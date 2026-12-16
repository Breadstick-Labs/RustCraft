# Package only the feature-gated Studio binary. Test the archive in isolation
# before it can join the release files in dist/.
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64','linux-x64','macos-arm64','macos-x64')][string]$Platform,
    [string]$OutputDirectory = 'dist',
    [ValidateSet('desktop','release')][string]$Profile = 'desktop',
    [switch]$Graphical
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$os = if ($IsWindows) { 'windows' } elseif ($IsMacOS) { 'macos' } else { 'linux' }
# Allow the Intel target on Apple silicon. The extracted build must still
# pass lipo, signature checks and an actual launch through Rosetta.
$intelOnArm = $IsMacOS -and $arch -eq 'arm64' -and $Platform -eq 'macos-x64'
if ($Platform -ne "$os-$arch" -and !$intelOnArm) { throw "Expected $Platform, running on $os-$arch" }

# Wait for the actual exit code even with a Windows GUI subsystem executable.
function Invoke-StudioCheck([string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = Join-Path $unpacked $executable
    $start.WorkingDirectory = $unpacked
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    foreach ($arg in $Arguments) { $start.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        if (!$process.WaitForExit(180000)) {
            $process.Kill()
            throw "Packaged QA Studio timed out running $Arguments"
        }
        if ($process.ExitCode -ne 0) { throw "Packaged QA Studio failed running $Arguments ($($process.ExitCode))" }
        $output.GetAwaiter().GetResult().Trim()
    } finally { $process.Dispose() }
}

$work = [IO.Directory]::CreateTempSubdirectory('rustcraft-studio-').FullName
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'rustcraft-native').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable workspace version.' }
    $out = [IO.Path]::GetFullPath($OutputDirectory, $PWD.ProviderPath)
    $stage = [IO.Directory]::CreateDirectory((Join-Path $work 'package')).FullName
    $unpacked = [IO.Directory]::CreateDirectory((Join-Path $work 'unpacked')).FullName
    $name = if ($IsWindows) { 'rustcraft-studio.exe' } else { 'rustcraft-studio' }
    $bin = if ($intelOnArm) { Join-Path $metadata.target_directory 'x86_64-apple-darwin' } else { $metadata.target_directory }
    $source = Join-Path $bin $Profile $name
    $executable = if ($IsMacOS) { 'RustCraft Studio.app/Contents/MacOS/rustcraft-studio' } else { $name }
    $examples = @('workshop', 'doorway', 'before-nightfall', 'gallery') | ForEach-Object { "examples/shots/$_.shot" }
    $content = @('LICENSE', 'docs/item-studio.md', 'docs/shot-scripting.md', 'docs/studio-roadmap.md') + $examples
    foreach ($file in $content) {
        $target = Join-Path $stage $file
        [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
        Copy-Item -LiteralPath $file -Destination $target
    }
    $expected = $content + @($executable, 'Quick Start.txt', 'Version.txt')
    Set-Content -LiteralPath (Join-Path $stage 'Version.txt') -Value $version -Encoding ascii
    if ($env:RUSTCRAFT_BUILD_SHA) {
        if ($env:RUSTCRAFT_BUILD_SHA -cnotmatch '^[a-f0-9]{40}$') { throw 'Invalid build revision.' }
        $expected += 'Revision.txt'
        Set-Content -LiteralPath (Join-Path $stage 'Revision.txt') -Value $env:RUSTCRAFT_BUILD_SHA -Encoding ascii
    }
    $launch = if ($IsWindows) { 'Open rustcraft-studio.exe' } elseif ($IsMacOS) { 'Open RustCraft Studio.app' } else { 'Run ./rustcraft-studio' }
    @"
RustCraft QA Studio $version

$launch from the extracted folder. Studio runs on its own.

1. Select Scripts, then Examples and Before Nightfall.
2. Press Play to watch the film, or drag the timeline to a frame.
3. Try Workshop to edit a short camera move. Apply your changes and play again.
4. Use Save as to keep a copy. Export writes numbered PNGs into an empty folder.
5. For MP4 + frames, install FFmpeg with libx264 separately.
6. Open Terrain to save the original atlas or preview another terrain PNG.

Read docs/item-studio.md for the item workbench and docs/shot-scripting.md
for the language and command line. Editable scripts are in examples/shots.
"@ | Set-Content -LiteralPath (Join-Path $stage 'Quick Start.txt') -Encoding utf8NoBOM

    if ($IsMacOS) {
        $bundle = 'RustCraft Studio.app/Contents'
        $contents = Join-Path $stage $bundle
        $expected += @("$bundle/Info.plist", "$bundle/Resources/RustCraft.icns", "$bundle/Resources/LICENSE",
            "$bundle/_CodeSignature/CodeResources")
        [IO.Directory]::CreateDirectory((Join-Path $contents 'MacOS')) | Out-Null
        $resources = [IO.Directory]::CreateDirectory((Join-Path $contents 'Resources')).FullName
        Copy-Item -LiteralPath native/assets/icon.icns -Destination (Join-Path $resources 'RustCraft.icns')
        Copy-Item -LiteralPath LICENSE -Destination $resources
        $plist = Join-Path $contents 'Info.plist'
        Copy-Item -LiteralPath native/Info.plist -Destination $plist
        $fields = @{ CFBundleVersion = $version; CFBundleShortVersionString = $version; CFBundleExecutable = $name
                     CFBundleIdentifier = 'org.breadsticklabs.rustcraft.studio'; CFBundleName = 'RustCraft QA Studio' }
        foreach ($key in $fields.Keys) { plutil -replace $key -string $fields[$key] $plist }
    }
    $binary = Join-Path $stage $executable
    Copy-Item -LiteralPath $source -Destination $binary
    if (!$IsWindows) { chmod +x $binary }
    if ($IsMacOS) { codesign --force --sign - (Join-Path $stage 'RustCraft Studio.app') }

    if ($IsWindows) {
        $archive = Join-Path $work "RustCraft-studio-$Platform.zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($stage, $archive)
        $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        try { $entries = @($zip.Entries.FullName) } finally { $zip.Dispose() }
    } else {
        $archive = Join-Path $work "RustCraft-studio-$Platform.tar.gz"
        $options = if ($IsMacOS) { @('--no-mac-metadata', '--no-xattrs') } else { @() }
        tar @options -czf $archive -C $stage .
        $entries = @(tar -tzf $archive | Where-Object { !$_.EndsWith('/') } | ForEach-Object { $_ -replace '^\./', '' })
    }
    $delta = Compare-Object -CaseSensitive -ReferenceObject $expected -DifferenceObject $entries
    if ($delta) { throw "Incorrect Studio archive contents: $($delta.InputObject -join ', ')" }
    if ($IsWindows) { [IO.Compression.ZipFile]::ExtractToDirectory($archive, $unpacked) }
    else { tar -xzf $archive -C $unpacked }
    foreach ($file in $expected) {
        $before = Get-FileHash -LiteralPath (Join-Path $stage $file)
        $after = Get-FileHash -LiteralPath (Join-Path $unpacked $file)
        if ($before.Hash -ne $after.Hash) { throw "Corrupt Studio file: $file" }
    }
    if ($IsMacOS) {
        $cpu = if ($Platform -eq 'macos-x64') { 'x86_64' } else { 'arm64' }
        lipo (Join-Path $unpacked $executable) -verify_arch $cpu
        codesign --verify --strict (Join-Path $unpacked 'RustCraft Studio.app')
        foreach ($key in $fields.Keys) {
            $value = plutil -extract $key raw (Join-Path $unpacked "$bundle/Info.plist")
            if ($value -cne $fields[$key]) { throw "Unexpected $key in Studio app." }
        }
    }
    if ((Invoke-StudioCheck @('--version')) -cne "RustCraft QA Studio $version") { throw 'Incorrect Studio version.' }
    $embedded = Invoke-StudioCheck @('--smoke-test')
    foreach ($example in $examples) {
        $report = Invoke-StudioCheck @('check', $example)
        if (!$report -or !$embedded.Contains($report)) { throw "Bundled example differs from Studio: $example" }
        Write-Host $report
    }
    if ($Graphical) {
        # Seek across a block break in a second process on the same adapter.
        $workshop = 'examples/shots/workshop.shot'
        Invoke-StudioCheck @('film', $workshop, 'sequence', '--preview', '--range', '29', '31')
        Invoke-StudioCheck @('film', $workshop, 'seek', '--preview', '--range', '31', '31')
        Invoke-StudioCheck @('compare', 'sequence', 'seek')
        if (!(Test-Path -LiteralPath (Join-Path $unpacked 'seek/0031.png'))) { throw 'Missing Studio preview.' }
    }
    [IO.Directory]::CreateDirectory($out) | Out-Null
    Copy-Item -LiteralPath $archive -Destination $out -Force
    Write-Host "Verified $(Split-Path -Leaf $archive)"
} finally {
    Pop-Location
    [IO.Directory]::Delete($work, $true)
}
