# Millwater release checks

[Play the route](../millwater.md) · [Roadmap](README.md) · [Server recovery](../server.md)

These checks compare the public **1.1.1** client and the **1.2.0** candidate on Windows x64 (build 26200, Intel Core i9-14900KF). The server baseline is the pre-change main commit `5cdb75e`. Browser tests use headless Chromium 160.0.8195.19 with WebGPU and SwiftShader. The simulated phone uses a 390 × 700 viewport at 2× resolution. This page distinguishes deterministic game ticks from measured wall time.

## R1 · Shelter and inventory

- The [desktop replay](../../site/scripts/trace-millwater.mjs) interrupts mining with the pack, waits 75 ticks, then cuts one log, walks while turning, jumps, crafts and places a table and opens the station. Both releases recorded one jump and one use, with 223 simulated ticks between the first and last checkpoints.
- On seed 64 the [shelter test](../../site/tests/game.spec.js) used the touch stick and camera together, jumped, cut a log, made planks and a crafting table, placed the table and opened its grid. It also checks menu interruption, touch cancellation, rotation with held controls and the ninth hotbar slot. The seed 64 table and rotation cases ran against both browser builds.
- [Inventory accounting](../../survival/tests/inventory_gestures.rs) starts with 27 planks. The test counts the hotbar, backpack, cursor, chest and ground after splitting, placing one, topping up another stack, exchanging unlike stacks and closing a full pack. It reopens the save, checks the remainder and rejects incompatible armor. The [block matrix](../../survival/tests/block_matrix.rs) round-trips every state, checks its pick result and verifies that rejected placement consumes nothing.
- [Hand captures](../../site/scripts/trace-pack.mjs) record idle, slot change, turn and swing for stone, a pick, a rose, an apple and an empty hand at 1280 × 720 and 390 × 700. The target and center reticle stay visible. The same 1.1.1 Creative save reopens with generator 2, its edit in chunk (0, −1) at index 16880 and all nine slots intact. The next save uses format 2.

**Device checks still open.** Repeat the shelter, interrupted holds, rotation and profiling on physical iPhone and iPad Safari. Record model, OS, orientation, temperature and screen resolution. The [touch guide](../touch.md) describes the inputs. A Chromium viewport cannot verify Safari's keyboard, graphics driver or thermal behavior.

## R2 · Private hosting and recovery

The [server guide](../server.md) covers fresh Docker and Compose setup, local WebSockets, HTTPS with WSS, setting precedence and offline backups. A private 1.1.1 image on Docker Desktop accepted a matching native client on loopback. The published HTTPS page reached the Compose server via WSS and rejoined after restart. The test pinned one temporary localhost certificate's public key to the disposable browser. It did not install a CA or change system trust. Use a normally trusted certificate with a matching hostname for a public server.

For 1.2, Chromium on Linux loaded the HTTPS game and connected to the private server over WSS with the browser's normal certificate checks. Both endpoints were on 127.0.0.1. The disposable container had no external network. Its temporary browser profile trusted a one-day test CA. No certificate exceptions or key pins were set. The player received game frames, opened the pack, focused chat, closed it, reopened it and sent `/help`.

A separate offline upgrade used the actual 1.1.1 Windows server. Two QUIC profiles joined, chatted and left one hotbar on slot 8. The 1.2 server exported that stopped world, restored it to a new folder and served it twice at the same address. Both profiles rejoined each time. The key, invitation and original checkpoint matched byte for byte before the first upgraded session. The three restored dimensions wrote format 2 with generators 2, 3 and 4. Both profiles also resumed on the untouched 1.1.1 original.

The [container test](../../scripts/check-server-container.sh) checks private joins, chat, permissions, shutdown, invite continuity, query settings, world recovery and log redaction. The [browser suite](../../multiplayer/tests/browser.rs) checks origin, version and invite errors. The [recovery test](../../multiplayer/tests/recovery.rs) moves two players' stacks, edits neighboring chunks, disconnects a player, restarts and restores to a new directory over QUIC and WebSocket. It checks both identities, settings and edits. Damaged backups and existing destinations must fail without replacing the source.

