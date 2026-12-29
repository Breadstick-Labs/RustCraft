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

For remote trials, configure the existing server transport and restrict access
to the test clients. The example above is loopback only. Keep a separate log
per server lifetime. Retain only lines beginning with `RCT,` for analysis. Use
a new world directory for each independent run. The fixture resets when a
client joins an empty server.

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

Build outside the GPU queue. Check `node scripts/gameqa/gpu.mjs status`
before each graphical launch. The examples use standalone queue labels.
During a coordinated run replace those three labels with the actual run,
assignment and owner identifiers. Queue each graphical command once.

For latency measurements run one graphical client at a time. The measured
player needs to join first. Wait for disconnect before repeating. The native
test injects raw egui events, supplies focus and disables pointer grabbing.
The browser test uses Playwright mouse and keyboard events in a new headed
Firefox profile. Both run real game rendering and network code.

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

The local timing server serves the Play shell, its font and the staged
engine. Requests for the title artwork, music and favicon can return 404
in this fixture. Run the site tests separately for full-page startup and
asset coverage. A failed engine request invalidates the trial.

For WSS use the test hostname in place of the loopback URL. Set the optional environment variables per fresh Firefox run and unset them before the next one. The delay and pixel probes can be combined.

- `TRACE_VERIFY=1` saves screenshots of one cycle. Keep these outside timing samples.
- `TRACE_ACTIVATION=1` writes a separate `.activation.json` file with the
  synchronous cost in milliseconds of the first audio context construction
  and pointer lock request. Run this separately from normal trials. The
  constructor may run during startup. The probe leaves playback untouched.
- `TRACE_PIXELS=1` samples a 128 by 128 area on the rendered canvas on animation frames. After analyze.py run `python scripts/interaction/pixels.py target/browser.csv`. Thresholds assume this fixture, aim, daylight and 1280 by 720 viewport. The first of two consecutive matching samples indicates an observed change. Use `--inventory-only` for the pack overlay if dusk makes terrain thresholds invalid. Reading pixels adds overhead. The timestamp includes readback and sampling delay. Neither pixel sampling nor present timing measures monitor scanout.
- `TRACE_STEP=1` taps W twice halfway through the edits.
- `TRACE_REVERSE=1` walks forward then backward for 205, 156 and 34 ms per
  direction after the aimed edits, jumps once, then looks right and left.
  The fixture starts facing north. Compare `axis`
  (0 released, 1 forward, 2 backward) with the first matching `stride`
  and next `present`. Stride column b contains displacement in thousandths
  of a block. `walk_route_milliblocks` sums signed camera changes between
  completed presentation requests, from the first direction to the jump.
  Inspect forward and backward totals, largest change and frames that move
  against a held key after an initial stride. `largest_opposing` measures
  the largest such frame. `release_windows` reports each neutral interval
  with an observed presentation until movement resumes. Compare all three
  stops to catch a correction between pairs of taps. `after_release` covers
  the final stop through the last presentation before the jump. Both
  exclude movement sampled before release. Compare `last_change_ms` with
  `observed_ms` to distinguish continued motion from a short recording.
  A null last change means no measured movement. Totals include visual
  easing and rounding.
  `reconcile` records matched-step distance error in the same units and
  the number of retired requests. `movement_phase_error_milliblocks`
  restricts the comparison to the portion starting at the first walking
  input, including the jump and turns. `applied` column b tracks
  outstanding requests. Compare `jump` with the first `rise`, and `look`
  with the next `turn` in the sampled direction. In a physical browser
  trial, column b on `axis`, `jump` and `look` gives the age of the
  latest press at sampling in microseconds. The resulting `observed`
  timing includes this wait. The `sampled` timing starts at control
  sampling. Both use the same backend presentation request. `presents`
  counts requests after sampling through the first matching response.
  Native injection and older traces use zero for this age.
- `TRACE_JITTER=1` holds outgoing browser game messages in order for about 105 ms once between the sixth and seventh edits, then restores normal sends and waits before measuring again. The sidecar records the actual hold and count. Use only on the test endpoint.
- To measure peer load, start the latency example with a separate profile and `--agent HOST:PORT --views` after the graphical player joins. Filter results to matching server ticks with two peers in the example CSV.

