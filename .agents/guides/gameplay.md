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
  Plain items inherit their stable key from their metadata-zero variant. For a family or an exception, set the key, component codec and Creative category in [item-profiles.csv](../../survival/item-profiles.csv).
  Check `item_by_key` when handling text. The historical aliases in launch data can collide. The key `diamond` resolves to 264 and `emerald` to 388.
  `ItemDef::fresh` returns one usable example. Eggs start at the declared default species. An explicit egg code of zero is invalid.
- In [recipes.csv](../../survival/recipes.csv), a new `reference_row` appends a recipe. Reusing a launch key replaces it in place.
  For example, `C137` narrows the [original planks recipe](../../docs/v1/reference/recipes.csv) from any log to oak.
  Use letters, digits and underscores in recipe keys. Each occupied grid cell consumes one piece. Write a count of one even when a recipe repeats an ingredient.
  Find `recipe_by_key("CAMP002")` in [the crafting code](../../survival/src/crafting.rs). Its middle cell uses `soul_fuel` in [ingredients.csv](../../survival/ingredients.csv).
  The first variant is the example and matches the recipe's source ID. List each accepted key once. A suffix of `:*` includes every registered variant of that item.
  The index, matching, labels and ingredient counts use that same group. `IngredientGroup::variants` expands each member to a stack, including reserved menu codes such as the ominous banner.
  Keep conditions that depend on several cells, such as mixed boards, in the matcher.
- [catalog.rs](../../survival/catalog.rs) binds [variant keys](../../survival/variants.csv) to exact item IDs and metadata.
  Keep occupied Creative slots in order because the slot number crosses the wire. Blank slots describe nonselectable variants.
  Check keys in [stonecutting.csv](../../survival/stonecutting.csv) and [formulas.csv](../../survival/formulas.csv) before renaming one.
- Use [`Stack::checked` and `components`](../../survival/src/inventory/components.rs) to create and inspect one physical stack. The compact encoding stays in the family codec.
  Check `stack_limit`, `can_merge`, `split` and `fuel_ticks` at item boundaries. Use `Inventory::insert` for physical transfers, `insert_bulk` for issuing batches and `covers` for one-slot payments.
  A fresh `/give` request can span several slots. Check `Stack::grantable` before issuing the batch. Reserve `Inventory::reclaim` for an existing piece returned by closing a window or picking up a drop. This lets an unknown historical potion occupy one empty slot while keeping it out of new grants and brewing recipes.
  `item` translates stable numeric codes into dense local positions. Only the codes and keys cross storage or network boundaries.
  `Payload` identifies the issuing library, apiary or shulker inventory and a dimension-qualified number. Check every physical owner with `Life::check_custody`, including offline players and carried boxes.
  Exercise old JSON tags, current writes, vehicle cargo and the positional reader in [legacy.rs](../../survival/src/life/legacy.rs). Keep full-width integers in Rust on web.
  For enchanted gear, check [the offer tables and rank limits](../../survival/src/enchant/mod.rs). The anvil and inventory share the maximum for each rank. Loot and books can supply extra ranks on compatible pieces.
  Keep the saved spell positions fixed. Try an item one use from breaking, a spell above its limit and a legal spell on the wrong item. Verify that the last two leave both slots untouched.

For a block, check [placement and picking](../../survival/src/placement/material.rs), [harvest](../../survival/src/mining.rs) and the [voxel registry](world.md).
A direct block item has a block key. Register a different portable item and fresh state together in `PORTABLE`. Exercise `material` on every pose, including wet and powered states.
Check what the player gets back. Picking partly eaten cake yields an intact cake. A filled cauldron yields an empty cauldron. Saving and loading keeps the exact placed state in both cases.

