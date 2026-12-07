$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $messages = cargo build --release --locked --target wasm32-unknown-unknown --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw 'Rust compilation failed.' }
    $wasm = $messages | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'faultglass' } |
        ForEach-Object { $_.filenames } | Where-Object { $_ -like '*.wasm' } | Select-Object -Last 1
    if (-not $wasm) { throw 'Cargo did not report a WebAssembly artifact.' }
    $html = Get-Content -LiteralPath web/index.html -Raw -Encoding UTF8
    $html = $html.Replace('__STYLE__', (Get-Content web/style.css -Raw -Encoding UTF8))
    $html = $html.Replace('__TITLE__', (Get-Content web/title.js -Raw -Encoding UTF8))
    $html = $html.Replace('__SESSIONS__', (Get-Content web/sessions.js -Raw -Encoding UTF8))
    $html = $html.Replace('__SCRIPT__', (Get-Content web/lab.js -Raw -Encoding UTF8))
    $html = $html.Replace('__WASM__', [Convert]::ToBase64String([IO.File]::ReadAllBytes($wasm)))
    $output = Join-Path $PSScriptRoot 'Faultglass.html'
    [IO.File]::WriteAllText($output, $html, [Text.UTF8Encoding]::new($false))
    Write-Output "Built $output"
} finally {
    Pop-Location
}
