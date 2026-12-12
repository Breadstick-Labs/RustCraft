# Copper Lake · native game and performance

The December 12, 2026 local build uses source revision `bee8493d15c80e043b91be720334ef5ae79e6c05`. The published preview uses an earlier renderer, recognizes fewer block states and expects an older multiplayer protocol.

## What to try

- **Title.** Watch smoke drift above the cabin, ripples cross the lake and fireflies move in the foreground. The title caches the pixel landscape, animates small overlays and requests a repaint after 33 ms. The stereo score has a 51.2-second cycle, up to 24 voices and a fade between screens. Music and sound effects have separate sliders in **Settings → Audio**.
- **Character.** Drag the preview to turn the explorer or choose one of three outfits. Import a classic 64×32 or layered 64×64 PNG with four-pixel arms. The client checks file size and dimensions, mirrors legacy limbs and stores a normalized copy. The same layout drives the preview, hands, inventory portrait and third-person model. In multiplayer the host sends a new skin once per observer and slot, then reuses the cached layer.
- **Building.** Put a stair roof on a wall and stack two matching slabs. Open a door from either half and rotate a gate by placing it from another side. Place a bed across a chunk border and remove its support. Try removing a ladder's wall, mining a hot furnace and switching tools halfway through a break. The same targeting and item mapping serve local play and the authoritative host.
- **Art.** A shared sheet supplies inventory, held and dropped item art. Tests check for blank or duplicate sprites across the registered non-block items. Inventory block faces use the installed texture pack. Corner occlusion, warm light, contact shadows, staged mining cracks and short-lived fragments give blocks and creatures more depth.

Use the same protocol 18 build for both client and host. Back up saves if you plan to open them with older clients. New directional states have additional block identifiers. The skin pipeline supports the classic arm width. It has no three-pixel arm model, capes or external account synchronization.

## Rendering measurements

All runs used one MacBook Pro (Mac14,10, Apple M2 Pro, integrated GPU, Metal, AC power, Low Power Mode off, display up to 120 Hz). The release build ran seed 9472 in separate 1920×1080 windows. The benchmark requests uncapped presentation and waits for GPU completion. Frame intervals include any compositor pacing. **The M1 and Iris Xe reference devices still need physical tests.**

The camera covers 384 blocks each way at 24 blocks/s. Creative flight runs normal simulation at about 10.9 blocks/s. The crowd fixture keeps 512 live pigs, chickens, sheep and cows near the camera by repositioning them before each simulation tick. It tests dense AI, collision and rendering work. It does not simulate the natural distribution of a herd. The benchmarks run locally without a multiplayer connection.

### Completed frames

Each pair is **p95 / p99 in milliseconds**. Repeated rows use the median of each stage percentile across runs. Cold time measures startup to full terrain residency. All rows use 100% world resolution except where marked.

| Route | Radius | Runs | Cold ms | Warm | Fresh terrain | Return | Boundary edits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Camera | 8 | 1 | 893 | 5.13 / 5.48 | 6.07 / 6.64 | 6.26 / 6.67 | 4.92 / 5.74 |
| Flight | 8 | 3 | 901 | 9.50 / 10.35 | 6.33 / 7.91 | 6.34 / 6.76 | 4.83 / 5.48 |
| Flight + 512 | 8 | 3 | 944 | 7.91 / 9.48 | 8.43 / 10.49 | 7.28 / 8.24 | 6.70 / 7.40 |
| Flight + 512 | 4 | 1 | 389 | 6.37 / 8.07 | 6.23 / 7.59 | 6.14 / 7.15 | 5.70 / 8.73 |
| Flight + 512 | 12 | 1 | 1763 | 8.10 / 8.85 | 10.10 / 14.96 | 8.09 / 8.40 | 7.95 / 8.23 |
| Flight + 512 at 75% | 4 | 1 | 399 | 9.34 / 10.22 | 9.61 / 10.47 | 9.82 / 11.37 | 8.87 / 9.73 |
| Flight + 512 at 50% | 4 | 1 | 383 | 4.34 / 4.82 | 4.72 / 5.16 | 5.03 / 8.97 | 3.34 / 4.44 |

The warm targets are p95 ≤16.7 ms and p99 ≤33.3 ms. At eight chunks across three runs the crowd p95 ranged from 7.72 to 8.30 ms and p99 from 9.19 to 9.96 ms. Ordinary flight ranged from 6.29 to 10.08 ms at p95 and 9.41 to 10.73 ms at p99. Frame pacing varied between runs. The lower median for the crowd does not establish a speed advantage over ordinary flight.

The slowest fresh-terrain run measured 13.06 ms at p95 and 15.72 ms at p99. Startup was less even. One four-chunk run at 75% reached 91.83 ms at p99 before full terrain residency. The warm traversal budget excludes startup.

### Simulation and memory

Idle values are frame p95 / p99. Simulation p95 covers fresh terrain. It measures the mean time per fixed step in each frame with simulation work, including the crowd fixture when present. Peak working set is the largest one-second sample across a row. Terrain memory counts only the GPU vertex payload. The column format now takes 16 bytes per vertex, down from 28, while retaining full-precision horizontal coordinates. Static meshes also carry corner occlusion, which can change the number of merged faces. Creatures share a static mesh for each model variant and upload small instance records as they move.