For native comparisons set `RUSTCRAFT_TRACE_WALK=1` before launching the
diagnostic client. It follows the same forward and reverse route after
the final pack closes. To measure the game's actual frame limiter, create
an empty diagnostic profile and put `{"frame_limit": 30}` in that profile's
`preferences.json`. Repeat with fresh profiles for 60 and 144 Hz and pass
the matching `--fps` to the analyzer. Check measured presentation intervals
at every setting. The platform and display can impose a lower rate.

## Two-player motion

For a separate walking trial, start the diagnostic server with both
`RUSTCRAFT_TRACE_FIXTURE=1` and `RUSTCRAFT_TRACE_PEER=1`. The second player
gets a parallel lane beside the first player. Build the existing latency
example with the same game revision. Start it when the graphical client's
`.status` reports `loaded=1`, using another disposable profile.

```sh
cargo build --offline --manifest-path target/interaction/Cargo.toml \
  --target-dir target/trace-native --profile desktop -p rustcraft-net \
  --features interaction-trace --example latency
target/trace-native/desktop/examples/latency ws://127.0.0.1:45211 \
  --profiles target/trace-peer --walk --frames 1100 > peer.csv
```

The example alternates ten forward and ten backward requests. It runs
40 warmup and 1,100 measured requests, long enough at 20 Hz to cover the
last movement controls on the ordinary route. Keep the server open until
both have finished. Confirm actual overlap using the `peers` marker.
The graphical client records the first remote avatar's displacement in
thousandths of a block and the blend uniform at view preparation.
`analyze.py` pairs those samples with completed presentation requests.
`intermediate` counts moving samples with blend strictly between zero and
one. This measures motion supplied to rendering. Use the separate pixel
probe for the fixture's visible edits and inventory.

Compare `peer_blocks_per_second` at each frame cap. It divides displacement
by the time between adjacent, presented uniform samples. It keeps stops
and omits intervals with a missing draw, a superseded sample or no elapsed
time. In network play `pose` records the simulation tick and the renderer's
chosen blend duration in microseconds. `pose_span_ms` summarizes that
duration. It excludes transport time and display latency.

## Two browsers at the last bridge block

Run this correctness test separately from latency traces. Use the staged
Wasm binary above. Install Playwright Chromium. Start a fresh disposable
Survival world for each winning order, with no other players.
Leave `RUSTCRAFT_TRACE_FIXTURE` and all delay controls unset for the first
run. Keep the server on loopback. Run these commands from separate shells.

```sh
cargo build --offline --manifest-path target/interaction/Cargo.toml \
  --target-dir target/trace-native --profile desktop -p rustcraft-net \
  --features interaction-trace --bin rustcraft-server
RUSTCRAFT_TRACE_BRIDGE=1 RUSTCRAFT_DATA_DIR=target/bridge-host \
  target/trace-native/desktop/rustcraft-server --world target/bridge-world \
  --bind 127.0.0.1:45210 --web 127.0.0.1:45211 --no-lan --public
```

```sh
TRACE_CHROMIUM=1 TRACE_BRIDGE=builder node scripts/gameqa/gpu.mjs \
  run standalone interaction bridge -- node scripts/interaction/firefox.mjs \
  ws://127.0.0.1:45211 target/builder.json
```

Stop the server with `stop`. Repeat on a **new** world, profile and output
path with `TRACE_BRIDGE=friend`. Both players use Classic.
The two contexts log in independently, sprint the builder
to a gap and each preview the same final dirt block.
Repeat with `TRACE_BRIDGE_BACKLOG=1` to fill the normal send window with
idle controls before either click. The probe waits for three quiet ticks
and records both queue sizes in `idleWindow`. It also checks that both
clients sent the first click without forward motion and records the sample
and send times in `placement`. Try both winners at 0, 40,
80 and 150 ms with fresh saves. A step queued after a stationary click
must leave the builder's target intact even when no reply has arrived.
After both previews the probe releases the ordered sends in the requested
order. The builder steps forward while the result is outstanding. Both
clients verify the confirmed column, rendered overlay, current meshes,
ground contact and both held counts, then disconnect and rejoin. Each
indicator draw from the first preview through publication must have either
temporary faces or a current confirmed mesh. The output records the fixture
state, queue counts, art settings and draw coverage. `traffic` gives each
profile's gameplay message counts and bytes over the same `durationMs`,
from the sprint to the end of mesh checks. Login, the initial world
download and rejoin are outside this interval. This check observes
client state supplied to rendering. The separate pixel test reads the canvas.

