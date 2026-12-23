# Stress testing simulation and multiplayer

[Source keys and direct links](../roadmap/citations.md)

The configured maximum of 1,024 follows the directory registration limit.
Each observer receives up to 32 nearby players, chosen by distance with
stable identity ordering. Every admitted player still runs in the same
simulation. The harness checks all sessions and reopens the checkpoint
to verify every player was saved.

Size a host using the actual world, machine, and network. Increase the
client count in stages. Compare server ticks against 50 ms and check the
QUIC and WebSocket exchange percentiles separately. A successful join
alone does not demonstrate that a host can sustain that load. The mixed
fixture concentrates players near the same machinery. Widely scattered
players can require more resident terrain and simulation work.

See the [measured results](simulation-stress-results.md) for the 32-player release run, the comparison with the original server and the behavior of large saves.

### Measure a cold start

Start with unloaded terrain and record ticks 1, 40 and 80 separately.
Movement can generate terrain under each player on the first tick.
Every 40 ticks the overworld samples nearby surfaces for weather, which
can load more columns even on a clear day. Keep the seed, generator,
player positions, time of day and CPU limits fixed between runs.

Native movement and weather can prepare terrain in parallel when at least
eight distinct columns are missing in one dimension. The caller shares
the batch with temporary helpers. The total thread count for that batch
is bounded by Rust's estimate of available parallelism and one thread per
four missing columns. Single-player reads and WebAssembly stay on the
calling thread. The simulation still installs each column on first use,
replays current edits and applies weather in player order.

When testing a container, record both CPU affinity and quota. Compare
elapsed time with process CPU time. A shorter burst can use the same
amount of CPU time across more cores. Check steady play separately from
startup and compare results with the same number of transport workers.

### Exercise the desktop invitation listener

Use this separate loopback check for **Pause → Invite to LAN**. It uses
the desktop slot adapter and an owner with real QUIC guests. Choose
34–1,024 total players including the owner (default 128). Allow a socket
per guest and start small on machines with a low open-file limit.

```sh
RUSTCRAFT_STRESS_PLAYERS=128 cargo test --locked --profile desktop -p rustcraft-net --test sharing_scale -- --ignored --nocapture
```

The test prepares separate player profiles and uses the invitation
fingerprint so client key and trust-file writes do not block the shared
network runtime. It ramps up guests in batches of 32, then times 200
ticks at full occupancy.
It checks ordered replies, the visible roster, guest identities across
closing and a guest-record round trip. The snapshot time covers copying
guest records only. Clients are idle at spawn. Run the dedicated workloads
below for edits and WebSocket clients. Physical network latency, rendering
and the desktop save writer need separate measurements.

### Check responsiveness with 64 players

Run a busy mixed world with 32 QUIC and 32 WebSocket clients. This test
uses the dedicated server’s two Tokio workers for both the host and all
loopback clients. The standard suite below uses four workers. Record the
worker count alongside the results, since client terrain processing also
competes for CPU time here.

```sh
RUSTCRAFT_STRESS_CLIENTS=64 RUSTCRAFT_STRESS_WEB_CLIENTS=32 \
RUSTCRAFT_STRESS_SCALE=3 RUSTCRAFT_STRESS_STRICT=1 \
cargo test --locked --release -p rustcraft-net --lib realm::stress::server_mixed_two_workers -- --ignored --exact --nocapture
```

Use scale 1 for a lighter workload. Run several times on an idle machine
and check the exchange times for each transport. The test includes initial
terrain delivery and autosaves. Measure internet latency separately.

The `STRESS` record separates `wake_delay` (time from the timer deadline
to the start of the tick) from `tick` (time from requesting the world
lock through simulation and autosave scheduling). `checkpoint_capture`
measures the part of a saving tick spent copying world state under the
lock. It excludes background writes and is null when no checkpoint was
taken. All three measurements exclude the final terrain drain.

### Dedicated and in-process server workloads

From a source checkout, run the full suite with PowerShell 7. It uses temporary worlds, fresh player identities and loopback ports for QUIC and optional WebSockets. It does not accept a remote target or open an existing save.

