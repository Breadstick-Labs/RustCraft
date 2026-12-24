# Simulation and multiplayer stress results

## 1.5.0 circuit and piston changes

All 22 [scale 4 checks](simulation-stress.md) passed on `57d1601`. Across seven workloads the hosts finished 2,572 ticks at 20 TPS and processed 82,285 client exchanges. No host tick exceeded 50 ms. Seven terrain replays agreed with independent mesh rebuilds. A separate restart test completed 17,856 exchanges and finished the saved chain.

The mixed case combines 6,144 pistons, 2,048 creatures and 16,384 blasts. The shorter runs compare the same work on either side of a change to circuit lookup and a change that skips distant groups of entities during a piston stroke. The two longer runs also span other changes. Both long runs reached the same final terrain across 32 clients, drained in one extra tick and completed 3,457,727 piston extensions. The latest run averaged 20.00 TPS over 767,623 exchanges. Five ticks took longer than 50 ms and the longest exchange exceeded 150 ms. It missed both maximum latency targets even as the p99 times fell.

Times below are in milliseconds. Skipped is the largest number of intermediate updates a client missed before catching up. The waits include time until the next server update.

| Mixed ticks | Revision | Host p99 | Host max | Over 50 ms | Client p99 | Client max | Skipped |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 852 | `a5cbd46` | 53.66 | 77.56 | 25 | 101.15 | 157.01 | 53 |
| 852 | `57d1601` | 25.44 | 38.75 | 0 | 67.25 | 102.15 | 1 |
| 24,000 | `bee550c` | 44.22 | 83.53 | 82 | 81.34 | 199.69 | 199 |
| 24,000 | `57d1601` | 25.54 | 104.89 | 5 | 64.75 | 184.78 | 13 |

The Apple M2 Pro ran the host, 16 QUIC clients and 16 WebSocket clients together on loopback. These runs measure a local simulation under load. Scheduling, rendering, distance and real network conditions can change what a player experiences. To repeat the timing runs in PowerShell, use a clean checkout with the pinned toolchain.

```powershell
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -WebClients 16 -Profile release -ReplayTerrain
./scripts/stress-server.ps1 -Scenario Mixed -Scale 4 -Clients 32 -WebClients 16 -Profile release -Ticks 24000
```

A separate [tick comparison](simulation-stress.md) of `a5cbd46` and `57d1601` matched across all 2,572 unpaced steps. It covered serialized machine state and entities, changed cells, three device sound samples, player push resolution and 92 terrain snapshots. Both files had SHA-256 digest `ba20e9ac7e80f3a2fd9f15eb12e99547cdb3b16f2f432147facb49e8cd564a30`. This is specific to these scenarios, serialization and platform.

## Earlier 1.5.0 measurements on Apple silicon

The 1.5.0 candidate at `c091586` passed all 22 [scale 4 checks](simulation-stress.md) on an Apple M2 Pro with 12 CPU cores and 16 GiB of memory running macOS 27.2.1. Run `./scripts/stress-server.ps1 -Scale 4 -Clients 32 -WebClients 16 -Profile release -ReplayTerrain` in PowerShell to repeat this test.

Each host sustained 20 ticks per second on loopback with 16 QUIC and 16 WebSocket clients. These clients exercise both protocols without running a browser. Across seven hosts, 2,572 measured ticks produced 82,293 exchanges. Every client converged on the same world. In the mixed workload some observers skipped one intermediate tick. Client times include the wait for a server update. The terrain column measures a separate CPU replay. Each replay rebuilt all 289 visible meshes independently and checked their contents.

All timings below are in milliseconds.

| Workload | Local max | Server p99 | Server max | QUIC p99 | WebSocket p99 | Terrain p99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 0.22 | 0.94 | 1.49 | 53.28 | 53.10 | 0.50 |
| Burst | 9.09 | 13.66 | 14.66 | 59.19 | 59.03 | 0.62 |
| Chain | 11.81 | 13.72 | 28.27 | 56.90 | 56.70 | 0.55 |
| Clock | 24.17 | 21.01 | 26.64 | 66.83 | 66.91 | 0.81 |
| Harvest | 22.61 | 19.09 | 32.84 | 67.00 | 67.35 | 0.77 |
| Spawners | 17.85 | 8.78 | 22.05 | 54.84 | 55.15 | 0.43 |
| Mixed | 26.19 | 31.08 | 45.73 | 70.73 | 70.74 | 0.73 |

Both farm runs counted 1,477 harvested melons and 7,428 slices from 6,144 extensions. The dedicated server also resumed a pending chain after a restart and finished it with the returning players connected.

