# Multiplayer interaction timing

This is a diagnostic build for an isolated, disposable test world. It places and mines dirt, opens and closes the pack, and records ordered timestamps. Use a fresh profile and fresh output names. The fixture changes terrain, inventory and position for the first player joining an empty server. Never enable it on a shared save. The default builds have neither diagnostic feature enabled.

## Server

Build from this workspace on the host or in its existing server build image.

```sh
cargo build --locked --release -p rustcraft-net --features interaction-trace --bin rustcraft-server
RUSTCRAFT_TRACE_FIXTURE=1 RUSTCRAFT_SEED=-8441044567823770217 \
  target/release/rustcraft-server --world ./disposable --bind 127.0.0.1:45210 \
  --web 127.0.0.1:45211 --no-lan --public 2>host.log
```

For remote trials, configure the existing server transport and restrict access to the test clients. The example above is loopback only. Keep a separate log per server lifetime. Retain only lines beginning with `RCT,` for analysis. Use a new world directory for independent worlds. The measured runs reused the same disposable seeded world and reset the fixture on each empty join.

The host timestamps each decoded input in the normal bounded reader. The
`interaction-arrivals` feature is a compatibility alias for the original
measurement commands. It no longer selects a different scheduling path.
Use matching builds at both ends. Older clients cannot decode batch counts.

## Graphical clients

Run from the repository root. Use Python 3.11+, the pinned Rust toolchain, fetched Cargo dependencies, and a matching wasm-bindgen CLI. The staging script creates a private copy of the locked wgpu source under target and registers an observer immediately after the backend present call. It never modifies the Cargo registry. A regular feature build without this hook cannot produce a complete trace.

```powershell
python scripts/interaction/prepare.py
cargo build --offline --manifest-path target/interaction/Cargo.toml --target-dir target/trace-native --profile desktop -p rustcraft-native --features interaction-trace --bin rustcraft-native
cargo rustc --offline --manifest-path target/interaction/Cargo.toml --target-dir target/webtest --profile desktop -p rustcraft-native --features interaction-trace --bin rustcraft-native --target wasm32-unknown-unknown -- -Copt-level=2 -Ccodegen-units=2
cargo install --locked --root target/tools --version '=0.2.130' wasm-bindgen-cli --debug --bin wasm-bindgen
target/tools/bin/wasm-bindgen.exe target/webtest/wasm32-unknown-unknown/desktop/rustcraft-native.wasm --target web --out-dir target/trace-page --out-name rustcraft --no-typescript
npm ci --prefix site
node site/node_modules/playwright/cli.js install firefox
```

Run one graphical client at a time. The measured player needs to join first. Wait for disconnect before repeating. The native test injects raw egui events, supplies focus and disables pointer grabbing. The browser test uses Playwright mouse and keyboard events in a new headed Firefox profile. Both run real game rendering and network code.

```powershell
$env:RUSTCRAFT_DATA_DIR = "$PWD/target/trace-profile"
$env:RUSTCRAFT_INTERACTION_TRACE = "$PWD/target/native.csv"
node scripts/gameqa/gpu.mjs run standalone interaction timing -- target/trace-native/desktop/rustcraft-native.exe --join 127.0.0.1:45210
$env:TRACE_PHYSICAL = '1'
node scripts/gameqa/gpu.mjs run standalone interaction timing -- node scripts/interaction/firefox.mjs ws://127.0.0.1:45211 target/browser.csv
python scripts/interaction/analyze.py host.log target/native.csv target/browser.csv
python scripts/interaction/test_analyze.py
```

The same runner supports the Chromium installation used by the browser tests.
Set `TRACE_CHROMIUM=1` to use it with a clean profile. On macOS install full
Chromium and keep Metal enabled. The `.traffic.json` sidecar records byte counts
per WebSocket gameplay request and view, excluding login and framing.

For WSS use the test hostname in place of the loopback URL. Set the optional environment variables per fresh Firefox run and unset them before the next one. The delay and pixel probes can be combined.

- `TRACE_VERIFY=1` saves screenshots of one cycle. Keep these outside timing samples.
- `TRACE_ACTIVATION=1` writes a separate `.activation.json` file with the
  synchronous cost in milliseconds of the first audio context construction
  and pointer lock request. Run this separately from normal trials. The
  constructor may run during startup. The probe leaves playback untouched.
