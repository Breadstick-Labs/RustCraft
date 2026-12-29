# Measuring the desktop and browser clients

For TNT bursts, piston clocks, automated farms and networked play, use the [simulation and multiplayer stress suite](simulation-stress.md).

Press **F3** on desktop or **G** in a browser while playing to display frame time, the outstanding terrain jobs, resident columns, mesh count and GPU vertex payload. Choose a horizontal radius of 4–12 chunks in **Settings → Display**. Desktop starts at eight and browsers at four. Multiplayer caps the radius at eight. A one-chunk apron supplies neighboring blocks for meshing. At radius r, the renderer maintains (2r + 1)² meshes and the terrain stream needs (2r + 3)² columns when settled. Simulation can load extra columns. Frustum culling reduces actual draws.

| Chunk radius | Meshes | Columns including apron |
| ---: | ---: | ---: |
| 4 | 81 | 121 |
| 8 | 289 | 361 |
| 12 | 625 | 729 |

On desktop, up to six workers generate terrain and build greedy meshes. The native queue holds at most two jobs per worker, including results waiting for the renderer. A job can generate two nearby columns or build one mesh. Browsers use one dedicated Worker, one generated column per job and up to three outstanding jobs. A switch to a disjoint view invalidates outstanding work. An edit revokes the old mesh ticket immediately. The next build for that column waits for any running snapshot to return.

The frame thread checks a 0.75 ms CPU budget between completed jobs, including generation and obsolete results. The usual per-frame limit is eight uploads or 2 MiB. An indivisible job or a group of meshes sharing an edited boundary can exceed a limit. Sparse local edits and network patches use the affected lighting and geometry footprint. Dense changes, portal arrivals and edits without exact positions use the full column neighborhood.

For a single edit in the nearest nine settled columns, immutable 16³ pages identify the changed cell. A plain opaque swap or an isolated daylight shaft can avoid rebuilding distant columns. The remaining columns still get a full light solve. An emitter that could reach the edit, unknown geometry, blocked sunlight, multiple changed cells or an outstanding build keeps the wider path.

An edit on an edge or corner keeps its old meshes visible until the adjoining replacements are ready. This applies to a tall wall received in one network patch as well as a single local placement. Overlapping edits join a group before the frame budget is assigned. For example, two adjacent corners can share six uploads. Unrelated groups wait if they would split that group. A continuous build wider than eight affected columns updates in batches, so a player may see the build extend across frames.

A small room sealed by solid blocks can omit distant draw calls. The check starts at the eye and includes edges and corners. An opening, an incomplete view or a search beyond its budget restores ordinary frustum culling. Simulation and collision keep the same world. Gameplay can reuse up to 32 spare GPU buffers totaling 2 MiB. Another 2 MiB of CPU memory can retain exact bytes for repeated replacements. Studio retains its independent submissions.

Just outside the generation apron, a cache holds up to two rows of unedited columns (38 at radius eight). These columns are unloaded from simulation. Returning installs their generated data with current edits and rebuilds lighting and geometry. Changing the view distance clears the cache. World snapshots share immutable terrain edits with the save worker until the next edit. File and browser saves process groups of up to 256 edits without changing the file format.

**World resolution** controls only the 3D scene. At 100% it renders directly to the framebuffer. At 75% or 50% it renders into a smaller color and depth target and scales up before drawing the interface. At 1920×1080 the lower settings render 1440×810 and 960×540. These reduce the number of shaded pixels. They leave terrain generation, simulation and the full-resolution UI intact.

## Physical GPU route

The statistics overlay reports application frame intervals over roughly one second. The default benchmark additionally waits for the GPU to complete each submission. Neither counts physical monitor refreshes. For the same world resolution at different window sizes, set `RUSTCRAFT_BENCHMARK_SIZE` to `854x480`, `1280x720` or the default `1920x1080`. Verify the actual framebuffer size in the report.

Check `average_fps`, `frame_max_ms`, `over_5_ms` and `over_16_67_ms` alongside percentiles. Five milliseconds is the 200 FPS budget. Compare `moving_frames` to `frames` during steady walking. This counts changes in camera position between successive observations within a stage, so the first observation has no movement sample.