The 1.2 Linux image also ran directly and under Compose with seed 64, structures off, Creative, Easy and capacity one on loopback. The first run reported those settings as overrides and PvP as the default. With Compose stopped, the server exported a backup, the checksums were verified outside the volume and a new world directory was restored. After removing the creation options the server reported saved rules, retained the capacity override and accepted the original invitation. The [commands](../server.md) use a separate destination so the original remains available.

## R3 · State storage and machines

| Boundary | Representation in 1.2 |
| --- | --- |
| [Block registry](../../voxel/src/block.rs) | 266 state IDs. IDs 0–242 retain their original names and order. A frozen [legacy fixture](../../voxel/tests/registry.rs) verifies the mapping and checks invalid versions and IDs even with valid checksums. |
| [Terrain](../../voxel/src/save.rs) | Desktop, browser and host terrain share RCVOXEL. Format 1 reads 11-byte edits with one state byte. Format 2 writes 12-byte edits with a little-endian 16-bit state. Chunk coordinates, local index, generator, seed and SHA-256 verification keep their roles. |
| [Network](../../multiplayer/src/wire.rs) | Protocol 21 uses pairs of 16-bit local index and state ID in sparse patches. Both transports carry the same patches. The client generates the base column with the host's saved generator. |
| Inventory and art | Stacks, recipes, drops, texture bounds and [map colors](../../voxel/src/maps.rs) use material IDs. The single map byte holds a material in 0–127. It never carries a powered or oriented state. The launch CSVs stay frozen. [Additional items](../../survival/content.csv) and [recipes](../../survival/recipes.csv) extend the catalog. |

[Workshop replay](../../multiplayer/src/realm/workshop_tests.rs) starts on seed 64 with a channel crossing X −1 to 0. At tick 20 close the source, remove the support and start the repeater. Tideglass lights at 23, remains lit through the tick 26 backup and goes dark at 42. Sand, gravel and sand settle at (0, 110–112, 6) on ticks 46, 48 and 50. The channel is dry at 55. At 100 there are no falling entities or loose drops. The test unloads the adjacent column, restores to a new folder and checks **received** QUIC and WebSocket frames against the uninterrupted solo timeline. An optional [Playwright run](../../site/tests/game.spec.js) opens a separate copy of the same checkpoint with a returning browser player facing the circuit. Chromium received every tick from 27 through 123, then 125 and 127. All 99 game frames matched the solo observations, including the lamp state, channel, stack, falling entities and drops.

[Tideglass play test](../../survival/tests/machine_play.rs) covers crafting, placement, collision, power from 0 through 15, removal and pickup. Its light and texture follow signal level. Mining returns one unpowered block.

## R4 · Watershed and cavern

New structured worlds use generator **6**. The [terrain tests](../../voxel/tests/millwater.rs) cover the original launch generator (2), structure-free generation (5), old edits, new visits and highland spawn. [Reverse traversal](../../multiplayer/src/realm/millwater_tests.rs) visits eleven signed chunk positions in opposite orders in solo and on the host. It hashes all cells in Y, Z, X order with their 16-bit state and appends the center light volume built with eight neighbors. It checks the water, roof and air in the hall independently. The SHA-256 prefixes below combine the per-column hashes in sorted coordinate order.

| Seed | Solo and host | Outward / return minimum air | Hall light | Round trip |
| --- | --- | --- | --- | --- |
| 64 | `78db9d7e71b9d8fb` | 225 / 223 | 12 | 733 ticks |
| 9472 | `3d00f3b33ea641a2` | 225 / 223 | 12 | 733 ticks |
| −1 | `f17cf68040e2c142` | 225 / 223 | 12 | 733 ticks |
| 0 | `1882974794353c42` | 225 / 223 | 12 | 733 ticks |

The [Survival traversal](../../survival/tests/millwater.rs) walks and swims, marks the route, unloads columns and reopens the world before the return. The player recovers full air (300) in the dry chamber. The water level follows the seed, while the submerged distance stays the same.

## R5 · Restocking and ownership

