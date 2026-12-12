# Exercise the executables inside an extracted native package.
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$package = (Resolve-Path -LiteralPath $Directory).Path
$extension = if ($IsWindows) { '.exe' } else { '' }
$world = [IO.Directory]::CreateTempSubdirectory('rustcraft-server-test-').FullName

function Start-ServiceProcess([string]$Name, [string[]]$Arguments, [string]$JoinCode) {
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = Join-Path $package ($Name + $extension)
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.Environment.Remove('RUSTCRAFT_DIRECTORY') | Out-Null
    $info.Environment.Remove('RUSTCRAFT_JOIN_CODE') | Out-Null
    if ($JoinCode) { $info.Environment['RUSTCRAFT_JOIN_CODE'] = $JoinCode }
    foreach ($argument in $Arguments) { $info.ArgumentList.Add($argument) }
    [Diagnostics.Process]::Start($info)
}

function Read-StartupLine([Diagnostics.Process]$Process) {
    $read = $Process.StandardOutput.ReadLineAsync()
    if (!$read.Wait(15000)) { throw 'Service startup timed out.' }
    $read.Result
}

$directoryProcess = Start-ServiceProcess 'rustcraft-directory' @('--bind', '127.0.0.1:0')
try {
    $line = Read-StartupLine $directoryProcess
    if ($line -notmatch '^Directory listening on (127\.0\.0\.1:\d+)$') { throw "Directory startup failed. $line" }
    $url = "http://" + $Matches[1]
    & (Join-Path $package ('rustcraft-directory' + $extension)) --check $url
    $game = Start-ServiceProcess 'rustcraft-server' @('--bind','127.0.0.1:0','--world',$world,'--seed','Cinder shelf','--no-lan','--private')
    try {
        $line = Read-StartupLine $game
        if ($line -notmatch '^Game listening on (127\.0\.0\.1:\d+) .* certificate ([0-9a-f]{64})$') {
            throw "Game server startup failed. $line"
        }
        $invite = Get-Content -LiteralPath (Join-Path $world 'join-code')
        $agent = Start-ServiceProcess 'rustcraft-agent' @('--join', $Matches[1], '--fingerprint', $Matches[2], '--temporary') $invite
        try {
            $agent.StandardInput.WriteLine('{}')
            $agent.StandardInput.Close()
            $view = Read-StartupLine $agent | ConvertFrom-Json
            if ($view.screen -ne 'play' -or $view.view.Count -ne 7 -or $null -ne $view.seed) {
                throw "Packaged agent did not receive a first-person view. $($view.error)"
            }
            if (!$agent.WaitForExit(15000) -or $agent.ExitCode) { throw 'Agent did not disconnect cleanly.' }
        } finally {
            if (!$agent.HasExited) { $agent.Kill() }
            $agent.Dispose()
        }
        $game.StandardInput.WriteLine('stop')
        $game.StandardInput.Flush()
        if (!$game.WaitForExit(15000) -or $game.ExitCode -ne 0) { throw 'Game server failed to save and stop.' }
        if (!(Get-ChildItem -LiteralPath $world -Filter 'level.rcnet' -File)) { throw 'World checkpoint missing after shutdown.' }
    } finally {
        if (!$game.HasExited) { $game.Kill() }
        $game.Dispose()
    }
} finally {
    if (!$directoryProcess.HasExited) { $directoryProcess.Kill() }
    $directoryProcess.Dispose()
}
