#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('All', 'Local', 'Server', 'Dedicated', 'Control', 'Burst', 'Chain', 'Clock', 'Harvest', 'Spawners', 'Mixed')]
    [string]$Scenario = 'All',
    [ValidateRange(1, 4)][int]$Scale = 1,
    [ValidateRange(2, 1024)][int]$Clients = 8,
    [ValidateRange(0, 1024)][int]$WebClients = 0,
    [ValidateRange(1, 100)][int]$Repeat = 1,
    [ValidateRange(1, 72000)][int]$Ticks,
    [ValidateSet('desktop', 'release')][string]$Profile = 'desktop',
    [switch]$RequireSmooth,
    [switch]$ReplayTerrain,
    [switch]$RecordTicks
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($WebClients -gt $Clients) {
    throw '-WebClients must be a subset of -Clients.'
}
if ($RecordTicks -and $Scenario -notin 'Local', 'All') {
    throw '-RecordTicks needs the local simulation. Select Local or All.'
}
$filter = switch ($Scenario) {
    'All'    { '' }
    'Local'  { 'local' }
    'Server' { 'server_' }
    'Dedicated' { 'clients::dedicated::restart_chain' }
    default  { 'server_' + $Scenario.ToLowerInvariant() }
}
$expected = switch ($Scenario) {
    'All' { 15 }
    { $_ -in 'Local', 'Server' } { 7 }
    default { 1 }
}

# The separate two-worker comparison also records Mixed.json. It cannot
# share a replay directory with the normal four-worker Mixed scenario.
$selection = @('--exact')
if ($Scenario -in 'All', 'Server') {
    $selection = @('--skip', 'realm::stress::server_mixed_two_workers')
}
$phases = @([pscustomobject]@{
    Arguments = @('-p', 'rustcraft-net', '--lib', "realm::stress::$filter")
    Selection = $selection
    Expected = $expected
})
if ($ReplayTerrain) {
    if ($Scenario -in 'Local', 'Dedicated') {
        throw '-ReplayTerrain needs an in-process host. Select All, Server or a build name.'
    }
    $phases += [pscustomobject]@{
        Arguments = @('-p', 'rustcraft-native', '--bin', 'rustcraft-native', 'streaming::replay::recorded_patches')
        Selection = @('--exact')
        Expected = if ($Scenario -in 'All', 'Server') { 7 } else { 1 }
    }
}

$prior = @{}
foreach ($name in 'SCALE', 'CLIENTS', 'WEB_CLIENTS', 'TICKS', 'STRICT', 'PROFILE', 'TRACES', 'DIGESTS') {
    $key = "RUSTCRAFT_STRESS_$name"
    $prior[$key] = [Environment]::GetEnvironmentVariable($key)
}
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $env:RUSTCRAFT_STRESS_SCALE = "$Scale"
    $env:RUSTCRAFT_STRESS_PROFILE = $Profile
    $env:RUSTCRAFT_STRESS_CLIENTS = "$Clients"
    $env:RUSTCRAFT_STRESS_WEB_CLIENTS = "$WebClients"
    $env:RUSTCRAFT_STRESS_TICKS = if ($Ticks) { "$Ticks" } else { $null }
    $env:RUSTCRAFT_STRESS_STRICT = if ($RequireSmooth) { '1' } else { '0' }
    $revision = git rev-parse HEAD
    $dirty = [bool](git status --porcelain)
    $folder = [IO.Directory]::CreateDirectory((Join-Path $PWD 'target/stress'))
    $path = Join-Path $folder.FullName ("{0:yyyyMMdd-HHmmss-fff}-{1}.jsonl" -f [DateTime]::UtcNow, $PID)
    Write-Host "Writing measurements to $path"
    $firstDigest = $null
    for ($run = 1; $run -le $Repeat; $run++) {
        $env:RUSTCRAFT_STRESS_DIGESTS = if ($RecordTicks) { "$path.run$run.sha256" } else { $null }
        $env:RUSTCRAFT_STRESS_TRACES = if ($ReplayTerrain) {
            [IO.Directory]::CreateDirectory("$path.run$run").FullName
        } else { $null }
        foreach ($phase in $phases) {
            $seen = 0
            $cargoArgs = $phase.Arguments
            $testArgs = $phase.Selection
            cargo test --locked --profile $Profile @cargoArgs -- --ignored @testArgs --nocapture --test-threads=1 |
                ForEach-Object {
                    if ($_ -match 'STRESS (\{.*\})$') {
                        $sample = $Matches[1] | ConvertFrom-Json -AsHashtable
                        $sample.run = $run
                        $sample.revision = $revision
                        $sample.dirty = $dirty
                        $sample.profile = $Profile
                        $sample.os = $PSVersionTable.OS
                        $sample | ConvertTo-Json -Depth 8 -Compress | Add-Content -LiteralPath $path
                        $seen++
                        $timing = $sample['tick'] ?? $sample['terrain']
                        [pscustomobject]@{
                            Run = $run
                            Scenario = $sample.scenario
                            Clients = $sample.clients
                            Web = $sample['web_clients']
                            Smooth = $sample.smooth
                            TPS = $sample['tps']
                            StepMaxMs = if ($timing) { $timing.max_ms }
                            ClientP99ms = if ($sample.clients) { $sample.exchange.p99_ms }
                            ClientMaxMs = if ($sample.clients) { $sample.exchange.max_ms }
                            DrainTicks = $sample['max_drain_ticks']
                            MaxSkipped = $sample['max_skipped']
                            StepP99ms = if ($timing) { $timing.p99_ms }
                            Over50ms = if ($sample['tick']) { $sample.tick.over_50_ms }
                        }
                    } elseif ($_ -match 'FAILED|failures:') {
                        Write-Host $_
                    }
                }
            if ($LASTEXITCODE -ne 0 -or $seen -ne $phase.Expected) {
                throw "Stress run $run failed or incomplete ($seen of $($phase.Expected) measurements for $($phase.Arguments[1])). See $path and Cargo output."
            }
        }
        if ($RecordTicks) {
            $file = $env:RUSTCRAFT_STRESS_DIGESTS
            $digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash
            Write-Host "Recorded local ticks in $file ($digest)"
            if ($run -eq 1) {
                $firstDigest = $digest
            } elseif ($digest -ne $firstDigest) {
                throw "Simulation changed between repeats. Compare $path.run1.sha256 with $file."
            }
        }
    }
} finally {
    foreach ($key in $prior.Keys) {
        if ($null -eq $prior[$key]) {
            Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue
        } else {
            [Environment]::SetEnvironmentVariable($key, $prior[$key])
        }
    }
    Pop-Location
}