In a fresh Survival save, [the player](../../survival/tests/millwater.rs) walks to the clay bed, cuts two stems, picks them up and takes them to the counter. The first exchange occurs at tick 228. There is one shared basket. Restocking consumes a real stem and requires a round trip by the miller. A blocked leg times out after 200 active ticks and retries after 100. Tests remove and move the desk, obstruct the walk, remove water or light, take the reserved crop and feed the sheep.

[Two buyers](../../multiplayer/src/realm/millwater_tests.rs) submit requests on the same host tick. Only one loses two reeds and gets two loaves. The other retains the original stack. A checkpoint with the miller carrying a basket at tick 150 preserves the destination, buyer, stock and herd. The delivery completes at tick 255 and the pair contest the next basket after reconnecting.

## R6 · The seals

The first exchange unlocks the clue for the whole world. On seed 64 a solo player traded at tick 228, reached the hall at 475 and returned with a placed Waylamp at 529. Two [hosted travelers](../../multiplayer/src/realm/millwater_tests.rs) reach the hall in 248 and 366 travel ticks respectively from their different starting points. The second arrives late and can choose Dayglass after the first collects a Waylamp. Quitting before collection, retrying after two reconnects, a partially full Dayglass stack and a blocked wharf all have regression tests.

[Browser trace](../../site/scripts/trace-millwater.mjs) uses normal menus, keyboard and mouse input, a controlled clock and read-only inspection of the game's own saves. Sound, music and walking motion are disabled. The trace checks the route, saves before and after claiming, retries, returns via the other seal, builds a Waylamp and uses it. With the initial streaming wait, the trace reached the counter at tick 398, traded at 416, cleared the water at 609, reached the hall at 724 and returned via the placed lamp at 940. A repeat reached the same landing and hall ticks and returned at 919. Menu frames and loading can shift these totals. They are **game ticks**, not a wall-clock speed test.

The prompt at the arch seal names the Waylamp and its travel effect. The other seal shows a sun and names four lights. Check the two-line objective and crosshair at 390 × 700, 844 × 390, 1024 × 768 and 1280 × 720 in the trace.

The optional [two-player replay](../../examples/millwater_party.py) uses a new Peaceful seed 64 world, two packaged text clients and a private loopback server. It reports elapsed wall time from before server startup. The first trade took 12.0 seconds, the late arrival saw the clue at 17.9, both returned after retrying the coffer at 31.6 and the placed Waylamp brought the builder back at 34.5. The final pack checks found two loaves and one lamp for the first player before construction, and four Dayglass for the second.

## Performance

### Desktop

Each pair below is **1.1.1 / 1.2.0**. The [Core suite](../../native/check-performance.ps1) used a GeForce RTX 4090, DX12 driver 32.0.16.2147, 1920 × 1080 at 100%, seed 9472 and radius 8. Each route ran three times per version, alternating which went first. Times are the median of three measurements in milliseconds. The frame interval ends after a GPU-completed scene draw. Cold start is the benchmark's loading stage. Memory is the highest sampled resident set across all stages and runs in MiB.

| Route | Cold start | Warm p50 | Warm p95 | Warm p99 | New terrain p95 | Warm simulation p95 | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Walk | 92.7 / 94.6 | 0.34 / 0.53 | 0.72 / 1.08 | 1.10 / 1.50 | 0.75 / 0.84 | 0.060 / 0.103 | 188.4 / 189.7 |
| Flight | 87.1 / 89.6 | 0.31 / 0.32 | 0.68 / 0.87 | 1.07 / 1.22 | 0.67 / 0.81 | 0.054 / 0.088 | 189.8 / 191.0 |
| Crowd | 93.2 / 87.6 | 0.33 / 0.32 | 0.81 / 0.72 | 1.18 / 1.16 | 0.74 / 0.72 | 0.508 / 0.406 | 217.2 / 216.3 |
| Camera | 93.7 / 88.0 | 0.38 / 0.36 | 1.03 / 0.79 | 1.28 / 1.18 | 1.01 / 0.77 | 0.003 / 0.003 | 189.1 / 190.1 |