Use the release profile, plug the machine into power and keep the window visible and unobstructed. Choose a new writable report path. For Windows, use PowerShell.

```powershell
$env:RUSTCRAFT_BUILD_SHA = git rev-parse HEAD
cargo run --release --locked -p rustcraft-native -- --benchmark "$PWD\rustcraft-performance.json"
```

For macOS or Linux, use a shell.

```sh
RUSTCRAFT_BUILD_SHA="$(git rev-parse HEAD)" cargo run --release --locked -p rustcraft-native -- --benchmark "$PWD/rustcraft-performance.json"
```

The native window closes after the route. The JSON records the renderer's adapter, backend and driver, OS, source revision, actual framebuffer size, seed, view distance and per-stage measurements. Benchmark presentation requests uncapped frames by default. Driver/compositor pacing can still apply. The route warms a seeded 1920×1080 scene, waits at spawn, traverses warmed terrain, travels 384 blocks into fresh terrain, turns back, and repeatedly edits a chunk boundary. Every run starts in temporary storage.

The requested display size in physical pixels is `requested_framebuffer_pixels`. Set `RUSTCRAFT_BENCHMARK_SIZE` to `854x480`, `1280x720` or the default `1920x1080`. `framebuffer_pixels` records the physical size at the final app update. On a scaled display the first draws can use a different size while the window adjusts. Each stage reports the display dimensions at its first draw in `first_framebuffer_pixels` and counts draws that differed from the request in `frames_outside_target`. These draws still count toward the timings. Reducing the world resolution leaves the display size unchanged.

The default benchmark samples each frame after the terrain draw callback executes and the GPU finishes the previous submission. The completion wait is enabled only while benchmarking. A successful 1080p warm-traversal result on a physical integrated GPU of the Iris Xe or Apple M1 class has p95 ≤16.7 ms and p99 ≤33.3 ms. Report fresh-terrain percentiles and time to full cold residency separately. The simulation metric samples movement ticks on the camera route. Use `--benchmark-flight FILE` to include the live Creative simulation and actor updates. Resident memory is the operating system's process working set, sampled once per second. Mesh bytes count resident terrain geometry. Each 44-byte general quad stores four corners with a shared material, color and light sample. At either end of the opaque pass, grid-aligned rectangles use 16 bytes each for two opposite corners, shading and material. A mesh containing compact rectangles stores four copies of the column origin (32 bytes total). All columns share a 24-byte index buffer. Most faces use the first six indices. Water near the eye uses six more to cover the gap at the near clipping plane. Record display refresh rate, hardware model and power mode with the report. A software renderer or a discrete GPU is a different measurement class.

## Frame pacing and capture

On desktop, **Settings → Display → Frame limit** applies immediately in play. The default is unlimited. VSync still needs a restart. A cap above the refresh rate cannot raise the rate of synchronized presentation.

For a repeatable comparison, vary one setting at a time. Benchmark runs ignore stored display preferences and record the requested settings under `presentation`.

| Environment variable | Values |
| --- | --- |
| `RUSTCRAFT_BENCHMARK_TIMING` | `completed` (default) waits for GPU completion. `gameplay` uses the normal unsynchronized queue. `vsync` requests synchronized presentation. The latter two omit the explicit wait. |
| `RUSTCRAFT_BENCHMARK_FPS` | 0 (unlimited), 30, 60, 90, 120, 144, 165, 240 or 360. |
| `RUSTCRAFT_BENCHMARK_QUEUE` | Optional request for 1, 2 or 3 frames of surface latency. Backends can constrain the actual queue. Leave unset to use the selected mode’s default. Unsynchronized macOS gameplay requests one frame. VSync and the historical completed mode keep the backend default. |

To isolate camera rotation from movement and chunk loading, try a stationary sweep at the default resolution.

```sh
RUSTCRAFT_BENCHMARK_TIMING=gameplay RUSTCRAFT_FRAME_TRACE=pan.jsonl \
  target/release/rustcraft-native --benchmark-pan pan.json
```

