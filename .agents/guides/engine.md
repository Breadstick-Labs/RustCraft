# Trace a player action through the engine

The [workspace](../../Cargo.toml) defaults to the root `rustcraft` package, which has its own [expedition simulation](../../src/game.rs).
Use `-p` for a focused test of the first-person game. Run commands from the repository root with the [pinned toolchain](../../rust-toolchain.toml).

| What went wrong | Start here |
| --- | --- |
| A tap vanishes or a held button fires twice | `rustcraft-native` samples input, then `rustcraft-net` queues it |
| Movement changes with frame rate or after pause | `rustcraft-net` controls the simulation clock and input history |
| A command reaches the right target but spends the wrong item | `rustcraft-survival` owns [gameplay rules and inventory](gameplay.md) |
| A block is wrong after unload or restart | `rustcraft-voxel` owns [world generation and terrain snapshots](world.md) |

## Follow one tick

1. [Play](../../native/src/game_app/play.rs) calls [`sample_actions`](../../native/src/game_app/input.rs), applies look and slot selection, then chooses `send_network_input` or `advance_private`.
   Both use [`authoritative_input`](../../native/src/game_app/network.rs) to build an `Input`. Check both `command` and `edit` when debugging Use.
2. In a private game, [`advance_private`](../../native/src/game_app/embedded.rs) submits input even on a frame with zero ticks.
   [`InputBuffer`](../../multiplayer/src/wire.rs) combines held controls and queues discrete events with their original aim.
   Use `preview` to inspect the next event and `sample` to consume it and acknowledge its sequence.
3. [`SlotState::advance`](../../multiplayer/src/realm/embedded.rs) lends the owner and dimension layers to the simulation for one tick.
   It returns those layers to the slot and handles dimension changes. Avoid a second copy of the live world or a second save writer.
4. [`Simulation::drive`](../../multiplayer/src/realm/simulation.rs) samples input, applies movement and effort, then calls `Life::tick_players` once per occupied dimension.
   For each player it applies pushes, calls `tick_avatar`, recomputes the [placement target](../../survival/src/placement.rs) and resolves the command through [`Life::act_from`](../../survival/src/life.rs).
   The [operator path](../../survival/src/life/logic.rs) wraps that same action.
5. Inspect `Tick.actions` for the applied sequence and `Tick.changes` for world edits.
   If the committed state is right but the display is stale, follow `embedded_tick` into scene invalidation or `network_updates` into the remote view.
   See [rendering](rendering.md) and [multiplayer](multiplayer.md).

## Separate frame timing from action timing

[`frame_ticks`](../../multiplayer/src/movement.rs) accumulates up to 100 ms per frame. A private game can advance zero, one or two 50 ms ticks per draw.
Movement uses three 60 Hz steps per tick. Charge costs and advance long interactions on the authoritative clock.

If the player snaps backward after a turn or release, compare the steps retained by [`frame_feet`](../../multiplayer/src/realm/embedded/motion.rs) with `player_strides`.
The [owner motion fixture](../../native/tests/owner_motion.rs) sweeps reversals across tick boundaries at six frame rates.

For a click that fires after focus returns, trace [`LocalSession::suspend`](../../multiplayer/src/realm/session.rs).
It discards queued actions and keeps the latest aim and slot.

## Reproduce on the CPU

Run either filtered library test. Check that Cargo actually ran one test for each filter.

```sh
cargo test --locked --profile desktop -p rustcraft-net --lib suspend_discards_actions
cargo test --locked --profile desktop -p rustcraft-net --lib an_active_meal_slows_forward_input
```

The first test queues Inventory before suspension and checks for a closed station afterward.
The [meal test](../../multiplayer/src/realm/effort_tests.rs) holds forward through the final serving tick. Sprint effort resumes on the following tick.
If sprinting resumes early, check whether action processing moved ahead of movement.

For a new regression, record the seed, mode, controls, slot and exact tick of the first mismatch.
Include a frame with no tick and a frame with two ticks when testing a short press. Compare the resulting state and event count.

## Verify the combined change

Keep the [required Rust checks](../../CONTRIBUTING.md#submit-a-pull-request).
For gameplay changes, explicitly run the expensive [local integration suite](../../scripts/gameqa/README.md#run-game-integration-before-handoff) once on the combined revision before handoff.
Keep it out of CI. Check the shared GPU queue and active testers first. The runner queues its own browser phases.
Use `--only client` to rerun hotbar input, inventory and slot persistence across reload.