```powershell
./scripts/stress-server.ps1 -Scale 3 -Clients 32 | Format-Table -Property * -AutoSize
```

Allow about three minutes after compilation for a full scale 3 run. The script prints a table and saves one JSON object per measurement in `target/stress/*.jsonl`. It records the Git revision, dirty flag, OS, profile, run number, seed, scale and player count. Use the same profile, player count, transport mix and hardware for comparisons. Run one suite at a time.

This example configures 32 slots and fills them with 16 QUIC and 16 WebSocket sessions. It runs the largest builds and replays their terrain updates through the native client. Allow about six minutes after compilation.

```powershell
./scripts/stress-server.ps1 -Scale 4 -Clients 32 -WebClients 16 -Profile release -ReplayTerrain | Format-Table -Property * -AutoSize
```

| Option | What it selects |
| --- | --- |
| `-Scenario All` | Default. Seven unpaced local simulations, seven real-time hosts and one dedicated server restart. |
| `-Scenario Local` or `Server` | Run just the seven local simulations or the seven hosts. Individual build names below select one host. |
| `-Scenario Dedicated` | Build and launch the actual `rustcraft-server` binary twice with a live TNT cascade between launches. |
| `-Scale 1` through `4` | Default 1. Multiply TNT and piston counts by the square of the scale. Multiply the seeded crowd by the scale. At scale 4, pistons move payloads up to the edge of an observer's eight-chunk view. |
| `-Clients 2` through `1024` | Default 8, matching the dedicated server default. Each client authenticates with a different player key. |
| `-WebClients 4` | Assign this many of the total players to the browser WebSocket protocol. Accepts zero through the value of `-Clients`. Remaining players use QUIC. The default is all QUIC. |
| `-Ticks 1200` | Extend each selected simulation to at least 1,200 ticks. The normal duration is scenario-specific. Clocks run until the last 64 ticks. The TNT and crop fixtures each run one finite workload. |
| `-Repeat 3` | Start three independent runs. Each recreates the world and all profiles. |
| `-Profile release` | Use release optimization for tests and the standalone binary. The default is the workspace's optimized `desktop` profile. |
| `-ReplayTerrain` | Record one client's block updates per host and replay them through the native terrain workers. Adds roughly the duration of the real-time hosts plus compilation. Requires the native build dependencies. |
| `-RecordTicks` | Write four SHA-256 digests per local tick and fail if a repeat differs. Select `Local` or `All`. |
| `-RequireSmooth` | Fail on a timing miss as well as on a functional failure. Leave off on noisy shared runners. |

To compare simulation results across two launches, record the local fixtures twice.

```powershell
./scripts/stress-server.ps1 -Scenario Local -Scale 4 -Profile release -RecordTicks -Repeat 2
```

Each run writes a new `*.runN.sha256` file beside the measurements. Compare the files line by line to find the first difference. A row starts with the scenario and tick, followed by digests of the following data.

1. Serialized machine state, including pending events
2. Serialized entities
3. Changed cell coordinates and state IDs, device sounds at three fixed positions and the result of resolving a push at the player's feet
4. Saved terrain on tick 1, every 32nd tick and the last tick of the scenario. Other rows use the digest of zero bytes.

Use the same scale, tick count, toolchain and platform for comparisons. A format change can alter the bytes even if play looks the same. Recording runs after each timed step and can perturb the next one. Leave it off for performance measurements.

For a sustained test of the moving machines, run the following.

```powershell
./scripts/stress-server.ps1 -Scenario Clock -Clients 32 -Scale 3 -Ticks 1200 -Repeat 3
```

To test a full day of simulation, run Mixed for 24,000 ticks. TNT fires in one series of waves. The piston loops keep running until the last 64 ticks, with the crowd in the chambers below. At 20 TPS this takes about 20 minutes.

```powershell
./scripts/stress-server.ps1 -Scenario Mixed -Scale 4 -Clients 32 -Profile release -Ticks 24000
```

To check how the native terrain workers handle a shorter mixed run, use the following.

