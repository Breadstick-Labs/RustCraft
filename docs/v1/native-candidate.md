# RustCraft 1.0.0-preview.1 playtest record

RustCraft’s native Survival campaign runs from the first tree in the Overworld to the dragon in the End and back home. The reference is Minecraft Java Edition 1.0.0 from November 2011. The tests below exercise the campaign in segments. An uninterrupted playthrough from an empty inventory to the credits and a full historical parity comparison remain open. [Launch study](README.md) · [Release criteria](roadmap.md)

## Try the first night

Choose **New game**, **Survival**, seed `64`, and leave structures enabled. Look for a tree near spawn. Hold the primary mouse button to break a log and walk over it to collect it. Press **E** to turn logs into planks. Four planks make a crafting table. Place the table and use it to make a wooden pickaxe. Eight cobblestone around an empty center make a furnace. Smelt a log into charcoal using a plank for fuel, then combine charcoal and a stick for torches. Close and light a shelter before nightfall.

The packaged `--smoke-test` starts with an empty pack on this seed. It locates naturally generated resources, uses player inventory actions to craft equipment and enclose a shelter, advances 24,000 simulation ticks, and reopens the native slot. It checks the player’s health, worn pick, torch, roof and furnace. Waypoints skip travel between resources. The preview package workflow ran this scenario on all four desktop targets. [First-night scenario](../../native/src/survival_check.rs) · [Native package workflow](https://github.com/Breadstick-Labs/RustCraft/blob/d3d9fbd2b1e2a9587c18356893f3600e368ed735/.github/workflows/native.yml)

<details>
<summary>Seed 64 landmarks for replaying the resource checks</summary>

Coordinates are in X, Y, Z order. These samples are from the Overworld with structures enabled.

| Resource | Coordinates |
| --- | --- |
| Log | `1, 65, 12` |
| Iron ore | `3, 4, 15` |
| Gravel | `6, 8, 0` |
| Diamond ore | `6, 4, 12` |
| Water | `−32, 60, −32` |
| Lava | `−80, 9, 56` |

</details>

## What the release gates cover

| Gate | Player behavior exercised in this preview |
| --- | --- |
| **G1 · A persistent voxel world** | Seeded 16×16×128 columns generate across positive and negative boundaries. Edited columns survive eviction and restart. A binary checkpoint from the earlier 3D host preserves a sheep, loose items and the owner’s inventory on import. [World tests](../../voxel/tests/world.rs) · [Host checkpoint reader and tests](../../multiplayer/src/realm.rs) |
| **G2 · The first night** | The packaged route above covers natural logs through a lit shelter and a full day. Separate scenarios exercise drowning, hunger, item collection, tool progression and bed use. [Survival tests](../../survival/tests/first_night.rs) · [Beds and stations](../../survival/tests/expedition.rs) |
| **G3 · A buildable, farmable world** | The crafting grid produces all 174 registered recipes. The furnace produces all 15 registered conversions. Other scenarios plant and harvest crops, dye and shear sheep, fish and cook the catch, use a double chest, edit signs and play records. Placed Creative block variants survive reload, including wool colors and slab materials. [Recipe and furnace tests](../../survival/tests/economy.rs) · [Farming and storage](../../survival/tests/living_world.rs) · [Fishing and furnishings](fieldcraft.md) |
| **G4 · Living terrain** | The Overworld has 12 reachable surface biomes. Structure settings control strongholds and other generated sites. Existing water flows when a wall is removed, loose sand falls, and exposed ice in a frozen river forms at night and thaws under the midday sky. Storms, sky and block light feed the simulation. [Terrain fixtures](../../voxel/tests/landscape.rs) · [Climate and weather tests](../../survival/src/environment.rs) |
| **G5 · Machines and travel** | A saved cross-chunk circuit drives a piston. A rapidly switched torch burns out after eight switch-offs in 100 ticks. A furnace cart follows either arm of a powered junction. The game also simulates boats, cart cargo, dispensers and explosions. Cover shields blocks and players in the blast fixture. [Machine play](../../survival/tests/machine_play.rs) · [Circuit and blast fixtures](../../survival/tests/mechanism_fidelity.rs) |
| **G6 · Nether expedition and equipment** | Mining gravel supplies flint. Flint and iron make the tool that lights an obsidian portal. The generated fortress supplies a Blaze whose rod can be collected after combat. Dimension travel, brewing and enchanting have their own fixtures, including effect application and saved equipment. [Campaign supplies](../../survival/tests/campaign_supply.rs) · [Equipment tests](../../survival/tests/equipment.rs) |
| **G7 · Complete Survival** | A naturally spawned Enderman drops the pearl used with blaze powder to craft an Eye. The thrown Eye travels 12 blocks toward the generated stronghold. Separate fixtures charge the 12 frames, exercise crystals and the dragon fight, award 20,000 XP once, leave a dragon egg, and return players through the exit. The two-explorer scenario restarts the host mid-encounter. These checks use waypoints and prepared gear for individual encounters. [Supply chain](../../survival/tests/campaign_supply.rs) · [Dragon encounter](../../survival/src/encounter.rs) · [Two-player checkpoint](../../multiplayer/src/realm.rs) |
| **G8 · Creative, Hardcore and client feedback** | Creative supports a selectable palette and flight. Hardcore persists death and locks the fallen world. The client exposes 27 achievements, statistics, rebindable controls, original audio and texture packs. The native HUD shows the nine-slot hotbar, item art, health, hunger, air, XP and tool wear. [Mode tests](../../survival/tests/modes.rs) · [Native HUD](../../native/src/vital_hud.rs) |
| **G9 · Multiplayer and release** | Two authenticated QUIC clients craft four planks from a harvested log. A late joiner sees the stack in slot 53 of a double chest. Both clients try to take it. After restart, the chest holds one plank, the winner’s pack holds three, and the other pack is empty. Other checks exercise directory loss, chat, operator permissions, RCON, Query and server shutdown. [Shared workshop](../../multiplayer/tests/shared_workshop.rs) · [Independent players and directory](../../multiplayer/tests/cluster.rs) · [Dedicated administration](../../multiplayer/tests/dedicated_admin.rs) |

## Performance on a physical GPU

The Windows lighting build at `19a28d7` ran the native 45.3-second route at 1920×1080 on an RTX 4090 through Vulkan. Seed `9472` used an eight-chunk view radius. Cold terrain reached full residency in 302.35 ms. Frame intervals include completion of the preceding GPU submission. A repeat run on an integrated GPU or a MacBook remains outstanding. [Benchmark procedure](performance.md) · [Measured revision](https://github.com/Breadstick-Labs/RustCraft/pull/20)

| Route stage | Frame interval p95 | Frame interval p99 |
| --- | ---: | ---: |
| Travel through warmed terrain | 0.362 ms | 0.636 ms |
| Stream fresh terrain | 0.367 ms | 0.680 ms |
| Edit a chunk boundary | 0.390 ms | 0.685 ms |

The distributed desktop profile compiles the voxel generator, mesher, simulation and direct multiplayer code at optimization level 3. With the same seed, radius, resolution and graphics adapter, two prepublication runs of the candidate reached full cold residency in 5.004 seconds with the former desktop profile and 0.268 seconds with these settings. On the optimized run the fresh-terrain frame interval was 0.597 ms at p95 and 0.747 ms at p99. The release includes a separate JSON report produced by its packaged Windows executable.

## Where launch fidelity remains open

- **Creatures and combat.** Broad historical comparisons of pathfinding, rare drop and spawn frequencies, knockback distances and exposure by creature shape remain open. The bow and guard tests verify charge, ammunition, tool wear and accepted hits. [Combat tests](../../survival/tests/weapon_use.rs)
- **Building and machines.** Orientation and shape behavior for every placement face, sloped rail junctions and every redstone update order still need comparison with the launch client. [Mechanism measurements](reference/README.md)
- **Furnishings and presentation.** Paintings currently occupy one block. The rod catches fish. Hooking entities remains open. Art, music, credits, terrain seeds, save files and the network protocol are RustCraft originals. [Fieldcraft](fieldcraft.md)
- **Playtesting.** The complete solo route on each platform, paired human playthroughs on listen and dedicated hosts, and every rare achievement trigger remain manual acceptance work. The benchmark above records one Windows graphics configuration. [Historical test plan](roadmap.md)