Compare p50, p95, p99, p99.9, standard deviation and maximum within each stage. Divide `over_8_33_ms`, `over_16_67_ms`, `over_33_3_ms` and `over_50_ms` by `frames` to get rates. The first two use the exact 120 and 60 Hz periods. `longest_streak_over_8_33_ms` counts consecutive 120 Hz misses. A deliberate 60 FPS cap will put almost every frame over the 120 Hz threshold. Separate capped, synchronized and GPU-completed runs.

Set `RUSTCRAFT_FRAME_TRACE` to a **new** file path to record native play or a benchmark. Each completed input interval produces one JSON line. The trace records pointer event counts and changes in view direction and position, without key values or chat content. Quit normally to flush it. A full writer queue drops samples and reports the count on exit. Frame numbers expose gaps.

- `interval_us` spans consecutive paced updates. `pacer_us` counts the wait inside the input hook.
- `update_us` includes `play_us` and `stream_us`. The benchmark's explicit GPU wait, when enabled, is part of `play_us`. Use upload counts and bytes, outstanding jobs and mesh count to investigate spikes.
- `draw_us` measures CPU work in the terrain draw callback. `input_batch_to_draw_us` runs from the input hook through that callback. Both are absent as measurements when no callback ran. They exclude subsequent GPU execution, display scanout and any wait before the app received input.

In a local session, `slot_loading` rows cover loading after selecting or creating a world. `slot_elapsed_us` includes synchronous slot work. The first update eligible to accept play input reports `first_control_us`. Pausing can interrupt this measurement. `simulation_ticks`, `simulation_us` and `changed_columns` describe local fixed steps within the frame, including other active dimensions. No server execution time is inferred for remote play.

The benchmark reports `nearby_data_ms` and `nearby_meshes_ms` when it first observes the 5×5 dependency area loaded and the nearest 3×3 meshes resident, respectively. These are readiness measurements. The loading stage continues until the entire view settles. The corresponding trace counts are `nearby_columns` and `nearby_meshes`.

Under `terrain`, count generated, restored and meshed columns separately. `cancelled` counts columns skipped before work began. `discarded` counts results that could no longer be installed. `queue_us`, `generation_us` and `mesh_light_us` sum overlapping worker intervals at consumption time. `discarded_us` is a subset of completed work. `upload_us` measures CPU time to submit the meshes. Use frame intervals to judge delivery.

For a separate GPU profile, set `RUSTCRAFT_TRACE_GPU=1` alongside `RUSTCRAFT_FRAME_TRACE`. On supported adapters, `gpu_world_us` measures the world pass with a timestamp pair. It excludes the composite, UI and presentation. Unsupported or late results are null. The trace reads a bounded pool of buffers asynchronously. At 100% scale GPU profiling adds a full-size intermediate target and a composite pass to isolate world drawing. Leave it off when measuring ordinary frame delivery.

## Movement and crowd checks

Use the same executable with the following arguments. Set `RUSTCRAFT_BENCHMARK_CHUNKS` to choose a radius for the benchmark independently of the player's settings. Values are clamped to 4–12. Set `RUSTCRAFT_BENCHMARK_SCALE` to 100, 75 or 50. Reports include `world_resolution_percent` and the actual `world_pixels` size. Keep scaled runs separate from full-resolution measurements.

| Argument | Work performed |
| --- | --- |
| `--benchmark FILE` | Scripted camera and terrain stream. The camera travels 384 blocks each way at 24 blocks/s. |
| `--benchmark-pan FILE` | Three seconds at rest after loading, then two full turns at 60 degrees per second without moving the camera position. |
| `--benchmark-walk FILE` | Survival movement on a level three-block-wide trail at spawn elevation. Uses local physics, collisions, camera interpolation, HUD and survival ticks in a temporary world. |
| `--benchmark-flight FILE` | Real Creative flight and simulation. A six-second shuttle crosses chunk boundaries, followed by 16 seconds each way at 10.9 blocks/s. |
| `--benchmark-crowd FILE` | The flight route with 512 moving pigs, sheep, chickens and cows. The fixture repositions them in front of the camera each tick to maintain density through the turn. They run the regular AI, collision, visibility and instanced rendering paths. |

