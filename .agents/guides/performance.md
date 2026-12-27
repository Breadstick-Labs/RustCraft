# Performance investigations

[Handbook](README.md) · [Native measurement procedure](../../docs/v1/performance.md) · [Simulation and server stress](../../docs/v1/simulation-stress.md)

## Choose a measurement

- For a stutter at chunk boundaries, follow [streaming](../../native/src/streaming.rs) into [rendering](../../native/src/renderer.rs). Compare warmed motion, new terrain, the return route and edits. Check pending jobs, upload work and invalidated neighbors.
- For crowd, flight or camera regressions, choose the matching [scripted route](../../native/src/benchmark.rs). For simulation throughput or server latency use the linked stress procedure. Keep world inputs and player counts fixed.
- For browser terrain and pixel cost, follow [the matched fixtures](../../docs/v1/performance.md#compare-terrain-work-and-world-resolution). Use [profile-terrain.mjs](../../site/scripts/profile-terrain.mjs) on release bundles. Compare actual world pixels, travel, mesh readiness and edit-to-draw latency. A browser callback, GPU completion and the first changed pixel are separate milestones.
- For changes to measurement code, first run `cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native benchmark::`. The tests cover frame thresholds, motion, route behavior and reporting.

## Run one comparable native route

Use a stable checkout, a physical GPU, the same display and power settings and an unobscured window. Check other testers for unregistered work. Build outside the reservation. The following example assumes a POSIX shell and standalone work. Factory workers use their assigned queue IDs.

```sh
gpu=scripts/gameqa/gpu.mjs
node "$gpu" status
RUSTCRAFT_BUILD_SHA="$(git rev-parse HEAD)" cargo build --release --locked -p rustcraft-native --bin rustcraft-native
mkdir -p target
out=$(mktemp -d target/bench.XXXXXXXX)
node "$gpu" run standalone benchmark my-agent -- "${CARGO_TARGET_DIR:-target}/release/rustcraft-native" --benchmark "$out/route.json"
```

Repeat on the comparison revision with a fresh output directory. Keep the machine free from competing builds during measurement. The default completed mode waits for GPU completion. Gameplay and VSync timings measure application intervals under different pacing. Record which mode ran.

## Read the report by stage

1. Match route, adapter, backend, driver, presentation, seed, view distance, actual framebuffer and world resolution. Check `frames_outside_target` for a resize. A mismatch can invalidate a comparison.
2. Compare `frame_p99_ms`, `frame_max_ms` and counts such as `over_16_67_ms` alongside average FPS. Check moving frames and travel distance on motion routes. A stalled camera can make throughput look better.
3. Separate `simulation_max_ms` from `gpu_wait_max_ms` and trace the affected phase. Repeat noisy runs before attributing a difference. Preserve the raw reports locally and summarize the comparable measurements, variability and remaining uncertainty.
4. Pair any optimization with [correctness checks](testing.md) for lost edits, stale geometry or skipped simulation steps.