Run `cargo test --locked --profile desktop -p rustcraft-survival --lib -- inventory::contracts placement::material registry:: pond::`.
Diff `cargo run --locked -p rustcraft-survival --example registry` against the previous release before updating the mapping test.
Review each saved spelling as well as the default. For example, both 373/8261 and 373/8197 must still resolve to the same drinkable Healing formula. The manifest records the actual decoder, including historical aliases, and the item-specific encodings of ranks and mixed books.
When adding a selector or a choice sent as an index, include its resolved target in the manifest. Try swapping two values without changing the row count. An incompatible remap must fail the pinned revision test and change the handshake.
For values outside the palette, update [saved component mappings](../../survival/src/registry/values.rs). Exercise the production encoder and decoder. For example, link each trim to the template, ingredient, saved stack and peer armor word. Keep translated names and rendering colors out of those rows.
For [packed counters](../../survival/src/registry/values/layout.rs), keep a word from a known older reader with different values in neighboring fields. Check each decoded field, the word written on capture and the projection a player sees. Swapping two fields in both directions can pass a round trip while changing what an older save means.
For a change to the meaning of a saved number, follow [the world upgrade guide](../../docs/world-upgrades.md#add-a-save-change).

## Add a creature

Use the Lantern Moth as a small example. Put its egg in an empty cage, bring in another player, watch the preview change, hatch an adult near a lamp and restart the host. Both players should see the same occupant and find the same adult after reconnecting.

1. Add one row to the [species table](../../survival/src/life/species.rs). Keep earlier codes and saved spellings stable. The moth's binary species code is `88`, its key is `lantern_moth` and its egg is `383:192`. These numbers have different owners. `Access::Command(192)` gives the moth an egg outside Creative. `Access::Creative` also takes a palette position. Use `Access::None` for a species without an egg. Record adult dimensions, optional young dimensions, population, movement, health and senses here.
2. Define behavior at the decision point. The [flight controller](../../survival/src/life/wildlife/bat.rs) looks for lamps in loaded terrain and steers toward them. The moth uses `Form::Natural`. For a new persistent trait, give it a [named form](../../survival/src/life/form.rs), validate it for the right species and age and follow the [save change procedure](../../docs/world-upgrades.md#add-a-save-change).
3. Let the [egg catalog](../../survival/src/eggs.rs) and [cages](../../survival/src/life/cages.rs) consume the definition. A new egg can share the empty carrier block. Keep the choice in the cage, then send a fresh `CageView` even if the block stayed the same. Use `SpawnSpec` for a preview. Creating a live entity would spend an ID and could advance the simulation.
4. Add the [model and Classic skin](studio.md). In Studio try `mob:LanternMoth`. Check a moving pose, a cage preview and a guest view. Keep equipment and visible cues in the [public projection](../../survival/src/life/actor.rs). Birth records, AI, targets and growth deadlines stay with the authority.
5. Extend the [two-client cage test](../../multiplayer/src/realm/recovery_tests.rs) and exercise the species in the [mob checks](../../scripts/gameqa/README.md). Run the commands below with the game's normal test toolchain.

```sh
cargo test --locked -p rustcraft-net --lib both_transports_follow
cargo test --locked -p rustcraft-net --test actor_views --test spawn_eggs
cargo test --locked -p rustcraft-survival --lib -- life::identity:: life::cages:: life::wildlife::tests::tusks::crossing::
python3 scripts/gameqa/qa.py check mobs
```

An animal's current handle is local to one dimension. A cart can have the same number. When an animal crosses dimensions, [`Entity::relocate`](../../survival/src/life/identity.rs) retains its birth dimension and serial under its new handle. Check both layers after a crossing and after a restart. Try a second animal with the same original number in the destination, and verify who owns the rider, gear and possessions.

For a new traveler, separate what follows the animal from what refers to the old terrain. [GateState](../../survival/src/life/frog_gates.rs) carries remaining durations. [GateIntent](../../survival/src/life/wildlife/crossing.rs) resumes outstanding actions such as a paid barter or a clutch on a fresh route. Move gear with [its contents](../../survival/src/life/apiary/carried.rs) and keep attribute rolls under the new handle. Leave a mount behind if another traveler is riding it. Test a blocked landing, a return to a different clock and a save immediately after arrival.

For a saved timer or relationship, identify which numbers refer to local creatures. Check those handles in the owning subsystem with [`Issued`](../../survival/src/life/identity/records.rs). A record waiting for cleanup can refer to an animal that left on the last tick. A record for the next birth could make a newborn inherit damage. Test both cases, and use a player number above the local counter to catch accidental checks on accounts.

A cage that depends on a nearby structure must give the same answer before and after neighboring terrain loads. [The mineshaft test](../../survival/src/life/cages.rs) compares the two previews with the actual first spawn, then removes the web and unloads its column. Use [`World::site_cell`](../../voxel/src/world.rs) for these rare reads. It can generate a sample for an absent column. Ordinary movement and rendering should keep using resident terrain.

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
