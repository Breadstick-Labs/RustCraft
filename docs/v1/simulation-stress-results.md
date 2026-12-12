# Simulation and multiplayer stress results

**All 22 scale 4 release measurements passed.** Seven local simulations, seven full-capacity hosts, seven native terrain replays and a dedicated server restart completed without crashes, disconnects during play or mismatched final terrain. The mixed workload came closest to the 75 ms client target, with p99 at 74.23 ms.

[The stress guide](simulation-stress.md) explains the original builds, sources and pass criteria. These runs used an Intel Core i9-14900KF with 32 logical processors, Windows build 26200 and Rust 1.100.1 on 12 December 2026. Clients used individual identities on the same computer over loopback QUIC. These timings describe this machine. Testing real Internet latency and GPU performance requires separate measurements.

## Release build with 32 players

At `52e5d73`, the seven hosts processed **2,572 ticks and 82,304 client exchanges**. No simulation tick exceeded 50 ms and no client skipped an update. All clients finished receiving terrain patches on the first extra tick after the measurement window.

All times are milliseconds. Client times include waiting for the next 20 Hz update. Terrain p99 measures CPU work per step in a separate replay of one client's patches.

| Build | Local max | Server TPS | Server p99 | Server max | Client p99 | Client max | Terrain p99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 0.13 | 20.01 | 0.58 | 0.76 | 63.92 | 66.79 | 0.22 |
| Burst | 8.79 | 20.01 | 15.21 | 19.39 | 68.32 | 71.69 | 0.73 |
| Chain | 13.14 | 19.99 | 13.34 | 15.60 | 65.00 | 72.56 | 0.68 |
| Clock | 13.11 | 19.99 | 16.47 | 17.52 | 71.19 | 74.40 | 1.05 |
| Harvest | 14.23 | 20.01 | 16.59 | 17.32 | 68.53 | 76.83 | 0.78 |
| Spawners | 11.71 | 20.00 | 9.95 | 17.19 | 67.10 | 69.17 | 0.27 |
| Mixed | 25.24 | 20.01 | 26.12 | 29.67 | 74.23 | 86.56 | 0.88 |

- **TNT** consumed all 16,384 fuses in both cases. Burst finished on tick 335 and Chain on tick 364. A synchronized burst of this size takes 256 ticks to process after the initial four-second fuse.
- **Machines and farms** completed 24,870 sticky piston extensions in Clock and lifted 1,468 melons in Harvest. Mixed processed 16,384 explosions and 128,913 piston extensions with 2,048 seeded zombies plus a natural cage spawn.
- **Dedicated restart** used the standalone server executable. The first process stopped with 16,088 TNT blocks left in the cascade. The second presented the same certificate, accepted the same 32 identities and finished with zero TNT remaining. Across both launches, 17,920 exchanges had a p99 of 69.03 ms and a maximum of 71.60 ms.
- **Native terrain** verified 2,023 final meshes and their lighting against fresh builds. During Mixed, up to 194 resident columns awaited a rebuild at once. The longest wait for workers to finish after the recorded frames was 116 ms. Intermediate machine states can still be missed while columns are being rebuilt.

### What the server timer missed

At scale 4, the earlier four-column limit allowed smooth server ticks while both Clock and Mixed needed **31 extra ticks** to deliver the remaining terrain. With room for more sparse changes, each reported a frame with no remaining patches on the **first extra tick**. The cost is more traffic while machines move. Clock sent 4,530,240 block entries across all 32 clients, up from 2,316,544. The server still limits dense frames to four full columns.

### Two minutes of continuous machinery

A separate `desktop` run extended Mixed to 2,400 ticks with 32 players. The TNT ran once, while machines and creatures kept moving. It completed 344,688 piston extensions at 20 TPS. The worst server tick was 33.80 ms. Client exchanges reached 72.52 ms at p99 and 87.76 ms maximum. Some clients skipped one update. No client skipped more than one, and every copy of the world converged.

The combined test process included the server and all clients. Five working-set samples from seconds 16 to 115 ranged from 111 to 116 MiB. The highest process peak reported at those samples was 140 MiB. These measurements cover a short session and cannot establish long-term memory behavior.

## Before and after with eight players

Both runs used the same scale 3 fixtures and `desktop` profile. The baseline was an isolated export of `f13a3d8` with only the benchmark driver, timers and read-only explosion counter added. The branch run used `40f70a7`. Each covered 2,148 server ticks. Misses count server ticks over 50 ms. Maximums are in milliseconds.

| Build | Old tick max | New tick max | Old misses | New misses | Old client max | New client max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control | 0.29 | 1.11 | 0 | 0 | 63.81 | 64.90 |
| Burst | 3837.03 | 17.35 | 1 | 0 | 3883.74 | 73.02 |
| Chain | 136.23 | 17.95 | 27 | 0 | 347.82 | 69.92 |
| Clock | 23.23 | 19.61 | 0 | 0 | 76.12 | 74.30 |
| Harvest | 159.38 | 17.41 | 1 | 0 | 205.60 | 64.94 |
| Spawners | 7.35 | 9.22 | 0 | 0 | 65.53 | 69.46 |
| Mixed | 106.16 | 26.08 | 54 | 0 | 146.78 | 80.57 |

- **The server missed 83 deadlines on the baseline and none on the branch.** The original host processed all 9,216 synchronized explosions on one tick. The branch fired up to 64 per tick and completed all 9,216. This changes burst timing, damage grouping and potentially crater shape.
- **Block entries delivered fell by 84.7%**, from 24,196,524 to 3,697,400 across the seven hosts. This counts cells in terrain patches, including initial delivery. It excludes packet headers, entities and other traffic.
- **Control and Spawners had higher maxima** in the branch run, both below 10 ms. These are single runs. Small differences can reflect scheduling noise.

### Persistent machinery

The one-minute, eight-player clock run completed 124,416 piston extensions in both builds. The simulation and player checkpoint fell from 75,479,442 bytes to 2,309,411 bytes. Worst tick time fell from 83.82 ms to 23.00 ms. Seven ticks exceeded 50 ms on the original host and none did on the branch. The voxel terrain files are separate.

For a compatibility check, the old host also saved the machine **while it was still running**. The new code loaded the 78,444,491-byte checkpoint at tick 1,200, registered 10,368 new extensions after excluding 2,592 pistons already extended at load, stopped the clocks, and reopened a 2,267,259-byte checkpoint at tick 1,350. Every sticky piston had returned its payload.

## Smaller runs

The two-player scale 1 run passed all 15 checks, including the dedicated restart. At scale 2, Mixed ran with 16 players, 4,096 explosions, 1,536 pistons and 1,024 seeded zombies. The slowest server tick took 23.59 ms. Neither run skipped a client update on the measured hosts.

## Reproduce the measurements

Run each command separately in PowerShell 7 from the worktree root. The script saves JSON Lines reports under `target/stress`. Use `-RequireSmooth` to turn timing misses into failed tests. The [guide](simulation-stress.md) describes the hardware-dependent thresholds and the shorter single-case commands.

```powershell
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -Profile release -ReplayTerrain
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -Scenario Mixed -Ticks 2400
./scripts/stress-server.ps1 -Scale 3 -Clients 8 -Scenario Server
./scripts/stress-server.ps1 -Scale 3 -Clients 8 -Scenario Clock -Ticks 1200
./scripts/stress-server.ps1 -Scale 2 -Clients 16 -Scenario Mixed
./scripts/stress-server.ps1 -Scale 1 -Clients 2
```
