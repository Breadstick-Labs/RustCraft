# Invite someone into a running solo world

**Desktop preview.** You can start sharing from an ordinary paused
world. Confirming the invitation enables the integrated server for that
session. To use it from the start of every session, select **Settings
→ Folders → Integrated server (preview)** and choose **Done**. The
desktop environment variable `RUSTCRAFT_INTEGRATED_SERVER=1` also enables
that preference. Set it to `0` to force the old driver and hide invitations.
The browser reads the variable at build time and cannot host.

1. Open the world and play privately. No listener is active.
2. Choose **Pause → Invite to LAN**, enter this computer’s private IPv4
   address, and confirm the UDP port and player limit including yourself.
   Choose **Start sharing**. Hardcore worlds stay private.
3. Send your friend the address, code and fingerprint privately. They
   can use **Join game**. Time keeps advancing while menus are open.
4. Choose **Stop sharing** to disconnect guests and return to private
   pause. Resume in the same world. Each invitation uses a fresh code.

The first invitation creates a verified **before sharing** copy in the
same folder. Keep it if you need to use an older build. The original
world now uses a guest-aware save even when closed to visitors. It
always reopens privately. `RUSTCRAFT_DISABLE_SHARE_UPGRADES=1` prevents
new upgrades while keeping upgraded worlds readable.

## Which code runs in the preview

* [Simulation::drive](../multiplayer/src/realm/simulation.rs) orders
  physics, commands, world updates and transfers. A private owner lends
  the loaded layers through [SlotState](../multiplayer/src/realm/embedded.rs).
  Pausing suspends controls. With the menu open only a shared world keeps
  ticking. A suspended browser discards elapsed time on return.
* Desktop invitations attach QUIC guests to that same slot. No new world
  opens. Stopping sharing revokes the listener and settles departures.
  The original slot writer owns the private backup and upgraded guest data.
* Host Game retains its separate server folder, operator key and network
  listeners. The owner uses the [local handle](../multiplayer/src/host/session.rs)
  and the same input and frame transaction as a remote client. Quitting
  ends this server. A dedicated server stays alive when a player leaves.
* Remote play uses interpolation, inventory views and lighting from
  received frames. The `online.playing` branches in the HUD, view and
  animation code select the source of that data. The play loop also
  distinguishes a remote chat or pause from a local pause. Keep the
  original solo and Host Game entry points during validation. Check
  display latency and a physical two-machine LAN before retiring them.

### Replay a loaded slot in Chromium

Build the test example separately so the production browser player never
exports a test interface. Run from the repository root with the project's
wasm-bindgen CLI and Playwright installed.

```sh
mkdir -p target/slot-trace
cargo run --locked --profile desktop -p rustcraft-native --example slot_trace > target/slot-trace/native.json
cargo build --locked --target wasm32-unknown-unknown -p rustcraft-native --example slot_trace
wasm-bindgen target/wasm32-unknown-unknown/debug/examples/slot_trace.wasm --target web --out-dir target/slot-trace --no-typescript
(cd site && RUSTCRAFT_TEST_TRACE="$PWD/../target/slot-trace" npm run test:browser -- slot-trace.spec.js)
```

## Original paths and rollback behavior

| Entry | Who advances the world | Who saves it |
| --- | --- | --- |
| Solo, desktop or browser | [Desktop::play](../native/src/game_app/play.rs) accumulates up to 100 ms of frame time per update, runs movement at 60 Hz and calls [advance_survival](../native/src/game_app/living.rs) every third step. | [Session](../native/src/game_app/session.rs) snapshots a [Slot](../native/src/slots.rs) or a [browser record](../native/src/web/worlds.rs). The client holds the active dimension and parks the others. |
| Desktop Host Game | [Route::Host](../native/src/online.rs) starts a RunningHost, grants the local key operator privileges and connects an ordinary QUIC client. Leaving shuts down the host. | A separate [realm checkpoint](../multiplayer/src/realm/checkpoint.rs) stores players by identity and the world layers together. The optional browser listener is loopback. |
| Dedicated | [rustcraft-server](../multiplayer/src/bin/server.rs) configures access, rules, optional web transport and console. The same [RunningHost](../multiplayer/src/host.rs) drives [Realm::step](../multiplayer/src/realm.rs) every 50 ms. It can outlive every client. | The realm writes an inactive terrain generation, then publishes `level.rcnet`. The host requests a save every 100 ticks, on command and at shutdown. |

Both original paths call survival code. The order of input, movement, actions,
travel and feedback still lives in two places. For example, a tap can span
one of the solo physics steps while the host applies [one sampled input to
three steps](../multiplayer/src/movement.rs). Starting Host Game with a terrain
import would lose the running session, inventory ownership and pending actions.

## Put the rules behind one tick

