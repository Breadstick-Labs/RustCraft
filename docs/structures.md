# Find and inspect structures

Create a world with **Structures** enabled and seed `3905553`. Open **Structures** in [browser Studio](browser-studio.md) or [desktop Studio](item-studio.md#inspect-structures). Pick a sample to see its realm, seed and origin. The origin anchors the layout and may be underground, underwater or inside a block. Approach from nearby in the matching realm.

Use **Global** for the footprint, **Outside** for entrances, **Inside** for rooms and **Special** for the named feature. In a cutaway, change **Layers above** to uncover more of the room. The isolated model omits surrounding terrain and ocean water. Open the world to check the approach, fluids, lighting and interactions.

## Sample routes

| Realm | Origin (X, Y, Z) | What to try |
| --- | --- | --- |
| Overworld | 1224, 70, 888 | Look for the stonecutter at 1235, 71, 877 in the plains village. Use either half of the door. |
| Overworld | 72, 67, 568 | Follow the stairs into the desert pyramid. Stepping onto the plate in the pit primes the explosives. |
| Overworld | 0, 24, 877 | Inspect the stronghold library, then follow the passage to the twelve portal frames. |
| Overworld | 712, 49, −2360 | Dive into the monument and find the gold vault. |
| Nether | −72, 43, −200 | Look for the treasure chamber above the lava basin. |
| End | 60, 67, 0 | Stand on the central light to travel to 1152, 64, 0. Step back onto the corresponding light to return. Both landing spaces must be clear. |
| End | −936, 64, −1192 | Climb the outer island city and follow the bridge from the tower. |

## Verify the spawners

On seed `3905553`, look for the cage at the coordinates below. The Studio origin can be several blocks away. **Special** frames a cage and lists its creature first. For individual trial pieces, search **Pieces** for `trial_chambers/spawner/`.

| Structure | Example cage (X, Y, Z) | Creature |
| --- | --- | --- |
| Monster room | 0, 10, 95 | Spider on this seed. Other rooms choose Zombie, Skeleton or Spider with weights 2, 1 and 1. |
| Mineshaft | −182, 26, −9 | Cave Spider |
| Stronghold | 0, 25, 882 | Silverfish |
| Woodland mansion | 12244, 71, −11025 | Spider in the hidden room, when present |
| Nether fortress | 172, 63, 123 | Blaze |
| Bastion remnant | −79, 45, −201 | Magma Cube in the treasure basin |
| Trial chambers | 104, −36, 200 | Breeze in the center. This sample also has Zombie, Silverfish and two Skeleton cages. |

For an in-game check, enable hostile mobs, leave Peaceful difficulty and approach within 16 blocks. Look for a miniature through the bars. Ordinary monsters need room to spawn and can be sensitive to light. Breaking or reconfiguring a cage takes precedence over its original occupant when a column reloads.

The trial chamber selects one mob per pool for the entire start. Ranged and slow ranged use the same species. The two profiles keep separate block states. These cages use RustCraft’s ordinary spawn cooldown and do not implement trial waves, ominous variants or rewards.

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

The library contains 1,511 templates and 1,651 palette selections. A piece records local coordinates, original block states and placement markers. The game rotates and maps those states to RustCraft blocks. It substitutes materials for 115 source names and can simplify properties even on supported materials. The [comparison guide](structure-qa.md) explains how to inspect both representations.

| Construction | Samples |
| --- | --- |
| Templates in the Overworld | All six village entries, mansion, outpost, igloo, camp, desert well, ruined portal, ancient city, trial chambers, trail ruins, fossil, shipwreck and both ocean ruins |
| Templates in other realms | Bastion treasure chamber, Nether fossil, Nether ruined portal and End city |
| Procedural plans | Stronghold, mineshaft, monster room, swamp hut, both pyramids, ocean monument, buried treasure, geode, iceberg, Nether fortress, End platform, spike and gateway |
| Encounter reward | End fountain |

The generator chooses pieces and assembles rooms, roads and foundations with RustCraft rules. A catalog entry shows one example. The full template library includes more variants than the generator currently uses. Source records alone do not reproduce another game's world seed, room selection, loot or encounter behavior. Spawners and caches use RustCraft survival mechanics. Specialized encounters, archaeology, trial keys and vaults, explorer maps and a wired jungle puzzle remain separate work.

## How placement works

Fresh structured saves use generator 37. Wilderness uses 38. Both span Y −64 through 319. The Nether (39) and End (40) span Y 0 through 255. Automatic Nether portals stay within the lower 128 blocks. The stored home generator determines both destinations even on a first visit. Joining new worlds requires a client that supports the taller dimensions.

Existing saves keep their original bounds and generation rules. In particular, the previous 35/36/34 family keeps its configured cages at the original heights, with the sample trial chamber’s Breeze at Y 27. Generators 31/33/34 and 28/29/30 retain their earlier cage behavior.

In a new world, look for the ancient city at 568, −27, −136 and the trial chamber at 104, −38, 200. Mines and monster rooms can also extend below zero. Rock galleries connect to some existing tunnels. The terrain uses RustCraft’s seed fields, ore rules and site selection. Matching build limits alone does not reproduce a reference world’s terrain or feature positions.

Each column enumerates nearby candidates, including starts across its borders. The planner uses signed coordinates, separate placement and layout seeds, biome and height checks, and a fixed priority for intersecting volumes. It protects the spawn clearing, separates outposts from villages and can reject a whole site before it writes a block. Foundations blend into nearby slopes. Buried rooms carve their own space. The drawing pass clips writes to the current column without generating neighbors.

## Compare individual blocks

Use [Studio’s block comparison guide](structure-qa.md) to export a sample from the same preview used by the inspector and compare it to a supplied reference. Use the current list to find an index, as catalog positions can change between versions.

## Verify a change

Run the following from the workspace root.

```sh
cargo test --locked -p rustcraft-voxel --lib -- structures:: templates:: --nocapture
cargo test --locked -p rustcraft-voxel --test natural --test millwater
cargo test --locked -p rustcraft-survival --lib -- life::validation::sites spawners::generated
cargo test --locked -p rustcraft-native --features item-studio --bin rustcraft-native -- renderer::studio::structures:: --include-ignored --test-threads=1
cargo test --locked -p rustcraft-net --lib realm::millwater_tests
```

The Studio test looks up each pinned start through the planner, requests real columns in reverse order and checks the displayed blocks and chest sources. A changed seed or footprint must be verified in a generated world before updating a sample. The same suite checks usable doors, the trap, gate landings, portal repair and previously overlapping underground rooms.
