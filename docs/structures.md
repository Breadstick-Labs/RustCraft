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
| Nether | −72, 43, −200 | Cross the bastion bridge and explore the lava vault. |
| End | 60, 67, 0 | Stand on the central light to travel to 1152, 64, 0. Step back onto the corresponding light to return. Both landing spaces must be clear. |
| End | −936, 64, −1192 | Climb the outer island city and cross the bridges to its caches. |

## Catalog

| Area | Samples |
| --- | --- |
| Settlements | Plains, desert, savanna, taiga, snowy and abandoned villages, plus Millwater Wharf and Hall |
| Inland | Pillager outpost, woodland mansion, swamp hut, igloo, desert and jungle pyramids, abandoned camp, desert well, ruined portal |
| Below ground | Stronghold, monster room, mineshaft, ancient city, trial chambers, trail ruins, fossil, crystal geode |
| Coast and ocean | Buried treasure, shipwreck, warm and cold ruins, monument, iceberg |
| Nether | Fortress, bastion remnant, fossil, ruined portal |
| End | Arrival platform, spike, gateway, city, post-fight fountain |

The catalog contains 39 terrain examples and one event. Studio shows the fountain on an unmodified island. The dragon encounter checks for space and can move the actual reward around player edits.

RustCraft uses its own dimensions, layouts, encounter rules and block palette. The city uses crimson trim, the fossils use calcite and the geode uses colored glass. Spawners and caches use existing survival mechanics. Specialized encounters, archaeology, trial keys and vaults, explorer maps and a wired jungle puzzle remain separate work. The catalog groups variants and shows one sample of each entry.

## How placement works

Fresh structured saves use generator 28, with 29 for the Nether and 30 for the End. The stored home generator determines both destinations even on a first visit. Older saves keep their original terrain. Wilderness stays on version 27. A peer joining a new structured world needs support for the three new versions.

Each column enumerates nearby candidates, including starts across its borders. The planner uses signed coordinates, separate placement and layout seeds, biome and height checks, and a fixed priority for intersecting volumes. It protects the spawn route, separates outposts from villages and can reject a whole site before it writes a block. Foundations blend into nearby slopes. Buried rooms carve their own space. The drawing pass clips writes to the current column without generating neighbors.

## Verify a change

Run the following from the workspace root.

```sh
cargo test --locked -p rustcraft-voxel --lib structures:: -- --nocapture
cargo test --locked -p rustcraft-survival --lib life::validation::sites
cargo test --locked -p rustcraft-net --lib realm::millwater_tests
```

The Studio test looks up each pinned start through the planner, requests real columns in reverse order and checks the displayed blocks and chest sources. A changed seed or footprint must be verified in a generated world before updating a sample. The same suite checks usable doors, the trap, gate landings, portal repair and previously overlapping underground rooms.