| Route | Radius | Idle ms | Simulation p95 ms | Peak working set MiB | Peak terrain MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Camera | 8 | 5.03 / 6.64 | 0.017 | 131.7 | 11.34 |
| Flight | 8 | 5.69 / 8.98 | 0.402 | 132.1 | 11.34 |
| Flight + 512 | 8 | 9.29 / 10.66 | 1.959 | 132.0 | 11.34 |
| Flight + 512 | 4 | 6.94 / 8.69 | 2.027 | 117.5 | 3.54 |
| Flight + 512 | 12 | 7.51 / 8.07 | 1.262 | 152.9 | 21.78 |
| Flight + 512 at 75% | 4 | 4.72 / 8.75 | 1.411 | 117.3 | 3.54 |
| Flight + 512 at 50% | 4 | 4.83 / 9.04 | 1.248 | 117.6 | 3.54 |

All eleven reports passed the route and warm-frame checks. The seven crowd runs submitted exactly 512 instances in all 59,651 frames after cold start. Occlusion and clipping can hide some of those instances. The flight routes measured 65.1–65.4 blocks in the warm stage and 174.3–174.4 on each long leg. The scripted camera recorded 48.0, 383.9 and 383.9 blocks. Every idle stage recorded zero movement.

At four chunks the full-resolution crowd reached residency in 389 ms, compared with a median of 944 ms at eight chunks. Peak terrain payload fell from 11.34 to 3.54 MiB. Treat the 75% and 50% results as single observations at 1440×810 and 960×540. A graphics-limited device needs separate measurements.

## Streaming, gameplay and packaging

- The one-worker test changed center and view distance 72 times without waiting for earlier work. It kept at most two jobs outstanding and settled at four chunks in 207 ms, with 121 columns, 81 meshes and no remaining jobs. The nine-checkpoint eight-chunk desktop test peaked at 10.75 MiB of terrain vertices and returned to exactly its initial byte count.
- Formatting, Clippy with warnings denied and all 211 workspace tests passed on macOS. The release first-night check used scripted waypoints, item actions and a save reload. The building tests cover all four stair directions, occupied cells, partial-block targeting, support removal, paired blocks, door hinges and furnace state.
- Layout tests check all 45 Survival slots while resizing the window, plus character choices, tab navigation and the exit controls at 480×340. The UI caps magnification when a window is small and restores the requested scale when space permits.
- A separate local desktop test supplied pointer and keyboard events to the game UI using copies of two furnished saves. It imported a skin, loaded both worlds, placed and mined a block, opened a furnace, filtered the Creative inventory for wool and flew around a roof. Capture used a fixed timestep. All performance results above came from the unmodified release benchmark.
- The Apple silicon archive was unpacked and its ad hoc signatures verified. The player, local discovery service, server checkpoint and two-client tests passed. Each graphical client observed a different remote skin in the same session. This test used loopback. A wide-area connection, the other platform packages and lower-end physical GPUs still need independent checks.
- As a separate packaging check, `native/check-performance.ps1 -Suite Crowd` launched the extracted player at 1080p and eight chunks. It reported the same build revision, 65.2 blocks of warm travel and 9.64 / 10.29 ms warm p95 / p99. This extra run is separate from the eleven-run table above. The checker also rejected altered reports with missing travel, an incomplete crowd, a queue overflow, a short stage, mismatched resolution or excessive p99.

## Extending a block or item

A placed furnace illustrates the separation between saved state, inventory and art. It can turn or light up without changing its inventory identity. When adding a variation, check these paths together.

1. **Save format.** The position of each entry in `voxel/src/block.rs` determines its on-disk byte. Append states at the end of the registry. Inserting a material before the existing states would renumber those states. This revision uses 243 of 256 byte values. Plan a versioned migration before outgrowing the field. Use `launch_id`, `from_item` and `variant` to translate materials and metadata.
2. **Placement and removal.** Keep facing, attachments and partner cells in `voxel/src/block/orientation.rs` and the geometry for ray selection and collision in `voxel/src/shape.rs`. In `survival/src/placement.rs`, `block` and `pick` map inventory forms, `target` finds the occupied cells for both the client and host, and `prepare` checks support. Apply edits, drops and machine updates through `Life` in `survival/src/life.rs`.
3. **Presentation.** Choose block faces in `native/src/terrain.rs` and draw the three atlas tiles per family in `native/src/textures.rs` or `textures/workshop.rs`. Draw separate item sprites in `native/src/item_art/sprites.rs`. Creative selection sends an index into `survival/src/creative.rs`, so keep indices consistent between clients and hosts.
4. **Regression tests.** Add a case in `survival/tests/building.rs` for a successful placement, a rejected placement that keeps the stack, and a break that returns the expected items. Include a chunk boundary and save reload for linked states. Run `cargo test --locked --profile desktop -p rustcraft-survival --test building` before the full workspace checks.

## Repeating the checks

The [benchmark guide](performance.md) lists the physical and deterministic routes. Earlier results included a stationary warm flight and a ridge that interrupted outbound travel. The current flight route shuttles between chunk boundaries, starts above that ridge and records the camera position used for rendering. Compare new runs with the same route and resolution. Older benchmark numbers are historical context.

The graphical smoke test can save a pair of real framebuffer images per run. Choose a separate preview directory for each scene. The scenes use prepared test worlds and a temporary profile. You can override world resolution with `RUSTCRAFT_PREVIEW_SCALE`. For a sequence of title frames, set `RUSTCRAFT_PREVIEW_TITLE_FRAMES` to a count from 1 to 1800. This advances the title at a fixed 30 frames per second and exports PNGs without audio.

```sh
RUSTCRAFT_PREVIEW_DIR="$PWD/preview" RUSTCRAFT_PREVIEW_SCENE=interior \
  target/release/rustcraft-native --window-smoke
```

Other scenes include `character`, `wardrobe`, `inventory`, `outfit`, `palette`, `builder`, `items`, `meadow` and `cabin`. The package script defaults to the desktop profile. Pass `-Profile release` after building the release workspace to package the measured binaries.
