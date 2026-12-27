# Package only the feature-gated Studio binary. Test the archive in isolation
# before it can join the release files in dist/.
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64','linux-x64','macos-arm64','macos-x64')][string]$Platform,
    [string]$OutputDirectory = 'dist',
    [ValidateSet('desktop','release')][string]$Profile = 'desktop',
    [switch]$Graphical,
    [switch]$Video
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$os = if ($IsWindows) { 'windows' } elseif ($IsMacOS) { 'macos' } else { 'linux' }
# Allow the Intel target on Apple silicon. The extracted build must still
# pass lipo, signature checks and an actual launch through Rosetta.
$intelOnArm = $IsMacOS -and $arch -eq 'arm64' -and $Platform -eq 'macos-x64'
if ($Platform -ne "$os-$arch" -and !$intelOnArm) { throw "Expected $Platform, running on $os-$arch" }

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
    $examples = @('workshop', 'doorway', 'before-nightfall', 'gallery', 'flight',
        'breakwater', 'lantern-loom', 'swatches', 'passengers') | ForEach-Object { "examples/shots/$_.shot" }
    $guides = @('docs/item-studio.md', 'docs/shot-scripting.md', 'docs/studio-video.md',
        'docs/studio-agents.md', 'docs/studio-roadmap.md', 'docs/browser-studio.md', 'docs/mob-art.md')
    # Include the actor and farming guides linked by this workbench version.
    $workbench = Get-Content -Raw -LiteralPath 'docs/item-studio.md'
    foreach ($article in 'villagers.md', 'horse-care.md', 'farming.md') {
        if ($workbench -cmatch ('\]\(' + [regex]::Escape($article) + '(?:#|\))')) {
            $guides += "docs/$article"
        }
    }
    # The farming guide embeds a field photo; ship it beside the guide.
    $offlineAssets = @('docs/mob-face-map.html')
    if ($guides -ccontains 'docs/farming.md') { $offlineAssets += 'docs/harvest.png' }
    # An explicit list keeps private drawings and editor backups out of
    # the archive. Match the repository layout so the offline bridge works
    # unchanged from the unpacked directory, without npm or a network.
    $mobs = 'native/assets/mobs'
    $offlineAssets += @("$mobs/manifest.json", "$mobs/models/Goat.bbmodel",
        "$mobs/examples/bluebell/Cow.mask.png", "$mobs/examples/bluebell/Cow.coat.png",
        'scripts/gameqa/mob-blockbench.mjs')
    $manifest = Get-Content -Raw -LiteralPath "$mobs/manifest.json" | ConvertFrom-Json
    if ($manifest.schema -ne 1) { throw 'Unsupported mob asset manifest.' }
    foreach ($look in 'classic', 'storybook') {
        $offlineAssets += "$mobs/$look/parts.csv"
        foreach ($skin in $manifest.families.skins) {
            if ($skin -cnotmatch '^[a-zA-Z][a-zA-Z0-9_]{0,63}$') { throw 'Invalid mob skin key.' }
            $offlineAssets += "$mobs/$look/$skin.png"
            foreach ($layer in 'mask', 'coat') {
                $file = "$mobs/$look/$skin.$layer.png"
                if (Test-Path -LiteralPath $file -PathType Leaf) { $offlineAssets += $file }
            }
        }
    }
    $content = @('LICENSE') + $guides + $offlineAssets + $examples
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
    # Only the repository references below require a browser. Keep the
    # creator guides, actor notes and editable examples available offline.
    $revision = if ($env:RUSTCRAFT_BUILD_SHA) { $env:RUSTCRAFT_BUILD_SHA } else { "v$version" }
    $online = @{
        'docs/browser-studio.md' = @('delivery.md')
        'docs/studio-video.md' = @('../native/src/renderer/studio/cinema/circuits.rs',
            '../native/src/renderer/studio/cinema/circuits/tests.rs')
        'docs/item-studio.md' = @('structures.md', 'structure-qa.md')
        'docs/horse-care.md' = @('server.md')
        'docs/farming.md' = @('server.md', '../README.md')
    }
    foreach ($guide in $guides) {
        if (!$online.ContainsKey($guide)) { continue }
        $copy = Join-Path $stage $guide
        $body = [IO.File]::ReadAllText($copy)
        foreach ($link in $online[$guide]) {
            $path = [IO.Path]::GetFullPath($link, (Join-Path $PWD 'docs'))
            if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing source for $guide ($link)" }
            $relative = [IO.Path]::GetRelativePath($PWD.ProviderPath, $path).Replace('\', '/')
            $url = "https://github.com/Breadstick-Labs/RustCraft/blob/$revision/$relative"
            $body = $body.Replace("]($link)", "]($url)").Replace("]($link#", "]($url#")
        }
        [IO.File]::WriteAllText($copy, $body)
    }
    $launch = if ($IsWindows) { 'Open rustcraft-studio.exe' } elseif ($IsMacOS) { 'Open RustCraft Studio.app' } else { 'Run ./rustcraft-studio' }
    @"
RustCraft Studio $version

$launch from the extracted folder. Studio runs on its own.

1. Select Scripts, then Examples and Before Nightfall.
2. Choose Prepare for smoother playback, then press Play or drag the timeline.
3. Try Workshop to edit a camera move or First Flight to follow an egg.
   Open Passengers for a two-seat river crossing and a minecart ride.
   Apply your changes and play again. Use Save as to keep your own copy.
4. With FFmpeg installed, click Export, choose a filename and click Save.
   Watch progress below the preview. Studio saves one WebM video.
5. Choose Actors to inspect the cast. Press 5 for the Iso view. Switch
   between Classic and Storybook in Look. Use Terrain to save the selected
   atlas or preview your own textures.
   For a painted cow, select Classic and search for mob:Cow. Choose
   Mob skins, then Open folder, and pick native/assets/mobs/examples/bluebell.
   Open docs/mob-face-map.html in a browser to look up the paint panels.
   See docs/mob-art.md for editable sheets, F5 reload and the model bridge.
6. Open Structures to orbit a site, cut through a roof or inspect a feature.
   Select Pieces and search for end_city/ship to see a single template.

Use the arrow beside Export for MP4 or numbered PNGs. PNG export works
with Studio alone. For movies, install FFmpeg separately with libvpx-vp9
for WebM or libx264 for MP4. Editable scripts are in examples/shots.

Read docs/item-studio.md for the workbench, docs/shot-scripting.md for
the language and docs/studio-video.md for video export. To work on .shot
scripts with an agent, see docs/studio-agents.md for the built-in --mcp mode.
"@ | Set-Content -LiteralPath (Join-Path $stage 'Quick Start.txt') -Encoding utf8NoBOM

    if ($IsMacOS) {
        $bundle = 'RustCraft Studio.app/Contents'
        $contents = Join-Path $stage $bundle
        $expected += @("$bundle/Info.plist", "$bundle/Resources/studio.icns", "$bundle/Resources/LICENSE",
            "$bundle/_CodeSignature/CodeResources")
        [IO.Directory]::CreateDirectory((Join-Path $contents 'MacOS')) | Out-Null
        $resources = [IO.Directory]::CreateDirectory((Join-Path $contents 'Resources')).FullName
        Copy-Item -LiteralPath native/assets/studio.icns -Destination $resources
        Copy-Item -LiteralPath LICENSE -Destination $resources
        $plist = Join-Path $contents 'Info.plist'
        Copy-Item -LiteralPath native/Info.plist -Destination $plist
        $fields = @{ CFBundleVersion = $version; CFBundleShortVersionString = $version; CFBundleExecutable = $name
                     CFBundleIdentifier = 'org.breadsticklabs.rustcraft.studio'; CFBundleName = 'RustCraft Studio'
                     CFBundleIconFile = 'studio.icns' }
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
    # The extracted guides are usable offline. Check local file links
    # against this package's allowlist, including case on Windows and Mac.
    $linkTargets = $content + @('examples/shots/')
    foreach ($guide in $guides) {
        $body = Get-Content -Raw -LiteralPath (Join-Path $unpacked $guide)
        foreach ($link in [regex]::Matches($body, '\]\((?![a-z]+:)([^#)\s]+)(?:#[^)]*)?\)')) {
            $path = [IO.Path]::GetFullPath($link.Groups[1].Value, (Join-Path $unpacked 'docs'))
            $relative = [IO.Path]::GetRelativePath($unpacked, $path).Replace('\', '/')
            if ($linkTargets -cnotcontains $relative) { throw "Missing target linked by $guide ($relative)" }
        }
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
    if ($IsWindows) {
        $properties = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $unpacked $executable))
        if ($properties.ProductName -cne 'RustCraft Studio' -or $properties.OriginalFilename -cne $name) {
            throw 'Incorrect Studio executable metadata.'
        }
    }
    # Load the unpacked templates through the public override path. Listing
    # the catalog parses and validates art without a graphics adapter.
    foreach ($look in 'classic', 'storybook') {
        $folder = Join-Path $unpacked "$mobs/$look"
        $json = & (Join-Path $unpacked $executable) --look $look --skins $folder actors list
        $catalog = ($json -join [Environment]::NewLine) | ConvertFrom-Json
        if (!$catalog.mobs.Count) { throw "Missing Studio actors for $look." }
        foreach ($actor in $catalog.mobs) {
            if ($manifest.families.skins -cnotcontains $actor.name) {
                throw "Missing $look skin for $($actor.name)."
            }
        }
    }
    & (Join-Path $PSScriptRoot 'check-studio.ps1') -Directory $unpacked -Executable $executable -Version $version `
        -Examples $examples -Graphical:$Graphical -Video:$Video
    [IO.Directory]::CreateDirectory($out) | Out-Null
    Copy-Item -LiteralPath $archive -Destination $out -Force
    Write-Host "Verified $(Split-Path -Leaf $archive)"
} finally {
    Pop-Location
    [IO.Directory]::Delete($work, $true)
}