- `TRACE_PIXELS=1` samples a 128 by 128 area on the rendered canvas on animation frames. After analyze.py run `python scripts/interaction/pixels.py target/browser.csv`. Thresholds assume this fixture, aim, daylight and 1280 by 720 viewport. The first of two consecutive matching samples indicates an observed change. Use `--inventory-only` for the pack overlay if dusk makes terrain thresholds invalid. Reading pixels adds overhead. The timestamp includes readback and sampling delay. Neither pixel sampling nor present timing measures monitor scanout.
- `TRACE_STEP=1` taps W twice between the sixth and seventh edits.
- `TRACE_JITTER=1` holds outgoing browser game messages in order for about 105 ms once between the sixth and seventh edits, then restores normal sends and waits before measuring again. The sidecar records the actual hold and count. Use only on the test endpoint.
- To measure peer load, start the latency example with a separate profile and `--agent HOST:PORT --views` after the graphical player joins. Filter results to matching server ticks with two peers in the example CSV.

## Interpretation

The analyzer joins each ordered send to its response and checks the complete tick sequence against one server session. It uses durations on each machine. A server time origin is never subtracted from a client time origin. Raw times are microseconds and derived action durations are milliseconds. Blank values are unmeasured.

- Event queue, input and pacing cover browser event delivery, input sampling and waiting to send. Native starts at injected input. Depth includes the new request.
- Path and backlog is the client round trip less measured server service. Arrival timestamps split out decoded inputs waiting for admission. These timestamps are absent from older serial-reader captures. The residual includes both directions, protocol work and browser event dispatch. It cannot isolate individual hops.
- Tick wait includes simulation work. View/write includes lock, scene construction and handing the reply to the transport. Do not add tick work again.
- The first crack requires the intended target, nonzero shader damage and presentation. Terrain changes require the matching cell patch, chunk upload, paint and present. Pack changes require the expected UI state. Swing means animation active. Extra updates covers the interval from the first applied response to the final terrain change, including intentional mining time.
- A trace file represents one connection. Truncated, unmatched or unpainted actions should be investigated separately. Instrumentation logs event types, times, counters and state flags. Keep profiles, world data and unfiltered server logs private.

## Compare predicted and authoritative effects

Use `TRACE_COUNT` for 1–12 cycles. With physical input, put a single
`TRACE_HOLD_MS` of 100–200 ms between halves, or run separate trials with
`TRACE_DELAY_MS` and `TRACE_JITTER_MS` for added outbound delay and deterministic
variation. The probe copies and sends game messages in order. The sidecar measures
actual time held per message. For a two-way trial, set `TRACE_RTT_MS` to 40, 80 or 150 instead of
`TRACE_DELAY_MS`. The test queues outgoing gameplay requests for half that
time and queues incoming gameplay messages for the other half. Login is
unmodified. `TRACE_JITTER_MS` adds outbound variation. The analyzer subtracts
both measured holds, charging a reply hold once to each request in its batch.
Use a new output path for each trial and run pixel sampling separately.
None of those settings measures an RTT. The residual
includes transit, protocol and dispatch. Only the native transport supplies an RTT.

Run the analyzer against one server lifetime per input set. Use fresh filenames.

```sh
python scripts/interaction/analyze.py target/before.log target/before.csv --expect 12
python scripts/interaction/analyze.py target/after.log target/after.csv --expect 12
python scripts/interaction/report.py --out target/comparison.html --run Baseline target/before.actions.csv --run Candidate target/after.actions.csv
```

For pixel trials run `pixels.py` on each client CSV before building the report.
Open the HTML offline, select an effect and choose a trial to inspect its
timestamps. The tables give the median, nearest-rank p95, maximum, count and
failures. Keep the generated files private. Inspect the failure column even
when charting a partial run.

For concurrent trials, `peers` stores the remote actor count in column a
and the applied tick in column b. Check overlap at the input, displayed
result and confirmation. A connected process alone cannot show that a peer
was visible. Report the peer's own successful actions separately.

One `ack` immediately before `rx` gives the number of ordered requests covered
by this frame. Legacy traces imply one. A fixture `predict` marks a successful
local change. The code identifies placed dirt (1), a crack on that dirt (2),
pack open (3), closed (4) or disappearance (5). Each prediction needs a matching
`confirm` during application. For placement the receipt must belong to this
player and match the requested cell and material. A `correct` marker records
adjustment and `rollback` rejects the sample.

Confirmation can follow presentation. A swing alone cannot pass. Predicted
placement requires a matching `preview` draw before early presentation. The
analyzer also verifies the terrain patch and subsequent chunk upload. The
report shows that upload separately as `replicated_upload_at` and records its
duration in `replicated_upload_work`. Older captures may lack upload duration.
For unpredicted edits the patch supplies the authoritative timestamp.
