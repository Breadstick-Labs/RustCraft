# Run after cargo build --locked --profile desktop -p faultglass-native.
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64','linux-x64','macos-arm64','macos-x64')][string]$Platform,
    [string]$OutputDirectory = 'dist'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $repo
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $out = [IO.Directory]::CreateDirectory((Join-Path (Get-Location) $OutputDirectory)).FullName
    $staging = [IO.Directory]::CreateTempSubdirectory('faultglass-package-').FullName
    $name = "Faultglass-$Platform"
    switch -Wildcard ($Platform) {
        'windows-*' {
            Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'desktop/faultglass-native.exe') -Destination (Join-Path $staging 'Faultglass.exe')
            Compress-Archive -LiteralPath (Join-Path $staging 'Faultglass.exe') -DestinationPath (Join-Path $out "$name.zip") -Force
        }
        'macos-*' {
            $contents = Join-Path $staging 'Faultglass.app/Contents'
            [IO.Directory]::CreateDirectory((Join-Path $contents 'MacOS')) | Out-Null
            Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'desktop/faultglass-native') -Destination (Join-Path $contents 'MacOS/Faultglass')
            Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Info.plist') -Destination $contents
            chmod +x (Join-Path $contents 'MacOS/Faultglass')
            # The Apple Silicon loader requires a valid local signature.
            codesign --force --sign - (Join-Path $staging 'Faultglass.app')
            tar -czf (Join-Path $out "$name.tar.gz") -C $staging Faultglass.app
        }
        'linux-*' {
            Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'desktop/faultglass-native') -Destination (Join-Path $staging 'faultglass')
            chmod +x (Join-Path $staging 'faultglass')
            tar -czf (Join-Path $out "$name.tar.gz") -C $staging faultglass
        }
    }
} finally {
    Pop-Location
}
