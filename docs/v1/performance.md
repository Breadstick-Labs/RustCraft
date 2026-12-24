# Measuring the native 3D client

For TNT bursts, piston clocks, automated farms and networked play, use the [simulation and multiplayer stress suite](simulation-stress.md).

Press **F3** on desktop or **G** in a browser while playing to display frame time, the outstanding terrain jobs, resident columns, mesh count and GPU vertex payload. Choose a horizontal radius of 4–12 chunks in **Settings → Display**. The default is eight and multiplayer caps it at eight. A one-chunk apron supplies neighboring blocks for meshing. At radius r, the renderer maintains (2r + 1)² meshes and the terrain stream needs (2r + 3)² columns when settled. Simulation can load extra columns. Frustum culling reduces actual draws.

| Chunk radius | Meshes | Columns including apron |
| ---: | ---: | ---: |
| 4 | 81 | 121 |
| 8 | 289 | 361 |
| 12 | 625 | 729 |

Up to six workers generate terrain and build greedy meshes. The queue holds at most two jobs per worker, including results waiting for the renderer. A native job can generate two nearby columns or build one mesh. Browsers generate one column per job. Switching to a disjoint view cancels work that has yet to start. An edit revokes the old mesh ticket immediately. The next build for that column waits for any running snapshot to return.

The frame thread checks a 0.75 ms CPU budget between completed jobs, including generation and obsolete results. The usual per-frame limit is eight uploads or 2 MiB. An indivisible job or a group of meshes sharing an edited boundary can exceed a limit. Sparse local edits and network patches use the affected lighting and geometry footprint. Dense changes, portal arrivals and edits without exact positions use the full column neighborhood.

Just outside the generation apron, a cache holds up to two rows of unedited columns (38 at the default radius). These columns are unloaded from simulation. Returning installs their generated data with current edits and rebuilds lighting and geometry. Changing the view distance clears the cache. World snapshots share immutable terrain edits with the save worker until the next edit. File and browser saves process groups of up to 256 edits without changing the file format.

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

## Deterministic CI route

```sh
cargo test --locked --profile desktop -p rustcraft-native eight_chunk_residency_stays_bounded_on_route -- --nocapture
```

To exercise a constrained queue during rapid direction and distance changes, run `cargo test --locked --profile desktop -p rustcraft-native one_worker_recovers -- --nocapture`. This test gives terrain preparation one worker and verifies eviction, queue depth and final residency.

The eight-chunk test visits 13 checkpoints on seed 9472. It crosses the adjacent boundaries west and east, then travels 32 chunks east and back. Each one-chunk return must restore all 19 columns without generating any. The test checks queue and residency bounds every iteration. It checks the geometry payload ceiling at every checkpoint and verifies the original geometry byte count after returning home. The test prints settle times, mesh bytes and process memory for comparisons between builds. It runs headlessly using the real terrain generator and mesher. Driver and display performance are measured by the windowed route.

See the [Copper Lake results](lantern.md) for measurements using these routes and the [earlier M2 Pro engine comparison](engine-performance.md) for historical context.