Compare revisions with `--benchmark-walk` on the same machine and display
settings, writing separate reports. Walk, flight and crowd runs use a
temporary slot and the normal authoritative tick. The synthetic camera and pan routes skip gameplay. Compare the same stage, frame percentiles
and distance. Simulation samples are normalized per 1/60 second, with
three movement steps per server tick.

Check `travel_blocks` before interpreting frame times. This counts the distance between actual camera positions inside a stage. The scripted camera should travel about 48 blocks on the warm route and 384 on each long leg. Expect about 65 blocks in warm flight and 174 on each long leg. The flight starts at y=120 to clear a ridge at y=118. In a crowd run, check both `min_creature_instances` and `max_creature_instances` for 512 in every stage after cold start. These count instances submitted for drawing, including any clipped or hidden fragments. The fixture stresses a dense group in motion and does not reproduce a naturally spawning herd. Previous flight results predate the moving warm stage and the higher flight path that clears a ridge on this seed.

### Run a suite on another computer

Use PowerShell 7 and a release executable compiled with `RUSTCRAFT_BUILD_SHA`. Point `-Player` to the executable in your extracted package. This example uses the Apple silicon package. Windows uses `RustCraft.exe` and Linux uses `rustcraft`. Choose a fresh output folder. The script verifies that each report matches the requested route, radius and resolution. Results stay on this computer.

```powershell
./native/check-performance.ps1 -Player ./RustCraft.app/Contents/MacOS/RustCraft -Directory ./measurements -Suite Full -RequireBudget | Format-Table
```

- `Crowd` runs one full-resolution, eight-chunk crowd test.
- `Core` is the default. It adds one walk, one flight and one camera run.
- `Full` repeats eight-chunk flight and crowd three times each. It also measures the four- and twelve-chunk crowd and adds 75% and 50% runs at radius four. Allow at least nine minutes for the twelve runs.

### Check a set of measurements

Collect the JSON files from one build and one graphics adapter in a directory. The PowerShell check requires a build SHA, the six route stages and their durations, a 1920×1080 framebuffer, correct world dimensions, plausible travel, a bounded queue and a full crowd in each measured crowd stage. Walking should cover about 26.4 blocks during warm traversal and 70.4 blocks on each long leg. The check also verifies that the camera moved during all three walking stages. It reports timings in milliseconds. Add `-RequireBudget` to fail if any included warm run exceeds either frame threshold. Check the adapter and scale before treating a result as evidence for the hardware target.

```powershell
./native/check-performance.ps1 -Directory ./measurements -RequireBudget | Format-Table
```

## Compare terrain work and world resolution

The desktop and WebGPU clients share five synthetic camera routes at seed 9472. The fixed views wait for the entire requested square of meshes and an empty job queue before measuring eight seconds. The cave is a sealed, illuminated chamber below zero. The water view looks across a natural lake. The camera route starts at (4, 120, 8) and runs east and back. The pan turns twice in twelve seconds. Land uses the same origin, water starts at (−240, 65, −336) and the cave starts at (8, −27, 8). These runs exercise the renderer and terrain with scripted poses. They have no live slot, save writer or multiplayer connection. Use flight and crowd for simulation costs.

| View | Desktop flag | Browser query after `/play/` |
| --- | --- | --- |
| Open land | `--benchmark-land` | `?benchmark=land&scale=100` |
| Lake | `--benchmark-water` | `?benchmark=water&scale=100` |
| Sealed room | `--benchmark-cave` | `?benchmark=cave&scale=100` |
| Stationary pan | `--benchmark-pan` | `?benchmark=pan&scale=100` |
| Travel, return and repeated edits | `--benchmark` | `?benchmark=camera&scale=100` |

Give each desktop command a fresh JSON path. For comparison with the browser, set `RUSTCRAFT_BENCHMARK_CHUNKS=4` on desktop. Set `RUSTCRAFT_BENCHMARK_SCALE` on desktop or `scale` in the browser to 100, 75 or 50. The browser fixture uses the default look, four chunks and the actual display framebuffer. It ignores saved display choices and leaves them unchanged. **Save frame report** downloads the JSON locally. Reject a trial if the tab was hidden, the screen rotated or the post-load framebuffer changed. Browser intervals include surface pacing and omit the desktop completion wait. They cannot certify presentation time or be graded against the desktop completed-mode budget.

