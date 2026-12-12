# Check existing reports, or run the packaged player and check its new reports.
#requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Check')]
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory, ParameterSetName='Run')][string]$Player,
    [Parameter(ParameterSetName='Run')][ValidateSet('Crowd','Core','Full')][string]$Suite = 'Core',
    [switch]$RequireBudget
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-BenchmarkRoute($Report) {
    # Reports from before the walking route only stored flight and crowd flags.
    if ($Report.PSObject.Properties['route']) { return $Report.route }
    if ($Report.moving_creatures) { return 'Crowd' }
    if ($Report.creative_flight) { return 'Flight' }
    return 'Camera'
}

if ($PSCmdlet.ParameterSetName -eq 'Run') {
    $exe = (Get-Item -LiteralPath $Player -ErrorAction Stop).FullName
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Specify the player executable.' }
    $output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Directory)
    [IO.Directory]::CreateDirectory($output) | Out-Null
    if (Get-ChildItem -LiteralPath $output -File -Filter '*.json') {
        throw "Choose a fresh output directory. $output already contains JSON reports."
    }

    # Each name encodes the fixture, radius and repetition or reduced scale.
    $routes = @('crowd-8-1')
    if ($Suite -ne 'Crowd') { $routes += 'walk-8-1', 'flight-8-1', 'camera-8-1' }
    if ($Suite -eq 'Full') {
        $routes += 'crowd-4-1', 'crowd-8-2', 'flight-8-2', 'crowd-8-3', 'flight-8-3',
                   'crowd-12-1', 'crowd-4-75', 'crowd-4-50'
    }
    foreach ($route in $routes) {
        $kind, $radius, $sample = $route.Split('-')
        $scale = if ($sample -in '50','75') { $sample } else { '100' }
        $flag = if ($kind -eq 'camera') { '--benchmark' } else { "--benchmark-$kind" }
        $path = Join-Path $output "$route.json"
        $start = [Diagnostics.ProcessStartInfo]::new($exe)
        $start.UseShellExecute = $false
        $start.Environment['RUSTCRAFT_BENCHMARK_SIZE'] = '1920x1080'
        $start.Environment['RUSTCRAFT_BENCHMARK_CHUNKS'] = $radius
        $start.Environment['RUSTCRAFT_BENCHMARK_SCALE'] = $scale
        $start.ArgumentList.Add($flag)
        $start.ArgumentList.Add($path)
        Write-Host "Running $route at $scale% world resolution"
        $client = [Diagnostics.Process]::Start($start)
        try {
            # The player allows 120 seconds for residency, then measures 45 seconds.
            if (!$client.WaitForExit(210000)) {
                $client.Kill()
                throw "$route timed out."
            }
            if ($client.ExitCode -or !(Test-Path -LiteralPath $path -PathType Leaf)) {
                throw "$route exited without completing a report."
            }
        } finally {
            $client.Dispose()
        }
        $written = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
        if ($written.view_chunks -ne [int]$radius -or $written.world_resolution_percent -ne [int]$scale -or
            (Get-BenchmarkRoute $written) -ne $kind) {
            throw "The player did not run the requested $route fixture."
        }
    }
}