```powershell
./scripts/stress-server.ps1 -Scenario Mixed -Scale 3 -Clients 32 -ReplayTerrain | Format-Table -Property * -AutoSize
```

Cargo alone can run the same tests. In Bash, the following command selects the combined workload. Use the filter `realm::stress::` for the full suite or `realm::stress::server_` for the seven hosts.

```sh
RUSTCRAFT_STRESS_SCALE=3 RUSTCRAFT_STRESS_CLIENTS=32 \
  cargo test --locked --profile desktop -p rustcraft-net --lib realm::stress::server_mixed -- --ignored --nocapture --test-threads=1
```

The other variables are `RUSTCRAFT_STRESS_WEB_CLIENTS` for the count using WebSockets, `RUSTCRAFT_STRESS_TICKS` for minimum duration, `RUSTCRAFT_STRESS_STRICT=1` for timing failures and `RUSTCRAFT_STRESS_PROFILE` for the standalone binary. Match the last variable to the Cargo profile when running the standalone test directly. The tests print a `STRESS` JSON line per measurement. Always check the exit status. A partial report can help diagnose a failed run.

## What runs

The [Meterstick benchmark](https://atlarge-research.com/pdfs/2023-jeickhoff-Meterstick-ICPE2023.pdf#page=5) used a 16 × 16 × 14 TNT stack, automated resource farms and complex machines to study voxel game performance. RustCraft uses its own circuits, crops and creature behavior. The suite separates a synchronized burst from a chain reaction to show how much work lands on a single tick. Seed 9472, Creative observers and disabled structure generation keep runs comparable.

| Scenario | Scale 1 / 2 / 3 / 4 | Work and correctness checks |
| --- | --- | --- |
| Control | One observation platform | Same connections, jumping and aim changes without a machine. |
| Burst | 1,024 / 4,096 / 9,216 / 16,384 TNT | Prime a square over two layers of dirt with all fuses due on tick 80. Count every explosion and confirm terrain damage. |
| Chain | 1,024 / 4,096 / 9,216 / 16,384 TNT | Ignite one block inside four layers of TNT. The remaining explosions must come from chained fuses. |
| Clock | 384 / 1,536 / 3,456 / 6,144 sticky pistons | Each button starts a loop of four delayed repeaters driving twelve pistons through dust. Every piston must push stone repeatedly and pull it back after the loop is cut. Some pushes cross column boundaries. [Redstone update costs · `wiki:Tutorial%3ARedstone_tips`](../roadmap/citations.md) |
| Harvest | 384 / 1,536 / 3,456 / 6,144 mature stems and upward pistons | Preload one melon per four pistons, record the occupied positions and deliver a delayed pulse. This keeps the load fixed while stem growth follows the field conditions. Each fruit must leave one stack of three to seven slices above its piston. There is no hopper or automatic item collection in this fixture. [Piston harvesting designs · `wiki:Tutorial%3APumpkin_and_Melon_farming`](../roadmap/citations.md) |
| Spawners | 192 cages and 512 / 1,024 / 1,536 / 2,048 additional zombies | Three enclosed underground floors. Verify one natural cage activation before adding a dense crowd above the natural cap. Clients must see moving creatures and reach the 512-entity view limit. [Stacked mob farms · `wiki:Tutorial%3AMob_farm`](../roadmap/citations.md) |
| Mixed | Same TNT, sticky pistons and crowd together | Stagger fuse deadlines in waves of 100 every four ticks, inspired by [MC-276136](https://mojira.dev/MC-276136). Separate heights keep the explosions from destroying the clocks and crowd. |

## Reading the measurements

- **Local** measures `Life::tick_players` and change collection for one stationary player without pacing. It isolates the shared world simulation. Use the [native performance routes](performance.md) to measure rendering.
- **Server** runs the production `RunningHost` loop and concurrent clients in one test process. WebSocket sessions use the browser challenge, signature, input and reply formats. They run headlessly without JavaScript, WebAssembly rendering or a TLS proxy. The timer starts before the host takes the simulation lock and ends after the tick and any checkpoint capture. The background write, per-connection frame delivery and test assertions are outside that timer. TPS uses elapsed time between tick starts. Fixture construction and authentication are outside the measurement window.
- **Client exchange** measures a request through decoding the authoritative reply. It includes the wait for the next 20 Hz tick. Even a healthy server can take slightly over 50 ms to reply. The table pools exchanges across clients and shows the highest number of skipped server ticks for any one client. JSON also breaks down latency by transport under `exchange.quic` and `exchange.websocket`. Patch cells count transmitted block entries, independent of packet framing.
- **Dedicated** stops the executable shortly after the initiating explosion, checks for remaining TNT, restarts it and rejoins with the same identities. Each transport reconnects with its original player keys. The saved server certificate must match. Both processes must exit successfully. This report includes client times and remaining TNT counts. The standalone executable carries no test instrumentation.
- **Terrain** starts with an empty client view. It replays one observer's captured patches at their original server ticks, with three terrain updates per tick. The step time includes applying edits, invalidating neighbors and hashing returned vertices and lighting. The test bounds worker jobs and residency and compares the final 289 meshes and their lighting with fresh builds. It measures CPU work without a GPU. Recordings live alongside the report in a `.jsonl.runN` directory. Set `RUSTCRAFT_STRESS_TRACES` to its absolute path to replay it again with `cargo test --locked --profile desktop -p rustcraft-native streaming::replay::recorded_patches -- --ignored --nocapture`.

In the table, `StepP99ms` and `StepMaxMs` refer to simulation ticks or, on a Terrain row, terrain updates. The Clients column counts all connections, including the subset shown under Web. A zero in the Clients column means that route runs offline. `DrainTicks` counts additional ticks after the timed window until the last observer gets a frame with no more terrain patches. The best value is one. The JSON includes timing percentiles, skipped updates and patch counts. Its `checkpoint_bytes` field measures the saved simulation and player state in `level.rcnet`. Terrain files are separate.

Every network run checks monotonic ticks, echoed aim, player movement, peer presence and finite positions. Clients merge the patches into independent voxel worlds. Once changes settle, every edited column must match the reopened server checkpoint. Crash, timeout, incomplete work, invalid state or divergence fails the test. Short tests for overload behavior, persistence and replication also run with the normal workspace tests.

The optional smoothness target requires every measured simulation tick to fit in **50 ms**, at least **19.5 TPS** on the paced host and client exchanges at **75 ms p99** or better with a **150 ms maximum**. The client thresholds apply to each transport and the pooled sample. All clients must finish receiving terrain patches within **five extra ticks** of the timed host run. Terrain updates target **16.67 ms p99** and **50 ms maximum**. Each route applies the thresholds it can measure. These are engineering goals for loopback. GPU frame rates and WAN latency require separate measurements.

## Behavior under overload

- Up to 64 due TNT fuses fire per tick in each simulated dimension, in deadline and insertion order. Extra fuses stay in the saveable queue. A chain delay starts when its parent actually detonates. A synchronized burst of 9,216 blocks takes 144 ticks to process. The 16,384-block test takes 256 ticks, or 12.8 seconds at 20 TPS. This trades simultaneity for responsiveness. The detonation tick contributes to the random seed, so deferring blasts can change crater shapes and the timing of damage.
- A single explosion reuses block reads until it changes terrain. Sunlit fields avoid a full lighting solve when the direct sky already provides maximum light.
- Repeated environmental wakeups keep the earliest outstanding visit to a cell. This bounds the queue for a fixed-size machine even when the clock outpaces the environment update budget.
- The host checks up to two dense columns per frame. If it has examined fewer than 4,096 edits, it can continue up to twelve columns. A frame examines at most 131,072 cells, so two full-height Tall columns need separate replies. When there is a backlog, one slot prioritizes nearby changes if another full column can fit. The remaining slots favor unseen columns and old revisions. The host remembers up to 1 MiB of sparse edits per connection and sends differences over the ordered stream. Uncached columns fall back to full overlays. Clients can miss intermediate machine states while the server is busy, but must converge after the machine stops.
