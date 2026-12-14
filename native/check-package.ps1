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

$unpacked = [IO.Directory]::CreateTempSubdirectory('rustcraft-check-').FullName
try {
    $path = Join-Path $Directory "RustCraft-$Platform"
    if ($IsWindows) {
        Expand-Archive -LiteralPath "$path.zip" -DestinationPath $unpacked
        $player = 'RustCraft.exe'
    } else {
        tar -xzf "$path.tar.gz" -C $unpacked
        $player = 'rustcraft'
        if ($IsMacOS) {
            $player = 'RustCraft.app/Contents/MacOS/RustCraft'
            $cpu = if ($Platform -eq 'macos-x64') { 'x86_64' } else { 'arm64' }
            foreach ($file in $player, 'rustcraft-server', 'rustcraft-directory', 'rustcraft-agent') {
                lipo (Join-Path $unpacked $file) -verify_arch $cpu
            }
            foreach ($file in 'RustCraft.app', 'rustcraft-server', 'rustcraft-directory', 'rustcraft-agent') {
                codesign --verify --strict (Join-Path $unpacked $file)
            }
        }
    }
    foreach ($file in 'LICENSE', 'README.md', 'Millwater.md', 'millwater.jpg', 'Farming.md', 'harvest.png', 'Directory.md', 'Server.md', 'server.env.example', 'Agents.md', 'agent_party.py', 'millwater_party.py') {
        if (!(Test-Path -LiteralPath (Join-Path $unpacked $file) -PathType Leaf)) {
            throw "Missing packaged file $file"
        }
    }
    $expectedLicense = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $PSScriptRoot '../LICENSE')).Hash
    $licenses = @('LICENSE')
    if ($IsMacOS) { $licenses += 'RustCraft.app/Contents/Resources/LICENSE' }
    foreach ($file in $licenses) {
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $unpacked $file)).Hash -ne $expectedLicense) {
            throw "Incorrect license in $file."
        }
    }
    foreach ($file in Get-ChildItem -LiteralPath $unpacked -Filter '*.md' -File) {
        $text = Get-Content -Raw -LiteralPath $file.FullName
        foreach ($link in [regex]::Matches($text, '\]\(([^)\s#]+)(?:#[^)\s]*)?\)')) {
            $target = $link.Groups[1].Value
            if ($target -match '^[a-z][a-z0-9+.-]*:') { continue }
            if (!(Test-Path -LiteralPath (Join-Path $unpacked $target) -PathType Leaf)) {
                throw "Broken relative link in $($file.Name) to $target"
            }
        }
    }
    $readme = Get-Content -Raw -LiteralPath (Join-Path $unpacked 'README.md')
    $guide = Get-Content -Raw -LiteralPath (Join-Path $unpacked 'Millwater.md')
    $farming = Get-Content -Raw -LiteralPath (Join-Path $unpacked 'Farming.md')
    if (!$readme.Contains('](LICENSE)') -or
        !$readme.Contains('[RustCraft by Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft)')) {
        throw 'Missing project credit or license link in the packaged readme.'
    }
    if (!$readme.Contains('](Millwater.md)') -or !$guide.Contains('](Server.md)') -or
        !$readme.Contains('](Farming.md)') -or !$farming.Contains('](harvest.png)')) {
        throw 'Broken offline links between the readme, player guides and server guide.'
    }
    $version = Get-Content -LiteralPath (Join-Path $unpacked 'Version.txt')
    $metadata = cargo metadata --locked --no-deps --format-version 1 --manifest-path "$PSScriptRoot/Cargo.toml" | ConvertFrom-Json
    if ($version -ne ($metadata.packages | Where-Object name -eq 'rustcraft-native').version) {
        throw 'Incorrect packaged version.'
    }
    if ($IsMacOS) {
        foreach ($key in 'CFBundleVersion', 'CFBundleShortVersionString') {
            $field = plutil -extract $key raw (Join-Path $unpacked 'RustCraft.app/Contents/Info.plist')
            if ($field -ne $version) { throw "Unexpected $key in the app bundle." }
        }
    }
    if ($env:RUSTCRAFT_BUILD_SHA) {
        $revision = Get-Content -LiteralPath (Join-Path $unpacked 'Revision.txt')
        if ($revision -ne $env:RUSTCRAFT_BUILD_SHA) { throw 'Incorrect build revision.' }
    }
    $process = Start-Process (Join-Path $unpacked $player) -ArgumentList '--smoke-test' -PassThru
    try {
        if (!$process.WaitForExit(120000)) {
            $process.Kill()
            throw 'Packaged player smoke test timed out.'
        }
        if ($process.ExitCode -ne 0) { throw "Packaged player failed ($($process.ExitCode))." }
    } finally {
        $process.Dispose()
    }
    & "$PSScriptRoot/check-services.ps1" -Directory $unpacked
    if ($Graphical) { & "$PSScriptRoot/check-peers.ps1" -Directory $unpacked }
} finally {
    [IO.Directory]::Delete($unpacked, $true)
}