An earlier run at `2f6bfd3` passed the correctness checks but missed the local time target on 7 of 852 mixed ticks. Its slowest local tick was 175.89 ms. All 852 stayed below 50 ms on the repeat. Both runs met the host targets. The cause of the first spike is unknown. These measurements do not predict frame rates, wide-area latency or performance on a different machine.

## 1.0.1 on Windows

**All 26 scale 4 release measurements passed.** The 22 checks in the full suite, three additional mixed runs and a 20-minute endurance run completed without crashes, unexpected disconnects or divergent terrain. The 32-player hosts processed 29,128 timed ticks. None exceeded 50 ms and the slowest took 33.73 ms.

The closest result to the 75 ms client p99 target was the mixed workload, at 74.71 ms over QUIC and 74.67 ms over WebSockets. Clients completed 932,081 exchanges on the timed hosts and another 17,920 across the dedicated server restart.

The [stress guide](simulation-stress.md) describes the fixtures, sources and pass criteria. These measurements used an Intel Core i9-14900KF with 32 logical processors, Windows build 26200 and Rust 1.100.1 on 12 December 2026. All connections used loopback. The WebSocket clients spoke the authenticated browser protocol. Browser rendering, TLS proxies, GPU frame rates and internet latency are outside the measurements.

## Release build with 32 players

On the 1.0.1 branch build at `d935287`, 16 QUIC and 16 WebSocket clients shared each world. The seven hosts processed **2,572 ticks and 82,304 client exchanges**. No server tick exceeded 50 ms and no observer skipped an update. All clients finished receiving terrain patches by the first tick after each measurement window.

Times are milliseconds. Client latency includes the wait for the next 20 Hz update. Terrain p99 measures CPU time per terrain update during a separate replay of one observer's patches.

| Build | Local max | Server TPS | Server p99 | Server max | QUIC p99 | WebSocket p99 | Client max | Terrain p99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 0.10 | 19.99 | 0.37 | 0.38 | 64.35 | 64.16 | 66.28 | 0.33 |
| Burst | 14.52 | 20.01 | 14.07 | 16.29 | 66.58 | 66.61 | 71.92 | 0.62 |
| Chain | 11.12 | 20.00 | 12.97 | 14.16 | 65.74 | 65.70 | 70.46 | 0.43 |
| Clock | 13.31 | 20.00 | 15.33 | 17.05 | 72.48 | 72.54 | 77.19 | 1.07 |
| Harvest | 14.07 | 20.03 | 15.77 | 18.65 | 66.95 | 66.63 | 74.47 | 0.83 |
| Spawners | 12.46 | 20.01 | 10.20 | 12.51 | 66.86 | 66.98 | 69.07 | 0.21 |
| Mixed | 24.35 | 20.00 | 25.67 | 28.05 | 74.71 | 74.67 | 83.48 | 0.87 |

- **Burst and Chain** each detonated all 16,384 TNT blocks. Burst finished on tick 335 and Chain on tick 364. The burst took 256 ticks to process after the initial four-second fuse.
- **Machines and farms** completed 24,870 sticky piston extensions in Clock and lifted 1,468 melons in Harvest. Mixed processed 16,384 explosions and 128,913 piston extensions with 2,048 seeded zombies plus a natural cage spawn.
- **Dedicated restart** used the standalone server executable. The first process stopped with 16,088 TNT blocks left in the cascade. The second presented the same certificate, accepted the same 32 identities and finished with zero TNT remaining. Across both launches, 17,920 replies had a p99 of 66.10 ms and a maximum of 70.56 ms.
- **Native terrain** checked 2,023 final meshes and their lighting against fresh builds. During Mixed, up to 195 resident columns awaited a rebuild at once. The longest update on the replay thread took 5.46 ms. The longest wait for workers to finish after the recorded frames was 116 ms. Clients may miss intermediate machine states while columns are rebuilding.
- **Repeatability** was checked against an earlier full-scale run before the version update. All seven recordings of one observer's block changes, including delivery ticks, matched byte for byte. Each replay schedules worker threads independently, so the number of intermediate mesh uploads can differ.

### Repeated mixed builds

Three additional runs recreated the players and the world each time. Each processed 16,384 explosions and 128,913 piston extensions at 20 TPS. All 81,792 exchanges completed without a skipped update. Pooled client p99 ranged from 73.99 to 74.14 ms and the maximum server tick across the three runs was 33.73 ms. The original 32-player test came within 0.29 ms of the client p99 target on QUIC, leaving little margin for slower hardware or network latency.

### A full day of simulation

The sustained run used all 32 slots for native QUIC clients. Over 24,000 ticks at 20 TPS, the server processed 16,384 explosions and 3,123,318 piston extensions. The 2,048 seeded zombies shared the world with the machines. TNT ran in one series of waves. The clocks ran until the final 64 ticks.