Each browser `bridge` trace event records a draw at the destination. In
column `a` the low three bits indicate temporary faces (1), actual Dirt (2)
and a current mesh (4). Column `b` records whether collision sees Dirt.
For a successful placement removed before the next view, check the first
draw after `applied`. With no newer placement, both the temporary faces and
the collision cube must be gone. Repeating an earlier empty cell can leave
the terrain delta empty even when the builder used the last Dirt.

To add latency after the sprint to the edge, repeat both orders with
`TRACE_RTT_MS=40`, `80` and `150` on the browser command. Each profile
holds gameplay messages for half this interval per direction. The initial
login, runway approach and rejoin run at normal speed. The builder sprints,
holds Sneak for the last stride to the lip and stands up before placing.
The ledge stops the player even on a slow frame. The approach checks that
the aim hits the exposed face before either click. Both clients must
show temporary faces before release. The test checks message delays
separately from the gate that chooses the winner.

Before either client releases its sends, the builder must step far enough
for the entire footprint to clear the lip in both the physical prediction
used for picking and the eased view. The last host position must still
be on the runway. `localStepMs` and `cameraStepMs` record the first draw
sample with each crossing, measured from the click. These times include
the delay between clicking and pressing forward.

The builder holds forward until the host puts the player's entire footprint
over the new block (`overGap`). A stone lintel above the far runway stops
the sprint while the key release travels to the host. The gap underneath
remains open until someone builds. Both players must stay grounded at
the runway height on every sampled draw, including the physical prediction
and the position used to draw the world (`unsupported` stays zero).
The builder must still stand entirely on the new block after rejoining.

Each right-click starts a local clock for these measurements.

| Field | Meaning |
| --- | --- |
| `firstCoverMs` | First draw with the temporary cube |
| `releasedMs` | Release of the ordered send gate |
| `confirmedMs` | First draw with a confirmed block in the client world |
| `currentMs` | First draw with current meshes and no temporary faces |
| `delays` | Measured send and receive hold counts, minima and medians in microseconds |

For the cross-transport restart, run
`cargo test --locked --profile desktop -p rustcraft-net --lib last_block_support_and_ownership`.
It also checks an unpatched denial, same names, a short warp and stale actions.
For the owner and guest clocks, run
`cargo test --locked --profile desktop -p rustcraft-net --test owner`.
The slot test suspends the owner's controls, starts a loopback invitation
and drives neutral ticks while a QUIC guest moves and opens their own bag.
The server test compares crafting and slot contents across three paths,
then restores the Host Game checkpoint.

## Isolated delay controls

To separate server, writer and terrain waits, run
`python -B scripts/interaction/prepare.py --delays` before the graphical
builds above. Build the server from the same staging directory.

```sh
cargo build --offline --manifest-path target/interaction/Cargo.toml \
  --target-dir target/trace-native --profile desktop -p rustcraft-net \
  --features interaction-trace --bin rustcraft-server
```

Start a fresh disposable world for each case. Set `RUSTCRAFT_TRACE_HOLD`
to exactly one option on the process indicated. Leave it unset for the
control and for all other processes.

| Option | Process | Work delayed | Marker |
| --- | --- | --- | --- |
| `tick` | Server | 150 ms in the simulation step after an inventory press | `RCT,hold,tick` |
| `checkpoint` | Server | 500 ms in the background writer requested on inventory open | `RCT,hold,checkpoint` |
| `terrain` | Desktop client | 150 ms on central fixture column mesh jobs | `terrain_wait`, `terrain_ready` |

Check for markers before interpreting any comparison. Server hold markers
include elapsed microseconds. If an autosave is running, the checkpoint
probe follows the request to the deferred write. The preparation script
instruments copies under `target` and stops if a probe no longer matches.
Rerun it without `--delays` before rebuilding normal traces. Regular builds
contain no injected waits.

## Interpretation

`analyze.py --fps 60` compares intervals between presentation calls after
the first press with a 60 Hz budget. The optional 30, 120 and 144 values
only change the comparison budget. Timer resolution can put a steady display
slightly above that threshold. Inspect both the strict count and the count
above 1.5 times the budget. Server work is measured from step start to step
end for the entire connected trial.

