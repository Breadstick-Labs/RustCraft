# Launch two packaged graphical clients against a real headless host.
param([Parameter(Mandatory)][string]$Directory, [string]$ToolsDirectory = $Directory)
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $Directory).Path
$fixture=[IO.Directory]::CreateTempSubdirectory('rustcraft-peer-smoke-').FullName
$extension=if($IsWindows){'.exe'}else{''}
function Start-PeerProcess([string]$Exe,[string[]]$Arguments,[string]$ProfileDir) {
    $info=[Diagnostics.ProcessStartInfo]::new()
    $folder=if($Exe -eq 'rustcraft-server'){$ToolsDirectory}else{$package}
    $info.FileName=Join-Path $folder ($Exe+$extension)
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.WindowStyle='Hidden'
    $info.RedirectStandardInput=$true
    $info.RedirectStandardOutput=$true
    if($ProfileDir){$info.Environment['RUSTCRAFT_DATA_DIR']=$ProfileDir}
    foreach($arg in $Arguments){$info.ArgumentList.Add($arg)}
    [Diagnostics.Process]::Start($info)
}
$peers=@()
$game=Start-PeerProcess 'rustcraft-server' @('--world',(Join-Path $fixture 'host'),'--bind','127.0.0.1:0','--seed','shared native test','--no-lan') ''
try {
    $startup=$game.StandardOutput.ReadLineAsync()
    if(!$startup.Wait(15000) -or $startup.Result -notmatch '^Game listening on (127\.0\.0\.1:\d+)'){
        throw 'The native test server failed to start.'
    }
    $address=$Matches[1]
    $client=if($IsWindows){'RustCraft'}elseif($IsMacOS){'RustCraft.app/Contents/MacOS/RustCraft'}else{'rustcraft'}
    foreach($name in @('one','two')){
        $profileDir=Join-Path $fixture $name
        [IO.Directory]::CreateDirectory($profileDir) | Out-Null
        $look=if($name -eq 'one'){'coast'}else{'grove'}
        $preferences=@{skin=$look;music=0;sound=0} | ConvertTo-Json
        [IO.File]::WriteAllText((Join-Path $profileDir 'preferences.json'),$preferences)
        $peers+=Start-PeerProcess $client @('--peer-smoke',$address) $profileDir
    }
    $clock=[Diagnostics.Stopwatch]::StartNew()
    while($true){
        if($peers.Where({$_.HasExited}).Count -gt 0){throw 'Native client exited before both peers were visible.'}
        if((Test-Path (Join-Path $fixture 'one/joined')) -and (Test-Path (Join-Path $fixture 'two/joined'))){break}
        if($clock.Elapsed.TotalSeconds -gt 60){throw "Two native clients did not observe each other. $fixture"}
        Start-Sleep -Milliseconds 150
    }
    foreach($name in @('one','two')){
        $joined=[IO.File]::ReadAllText((Join-Path $fixture "$name/joined"))
        if($joined -notmatch 'remote skins 1$'){throw "Missing remote skin for client $name. $joined"}
        [IO.File]::WriteAllText((Join-Path $fixture "$name/stop"),'stop')
    }
    foreach($peer in $peers){if(!$peer.WaitForExit(15000) -or $peer.ExitCode){throw 'Native client failed to close normally.'}}
    $game.StandardInput.WriteLine('stop')
    $game.StandardInput.Flush()
    if(!$game.WaitForExit(15000) -or $game.ExitCode){throw 'Dedicated server failed to commit its checkpoint.'}
    Write-Output 'Two native clients received distinct remote skins in the same 3D session.'
} finally {
    foreach($p in @($game)+$peers){if(!$p.HasExited){$p.Kill()};$p.Dispose()}
}