All 24 reports met the warm p95 / p99 limits of 16.7 / 33.3 ms. Walking and flight cost an extra 0.36 and 0.19 ms at p95. Simulation also rose on those routes. The 512-creature crowd and camera routes were faster. There was run-to-run variation. The last walk and flight runs measured 0.71 and 0.66 ms on 1.2. The route script and seed match, but the new generator changes the scenery along the first stretch. These measurements include rendering, streaming and simulation.

The first wide-state prototype doubled the cell width throughout generated terrain. [Compact sections](../../voxel/src/column.rs) now keep a byte per cell until a higher state needs two. Looking up light and visibility by row avoids decoding a whole section on each read. On one CPU core, four alternating pairs of five samples each in the 64-column lit mesh test gave a median of run medians of 42.27 ms for the wide prototype and 40.10 ms after these changes. Both produced digest `a262c713fd0af19b`. This comparison isolates the storage and mesh work within 1.2.

### Shared world

The [stress suite](../../scripts/stress-server.ps1) used seed 9472, scale 2, the desktop profile and the same PC. Each pair is **main at `5cdb75e` / 1.2.0**. Tick, exchange and terrain columns give p99 in milliseconds for a single complete run per version. Local ticks have no connected players. Hosted ticks have four QUIC clients and four WebSocket clients. Exchange includes the wait for the host tick. Terrain is the client replay of the recorded changes.

| Workload | Local tick | Hosted tick | Exchange | Terrain | Hosted ticks/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 0.070 / 0.072 | 0.205 / 0.194 | 63.478 / 63.628 | 0.144 / 0.134 | 20.01 / 20.00 |
| Burst | 8.225 / 8.169 | 8.591 / 8.146 | 63.487 / 63.518 | 0.361 / 0.259 | 20.02 / 19.99 |
| Chain | 8.107 / 8.369 | 8.725 / 8.374 | 64.100 / 63.888 | 0.297 / 0.321 | 19.99 / 19.99 |
| Clock | 10.867 / 11.856 | 11.158 / 12.244 | 63.771 / 63.538 | 0.702 / 0.698 | 20.01 / 20.01 |
| Harvest | 9.567 / 10.062 | 9.602 / 10.181 | 63.092 / 63.333 | 0.386 / 0.515 | 19.99 / 20.02 |
| Spawners | 1.878 / 2.077 | 2.420 / 2.171 | 63.686 / 63.340 | 0.130 / 0.133 | 20.01 / 20.01 |
| Mixed | 18.894 / 19.848 | 19.112 / 20.144 | 72.208 / 71.533 | 0.736 / 0.700 | 20.00 / 20.00 |

All 22 measurements per version passed the suite's smoothness checks. The dedicated server restart chain measured 63.556 / 63.850 ms at exchange p99. Clock and Mixed added about one millisecond per hosted tick at p99. During development, one earlier Mixed run reached 28.776 ms locally. Three isolated repeats of that build measured 19.137, 19.464 and 19.511 ms. The table keeps the result from the full final run.

### Chromium with simulated touch

The [touch profile](../../site/scripts/profile-touch.mjs) uses the same local site shell with each engine and a fresh browser per run. On seed 64 it measures starting a world through two paint opportunities after entering solo play. After 40 more frames it sweeps the camera twice with touch input and measures real animation frame intervals. Each version had three completed runs and 1,930 intervals. The table shows medians of the three per-run measurements and the maximum allocated WebAssembly memory during the sweeps. One 1.1.1 launch timed out before reaching the title screen. That pair was restarted before sampling.