For sustained land or water runs, set `RUSTCRAFT_BENCHMARK_THERMAL=1` or append `&thermal=1` to the URL. The report contains cold start followed by ten consecutive one-minute samples, in order. Compare early and late minutes, including worst stalls, actual resolution and missed budgets. Record device, adapter, OS, browser, build, power source, low-power mode, refresh rate and thermal state where available. Keep brightness, orientation and charging conditions fixed, allow a cooldown between trials and keep the device awake.

**Choose a comparable build.** The 1.5.5 player supports the stock camera, flight and crowd runs. The fixed land, water and cave runs require the new measurement code on both sides. Use a control with just the measurement changes on the earlier game. Record its revision separately from the stock build. Compare equal settings first and report resolution or shader changes separately.

**Check the save result.** Use a fresh report path for each trial. The desktop walking, flight and crowd routes run a disposable world through normal autosaves. The final save completes outside the timed interval. If a write fails, the player exits with an error and skips the report. Discard any older run with a save error in the log because the pause menu changes the workload. The crowd uses the same 512 moving animals on both legs, each with its species' starting health.

### Reproduce on Windows

For the RTX 4090 use a release executable from each revision on the same driver and monitor. In Windows Graphics settings choose the high-performance adapter for both builds. Confirm the adapter and backend in each report. Record the monitor refresh, disable overlays, leave the app foreground and keep the same power and presentation settings. Start in PowerShell 7 with no benchmark, trace or GPU overrides. Replace the package path and use a new output folder per revision.

```powershell
$player = (Resolve-Path ./RustCraft.exe).Path
$folder = New-Item -ItemType Directory ./measurements/terrain
$env:RUSTCRAFT_BENCHMARK_SIZE = '1920x1080'
$env:RUSTCRAFT_BENCHMARK_CHUNKS = '4'
$env:RUSTCRAFT_BENCHMARK_TIMING = 'completed'
$cases = 'land-100','land-75','land-50','water-100','water-75','water-50','pan-100','cave-100','camera-100'
foreach ($trial in 1..3) {
    foreach ($case in $cases) {
        $route, $scale = $case.Split('-')
        $env:RUSTCRAFT_BENCHMARK_SCALE = $scale
        $flag = if ($route -eq 'camera') { '--benchmark' } else { "--benchmark-$route" }
        $report = Join-Path $folder.FullName "$case-$trial.json"
        $process = Start-Process $player -ArgumentList $flag,('"' + $report + '"') -Wait -PassThru
        if ($process.ExitCode -ne 0 -or !(Test-Path $report)) { throw "Failed $case $trial" }
    }
    [Array]::Reverse($cases)
}
```

In a fresh PowerShell session, run `./native/check-performance.ps1 -Directory ./measurements/stock -Player ./RustCraft.exe -Suite Full -RequireBudget` for the stock routes. The six-stage budget checker does not accept the short fixed views or pan. For a trace, use another new path and one camera run with GPU profiling enabled as described above. Keep traced samples separate.

### Reproduce on the web

Release packages omit the optional Wasm `name` section for both player and Studio. This reduces download size without changing the executable code or game resources. Browser stack traces can show function numbers in place of Rust names. For local debugging, run the same `wasm-bindgen` commands without `--remove-name-section` in a separate output directory. Use identical packaging options on both sides of a timing comparison.

Build both revisions with the matching wasm-bindgen CLI and Node 24. On a shared checkout, follow [GPU coordination](../../scripts/gameqa/README.md), build outside the reservation and queue each standalone GPU command once. Record the commit and SHA-256 of each `rustcraft_bg.wasm`. Use the same browser version for every trial and verify hardware acceleration. For the desktop browser comparison, run these in a clean checkout with the repository web prerequisites installed.

```sh
RUSTCRAFT_BUILD_SHA="$(git rev-parse HEAD)" bash scripts/build-web.sh
npm --prefix site ci
npm --prefix site run build
(cd site && npx playwright install chromium)
python3 -m http.server 8793 --directory site/dist --bind 127.0.0.1
```

