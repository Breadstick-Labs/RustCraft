#requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('All', 'Local', 'Server', 'Dedicated', 'Control', 'Burst', 'Chain', 'Clock', 'Harvest', 'Spawners', 'Mixed')]
    [string]$Scenario = 'All',
    [ValidateRange(1, 3)][int]$Scale = 1,
    [ValidateRange(2, 32)][int]$Clients = 8,
    [ValidateRange(1, 100)][int]$Repeat = 1,
    [ValidateRange(1, 72000)][int]$Ticks,
    [ValidateSet('desktop', 'release')][string]$Profile = 'desktop',
    [switch]$RequireSmooth
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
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

$prior = $env:RUSTCRAFT_STRESS_SCALE, $env:RUSTCRAFT_STRESS_CLIENTS, $env:RUSTCRAFT_STRESS_TICKS, $env:RUSTCRAFT_STRESS_STRICT, $env:RUSTCRAFT_STRESS_PROFILE
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $env:RUSTCRAFT_STRESS_SCALE = "$Scale"
    $env:RUSTCRAFT_STRESS_PROFILE = $Profile
    $env:RUSTCRAFT_STRESS_CLIENTS = "$Clients"
    $env:RUSTCRAFT_STRESS_TICKS = if ($Ticks) { "$Ticks" } else { $null }
    $env:RUSTCRAFT_STRESS_STRICT = if ($RequireSmooth) { '1' } else { '0' }
    $revision = git rev-parse HEAD
    $dirty = [bool](git status --porcelain)
    $folder = [IO.Directory]::CreateDirectory((Join-Path $PWD 'target/stress'))
    $path = Join-Path $folder.FullName ("{0:yyyyMMdd-HHmmss-fff}-{1}.jsonl" -f [DateTime]::UtcNow, $PID)
    Write-Host "Writing measurements to $path"
    for ($run = 1; $run -le $Repeat; $run++) {
        $seen = 0
        cargo test --locked --profile $Profile -p rustcraft-net --lib "realm::stress::$filter" -- --ignored --nocapture --test-threads=1 |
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
                    [pscustomobject]@{
                        Run = $run
                        Scenario = $sample.scenario
                        Clients = $sample.clients
                        TPS = $sample['tps']
                        TickP99ms = if ($sample['tick']) { $sample.tick.p99_ms }
                        TickMaxMs = if ($sample['tick']) { $sample.tick.max_ms }
                        Over50ms = if ($sample['tick']) { $sample.tick.over_50_ms }
                        ClientP99ms = if ($sample.clients) { $sample.exchange.p99_ms }
                        ClientMaxMs = if ($sample.clients) { $sample.exchange.max_ms }
                        Smooth = $sample.smooth
                    }
                } elseif ($_ -match 'FAILED|failures:') {
                    Write-Host $_
                }
            }
        if ($LASTEXITCODE -ne 0 -or $seen -ne $expected) {
            throw "Stress run $run failed or incomplete ($seen of $expected measurements). See $path and Cargo output."
        }
    }
} finally {
    $env:RUSTCRAFT_STRESS_SCALE, $env:RUSTCRAFT_STRESS_CLIENTS, $env:RUSTCRAFT_STRESS_TICKS, $env:RUSTCRAFT_STRESS_STRICT, $env:RUSTCRAFT_STRESS_PROFILE = $prior
    Pop-Location
}