Extract the simulation portion of Realm into a portable module of
`rustcraft-net`, which both clients already depend on. Keep the [native-only
modules](../multiplayer/src/lib.rs) responsible for files, sockets, identity
and Tokio. Keep terrain and survival rules in their existing crates. Make the
following boundaries testable before changing either menu.

1. **The simulation owns all mutable game state.** Give it the world layers,
   life, players, explorers, rules, tick number and ordered input buffers.
   Pass in a clock budget and commands. Run movement and effort, carts, world
   and avatar ticks, validated interactions, sleep, station cleanup and
   dimension transfers in one defined order. Step each occupied layer once.
   Commit transfers after all layers so a traveler cannot act twice. Resolve
   competing pickups and edits in stable participant order. Return changed
   chunks, player views and action receipts tagged with tick and dimension.
2. **Local play uses an in-process connection.** Start an owner seat with
   the loaded player and explorer. Route even local inventory, Creative,
   teleport and rule changes through validated commands. Never accept client
   positions, claimed drops or unchecked edits. Use bounded typed queues for
   input and receipts, with no serialization, socket, certificate, host task
   or discovery in private play. Sample the latest held controls and retain
   ordered action edges with their original aim and slot. Reuse
   [InputBuffer](../multiplayer/src/wire.rs), including its 64-edge limit and
   cancellation on overflow. Preserve brief press and release edges through
   the next tick. Measure the result against solo taps. Treat any need for
   finer remote timing as a separate protocol change.
3. **Presentation reads a view.** Share immutable chunk snapshots locally,
   reuse the [network view](../native/src/game_app/network.rs) for peers and
   interpolate a predicted camera at display rate. Keep prediction on a copy.
   Only the authority charges stamina, consumes inventory or emits pickups.
   Give each edge a local sequence and retire it on acknowledgement. Deduplicate
   effects across repeated views. Coalesce only replaceable views. A lagging
   consumer needs a fresh baseline and an event cursor before resuming.
4. **One driver owns the clock.** In private play, the local driver freezes on
   pause or focus loss and clears held input. When sharing, a native driver
   keeps ticking behind menus, sends neutral owner input and bounds catch-up
   after a stall. Show **World running**. Swap clock policy at a tick boundary,
   retaining the accumulator once and discarding time spent paused. Keep disk
   writes and slow peers off the tick path. The dedicated driver keeps its
   current lifetime and missed-tick policy.

## Open and close a LAN invitation

Assign each sharing attempt an increasing generation. Accept a callback or
queued command only for its active generation and live connection. This
prevents a slow handshake from a previous invitation joining the next one.

| State | Owner action and observable result | Failure or cancellation |
| --- | --- | --- |
| Private | Open **Invite to LAN**. Show the selected private interface, UDP port, player limit including the owner, rules, and what guests can do. Keep Hardcore solo. | Cancel leaves the session paused and offline. Reject unsupported modes again at the authority. |
| Preparing | Finish a durable checkpoint and the first-share upgrade below. Load or create a stable host identity. Bind only the selected interface. Prepare a fresh random private code. | On write, identity or bind error, tear down partial listeners, invalidate the attempt and keep the world open. Offer retry or another address. |
| Sharing | On confirmation, attach the listener to the current authority and resume. Show the address, code and fingerprint for explicit sharing. Guests receive a baseline of the current tick and then ordered updates. | A rejected join changes no gameplay state. On interface loss or listener failure, close sharing and tell the owner. Never rebind on another interface automatically. |
| Closing | Revoke the invitation first, reject in-flight joins, stop accepting input from guests, disconnect them, resolve mounts and open stations once, and checkpoint their offline state. Return to private pause semantics. | Bound the network drain. Even if saving fails, stay offline, retain the unsaved state and offer retry. Never return to the menu silently. |

Show the warning that time will advance before opening. Default to direct
connections. Make LAN discovery a separate opt-in that advertises only public
metadata while sharing. Leave directory registration, public access, console,
port forwarding and agent connections off. Do not log codes, put them in a
URL or save them with the world. Create a new code after every close. Starting
the game always starts a private session.

Reuse [admission and player proofs](../multiplayer/src/host/session.rs),
connection limits, rate limits, host pinning, bans and whitelist policy.
Distinguish an internal owner seat from a guest public key. No packet can
claim that seat. Reject duplicate identities and reserve capacity for the
owner. Admit guests under the world's mode, difficulty, PvP and building
rules. Use owner-only controls to remove or ban a guest, rotate the code
or stop sharing. Rotation invalidates pending joins. An already admitted
guest stays until removed. Persist bans by key. Leave operator grants and
server configuration in the existing hosting tools.

Preserve the solo explorer's numeric owner ID. Pet ownership, [leads](../survival/src/life/leads.rs),
rides and pending throws can refer to it even while a player is offline.
Store a collision-checked mapping from each full guest key to a distinct
world-local numeric ID. Authenticate by the full key. A colliding key prefix
or a reused display name must never inherit another player's possessions.

