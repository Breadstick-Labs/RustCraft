# Find and inspect structures

Create a world with **Structures** enabled and seed `3905553`. Open **Structures** in [browser Studio](browser-studio.md) or [desktop Studio](item-studio.md#inspect-structures). Pick a sample to see its realm, seed and origin. The origin anchors the layout and may be underground, underwater or inside a block. Approach from nearby in the matching realm.

Use **Global** for the footprint, **Outside** for entrances, **Inside** for rooms and **Special** for the named feature. In a cutaway, change **Layers above** to uncover more of the room. The isolated model omits surrounding terrain and ocean water. Open the world to check the approach, fluids, lighting and interactions.

## Sample routes

| Realm | Origin (X, Y, Z) | What to try |
| --- | --- | --- |
| Overworld | 1672, 66, 2808 | Look for the stonecutter at 1683, 67, 2797 in the plains village. Use either half of the door. |
| Overworld | −392, 69, 760 | Follow the stairs into the desert pyramid. Stepping onto the plate in the pit primes the explosives. |
| Overworld | 1208, 75, 1191 | At the desert well, brush the sand under the water at 1208, 74, 1191. Clear the ordinary sand one block west and brush again at 1207, 73, 1191. |
| Overworld | −2472, 24, −616 | Inspect the stronghold library, then follow the passage to the twelve portal frames. |
| Overworld | 600, 40, 216 | Dive into the monument and find the gold vault. |
| Overworld | 792, −22, −1368 | Find the Breeze cage, then look for the ordinary vaults and an ominous vault on an upper pedestal. |
| Nether | −72, 43, −200 | Look for the treasure chamber above the lava basin. |
| End | 60, 67, 0 | Defeat the dragon to activate the gateway above the light. Enter at 60, 68, 0. The far gateway is at 1152, 65, 0. Keep both lights intact and leave the landing one block east of each gateway clear. |
| End | −936, 64, −1192 | Watch for Shulkers on the tower and ship. Their projectiles can lift you off the bridge. |

## Verify the spawners

On seed `3905553`, look for the cage at the coordinates below. The Studio origin can be several blocks away. **Special** frames a cage and lists its creature first. For individual trial pieces, search **Pieces** for `trial_chambers/spawner/`.

| Structure | Example cage (X, Y, Z) | Creature |
| --- | --- | --- |
| Monster room | −42, −39, 39 | Spider on this seed. Other rooms choose Zombie, Skeleton or Spider with weights 2, 1 and 1. |
| Mineshaft | −182, 26, −9 | Cave Spider |
| Stronghold | −2472, 25, −611 | Silverfish |
| Woodland mansion | −8529, 66, 30140 | Spider in the hidden room, when present |
| Nether fortress | 172, 63, 123 | Blaze |
| Bastion remnant | −79, 45, −201 | Magma Cube in the treasure basin |
| Trial chambers | 792, −20, −1368 | Breeze in the center of the Studio sample. A second Breeze cage is at 104, −36, 200 in a different chamber. |

In an existing generator 46 world with this seed, the Spider cage is at 0, 10, 95. Both Breeze cages are at the same coordinates on generators 46 and 47.

For an in-game check, enable hostile mobs, leave Peaceful difficulty and approach within 16 blocks. Look for a miniature through the bars. Ordinary monsters need room to spawn and can be sensitive to light. Breaking or reconfiguring a cage takes precedence over its original occupant when a column reloads.

## Trial rewards

Each chamber selects one creature per pool. Ranged and slow ranged cages share a species but keep separate profiles. Finish a wave for a chance at a key. Bring a trial key to the vault at 782, −19, −1376. Each player can claim that vault once.

An ordinary vault can dispense an ominous bottle. Drink it and approach a trial spawner to start an ominous wave. Use an ominous trial key on the upper vault at 784, −13, −1379. Bring blocks to climb to the pedestal. Each eligible opening has a 7.5% chance of a Heavy Core. A key, a bottle and a Heavy Core each depend on separate rolls.

Chambers have different layouts. Some have only an ominous vault, so you may have to visit another chamber for an ordinary vault. In the Eruption room, the center stays filled with magma. There is no hidden vault underneath it.

## Brush an ocean ruin

Look for suspicious sand in warm ruins and suspicious gravel in cold ruins. Hold a brush on the block to reveal one item. The generated pieces can each contribute up to five suspicious blocks. A small ruin can contain two pieces. Buried or overlapping blocks may be hard to find.

On the sample seed, brush the top of the suspicious sand at −824, 55, 1765 to recover a Sniffer Egg. Try another warm ruin at 372, 34, −1214 and a cold ruin at 185, 48, 191. In a generator 46 world, use −1134, 55, −3494 for the egg and −901, 52, 1374 for cold ruin gravel. Both kinds can yield pottery sherds. Only warm ruin sand can yield a Sniffer Egg, with a one in fifteen chance per brush reward.

## Catalog

| Area | Samples |
| --- | --- |
| Settlements | Plains, desert, savanna, taiga, snowy and abandoned villages |
| Inland | Pillager outpost, woodland mansion, swamp hut, igloo, desert and jungle pyramids, abandoned camp, desert well, ruined portal |
| Below ground | Stronghold, monster room, mineshaft, ancient city, trial chambers, trail ruins, fossil, crystal geode |
| Coast and ocean | Buried treasure, shipwreck, warm and cold ruins, monument, iceberg |
| Nether | Fortress, bastion remnant, fossil, ruined portal |
| End | Arrival platform, spike, gateway, city, post-fight fountain |

The catalog contains 37 terrain examples and one event. Studio shows the fountain on an unmodified island. The dragon encounter checks for space and can move the actual reward around player edits.

## Which blocks come from templates?

Choose **Pieces** in either Studio to inspect individual templates. Search for a path such as `end_city/ship` or `igloo/bottom`. Select a numbered palette to see a material variation. The inspector shows the dimensions in X, Y, Z order, the visible block count and how many cells use a substitute material in that palette. The counter excludes changes to state properties. Empty pieces and markers with no geometry remain available through the source export. Choose **All** to return to assembled samples.

The library contains 1,511 templates and 1,651 palette selections. A piece records local coordinates, original block states and placement markers. The game rotates and maps those states to RustCraft blocks. All 115 previously substituted material names now have explicit mappings. Properties such as orientation and connections can still differ from the source. The [comparison guide](structure-qa.md) explains how to inspect both representations.

| Construction | Samples |
| --- | --- |
| Templates in the Overworld | All six village entries, mansion, outpost, igloo, camp, desert well, ruined portal, ancient city, trial chambers, trail ruins, fossil, shipwreck and both ocean ruins |
| Templates in other realms | Bastion treasure chamber, Nether fossil, Nether ruined portal and End city |
| Procedural plans | Stronghold, mineshaft, monster room, swamp hut, both pyramids, ocean monument, buried treasure, geode, iceberg, Nether fortress, End platform, spike and gateway |
| Encounter reward | End fountain |

The generator chooses pieces and assembles rooms, roads and foundations with RustCraft rules. A catalog entry shows one example. The full template library includes more variants than the generator currently uses. Source records alone do not reproduce another game's world seed, room selection, loot or encounter behavior.

## How placement works

A new Overworld spans Y −64 through 319. With structures enabled it uses generator 47, Nether 50 and End 52. Wilderness uses 48, Nether 51 and End 53. Existing worlds keep their generation rules, including the previous Overworld 46 and 42, Nether 43 and 44, and End 45. The Nether and End span Y 0 through 255. Automatic Nether portals stay within the lower 128 blocks.

Look for the ancient city at −1752, −27, −552 and a second trial chamber at 104, −38, 200. Mines and monster rooms can also extend below zero. Rock galleries connect to some existing tunnels.

Each column enumerates nearby candidates, including starts across its borders. The planner uses signed coordinates, separate placement and layout seeds, biome and height checks, and a fixed priority for intersecting volumes. It protects the spawn clearing, separates outposts from villages and can reject a whole site before it writes a block. Foundations blend into nearby slopes. Buried rooms carve their own space. The drawing pass clips writes to the current column without generating neighbors.

The geode uses a layered shell with clusters growing from supported faces. Sulfur springs use a local cave selection rule. Their locations and frequency are approximate. Studio shows isolated examples and omits the surrounding geology.

Use matching builds on the host and clients. Back up a world before changing previews. For the routes on this page, start a new world with structures enabled.

## Compare individual blocks

Use [Studio’s block comparison guide](structure-qa.md) to export a sample from the same preview used by the inspector and compare it to a supplied reference. Use the current list to find an index, as catalog positions can change between versions.

## Verify a change

Run the following from the workspace root.

```sh
cargo test --locked -p rustcraft-voxel --lib -- structures:: templates:: --nocapture
cargo test --locked -p rustcraft-voxel --test natural --test millwater
cargo test --locked -p rustcraft-survival --lib -- life::validation::sites spawners::generated relic::tests sentries::tests
cargo test --locked -p rustcraft-native --features item-studio --bin rustcraft-native -- renderer::studio::structures:: --include-ignored --test-threads=1
cargo test --locked -p rustcraft-net --lib realm::millwater_tests
```

The Studio test looks up each pinned start through the planner, requests real columns in reverse order and checks the displayed blocks and chest sources. A changed seed or footprint must be verified in a generated world before updating a sample. The same suite checks usable doors, the trap, gate landings, portal repair and previously overlapping underground rooms.
