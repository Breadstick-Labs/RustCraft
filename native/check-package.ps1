# Verify the archive users receive, without relying on the Cargo output directory.
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64','linux-x64','macos-arm64','macos-x64')][string]$Platform,
    [string]$Directory = 'dist',
    [switch]$Graphical
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$os = if ($IsWindows) { 'windows' } elseif ($IsMacOS) { 'macos' } else { 'linux' }
$rosetta = $IsMacOS -and $arch -eq 'arm64' -and $Platform -eq 'macos-x64'
if (!$rosetta -and $Platform -ne "$os-$arch") { throw "Expected $Platform, running on $os-$arch" }

# Check raw entries before extraction. macOS tar can hide ._ files on disk.
function Expand-CheckedArchive([string]$Name, [string]$Destination, [string[]]$Files) {
    $path = Join-Path (Resolve-Path -LiteralPath $Directory).Path $Name
    if ($IsWindows) {
        $zip = [IO.Compression.ZipFile]::OpenRead("$path.zip")
        try {
            $names = @($zip.Entries.FullName)
        } finally { $zip.Dispose() }
    } else {
        $inputFile = [IO.File]::OpenRead("$path.tar.gz")
        $gzip = [IO.Compression.GZipStream]::new($inputFile, [IO.Compression.CompressionMode]::Decompress)
        $reader = [System.Formats.Tar.TarReader]::new($gzip)
        try {
            $names = @(
                while ($null -ne ($entry = $reader.GetNextEntry())) {
                    if ($entry.EntryType -eq 'Directory') { continue }
                    if ($entry.EntryType -notin 'RegularFile','V7RegularFile') { throw "Unexpected entry $($entry.Name)" }
                    $entry.Name -replace '^\./', ''
                }
            )
        } finally { $reader.Dispose(); $gzip.Dispose(); $inputFile.Dispose() }
    }
    # Downloaded CI archives carry a revision even during local verification.
    if (!$env:RUSTCRAFT_BUILD_SHA -and $names -ccontains 'Revision.txt') { $Files += 'Revision.txt' }
    $difference = Compare-Object -CaseSensitive -ReferenceObject $Files -DifferenceObject $names
    if ($difference) { throw "Incorrect contents of $Name ($($difference.InputObject -join ', '))" }
    if ($IsWindows) {
        Expand-Archive -LiteralPath "$path.zip" -DestinationPath $Destination
    } else {
        tar -xzf "$path.tar.gz" -C $Destination
    }
}

$unpacked = [IO.Directory]::CreateTempSubdirectory('rustcraft-check-').FullName
try {
    $game = [IO.Directory]::CreateDirectory((Join-Path $unpacked 'game')).FullName
    $tools = [IO.Directory]::CreateDirectory((Join-Path $unpacked 'tools')).FullName
    $expectedLicense = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $PSScriptRoot '../LICENSE')).Hash
    $metadata = cargo metadata --locked --no-deps --format-version 1 --manifest-path "$PSScriptRoot/Cargo.toml" | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'rustcraft-native').version
    $common = @('LICENSE', 'Version.txt')
    if ($env:RUSTCRAFT_BUILD_SHA) { $common += 'Revision.txt' }
    $services = @('rustcraft-server', 'rustcraft-directory', 'rustcraft-agent')
    $player = if ($IsWindows) { 'RustCraft.exe' } elseif ($IsMacOS) { 'RustCraft.app/Contents/MacOS/RustCraft' } else { 'rustcraft' }
    if ($IsWindows) { $services = @($services | ForEach-Object { "$_.exe" }) }
    $clientFiles = $common + $player
    if ($IsMacOS) {
        $clientFiles += @('RustCraft.app/Contents/Info.plist', 'RustCraft.app/Contents/Resources/RustCraft.icns',
            'RustCraft.app/Contents/Resources/LICENSE', 'RustCraft.app/Contents/_CodeSignature/CodeResources')
    }
    Expand-CheckedArchive "RustCraft-$Platform" $game $clientFiles
    Expand-CheckedArchive "RustCraft-tools-$Platform" $tools ($common + $services)
    foreach ($folder in $game, $tools) {
        if ((Get-Content -LiteralPath (Join-Path $folder 'Version.txt')) -ne $version) { throw "Incorrect version in $folder" }
        $stamp = Join-Path $folder 'Revision.txt'
        if (Test-Path -LiteralPath $stamp) {
            $revision = (Get-Content -Raw -LiteralPath $stamp).Trim()
            if ($revision -cnotmatch '^[a-f0-9]{40}$' -or ($env:RUSTCRAFT_BUILD_SHA -and $revision -cne $env:RUSTCRAFT_BUILD_SHA)) {
                throw "Incorrect revision in $folder"
            }
        }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $folder 'LICENSE')).Hash -ne $expectedLicense) {
            throw "Incorrect license in $folder"
        }
    }
    if ($IsMacOS) {
        $cpu = if ($Platform -eq 'macos-x64') { 'x86_64' } else { 'arm64' }
        lipo (Join-Path $game $player) -verify_arch $cpu
        codesign --verify --strict (Join-Path $game 'RustCraft.app')
        foreach ($file in $services) {
            lipo (Join-Path $tools $file) -verify_arch $cpu
            codesign --verify --strict (Join-Path $tools $file)
        }
        $license = Join-Path $game 'RustCraft.app/Contents/Resources/LICENSE'
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $license).Hash -ne $expectedLicense) { throw 'Incorrect app license.' }
        foreach ($key in 'CFBundleVersion', 'CFBundleShortVersionString') {
            $field = plutil -extract $key raw (Join-Path $game 'RustCraft.app/Contents/Info.plist')
            if ($field -ne $version) { throw "Unexpected $key in the app bundle." }
        }
    }
    $process = Start-Process (Join-Path $game $player) -ArgumentList '--smoke-test' -PassThru
    try {
        if (!$process.WaitForExit(120000)) {
            $process.Kill()
            throw 'Packaged player smoke test timed out.'
        }
        if ($process.ExitCode -ne 0) { throw "Packaged player failed ($($process.ExitCode))." }
    } finally {
        $process.Dispose()
    }
    & "$PSScriptRoot/check-services.ps1" -Directory $tools
    if ($Graphical) { & "$PSScriptRoot/check-peers.ps1" -Directory $game -ToolsDirectory $tools }
} finally {
    [IO.Directory]::Delete($unpacked, $true)
}