| Engine | Start (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Peak WebAssembly MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.1.1 | 529.4 | 87.3 | 106.6 | 114.1 | 11.81 |
| 1.2.0 | 523.0 | 70.8 | 104.4 | 108.7 | 12.13 |

The wide prototype reached 13.69 MiB on this test. Compact sections recovered 1.56 MiB. These memory figures exclude browser and graphics allocations. SwiftShader renders on the CPU. The long frame intervals here make the profile useful for comparison within this setup only. Physical device timings and peak process memory remain open.

## Reproduce the checks

Use the [build instructions](../delivery.md) and the pinned toolchain. Start in the repository root. The Rust tests and roadmap checks run without a browser.

```sh
cargo test --locked --profile desktop --workspace
cargo test --locked --profile desktop -p rustcraft-net --lib workshop_tests -- --nocapture
cargo test --locked --profile desktop -p rustcraft-net --lib millwater_tests -- --nocapture
cargo test --locked --profile desktop -p rustcraft-survival --test millwater -- --nocapture
cargo test --locked --profile desktop -p rustcraft-native lit_mesh_throughput -- --ignored --nocapture
python scripts/roadmap/catalog.py check
python -m unittest discover -s scripts/roadmap
cargo build --locked --profile desktop --workspace
python examples/millwater_party.py target/desktop
```

For the [two-player upgrade check](../../scripts/check-world-upgrade.mjs), build `cargo build --locked --profile desktop -p rustcraft-net --bin rustcraft-server --example check_server` in both a separate 1.1.1 checkout and the 1.2 checkout. You can substitute the matching packaged server in either case. With Node 24.12, pass the four paths in this order.

```powershell
node scripts/check-world-upgrade.mjs ../old/target/desktop/rustcraft-server.exe ../old/target/desktop/examples/check_server.exe target/desktop/rustcraft-server.exe target/desktop/examples/check_server.exe
```

For browser checks, build the matching WebAssembly engine and server. Install the site dependencies and Playwright Chromium, then run `npm run dev -- --local --ip 127.0.0.1 --port 8793` in `site/`. Use a second terminal at the repository root. Each recording starts in a fresh browser context. The output directories below are ignored by Git.

```powershell
$env:RUSTCRAFT_TEST_URL = 'http://127.0.0.1:8793'
npm --prefix site run test:browser -- --trace retain-on-failure
$env:RUSTCRAFT_WORKSHOP_BROWSER = '1'
cargo test --locked --profile desktop -p rustcraft-net --lib workshop_tests -- --nocapture
Remove-Item Env:RUSTCRAFT_WORKSHOP_BROWSER
node site/scripts/trace-millwater.mjs target/shelter --shelter
node site/scripts/trace-millwater.mjs target/expedition
node site/scripts/trace-pack.mjs target/hands
```

For a save upgrade, capture `target/hands-old` with `trace-pack.mjs` against a served copy of the verified 1.1.1 Web archive first. Then run `node site/scripts/trace-pack.mjs target/hands-new target/hands-old/solo.json` against 1.2. The script compares the same complete world record and writes hand images, `hands.zip` and a new save. Use a disposable test save. Do not publish a player's browser profile.

The dedicated browser check uses a temporary private server and plain loopback WebSockets by default. For WSS set `RUSTCRAFT_TEST_WSS_CERT` and `RUSTCRAFT_TEST_WSS_KEY` to absolute paths to a disposable matching PEM pair for 127.0.0.1. The browser must trust the issuer and the certificate must cover the loopback IP. In a disposable Linux test profile you can import a test CA into the profile's NSS database. For a self-signed test with no test CA, set `RUSTCRAFT_TEST_WSS_PIN=1` to trust just that public key in the test browser instead. Set `RUSTCRAFT_TEST_URL` to the HTTPS site for a matching published build and run `npm --prefix site run test:browser -- game.spec.js -g "private dedicated"`. Keep the key and traces private. Remove these environment settings before returning to ordinary tests.

Run the performance checks separately, with no builds or other benchmarks in progress. For the browser comparison use the same local site shell and pass two directories containing `rustcraft.js`, `rustcraft_bg.wasm` and their matching snippets. The optional replay and benchmark scripts do not run on every pull request.

```powershell
./scripts/stress-server.ps1 -Scale 2 -Clients 8 -WebClients 4 -ReplayTerrain
$env:RUSTCRAFT_BUILD_SHA = git rev-parse HEAD
$env:WGPU_BACKEND = 'dx12'
cargo build --locked --release --workspace
./native/check-performance.ps1 -Player ./target/release/rustcraft-native.exe -Directory ./target/performance-1.2 -Suite Core -RequireBudget
$env:RUSTCRAFT_TEST_URL = 'http://127.0.0.1:8793'
node site/scripts/profile-touch.mjs target/engine-1.1.1 target/web
```
