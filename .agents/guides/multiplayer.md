# Multiplayer

Start with the [session map](../../docs/integrated-server.md#where-gameplay-runs).
See [input and prediction](../../docs/multiplayer-interactions.md) for the interaction audit, ownership of effects and rollback rules.
For admission, keys and permissions see [security](security.md). For a gameplay
bug, identify who advances time and who writes the save before changing code.

## Find the owner of the world

- Desktop and browser solo games lend the active and parked layers to the
  simulation through [`SlotState`](../../multiplayer/src/realm/embedded.rs).
  The slot takes them back after each tick for rendering and saving.
- On desktop, [Invite to LAN](../../multiplayer/src/host/sharing.rs) keeps
  the same slot, clock and writer. During sharing, menus send
  neutral owner input and guests keep playing.
- Host Game and dedicated servers run [`RunningHost`](../../multiplayer/src/host.rs).
  In Host Game the [local owner](../../multiplayer/src/host/session.rs)
  exchanges inputs and frames in process. A dedicated server keeps
  running when players leave.
  Both use a [server checkpoint](../../multiplayer/src/realm/checkpoint.rs).
  Save the dimensions and players from one tick, then publish `level.rcnet`
  only after writing the inactive generation.

## Trace a misplaced block

1. Start at [`Controls` and `Pace`](../../native/src/connection.rs) for remote
   play. Native QUIC and browser WebSockets share the input schedule.
   [`InputBuffer`](../../multiplayer/src/wire.rs) combines held movement and
   preserves each placement's aim and hotbar slot. A slot switch before the
   next tick must leave that earlier placement intact. On the web, process
   incoming updates before play and transmit only after sampling this draw.
   Every ordered view retires `Frame::acknowledged` requests. Check the count
   against the outstanding window before removing any predicted samples.
   The host reads into a bounded channel independently of socket writes.
   Each batch ends at the first discrete action, control transition, chat,
   window limit or tick. The host samples the latest continuous controls
   once in that tick. A racing read belongs to the next batch when the
   clock changed under the world lock. Shared LAN worlds drain complete
   requests at the owner's tick boundary without blocking the renderer.
2. [`Simulation::submit`](../../multiplayer/src/realm.rs) checks finite angles,
   movement axes and the slot. The receiving session assigns the sequence.
   If a burst loses every edit, check the 64-entry queue limit. Overflow
   clears queued actions and issues `CancelWeapon`.
3. [`Simulation::drive`](../../multiplayer/src/realm/simulation.rs) runs three
   movement steps per 50 ms tick. It derives the target from the player and
   held stack, checks the requested destination and tests player clearance.
   Apply inventory costs once here through the survival action. Keep client
   prediction separate from committed state.
4. If only one guest misses the edit, inspect `frame` and
   [`Baseline::patches`](../../multiplayer/src/realm/replication.rs). Clients
   may share immutable column data. Each needs its own record of revisions
   sent. Test a slow reader, eviction and a dimension change.

## Change the wire format

Keep `Scene` field order aligned with `Frame::scene` and update
`Frame::from_scene` validation in [wire.rs](../../multiplayer/src/wire.rs).
Check both transports in [`Link`](../../multiplayer/src/host/link.rs).
Compact native sessions and browser gameplay views use independent
[LZ4 blocks](../../multiplayer/src/wire/compact.rs) with a raw fallback.
QUIC uses the length prefix's high bit. WebSockets carry a one-byte
codec tag after each world view. Keep login and requests uncompressed.
Discovery and login share `PROTOCOL`. Bump its revision for incompatible
changes even if the palette length is unchanged. Both also check the
[canonical registry digest](../../survival/src/registry.rs). Update the
manifest when adding a wire mapping. Cosmetic assets stay outside it.
Preserve the native compact and agent bits.

## Pick a regression test

Run the relevant command from the repository root with the pinned Rust toolchain.

```sh
cargo test --locked --profile desktop -p rustcraft-net --test input_edges
cargo test --locked --profile desktop -p rustcraft-net --lib realm::replication::tests::
cargo test --locked --profile desktop -p rustcraft-net --test owner --test shared_workshop
```

For a repeatable controlled delay and a target-verified presentation trace,
see [interaction timing](../../scripts/interaction/README.md). Keep the
instrumented build and seeded test world separate from player profiles.

Use [input_edges](../../multiplayer/tests/input_edges.rs) for taps and slot
changes, then the replication unit tests for missing deltas. The last command
uses loopback. [owner](../../multiplayer/tests/owner.rs) checks crafting across
session types and a backup restore. [shared_workshop](../../multiplayer/tests/shared_workshop.rs)
checks a contested chest and both inventories after restart.

Keep [required checks](../../CONTRIBUTING.md#submit-a-pull-request). For a
combined gameplay change, follow the [local integration setup](../../scripts/gameqa/README.md#run-game-integration-before-handoff)
and run `python3 scripts/gameqa/integration.py` once before handoff. This
expensive suite queues its own GPU work and covers solo play. Keep
multiplayer assertions in the network tests.
