# Measuring the native 3D client

Press **F3** while playing to display frame time, the outstanding terrain jobs, resident columns, mesh count and GPU vertex payload. The view extends eight chunks in each horizontal direction. A one-chunk apron supplies neighboring blocks for meshing, giving 289 drawn columns and at most 361 resident columns after settling. Frustum culling reduces actual draws.

Up to four workers generate terrain and build greedy meshes. The queue holds at most two slots per worker, including completed results waiting for the renderer. The frame thread examines nearer jobs first, rejects stale mesh results, and uploads at most two column meshes in a frame. It stops after reaching 2 MiB of uploads, so a single indivisible mesh can cross that byte threshold. World snapshots share their immutable terrain edits with the save worker until the next edit. At most one snapshot is being written per session.

## Physical GPU route

Use the release profile, plug the machine into power and keep the window visible and unobstructed. Choose a new writable report path. On Windows PowerShell run:

```powershell
$env:RUSTCRAFT_BUILD_SHA = git rev-parse HEAD
cargo run --release --locked -p rustcraft-native -- --benchmark "$PWD\rustcraft-performance.json"
```

On macOS or Linux run:

```sh
RUSTCRAFT_BUILD_SHA="$(git rev-parse HEAD)" cargo run --release --locked -p rustcraft-native -- --benchmark "$PWD/rustcraft-performance.json"
```

The native window closes after the route. The JSON records the renderer's adapter, backend and driver, OS, source revision, actual framebuffer size, seed, view distance and per-stage measurements. Benchmark presentation requests uncapped frames. Driver/compositor pacing can still apply. The route warms a seeded 1920×1080 scene, waits at spawn, traverses warmed terrain, travels 384 blocks into fresh terrain, turns back, and repeatedly edits a chunk boundary. Every run starts in temporary storage.

The benchmark samples each frame after the terrain draw callback executes and the GPU finishes the previous submission. The completion wait is enabled only while benchmarking. A successful 1080p warm-traversal result on a physical integrated GPU of the Iris Xe or Apple M1 class has p95 ≤16.7 ms and p99 ≤33.3 ms. Report fresh-terrain percentiles and time to full cold residency separately. The simulation metric samples movement ticks on the camera route. Use `--benchmark-flight FILE` to include the live Creative simulation and actor updates. Resident memory is the operating system's process working set, sampled once per second. Mesh bytes count terrain vertex payload. The renderer stores four vertices per quad and shares a 48 KiB index buffer across all columns. Record display refresh rate, hardware model and power mode with the report. A software renderer or a discrete GPU is a different measurement class.

## Deterministic CI route

```sh
cargo test --locked --profile desktop -p rustcraft-native eight_chunk_residency_stays_bounded_on_route -- --nocapture
```

Nine checkpoints travel 32 chunks east and back using seed 9472. The test checks queue and residency bounds every iteration. It checks the geometry payload ceiling at every checkpoint and verifies the original geometry byte count after returning home. The test prints settle times, mesh bytes and process memory for comparisons between builds. It runs headlessly using the real terrain generator and mesher. Driver and display performance are measured by the windowed route.


See the [M2 Pro engine comparison](engine-performance.md) for stage timings and the populated-scene measurements.