$files = @(Get-ChildItem -LiteralPath $Directory -File -Filter '*.json' | Sort-Object Name)
if (!$files.Count) { throw "No benchmark reports in $Directory" }
$seconds = 0, 3, 6, 16, 16, 4
$phases = 'cold_start', 'idle', 'warm_traversal', 'fresh_terrain', 'turn_back', 'boundary_edits'
$fingerprint = $null
$overBudget = @()
foreach ($file in $files) {
    $name = $file.Name
    $report = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json
    $gpu = $report.hardware
    $current = @($gpu.build_commit, $gpu.adapter, $gpu.backend, $gpu.device_type, $gpu.os,
                 $gpu.arch, $gpu.driver, $gpu.driver_info) -join '|'
    if ($gpu.build_commit -notmatch '^[0-9a-f]{40}$' -or !$gpu.adapter -or !$gpu.backend) {
        throw "$name is missing build or GPU information. Set RUSTCRAFT_BUILD_SHA before compiling."
    }
    if ($null -eq $fingerprint) { $fingerprint = $current }
    if ($fingerprint -ne $current) { throw "$name differs in build or hardware from the rest of the set." }
    if ($report.seed -ne 9472 -or $report.view_chunks -notin 4..12 -or
        $report.timing -ne 'interval after GPU-completed scene draw' -or
        ($report.stages.phase -join ',') -ne ($phases -join ',')) {
        throw "$name has an unexpected route or timing method."
    }
    $scale = $report.world_resolution_percent
    if (($report.framebuffer_pixels -join 'x') -ne '1920x1080' -or $scale -notin 50,75,100 -or
        ($report.world_pixels -join 'x') -ne (@(1920,1080 | ForEach-Object { $_ * $scale / 100 }) -join 'x')) {
        throw "$name has an unexpected display or world resolution."
    }
    $kind = Get-BenchmarkRoute $report
    $count = $report.moving_creatures
    $actors = if ($kind -eq 'Crowd') { 512 } else { 0 }
    if ($count -ne $actors -or $report.creative_flight -ne ($kind -in 'Flight','Crowd')) {
        throw "$name has inconsistent flight or crowd settings."
    }
    $distance = switch ($kind) {
        'Camera' { 0, 0, 48, 384, 384, 0 }
        'Walk' { 0, 0, 26.4, 70.4, 70.4, 0 }
        { $_ -in 'Flight','Crowd' } { 0, 0, 65, 174, 174, 0 }
        default { throw "$name has an unknown fixture." }
    }
    # Two outstanding jobs per worker. Older builds used up to four workers.
    $jobLimit = if ($report.PSObject.Properties['route']) { 12 } else { 8 }
    for ($i = 0; $i -lt $phases.Count; $i++) {
        $s = $report.stages[$i]
        $label = "$name $($s.phase)"
        if ($s.frames -le 0 -or $s.elapsed_ms -le 0 -or $s.max_jobs -notin 0..$jobLimit -or
            $s.frame_p50_ms -le 0 -or $s.frame_p95_ms -lt $s.frame_p50_ms -or
            $s.frame_p99_ms -lt $s.frame_p95_ms) {
            throw "$label has invalid samples or exceeded the streaming queue limit."
        }
        if ($i -eq 0) { continue }
        if ($s.elapsed_ms -lt ($seconds[$i] * 1000 - 1) -or $s.elapsed_ms -gt ($seconds[$i] * 1000 + 1000)) {
            throw "$label did not sample the expected duration."
        }
        if ([Math]::Abs($s.travel_blocks - $distance[$i]) -gt [Math]::Max(1.0, 0.04 * $distance[$i])) {
            throw "$label travelled $($s.travel_blocks) blocks, expected about $($distance[$i])."
        }
        if ($kind -eq 'Walk' -and $distance[$i] -gt 0 -and
            ($s.moving_frames -lt 1 -or $s.moving_frames -ge $s.frames)) {
            throw "$label has an invalid number of moving frames."
        }
        if ($count -and ($s.min_creature_instances -ne $count -or $s.max_creature_instances -ne $count)) {
            throw "$label did not submit the full crowd on every frame."
        }
    }
    $warm = $report.stages[2]
    $ok = $warm.frame_p95_ms -le 16.7 -and $warm.frame_p99_ms -le 33.3
    if (!$ok) { $overBudget += $name }
    [PSCustomObject]@{
        File = $name
        Route = $kind
        Radius = $report.view_chunks
        World = $report.world_pixels -join 'x'
        Crowd = $count
        Blocks = [Math]::Round($warm.travel_blocks, 1)
        Warm95 = [Math]::Round($warm.frame_p95_ms, 2)
        Warm99 = [Math]::Round($warm.frame_p99_ms, 2)
        Fresh95 = [Math]::Round($report.stages[3].frame_p95_ms, 2)
        InBudget = $ok
    }
}
if ($RequireBudget -and $overBudget.Count) {
    throw "Warm traversal exceeds the frame budget in $($overBudget -join ', ')."
}