`pending` samples depth after each applied reply. It records the time from
the first highest observed count to the first decrease. An empty value
means no decrease was observed. `outstanding_at_send` checks the actual
eight-request window before each reply can drain it. It reports the highest
depth, how often the sender reached it, and the time to the next reply on
each visit. `unobserved` counts visits where the recording ended first.
A single batch can retire several requests. It counts as one reply.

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
For a separate active release check, use `TRACE_PHYSICAL=1`,
`TRACE_REVERSE=1`, `TRACE_RTT_MS=80`, `TRACE_JITTER_MS=22` and
`TRACE_TURN_HOLD_MS=150`. The runner holds the first due view just
before the last pair of taps. Both key presses and releases must
finish inside this additional hold. Subsequent due views resume in order.
The `.turn.json` sidecar records the extra delay and final release
time in milliseconds from the start of the hold, plus the number of
replies due and number already delivered. The runner fails if the taps
miss the hold or fewer than two replies are due. The analyzer also
checks the input samples, transmitted directions and present requests.
Column b of each `send` records its forward axis using the same numbers
as `axis`. Both directions must be presented and sent, followed by a
neutral send, before the first withheld view reaches the game. This
catches input loss that a responsive camera alone could hide.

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

The optional host stress tests report a separate `intervals` object. They
send serial requests, so the gap between two consecutive server updates
can affect a client's next exchange. Run the ordinary test binary with the
same load and settings before interpreting a traced game.

```sh
RUSTCRAFT_STRESS_CLIENTS=8 RUSTCRAFT_STRESS_WEB_CLIENTS=4 \
  cargo test --locked --profile desktop -p rustcraft-net --lib -- \
  --ignored --nocapture --exact realm::stress::server_mixed_two_workers
```

- `host_ready` covers consecutive host timestamps taken after each measured
  simulation step and immediately before the tick broadcast.
- Each exchange after the first is paired with its corresponding interval.
  An observer that skipped a tick is excluded from pairing. The original
  exchange statistics still include it.
- `paired_exchanges`, `mean_absolute_ms` and `max_absolute_ms` report the
  sample count and absolute gap between an exchange and its host interval.
  The gap includes scheduling and client work. It cannot isolate a network hop.
- `exchange_over_75_ms` counts paired exchanges exceeding 75 ms.
  `both_over_75_ms` counts those whose host interval also exceeded 75 ms.
  The comparison leaves the original per-transport targets intact.

For a separate breakdown, add `RUSTCRAFT_STRESS_PHASES=1` to the host
stress command above. The test records six timestamps per measured tick.
It prints the `PHASES` rows after the world has stopped. The columns are
nanoseconds from the first scheduled tick, in this order.

1. Scheduled timer deadline.
2. Timer wake, before waiting for the world lock.
3. World lock acquired.
4. Simulation and owner check finished.
5. Save bookkeeping and any synchronous checkpoint capture finished.
6. Fixture checks finished, just before broadcast.

For an exact interval, subtract the preceding row's last column from
the current row's last column. To explain the change, start with the
difference between scheduled deadlines. Add the change in duration of
each of the five stages. A previous fast step followed by an expensive
step can produce a long interval even if both meet the tick budget.
The fifth column excludes the concurrent file write. The final span
includes timer recording and fixture observation. Keep this diagnostic
separate from measurements of the ordinary build.

One `ack` immediately before `rx` gives the number of ordered requests covered
by this frame. Legacy traces imply one. A fixture `predict` marks a successful
local change. The code identifies placed dirt (1), a crack on that dirt (2),
pack open (3), closed (4) or disappearance (5). Each prediction needs a matching
`confirm` during application. For placement the receipt must belong to this
player and match the requested cell and material. The host identifies the
resolved packet. The sender maps it back to the last local sample it covered.
Two neutral samples followed by a click can make that click sample 3 in
packet 2. Compare sequence numbers only within the same stream. A `correct`
marker records adjustment and `rollback` rejects the sample.

Confirmation can follow presentation. A swing alone cannot pass. Predicted
placement requires a matching `preview` draw before early presentation. The
analyzer also verifies the terrain patch and subsequent chunk upload. The
report shows that upload separately as `replicated_upload_at` and records its
duration in `replicated_upload_work`. Older captures may lack upload duration.
For unpredicted edits the patch supplies the authoritative timestamp.
