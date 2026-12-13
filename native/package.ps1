# Run after cargo build --locked --profile desktop --workspace, or use -Profile release after a release build.
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64','linux-x64','macos-arm64','macos-x64')][string]$Platform,
    [string]$OutputDirectory = 'dist',
    [ValidateSet('desktop','release')][string]$Profile = 'desktop'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path -Parent $PSScriptRoot
$staging = $null
Push-Location -LiteralPath $repo
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'rustcraft-native').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable workspace version.' }
    $bin = Join-Path $metadata.target_directory $Profile
    $out = [IO.Directory]::CreateDirectory((Join-Path (Get-Location) $OutputDirectory)).FullName
    $staging = [IO.Directory]::CreateTempSubdirectory('rustcraft-package-').FullName
    $name = "RustCraft-$Platform"
    $extension = if ($Platform -eq 'windows-x64') { '.exe' } else { '' }
    foreach ($tool in 'rustcraft-server','rustcraft-directory','rustcraft-agent') {
        $filename = $tool + $extension
        $copy = Join-Path $staging $filename
        Copy-Item -LiteralPath (Join-Path $bin $filename) -Destination $copy
        if ($Platform -ne 'windows-x64') { chmod +x $copy }
        if ($Platform -like 'macos-*') { codesign --force --sign - $copy }
    }
    Set-Content -LiteralPath (Join-Path $staging 'Version.txt') -Value $version -Encoding ascii
    if ($env:RUSTCRAFT_BUILD_SHA) {
        if ($env:RUSTCRAFT_BUILD_SHA -notmatch '^[a-f0-9]{40}$') { throw 'Invalid build revision.' }
        Set-Content -LiteralPath (Join-Path $staging 'Revision.txt') -Value $env:RUSTCRAFT_BUILD_SHA -Encoding ascii
    }
    Copy-Item -LiteralPath README.md -Destination $staging
    Copy-Item -LiteralPath docs/server.md -Destination (Join-Path $staging 'Server.md')
    Copy-Item -LiteralPath server.env.example -Destination (Join-Path $staging 'server.env.example')
    Copy-Item -LiteralPath docs/agents.md -Destination (Join-Path $staging 'Agents.md')
    Copy-Item -LiteralPath examples/agent_party.py -Destination $staging
    Copy-Item -LiteralPath discovery/README.md -Destination (Join-Path $staging 'Directory.md')
    switch -Wildcard ($Platform) {
        'windows-*' {
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native.exe') -Destination (Join-Path $staging 'RustCraft.exe')
            $files = (Get-ChildItem -LiteralPath $staging -File).FullName
            Compress-Archive -LiteralPath $files -DestinationPath (Join-Path $out "$name.zip") -Force
        }
        'macos-*' {
            $contents = Join-Path $staging 'RustCraft.app/Contents'
            [IO.Directory]::CreateDirectory((Join-Path $contents 'MacOS')) | Out-Null
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native') -Destination (Join-Path $contents 'MacOS/RustCraft')
            $plist = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'Info.plist')
            Set-Content -LiteralPath (Join-Path $contents 'Info.plist') -Value $plist.Replace('@VERSION@', $version) -Encoding utf8NoBOM
            $resources = [IO.Directory]::CreateDirectory((Join-Path $contents 'Resources')).FullName
            Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets/icon.icns') -Destination (Join-Path $resources 'RustCraft.icns')
            chmod +x (Join-Path $contents 'MacOS/RustCraft')
            codesign --force --sign - (Join-Path $staging 'RustCraft.app')
        }
        'linux-*' {
            $client = Join-Path $staging 'rustcraft'
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native') -Destination $client
            chmod +x $client
        }
    }
    if ($Platform -ne 'windows-x64') {
        tar -czf (Join-Path $out "$name.tar.gz") -C $staging .
    }
} finally {
    if ($staging -and (Test-Path -LiteralPath $staging)) { [IO.Directory]::Delete($staging, $true) }
    Pop-Location
}