In a second shell run `node site/scripts/profile-terrain.mjs > terrain.jsonl`. Each line contains one JSON report. The default is three runs, reversing order on the second. To examine the two-tap ground filter independently, run `RUSTCRAFT_SINGLE_SAMPLE=1 node site/scripts/profile-terrain.mjs land:100 water:100 > filter.jsonl`. This changes the shader at compile time **only for those Playwright pages**. Check ground shimmer and detail in motion before drawing conclusions. Keep this quality tradeoff separate from equal-quality timings.

On a physical iPhone 13 Pro Max, use Safari with WebGPU on a trusted HTTPS test origin hosting each exact bundle. Loopback on your computer is unreachable from the phone. Use the same iOS version, normal zoom and a fixed landscape orientation. Disable Low Power Mode, record whether Limit Frame Rate is enabled, close other apps and disconnect remote inspection during timing. Do not expose a player profile or server.

1. Open the land and water URLs above at each of 100, 75 and 50. Tap **Save frame report** after each trial. Repeat the matrix three times, reversing case order on the second pass.
2. At 100%, repeat the cave, pan and camera URLs three times. Match `framebuffer_pixels`, `world_pixels`, radius, actual travel, completed edits and browser pacing across builds. Repeat a run interrupted by a tab switch or rotation.
3. Open `/play/?benchmark=water&scale=100&thermal=1` and keep it visible for the full interval. Repeat at 75 or 50 after cooldown for a separate quality comparison. Record battery level, screen brightness, whether screen recording is active, any thermal warning and any unexpected tab reload. Keep direct observations and browser frame intervals separate.
4. Return to regular play on a disposable world. Verify manual resolution choices, HUD detail, belt selection and movement through both orientations. On a fresh world, background the tab for ten seconds while terrain is arriving. Return, resume from pause and check first input, visible seams and eventual settlement. Repeat with reconnect and rotation separately from thermal timing.

### Interpret the counters

- `nearby_data_ms` is time to the central 25 loaded columns. `nearby_meshes_ms` waits for nine resident meshes. Cold start continues until all requested meshes and an empty job queue. These are separate milestones.
- `terrain.draws`, `quads`, `vertex_binds` and `pipeline_switches` are totals over the measured frames. Divide by `frames` for an average. `uploads` and `upload_bytes` describe logical replacements. Compare `allocations`, `writes` and `bytes_written` for the actual GPU work. `peak_capacity_bytes` includes spare buffers. `peak_spare_bytes` and `peak_shadow_bytes` split out retained GPU and CPU storage.
- `terrain.work` includes generation, combined meshing and lighting, and time spent publishing. Parallel work overlaps. Native queue time ends when a worker starts. Browser wait also includes transfer and time until the next poll. Browser `transfer` counts input/output bytes, main-thread encode/decode microseconds and remote and inline completions. `peak` samples the worker's own Wasm memory in bytes. The browser harness adds `wasm_bytes` for the page instance. Neither measures total tab memory.
- `stream_p95_ms`, `stream_p99_ms` and `stream_max_ms` time the frame thread's terrain step. `requested_edits` and `superseded_edits` count logical fixture changes and replacements before the matching seam was published. `observed_edits` counts the first matching draw callbacks. Keep any gap at shutdown visible. `edit_to_draw_p95_ms` stops in the draw callback, before queue submission, GPU completion and display.

### World resolution and fallback

Manual 100%, 75% and 50% are fixed per axis. The optional **Auto** setting preserves the last manual choice. Auto starts at 75% on touch displays of at least two million pixels with device scale at least two, and at 100% otherwise. The frame overlay shows the current scale and its reason. An explicit desktop cap below 60 disables adaptation. The world alone uses the smaller texture. Text, the crosshair, menus and touch coordinates use the native framebuffer.

Auto samples two-second windows of settled play. Two consecutive windows with at least half the intervals over 21 ms trigger a 25-point reduction. Six consecutive windows averaging under 17.5 ms with at most 5% late intervals allow a 25-point increase. A half-second hold excludes surface allocation. If a reduction fails to improve average frame time by at least 8%, or an increase produces more than 20% late frames, the previous scale returns for at least 30 seconds of play. Brief uploads pause sampling. Longer interruptions cancel the sample. Rotation restarts measurement. The fixed camera benchmarks never change resolution during a run.