- **Simulation** reached 21.73 ms at p99 and 33.52 ms maximum. Every measured server tick stayed within 50 ms.
- **Clients** completed 767,985 exchanges with a p99 of 70.21 ms and a maximum of 82.33 ms. Some observers skipped one update. None skipped more than one. All players were caught up on the first extra tick. Every final terrain overlay matched the reopened server save.
- **Memory** was sampled 39 times between 10 seconds and 19 minutes 34 seconds into the run. The working set ranged from 110 to 143 MiB. The last sample showed 141 MiB and a process peak of 158 MiB. All samples recorded 140 open handles. These figures cover the host, all clients and one stored duration per exchange. They cannot isolate server memory or establish longer-term behavior.

## Before and after with eight players

Both runs used scale 3, eight QUIC clients and the `desktop` profile. The baseline used an export of RustCraft 1.0 at `e371a59` with the benchmark driver, timers and read-only explosion counter added. The updated build used the code at `57f02a9`. Its logs record `10f8aca` from before a website-only rebase. All files outside `site/` matched after the rebase. Each run covered 2,148 server ticks. Misses count ticks over 50 ms. The maximums are in milliseconds.

| Build | Old tick max | New tick max | Old misses | New misses | Old client max | New client max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 0.91 | 0.39 | 0 | 0 | 64.33 | 63.45 |
| Burst | 3341.60 | 14.95 | 1 | 0 | 3388.05 | 65.98 |
| Chain | 125.67 | 16.62 | 27 | 0 | 327.85 | 66.47 |
| Clock | 20.25 | 19.59 | 0 | 0 | 69.23 | 73.80 |
| Harvest | 102.77 | 16.93 | 1 | 0 | 149.88 | 68.21 |
| Spawners | 8.75 | 9.70 | 0 | 0 | 65.95 | 67.43 |
| Mixed | 66.29 | 28.36 | 28 | 0 | 123.29 | 82.50 |

- **Missed tick deadlines fell from 57 to 0.** The old host processed all 9,216 synchronized explosions in one tick. The branch processed the same number in 144 ticks, at most 64 per dimension per tick. This changes burst timing, damage grouping and potentially crater shape.
- **Mixed held about 20 TPS in both runs.** One client skipped 71 updates on the original host. All eight clients received every measured tick on the branch.
- **Delivered block entries fell by 84.7%**, from 24,191,739 to 3,697,400 across the seven hosts. This measures cells in terrain patches, including initial delivery. It excludes headers, entities and other traffic.
- The Spawners tick maximum increased from 8.75 to 9.70 ms. Clock and Spawners also had slightly higher maximum client latency. These are single runs, and small differences can reflect scheduling noise.

### Persistent machinery and save compatibility

The one-minute clock runs with eight players each completed 124,416 piston extensions. The simulation and player checkpoint fell from 75,479,526 bytes to 2,309,405 bytes. Worst tick time went from 70.78 to 20.68 ms. Five ticks exceeded 50 ms on the original host and none did on the branch. Voxel terrain files are separate.

Two additional saves tested upgrades from the original simulation.

- With the clock **still running**, the new code loaded a 78,444,557-byte checkpoint at tick 1,200. It registered 10,368 new extensions after excluding 2,592 pistons already extended at load. After the clock stopped, all 3,456 pistons returned their payloads. The new checkpoint reopened at tick 1,350 and took 2,267,325 bytes.
- The original simulation saved **9,216 primed TNT** at tick 79. The branch fired 2,624 fuses, saved and reopened at tick 120, then completed all 9,216 explosions by tick 223. The final world reopened at tick 300.

## Smaller runs

The two-player scale 1 suite passed all 15 checks with one player on each transport. The scale 2 Mixed run used 16 WebSocket players, 4,096 explosions, 1,536 pistons and 1,024 seeded zombies. The slowest server tick took 25.56 ms. Neither configuration skipped a client update on the measured hosts.

## Reproduce the measurements

Run each command separately in PowerShell 7. The script saves JSON Lines reports under `target/stress`. Use `-RequireSmooth` to turn timing misses into failed tests. The [guide](simulation-stress.md) explains what each route measures.

```powershell
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -WebClients 16 -Profile release -ReplayTerrain
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -WebClients 16 -Profile release -Scenario Mixed -Repeat 3
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -Profile release -Scenario Mixed -Ticks 24000
./scripts/stress-server.ps1 -Scale 3 -Clients 8 -Scenario Server
./scripts/stress-server.ps1 -Scale 3 -Clients 8 -Scenario Clock -Ticks 1200
./scripts/stress-server.ps1 -Scale 3 -Scenario Local
./scripts/stress-server.ps1 -Scale 2 -Clients 16 -WebClients 16 -Scenario Mixed
./scripts/stress-server.ps1 -Scale 1 -Clients 2 -WebClients 1
```
