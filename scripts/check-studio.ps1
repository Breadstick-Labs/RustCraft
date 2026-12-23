# Exercise the extracted download using only the public Studio entry points.
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string[]]$Examples,
    [switch]$Graphical,
    [switch]$Video
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Start-StudioProcess([string[]]$Arguments, [switch]$PipeInput) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = Join-Path $Directory $Executable
    $start.WorkingDirectory = $Directory
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    if ($PipeInput) {
        $start.RedirectStandardInput = $true
        $start.StandardInputEncoding = [Text.UTF8Encoding]::new($false)
    }
    foreach ($arg in $Arguments) { $start.ArgumentList.Add($arg) }
    [Diagnostics.Process]::Start($start)
}

function Invoke-StudioCheck([string[]]$Arguments) {
    $process = Start-StudioProcess $Arguments
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        if (!$process.WaitForExit(180000)) {
            $process.Kill($true)
            throw "Packaged Studio timed out running $Arguments"
        }
        if ($process.ExitCode -ne 0) { throw "Packaged Studio failed running $Arguments ($($process.ExitCode))" }
        $output.GetAwaiter().GetResult().Trim()
    } finally { $process.Dispose() }
}

# Require a flushed JSON response before writing the next request. This also
# catches a stray banner on stdout or a Windows launch that drops stdin.
function Send-StudioMessage([Diagnostics.Process]$Server, [hashtable]$Message) {
    $Message.jsonrpc = '2.0'
    $Server.StandardInput.WriteLine((ConvertTo-Json -InputObject $Message -Depth 8 -Compress))
    $Server.StandardInput.Flush()
    if (!$Message.ContainsKey('id')) { return }
    $line = $Server.StandardOutput.ReadLineAsync()
    if (!$line.Wait(60000)) { throw "Studio MCP timed out during $($Message.method)" }
    $reply = $line.GetAwaiter().GetResult() | ConvertFrom-Json
    if ($reply.jsonrpc -cne '2.0' -or $reply.id -ne $Message.id -or $reply.error -or $null -eq $reply.result) {
        throw "Invalid Studio MCP reply to $($Message.method): $($line.Result)"
    }
    $reply.result
}

function Test-StudioAgent([string]$Rehearsal) {
    $server = Start-StudioProcess @('--mcp') -PipeInput
    try {
        $protocol = '2025-11-25'
        $hello = Send-StudioMessage $server @{ id = 1; method = 'initialize'; params = @{
            protocolVersion = $protocol; capabilities = @{}
            clientInfo = @{ name = 'studio-package-test'; version = $Version }
        }}
        if ($hello.protocolVersion -cne $protocol -or $hello.serverInfo.name -cne 'rustcraft-studio' -or
            $hello.serverInfo.version -cne $Version) {
            throw 'Incorrect packaged Studio MCP server.'
        }
        Send-StudioMessage $server @{ method = 'notifications/initialized' }
        $list = Send-StudioMessage $server @{ id = 2; method = 'tools/list'; params = @{} }
        foreach ($tool in 'list_scripts', 'read_script', 'check_script', 'preview_frame') {
            if ($list.tools.name -cnotcontains $tool) { throw "Missing Studio MCP tool $tool" }
        }
        if ($list.tools.name -ccontains 'save_script') { throw 'Unexpected write tool without a shared folder.' }
        $take = Send-StudioMessage $server @{ id = 3; method = 'tools/call'; params = @{
            name = 'check_script'; arguments = @{ name = 'example:workshop' }
        }}
        if ($take.isError -or !$take.content -or $take.content[0].text -cnotmatch 'Workshop') {
            throw 'Studio MCP could not check the bundled Workshop example.'
        }
        $report = $take.content[0].text | ConvertFrom-Json
        $example = Get-FileHash -LiteralPath (Join-Path $Directory 'examples/shots/workshop.shot')
        $digest = $report.shots[0].scene_sha256
        if ($report.sha256 -ne $example.Hash -or !$digest -or !$Rehearsal.Contains($digest)) {
            throw 'Studio MCP and the standalone app used different Workshop scripts or scenes.'
        }
        # Checking each file alone would miss a newly embedded example
        # omitted from the editable scripts in the download.
        $listing = Send-StudioMessage $server @{ id = 4; method = 'tools/call'; params = @{
            name = 'list_scripts'; arguments = @{}
        }}
        if ($listing.isError -or !$listing.content) { throw 'Studio MCP could not list bundled examples.' }
        $scripts = $listing.content[0].text | ConvertFrom-Json
        $names = @($Examples | ForEach-Object { 'example:' + [IO.Path]::GetFileNameWithoutExtension($_) })
        $delta = Compare-Object -CaseSensitive -ReferenceObject $names -DifferenceObject @($scripts.examples.name)
        if ($delta) { throw "Packaged scripts differ from Studio examples: $($delta.InputObject -join ', ')" }
        $server.StandardInput.Close()
        if (!$server.WaitForExit(15000) -or $server.ExitCode -ne 0) { throw 'Studio MCP failed to close.' }
        Write-Host 'Verified Studio MCP on standard input and output.'
    } finally {
        if (!$server.HasExited) { $server.Kill($true) }
        $server.Dispose()
    }
}

