# Native engine performance on Apple M2 Pro

Base `076c032` and engine `aeef779` ran on the same MacBook Pro (Mac14,10) with Metal, AC power, Low Power Mode off, and a 120 Hz display. Each release build ran the seeded 1920×1080 camera route and the live Creative-flight route three times at eight-chunk view distance. Each stage uses GPU-completed frames. The camera route scripts the viewpoint. The flight route runs the player and survival ticks.

Cold residency arrived 124 ms sooner on the camera route and 116 ms sooner in Creative flight. Building lit meshes took 23% less CPU time across the test corpus. All six optimized window runs met the warm-traversal budgets of 16.7 ms at p95 and 33.3 ms at p99. The baseline also met those budgets.

Warm frame timings overlapped between revisions. During camera boundary edits, the median frame rose from 3.88 to 4.44 ms while p99 fell from 21.06 to 17.55 ms. Creative flight also showed higher idle p99 (16.37 to 18.49 ms) and higher cold-start p50 (5.16 to 6.45 ms) despite reaching full residency sooner. These changes recurred across runs. The physical-window benchmark includes presentation pacing and does not isolate the cause of those increases.

## Gameplay measurements

Values are medians across the three runs. Brackets show the minimum and maximum run result. Frame and simulation times are milliseconds. Peak RSS uses the largest one-second process-memory sample in each run.

| Metric | Base [range] | Engine [range] | Change |
|---|---:|---:|---:|
| Camera cold residency | 1161 [1159–1177] | 1037 [1027–1048] | -10.7% |
| Camera warm frame p95 | 14.72 [14.49–14.79] | 14.87 [14.70–15.42] | +1.0% |
| Camera warm frame p99 | 17.82 [17.30–19.80] | 17.07 [16.91–23.28] | -4.2% |
| Camera fresh frame p50 | 4.32 [3.98–4.52] | 4.19 [4.10–7.37] | -3.0% |
| Camera fresh frame p99 | 19.89 [18.58–19.94] | 17.41 [17.29–17.73] | -12.5% |
| Camera boundary-edit frame p99 | 21.06 [18.37–22.32] | 17.55 [17.32–17.59] | -16.7% |
| Camera fresh simulation p95 | 0.015 [0.014–0.017] | 0.013 [0.012–0.014] | -11.6% |
| Camera peak RSS (MiB) | 130.3 [128.3–131.9] | 128.4 [127.8–130.0] | -1.4% |
| Flight cold residency | 1186 [1152–1195] | 1070 [1068–1086] | -9.8% |
| Flight warm frame p95 | 14.30 [12.28–14.88] | 14.05 [13.82–15.06] | -1.7% |
| Flight warm frame p99 | 16.44 [15.79–18.16] | 16.60 [16.28–19.28] | +1.0% |
| Flight fresh frame p50 | 4.18 [4.06–4.22] | 4.23 [4.01–4.29] | +1.1% |
| Flight fresh frame p99 | 17.51 [17.39–17.91] | 17.88 [16.82–17.97] | +2.1% |
| Flight boundary-edit frame p99 | 18.09 [17.69–19.84] | 17.82 [17.03–19.28] | -1.5% |
| Flight fresh simulation p95 | 0.402 [0.399–0.419] | 0.379 [0.377–0.385] | -5.8% |
| Flight peak RSS (MiB) | 127.9 [127.2–129.5] | 128.0 [127.3–128.8] | +0.1% |

Each row below lists the median frame percentiles in p50 / p95 / p99 order. The extra baseline control ran during final validation and is reported separately.

| Route and stage | Base (ms) | Engine (ms) | Extra baseline control (ms) |
|---|---:|---:|---:|
| Camera, cold start | 5.83 / 15.27 / 22.51 | 6.15 / 14.59 / 17.05 | 4.15 / 15.15 / 27.63 |
| Camera, idle | 4.39 / 15.20 / 19.21 | 4.16 / 14.37 / 17.06 | 4.35 / 16.03 / 20.59 |
| Camera, warm traversal | 4.33 / 14.72 / 17.82 | 4.11 / 14.87 / 17.07 | 4.35 / 15.28 / 19.97 |
| Camera, fresh terrain | 4.32 / 14.84 / 19.89 | 4.19 / 14.55 / 17.41 | 4.24 / 15.41 / 22.15 |
| Camera, turn back | 4.18 / 14.95 / 18.23 | 4.22 / 14.23 / 18.09 | 4.57 / 15.83 / 21.32 |
| Camera, boundary edits | 3.88 / 15.55 / 21.06 | 4.44 / 15.02 / 17.55 | 4.09 / 14.45 / 18.72 |
| Flight, cold start | 5.16 / 14.17 / 23.33 | 6.45 / 14.45 / 19.90 | 5.08 / 14.79 / 21.44 |
| Flight, idle | 4.18 / 14.33 / 16.37 | 4.24 / 14.47 / 18.49 | 4.20 / 14.59 / 16.05 |
| Flight, warm traversal | 4.21 / 14.30 / 16.44 | 4.38 / 14.05 / 16.60 | 4.32 / 14.63 / 17.40 |
| Flight, fresh terrain | 4.18 / 14.60 / 17.51 | 4.23 / 14.59 / 17.88 | 4.22 / 14.66 / 17.60 |
| Flight, turn back | 3.99 / 14.67 / 18.05 | 3.95 / 14.75 / 17.73 | 4.02 / 14.81 / 17.60 |
| Flight, boundary edits | 3.82 / 15.06 / 18.09 | 4.00 / 15.08 / 17.82 | 3.73 / 15.06 / 17.26 |

## Terrain and populated-scene measurements

An instrumented desktop-profile build measured terrain generation, the light solver, and combined lighting and meshing in a 30-column corpus across the five generators. It included cross-border edits, a ceiling-height emitter and a rail mesh larger than one index batch. Both revisions returned the same digest for blocks, light samples, and triangles after normalizing triangle order while preserving winding and every vertex attribute.

A separate Metal fixture rendered 128 sheep, pigs, creepers and zombies over fully resident terrain at 1080p. It timed 209 frames per run after warm-up. Actor CPU time includes geometry preparation and staging the upload. Completed frame time also includes terrain drawing and waiting for the GPU. Six framebuffer captures covering a normal frame, damage, despawn and reappearance matched pixel for pixel.

| Metric (ms) | Base [range] | Engine [range] | Change |
|---|---:|---:|---:|
| Generate missing neighbor columns | 26.93 [26.35–27.14] | 26.19 [26.15–26.30] | -2.8% |
| Solve lighting | 17.94 [17.23–20.71] | 17.35 [17.24–17.38] | -3.3% |
| Build lit meshes | 75.84 [73.89–83.67] | 58.19 [58.14–58.30] | -23.3% |
| Actor CPU p95 | 0.918 [0.768–0.949] | 0.551 [0.428–0.563] | -40.0% |
| Upload staging p95 | 0.499 [0.333–0.514] | 0.400 [0.294–0.408] | -19.8% |
| Populated frame p95 | 4.624 [4.222–5.402] | 4.113 [3.664–4.136] | -11.0% |

Settled spawn terrain used 15,747,144 vertex bytes on the base and 10,498,096 on the engine. The engine also keeps one shared 49,152-byte index buffer. Both runs settled at 289 meshes and 361 resident columns. The nine-checkpoint residency test checks a 16 MiB terrain vertex ceiling and verifies the original mesh size on return to spawn.
