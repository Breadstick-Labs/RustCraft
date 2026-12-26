# Change terrain, block states and saves

Reproduce with the seed, generator profile, dimension, coordinates and structure setting. Record whether the cell has a saved edit.
Use a temporary fixture or a backup of the complete save. Keep originals and test data out of Git.

## Trace a generated cell

1. [`seed_from_text`](../../voxel/src/generation.rs) parses signed integers or hashes text. [`World::new`](../../voxel/src/world.rs) uses `Generator::CURRENT`.
   When reproducing an older world, supply the saved profile to `World::with_generator` and call that profile's `column` and `spawn` methods.
2. [`Generator::column`](../../voxel/src/generator.rs) chooses the generation path and gates features by profile.
   Keep existing `from_version` mappings and generation behavior stable. Changing an old profile can move terrain under saved builds when columns regenerate.
3. For a missing structure, compare [site planning](../../voxel/src/structures/plan.rs) with [placement](../../voxel/src/structures.rs).
   Generate each affected column independently, then in reverse order. Planning must work without loaded neighbors.
   Check structures enabled and disabled with the same seed.
4. [`World::column` and `install`](../../voxel/src/world.rs) replay saved edits before indexing new terrain. A late worker result must leave a resident column intact.
   [Batched generation](../../voxel/src/world/batch.rs) prepares only unedited terrain.

Try [the room tests](../../voxel/tests/watersheds.rs). At seed `3905553`, position `(-42, -39, 39)` has a spider spawner under `Watersheds`.
The same position under `WatershedsWilderness` must lack that spawner.

## Diagnose seams and missing edits

- [`ChunkPos::at`](../../voxel/src/column.rs) uses Euclidean division by 16. At `x = -1`, the column is `-1` and the local coordinate is `15`.
  Exercise both sides of zero and the next negative boundary.
- Use `world.contains_y(y)` or the half-open range `min_y()..max_y()`. `HEIGHT` is the legacy height. For signed terrain use `Column::get_signed`.
  Saved cell indices count up from the generator's minimum Y.
- For runtime terrain edits, follow `World::set` through sparse edit storage, lighting invalidation and device indexes.
  Changing only the resident column loses the edit on eviction.
- For a block with the wrong hit area, compare the shared [bounds in sixteenths](../../voxel/src/shape.rs) with [placement](../../survival/src/placement.rs).

## Preserve the block registry

[`Block::state_id`](../../voxel/src/block.rs) indexes `Block::ALL` for saves and network overlays. `launch_id` identifies material.
[Inventory stacks](gameplay.md) use an item ID and metadata. For example, `Block::cake(slices)` represents each remaining portion as a terrain state and maps zero to air.

Append states after the existing registry. Check generated poses in [voxel/build.rs](../../voxel/build.rs) as well as the enum macro.
Inserting a sign orientation early can shift every later index. For a registry mismatch, compare state order and material mappings against the previous revision.

## Locate the commit point for a save

[`World::snapshot`](../../voxel/src/world.rs) captures the seed, generator and edits.
[The voxel codec](../../voxel/src/save.rs) checks the format, generator, index width, state IDs, duplicate edits and checksum.
A valid checksum alone cannot establish compatibility. Tall profiles use 32-bit cell indices.

| Save path | Where to check |
| --- | --- |
| Desktop slot | [`Save::commit_with`](../../native/src/slots.rs) writes inactive terrain files for all visited dimensions before [publishing metadata](../../native/src/slots/shared.rs) in `player.json`. Load the generation selected by that file. |
| Browser slot | [World records](../../native/src/web/worlds.rs) carry player, simulation and terrain together. [IndexedDB commit](../../native/src/web/platform.js) checks the prior revision within the write transaction. Test an abort followed by retry. |
| Server | [Checkpoints](../../multiplayer/src/realm/checkpoint.rs) capture all dimensions at the same tick and publish `level.rcnet` last. See [multiplayer](multiplayer.md). |

For `Mismatched dimension in checkpoint`, inspect [`SlotState::checked_home`](../../multiplayer/src/realm/embedded.rs).
Every parked world needs matching life data, the same seed and the generator derived from the home profile. The active dimension must be absent from the parked map.

## Run focused checks from the repository root

```sh
cargo test --locked --profile desktop -p rustcraft-voxel --test world --test registry
cargo test --locked --profile desktop -p rustcraft-voxel --test watersheds generation_profiles_round_trip_without_retargeting_old_saves
```

[World tests](../../voxel/tests/world.rs) cover eviction, late installation, restart and corrupt data.
[Registry tests](../../voxel/tests/registry.rs) use frozen legacy bytes. For a new format, test an old fixture, a round trip and a malformed record.
Run `python3 scripts/gameqa/qa.py check catalog` with Python 3.10+ for block identity, shape and light checks.

Keep [required validation](../../CONTRIBUTING.md#submit-a-pull-request).
Run the expensive [local integration suite](../../scripts/gameqa/README.md#run-game-integration-before-handoff) explicitly once per combined gameplay change before handoff.
Check the shared GPU queue first. The runner queues GPU work automatically and stays out of CI. Use `--only retry` to isolate browser save recovery.