Browser terrain uses a dedicated Worker and transfers immutable snapshots without shared memory. At most three jobs are outstanding. Each request is limited to 2 MiB and each response to 16 MiB. Unsupported, oversized, failed or stalled work falls back for the current scene. The Worker caches the last writer for each position in an 11×11 table. The frame thread replays the unconsumed snapshots, at most one generation, lighting solve or mesh phase per frame. A new scene can try the Worker again. Run `npm --prefix site run test:browser -- terrain.spec.js` against a release build to check recovery and the touch layout. These tests use real WebGPU rendering with injected Worker failures and visibility events. These limits bound transfers and phase counts. A difficult individual phase can still exceed a frame budget.

### Trace an edit or try another pace

**Check memory after an undo.** Build at (15, 319, −1) in a fresh Fields world with seed 79. Remove the last block at that height. The column can use implicit sunlight above the terrain again. The saved edit still says Air. Cave Air and Void Air remain distinct states. To check this without waiting for an unload, run these from the workspace root.

```sh
cargo test --locked -p rustcraft-voxel --test height undoing_a_sky_build
cargo test --locked -p rustcraft-native --bin rustcraft-native a_high_edit_and_its_removal
```

The first test compares the host and a copy that received its edits. The second sends a lit block through the Worker snapshot format, changes a second block in the section, then compares light and geometry to the original column after both removals.

Use a separate local browser run for each experiment. Keep fixed timing, shader quality, scale and instrumentation constant within a comparison.

```sh
RUSTCRAFT_SAMPLES=1 RUSTCRAFT_PIXEL_TRACE=1 node site/scripts/profile-terrain.mjs camera:100 > pixels.jsonl
RUSTCRAFT_BENCHMARK_FPS=30 node site/scripts/profile-terrain.mjs water:100 > pace.jsonl
RUSTCRAFT_SAMPLES=1 RUSTCRAFT_BENCHMARK_THERMAL=1 node site/scripts/profile-terrain.mjs water:100 > heat.jsonl
```

The pixel trace records the scripted placement or removal, terrain messages, GPU buffer writes and matching publication using the page’s performance clock. It follows the first indexed draw that binds a changed terrain buffer to its command encoder, queue submission and completion. It also samples a 240×180 region around the stone at the boundary. The image comparison uses the first sample and the most different sample as references. The report contains mean absolute RGB differences, sample intervals and event times. It contains no screenshots. Bracket a visible change between the start of the last unchanged capture and the end of the first changed capture. Reject ambiguous transitions and brackets covering more than one replacement. This measures the composited browser image. It cannot identify the physical display scanout. Screenshot and queue instrumentation disturb timing.

The optional browser pacing experiment gates animation callbacks to 30 per second. It changes frame delivery on that test page only. Compare callback intervals, repeated missed 33.3 and 50 ms budgets, travel distance, terrain arrival and edit latency separately. A 30 Hz display or gate can reduce draw count and also postpone work that runs only on a new frame. Neither the gate nor phone-sized browser emulation measures iPhone performance.

## Deterministic CI route

```sh
cargo test --locked --profile desktop -p rustcraft-native eight_chunk_residency_stays_bounded_on_route -- --nocapture
```

To exercise a constrained queue during rapid direction and distance changes, run `cargo test --locked --profile desktop -p rustcraft-native one_worker_recovers -- --nocapture`. This test gives terrain preparation one worker and verifies eviction, queue depth and final residency.

The eight-chunk test visits 13 checkpoints on seed 9472. It crosses the adjacent boundaries west and east, then travels 32 chunks east and back. Each one-chunk return must restore all 19 columns without generating any. The test checks queue and residency bounds every iteration. It checks the geometry payload ceiling at every checkpoint and verifies the original geometry byte count after returning home. The test prints settle times, mesh bytes and process memory for comparisons between builds. It runs headlessly using the real terrain generator and mesher. Driver and display performance are measured by the windowed route.

See the [Copper Lake results](lantern.md) for measurements using these routes and the [earlier M2 Pro engine comparison](engine-performance.md) for historical context.