Keep the [wire contract](../multiplayer/src/wire.rs) independent of local
messages. Retain protocol 24 and its negotiated collection and scene frames
for unchanged packets, with native agents confined to existing hosts. Run
the same validation on incoming actions across all adapters. A required new
field needs a versioned handshake, decoder tests and a clear incompatible
version error before admission. Never append bytes to existing postcard
records and assume older clients can read them.

## Keep one writer

The desktop slot holds `session.lock` for the whole session. Publish immutable
snapshots from a single tick, with one write in flight. A completion clears
only the revision it wrote. Drain newer edits before exit. Keep the server's
`voxel.lock`, terrain filenames and checkpoint format confined to server
folders. Never open the active slot as a second realm.

* Unshared saves keep their current representation. Before the first guest
  can enter, explain the format upgrade, write a complete private snapshot
  and verify a separate, restorable backup. Include parked dimensions.
* Add a versioned envelope in `player.json` with owner, offline and connected
  guest records, permissions, tick, generator settings, rules and all layer
  life. Reference one consistent terrain generation. Stage and validate
  inactive files before atomically replacing the index. Require an explicit
  version decoder in list, rename, open, save, [Save As](../native/src/slots/desktop.rs),
  backup and restore. Give a copy a separate host identity, clear any active
  sharing state and preserve in-world ownership. Ensure
  old builds reject the envelope instead of dropping guest data on resave.
* Keep that format even after sharing closes. Reconnect by authenticated key,
  including after a restart. Keep the host key in protected local storage
  outside the portable save. A restored world needs explicit identity
  recovery or confirmation of a new pin.
* On **Save and quit**, close admission before the final snapshot, wait for
  the writer, then release the lock. Losing the owner ends the session.
  Never elect a guest or let a departing client save its rendered view.
* After a crash, load only the last committed generation in private mode.
  Ignore incomplete staging. If the index or terrain fails validation, keep
  the originals and offer recovery into a new slot. A failed write pauses
  play, closes sharing and leaves the lock and dirty state intact for retry.

## Browser boundary

Run the same portable tick in the browser's existing update loop. Keep the
[atomic IndexedDB save](../native/src/web/worlds.rs) and the pending-write
guard. A suspended tab cannot be the clock for other players. Browser builds
remain solo or [join-only](../native/src/web/online.rs), with no hosting
button. Keep desktop invitations native-only initially. A later explicit
browser option can attach the existing WebSocket adapter with origin checks,
the same admission policy and a separately configured listener. Follow the
[WSS and trusted LAN paths](server.md#join-from-the-browser). Never silently
downgrade a secure connection or expose an unencrypted listener.

## Roll out in reversible stages

Each stage needs a default-off switch until its exit tests pass. Keep a
reader for every save format already written, independent of those switches.

| Stage | Gate to proceed | Rollback |
| --- | --- | --- |
| 1. Record and extract | Replay identical seeded input against the old host and portable tick. Compare positions, inventories, edits, drops, clocks, sleep and travel at each tick. Run [input edges](../multiplayer/tests/input_edges.rs), realm and dedicated tests. | Select the old host loop. No disk or wire change. |
| 2. Use local transport | Run the same trace in private desktop, WASM and a one-player host. Check 30, 60 and 144 Hz, stalls, tap/release, stop and reversal, focus loss, carts, death, Creative drag and Hardcore lockout. Require no listening sockets and compare frame time, input latency, memory and save time against stage 1. | Restore the solo driver on next open. Keep original slot writes. |
| 3. Add durable guests | Round-trip old saves and a shared copy across all dimensions. Inject disk-full, a second opener, interrupted writes at each publish step and unknown versions. Run [recovery](../multiplayer/tests/recovery.rs) and test older readers against copies. | Disable new upgrades. Open upgraded slots privately with their guest data intact. Restore a pre-share backup only by explicit choice into a separate slot. |
| 4. Enable desktop invitations | Invite two real clients while mining and during an autosave. Prove continuous owner position and tick, one copy of each item, matching guest baselines, stable reconnects and private pause after closing. Race a join against close, occupy the port, unplug the interface and retry with expired codes and banned keys. Run [access](../multiplayer/tests/access.rs) and [private host](../multiplayer/tests/private.rs) tests. | Revoke current invites and disable the listener. Keep local play and saves available. |
| 5. Consolidate | Move Host Game to the same owner transport while retaining its server-folder and existing operator semantics. Keep dedicated, agent and [browser](../multiplayer/tests/browser.rs) compatibility. Test backup restore, latency under slow clients and a real LAN across two machines before retiring duplicate loops. | Keep the original hosting entry point until parity is repeatable. Defer browser invitations independently. |
