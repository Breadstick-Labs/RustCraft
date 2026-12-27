# Invite someone into a running solo world

Desktop and browser worlds start as private, in-process sessions. They
work offline. A desktop owner can admit guests to a running world
without closing the save, restarting the clock or moving anyone to a
different server. Browser players can [join a server](server.md#join-from-the-browser)
but cannot host.

1. Open the world and play privately. No listener is active.
2. Choose **Pause → Invite to LAN**. Check the suggested private address.
   Use **Advanced network settings** to switch interfaces or change ports.
   **No code** lets anyone who can reach the game join. On a shared network,
   select **Require join code**. Choose **Start sharing**. Hardcore worlds stay private.
3. Desktop guests can use **Join game → Find LAN games** for open games.
   If the game is private or missing from the list, share the address and any
   required code privately for **Direct connect**. If the host changed, compare
   the **Host check** on both screens before joining. Time keeps advancing
   while menus are open. For browser guests, start from **Host game** instead.
4. Choose **Stop sharing** to disconnect guests and return to private
   pause. Each private invitation uses a fresh code.
   **Generate new code** revokes the old one. Use **Kick** to disconnect
   an existing guest or **Ban** to block that identity from returning.

The first invitation creates a verified **before sharing** copy in the
same folder. Keep it if you need to use an older build. The original
world now uses a guest-aware save even when closed to visitors. It
always reopens privately. `RUSTCRAFT_DISABLE_SHARE_UPGRADES=1` prevents
new upgrades while keeping upgraded worlds readable.

## Where gameplay runs

Every session uses [Simulation::drive](../multiplayer/src/realm/simulation.rs).
A 50 ms tick orders input, three movement substeps, player actions, world
updates, sleep and dimension transfers. The authority applies effort and
inventory changes once. Renderers can predict movement on a copy and
display effects from the committed tick. They never advance gameplay.

| Entry | Clock and access | Persistence |
| --- | --- | --- |
| Desktop private | The local owner advances the simulation. No sockets, certificates or discovery. Pause and loss of focus suspend input and freeze time. | The open slot keeps its lock, owner and parked dimensions. |
| Desktop sharing | The same owner and clock continue. QUIC guests join on the selected interface. Menus send neutral owner input. | The same writer stores guest records by authenticated key, including offline guests and bans. |
| Browser private | The page runs the portable tick. Suspending the tab clears controls and discards the time away. | [IndexedDB](../native/src/web/worlds.rs) commits the record and terrain together. |
| Host Game | A [local owner](../multiplayer/src/host/session.rs) with operator privileges exchanges inputs and frames with RunningHost in process. Leaving ends the server. | The [server checkpoint](../multiplayer/src/realm/checkpoint.rs) and lock belong to a separate server folder. |
| Dedicated | RunningHost keeps ticking independently of player menus and disconnections. The server admits native, browser and agent connections according to its configuration. | The server folder stays open until shutdown. Use the [server backup and restore tools](server.md). |

[SlotState](../multiplayer/src/realm/embedded.rs) lends the active and
parked layers to the simulation for each tick. The same data returns to
the renderer and save writer. Local draws accumulate at most 100 ms per
update, so a stall can trigger at most two ticks. Releasing input on
pause clears queued actions while preserving aim and the selected slot.

On desktop and in the browser, the local owner samples movement as each
of the three 60 Hz steps begins. Once a frame has shown part of a step,
a new direction or release applies to the next step. The camera follows
the same path the server will commit, including turns within a tick.
Actions retain their original aim and execute once on the 20 Hz clock.
A draw can already show the first mining crack, a personal pack opening
or a simple cube. The owner strips speculative terrain before the next tick.
All participants step against the same committed world. A successful cube
stays visible over the old mesh until its replacement reaches the renderer.

The first share checks the backup before opening admission. If the
interface disappears or a save fails, sharing closes. Check the error
and retry from pause. The host certificate stays outside the portable
save. Keep the guest's local player key to preserve their identity across
renames and reconnects. Never publish an invitation or private key.

Host Game and remote players render received frames. Their HUD, lighting,
inventory views and camera interpolation use that data. The client can
preview movement and simple placements before the host responds. Only a
simulated input and a matching placement result can confirm the edit.
[Prediction and recovery](multiplayer-interactions.md) describes the data
each step uses and how a new session resets it. A remote menu cannot pause
the server. Native QUIC and browser WebSocket clients must
match the [wire revision](../multiplayer/src/wire.rs) and
[registry fingerprint](../survival/src/registry.rs). LAN discovery filters
incompatible games. Direct joins report a mismatch before creating a player.
The registry fingerprint identifies game definitions and is separate from
the host certificate fingerprint.
The per-view limit of 32 visible peers is separate from the server's
configurable capacity of up to 1,024 players.

## Regression checks

Run `cargo test --locked --profile desktop --workspace --features rustcraft-native/item-studio`
for the clock, action, guest, persistence and server suites. The
[owner test](../multiplayer/tests/owner.rs) compares a crafting sequence
across a loaded slot, live sharing, Host Game and a network client, then
restores a server backup. The [interaction tests](../multiplayer/src/realm/effort_tests.rs)
switch sharing during open station, sleep and cart scenarios.

### Build and test the production browser player

Use the wasm-bindgen CLI matching Cargo.lock, the wasm32-unknown-unknown
target, the site's Node dependencies and Playwright Chromium. Build the
server first so the real remote join scenario runs. Set the portal
fixture path for both commands.

```sh
cargo build --locked --profile desktop -p rustcraft-net --bin rustcraft-server
bash scripts/build-web.sh
export RUSTCRAFT_TEST_PORTAL="$PWD/target/portal.json"
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native browser_portal_fixture -- --ignored
(cd site && npm run build && npm test && npm run test:browser -- game.spec.js)
```

Use `RUSTCRAFT_TEST_WSS_CERT` and `RUSTCRAFT_TEST_WSS_KEY` for a local TLS
server. For a disposable self-signed certificate, set
`RUSTCRAFT_TEST_WSS_PIN=1` to trust only its key in the test browser.

### Replay a loaded slot in Chromium

Build the test example separately so the production browser player never
exports a test interface. The [movement regression](../native/tests/owner_motion.rs)
checks quick reversals, releases and turns during Creative flight at
30, 60, 90, 120, 144 and 240 Hz on both builds. Compare 360 ticks of play across Survival,
Creative and Hardcore at 30, 60 and 144 Hz. Another 24 ticks cover a
fatal burn, a single inventory drop and a respawn request during a long
frame. Only Survival allows the respawn. Run from the repository root
with the project's wasm-bindgen CLI and Playwright installed.

```sh
mkdir -p target/slot-trace
cargo run --locked --profile desktop -p rustcraft-native --example slot_trace > target/slot-trace/native.json
cargo build --locked --release --target wasm32-unknown-unknown -p rustcraft-native --example slot_trace
wasm-bindgen target/wasm32-unknown-unknown/release/examples/slot_trace.wasm --target web --out-dir target/slot-trace --no-typescript
(cd site && RUSTCRAFT_TEST_TRACE="$PWD/../target/slot-trace" npm run test:browser -- slot-trace.spec.js)
```
