# Change Survival behavior and content

Run commands from the repository root with Python 3.10+ and the [pinned Rust toolchain](../../rust-toolchain.toml).
Pick the closest CPU check and add a regression for any missing behavior.

| Change | Focused check |
| --- | --- |
| Item identity, stacking, recipes, block states | `python3 scripts/gameqa/qa.py check catalog` |
| Eating, saturation, effects, starvation | `python3 scripts/gameqa/qa.py check food` |
| Creature health, sight, loot, breeding | `python3 scripts/gameqa/qa.py check mobs` |

## Find the source of an item or recipe

[`survival/build.rs`](../../survival/build.rs) merges [launch items](../../docs/v1/reference/content.csv) with current tables and generates `launch.rs` for [the Survival crate](../../survival/src/lib.rs).
Edit the checked-in tables. Keep launch history intact.

- Add an ID in [content.csv](../../survival/content.csv). Use [current.csv](../../survival/current.csv) for a launch item's revised name, stack limit or fuel ticks.
  Match its original name. Every item with nonzero wear needs a matching [equipment profile](../../survival/equipment.csv) and a stack limit of one.
- In [recipes.csv](../../survival/recipes.csv), a new `reference_row` appends a recipe. Reusing a launch key replaces it in place.
  For example, `C137` narrows the [original planks recipe](../../docs/v1/reference/recipes.csv) from any log to oak.
  Trace ingredient matching and guide examples in [crafting.rs](../../survival/src/crafting.rs).
- [catalog.rs](../../survival/catalog.rs) binds [variant keys](../../survival/variants.csv) to exact item IDs and metadata.
  Keep occupied Creative slots in order because the slot number crosses the wire. Blank slots describe nonselectable variants.
  Check keys in [stonecutting.csv](../../survival/stonecutting.csv) and [formulas.csv](../../survival/formulas.csv) before renaming one.
- A [`Stack`](../../survival/src/inventory.rs) contains `id`, `meta` and `count`. Preserve metadata through merges, transfers and reloads.
  Some JSON saves tag metadata by item family. Exercise both legacy reads and new writes when changing validation.

For a block, check [placement and picking](../../survival/src/placement.rs), [harvest](../../survival/src/mining.rs) and the [voxel registry](world.md).
A portable item can map to many placed states. A wrong drop can survive a successful placement test.

## Follow the command through the tick

Use [`Life`](../../survival/src/life.rs) for world behavior and `Explorer` for a player's pack, vitals, station and current activity.
[The engine](engine.md) calls `act_from` with a physics player. A direct `Life::act` fixture assumes a standing, grounded player.
Include movement or reach in the test when it affects acceptance.

- **Meals.** `Command::Eat` calls `start_meal`. [`advance_activity`](../../survival/src/life/activity.rs) checks the slot, serving and elapsed ticks.
  Release one tick early and exactly at completion. Check both the remaining stack and [nutrition and effects](../../survival/src/life/food.rs).
  Use `meal_ticks(item)` because dried kelp takes 16 ticks, ordinary meals 32 and honey bottles 40.
- **Stations.** [Click handling](../../survival/src/life/interactions.rs) must recheck reach and the current block.
  Try a [cut](../../survival/src/life/stonecutting.rs) after replacing the station. Also test a full destination and a repeated command.
  Count the cursor, pack, station and loose drops before and after rejection.
- **Creatures.** Start with [species traits](../../survival/src/life/species.rs) and preserve the order of `Creature` variants.
  [Wildlife](../../survival/src/life/wildlife.rs) decides from shared starting positions before applying attacks and edits. Hold the seed and player cues fixed.
  Reload during a cooldown to catch duplicated rewards.

## Check conservation across a restart

Run the [inventory gesture](../../survival/tests/inventory_gestures.rs) and [stonecutter](../../survival/tests/stonecutting.rs) fixtures for transfers and output handling.

```sh
cargo test --locked --profile desktop -p rustcraft-survival --test inventory_gestures --test stonecutting
```

For a longer scenario, follow [`field_to_baked_potato`](../../scripts/gameqa/journeys.rs). Two cooked potatoes bank 14/20 of an experience point.
Saving there and cooking two more should award one point on collection.
If all four items arrive with zero experience, inspect [fractional credit at the furnace](../../survival/src/life/smelting.rs).

## Compare and hand off

Keep the checkout stable during a probe.
For a behavioral diff, [save a baseline](../../scripts/gameqa/README.md#compare-behavior-across-revisions) on a known good revision, then rerun the same profile with `--baseline`.
Keep the original snapshot and write fresh reports under `target/gameqa/`. Investigate the first changed case and field before accepting a new baseline.

For combined gameplay changes, keep [required checks](../../CONTRIBUTING.md#submit-a-pull-request) and explicitly run [local integration](../../scripts/gameqa/README.md#run-game-integration-before-handoff) once before handoff.
Check the shared GPU queue first. The runner queues its own browser phases. Keep it out of CI. Use `--only world` for a CPU rerun of the potato and cow journeys.