function Test-StudioVideo {
    # Test the optional external encoder on a tiny clip with a camera move
    # and a visible edit. Exercise the same filenames a creator would use.
    @'
film 1
fps 24
size 320 180
start 2
shot Timber 6
world 73 8 95 8 1
stage meadow 6 6
camera 0,2,5 | 0,1,0 | 48
at 6 camera smooth 2,2,4 | 0,1,0 | 44
place 0 0 0 Log
at 3 break 0 0 0 Log
'@ | Set-Content -LiteralPath (Join-Path $Directory 'video check.shot') -Encoding utf8NoBOM
    $movies = [IO.Directory]::CreateDirectory((Join-Path $Directory 'Movies 100% %04d')).FullName
    $sentinel = Join-Path $movies '0000.png'
    [IO.File]::WriteAllText($sentinel, 'existing file')
    $codecs = [ordered]@{ webm = 'vp9'; mp4 = 'h264' }
    foreach ($format in $codecs.Keys) {
        Invoke-StudioCheck @('film', 'video check.shot', "take $format", "--$format")
        $reference = Join-Path $Directory "take $format" "film.$format"
        $movie = Join-Path $movies "My 100% loop.$format"
        Invoke-StudioCheck @('movie', 'video check.shot', $movie)
        $probe = ffprobe -v error -select_streams v:0 -count_frames -of json -show_entries stream=codec_name,width,height,avg_frame_rate,nb_read_frames $movie |
            ConvertFrom-Json
        $stream = $probe.streams[0]
        if ($stream.codec_name -cne $codecs[$format] -or $stream.width -ne 320 -or $stream.height -ne 180 -or
            $stream.avg_frame_rate -ne '24/1' -or $stream.nb_read_frames -ne '6') {
            throw "Incorrect encoded Studio video: $movie"
        }
        # Compare decoded pixels, including the wrap across frame zero.
        $fromPngs = ffmpeg -v error -nostdin -i $reference -map 0:v:0 -f hash -hash sha256 -
        $direct = ffmpeg -v error -nostdin -i $movie -map 0:v:0 -f hash -hash sha256 -
        if (!$direct -or $fromPngs -cne $direct) { throw "Movie differs from the recorded frames: $movie" }
    }
    if ([IO.File]::ReadAllText($sentinel) -cne 'existing file' -or
        @(Get-ChildItem -LiteralPath $movies -Force).Count -ne 3) {
        throw 'A movie export left extra files or changed unrelated content.'
    }
    $bare = 'Bare name.webm'
    Invoke-StudioCheck @('movie', 'video check.shot', $bare, '--preview')
    if (!(Test-Path -LiteralPath (Join-Path $Directory $bare) -PathType Leaf)) {
        throw 'A bare movie filename must save in the current directory.'
    }
    Write-Host 'Verified standalone WebM and MP4 movies and matching frame order.'
    Invoke-StudioCheck @('compare', 'take webm', 'take mp4')
}

if ((Invoke-StudioCheck @('--version')) -cne "RustCraft Studio $Version") { throw 'Incorrect Studio version.' }
$usage = Invoke-StudioCheck @('--help')
foreach ($entry in "RustCraft Studio $Version", 'rustcraft-studio', 'actors', '--mcp', 'movie SCRIPT', '--webm', '--mp4') {
    if (!$usage.Contains($entry)) { throw "Missing $entry in Studio help." }
}
$catalog = Invoke-StudioCheck @('actors', 'list') | ConvertFrom-Json
if ($catalog.mobs.name -cnotcontains 'Chicken' -or $catalog.projectiles.name -cnotcontains 'Egg') {
    throw 'Missing First Flight actors in the packaged catalog.'
}
$structures = Invoke-StudioCheck @('structures', 'list') | ConvertFrom-Json
if ($structures.Count -ne 38 -or $structures.name -cnotcontains 'Stronghold' -or
    $structures.name -cnotcontains 'End City' -or $structures.name -match 'Millwater') {
    throw 'Unexpected structure catalog in packaged Studio.'
}
$pieces = Invoke-StudioCheck @('structures', 'pieces') | ConvertFrom-Json
if ($pieces.name -cnotcontains 'end_city/ship' -or $pieces.name -cnotcontains 'igloo/bottom') {
    throw 'Missing structure templates in packaged Studio.'
}
$embedded = Invoke-StudioCheck @('--smoke-test')
foreach ($example in $Examples) {
    $report = Invoke-StudioCheck @('check', $example)
    if (!$report -or !$embedded.Contains($report)) { throw "Bundled example differs from Studio: $example" }
    Write-Host $report
}
Test-StudioAgent $embedded
if ($Graphical) {
    # Seek across a block break in a second process on the same adapter.
    $workshop = 'examples/shots/workshop.shot'
    Invoke-StudioCheck @('film', $workshop, 'sequence', '--preview', '--range', '29', '31')
    Invoke-StudioCheck @('film', $workshop, 'seek', '--preview', '--range', '31', '31')
    Invoke-StudioCheck @('compare', 'sequence', 'seek')
    if (!(Test-Path -LiteralPath (Join-Path $Directory 'seek/0031.png'))) { throw 'Missing Studio preview.' }
}
if ($Video) { Test-StudioVideo }
