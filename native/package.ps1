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
function Write-Archive([string]$Source, [string]$Name) {
    if ($Platform -eq 'windows-x64') {
        $files = (Get-ChildItem -LiteralPath $Source -File).FullName
        Compress-Archive -LiteralPath $files -DestinationPath (Join-Path $out "$Name.zip") -Force
    } else {
        # macOS tar otherwise adds AppleDouble records even for signed bundles.
        $options = if ($IsMacOS) { @('--no-mac-metadata', '--no-xattrs') } else { @() }
        tar @options -czf (Join-Path $out "$Name.tar.gz") -C $Source .
    }
}

Push-Location -LiteralPath $repo
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'rustcraft-native').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable workspace version.' }
    $bin = Join-Path $metadata.target_directory $Profile
    $out = [IO.Path]::GetFullPath($OutputDirectory, $PWD.ProviderPath)
    [IO.Directory]::CreateDirectory($out) | Out-Null
    $staging = [IO.Directory]::CreateTempSubdirectory('rustcraft-package-').FullName
    $game = [IO.Directory]::CreateDirectory((Join-Path $staging 'game')).FullName
    $tools = [IO.Directory]::CreateDirectory((Join-Path $staging 'tools')).FullName
    $extension = if ($Platform -eq 'windows-x64') { '.exe' } else { '' }
    foreach ($tool in 'rustcraft-server','rustcraft-directory','rustcraft-agent') {
        $filename = $tool + $extension
        $copy = Join-Path $tools $filename
        Copy-Item -LiteralPath (Join-Path $bin $filename) -Destination $copy
        if ($Platform -ne 'windows-x64') { chmod +x $copy }
        if ($Platform -like 'macos-*') { codesign --force --sign - $copy }
    }
    foreach ($folder in $game, $tools) {
        Copy-Item -LiteralPath LICENSE -Destination $folder
        Set-Content -LiteralPath (Join-Path $folder 'Version.txt') -Value $version -Encoding ascii
        if ($env:RUSTCRAFT_BUILD_SHA) {
            if ($env:RUSTCRAFT_BUILD_SHA -notmatch '^[a-f0-9]{40}$') { throw 'Invalid build revision.' }
            Set-Content -LiteralPath (Join-Path $folder 'Revision.txt') -Value $env:RUSTCRAFT_BUILD_SHA -Encoding ascii
        }
    }
    switch -Wildcard ($Platform) {
        'windows-*' {
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native.exe') -Destination (Join-Path $game 'RustCraft.exe')
        }
        'macos-*' {
            $contents = Join-Path $game 'RustCraft.app/Contents'
            [IO.Directory]::CreateDirectory((Join-Path $contents 'MacOS')) | Out-Null
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native') -Destination (Join-Path $contents 'MacOS/RustCraft')
            $plist = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'Info.plist')
            Set-Content -LiteralPath (Join-Path $contents 'Info.plist') -Value $plist.Replace('@VERSION@', $version) -Encoding utf8NoBOM
            $resources = [IO.Directory]::CreateDirectory((Join-Path $contents 'Resources')).FullName
            Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets/icon.icns') -Destination (Join-Path $resources 'RustCraft.icns')
            Copy-Item -LiteralPath LICENSE -Destination (Join-Path $resources 'LICENSE')
            chmod +x (Join-Path $contents 'MacOS/RustCraft')
            codesign --force --sign - (Join-Path $game 'RustCraft.app')
        }
        'linux-*' {
            $client = Join-Path $game 'rustcraft'
            Copy-Item -LiteralPath (Join-Path $bin 'rustcraft-native') -Destination $client
            chmod +x $client
        }
    }
    Write-Archive $game "RustCraft-$Platform"
    Write-Archive $tools "RustCraft-tools-$Platform"
} finally {
    if ($staging -and (Test-Path -LiteralPath $staging)) { [IO.Directory]::Delete($staging, $true) }
    Pop-Location
}
