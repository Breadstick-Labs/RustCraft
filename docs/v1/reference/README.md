# Launch reference data

[Source keys and direct links](../../roadmap/citations.md)

These four UTF-8 CSVs record facts from Mojang’s public `1.0` client. They can drive Rust data fixtures or be opened in a spreadsheet. The numbers are **historical reference IDs**. RustCraft can choose stable IDs of its own and map them in tests. [Publisher’s version record](https://piston-meta.mojang.com/v1/packages/75062586b830dd5160f13f1c9130eb365e01f1b9/1.0.json)

| File | Contents |
| --- | --- |
| [content.csv](content.csv) | 260 distinct item slots, with the matching block key for all 122 occupied block slots. Numeric ID, readable name and observed lookup keys, stack capacity, maximum damage value and furnace fuel ticks. |
| [recipes.csv](recipes.csv) | 174 crafting registrations and 15 furnace conversions, each with ingredient IDs, metadata, dimensions, output count and readable names. |
| [world-registry.csv](world-registry.csv) | 16 biome definitions, 39 entity IDs and 17 enchantments with their minimum and maximum levels. Launch-role annotations distinguish reachable mobs, other entities and unused definitions. |
| [achievements.csv](achievements.csv) | The 27 registered achievement goals, prerequisite links and map positions. The inventory goal has no parent. |

## Mechanism measurements

The launch client's torch class `ku` schedules a change after two game ticks. It counts eight switch-offs at one location within 100 game ticks. Later releases shortened the window to 60 ticks. A level three-way rail junction routes a cart from its stem toward the south or east while unpowered and takes the other arm when powered. The Rust fixture drives a fueled minecart through both routes. [Torch history · `wiki:Redstone_Torch#History`](../../roadmap/citations.md) · [Rail junctions · `wiki:South-east_rule`](../../roadmap/citations.md)

The voxel simulation maps each occupied launch block ID to the result of `yy.k[id].a((ia)null)` from the verified client archive. Examples include 0.5 for dirt, 3 for iron ore, 6 for stone, 100 for still water and 1200 for obsidian. Charge changes a creeper's game explosion power from 3 to 6. The terrain implementation samples the launch direction grid and applies these measured block values along each path. RustCraft seeds the random part of each ray from its own world and tick. The entity exposure fixture samples multiple points across a player's body. [Virtual block implementation](../../../voxel/src/machines/blast.rs) · [Native fixtures](../../../survival/tests/mechanism_fidelity.rs) · [Launch mechanics and history · `wiki:Explosion`](../../roadmap/citations.md)

## Read a recipe

In a stack token `id:metadata:count`, `-1` means the crafting matcher accepts any ingredient metadata. An underscore in the readable grid and a dash in the numeric grid represent an empty slot. Within a shaped recipe, vertical bars separate columns and slashes separate rows. For a shapeless recipe, plus signs separate ingredients. A furnace selects by input ID, so the exported input also uses the wildcard marker. The output token always records the actual metadata and stack count.

| Row | Evidence and an implementation test |
| --- | --- |
| C043 | Place an apple in the center of eight gold **blocks**. Collect one golden apple. Eight nuggets do not match. |
| C072 | Two full horizontal rows of three sticks produce **two** fences. |
| C109 | A vertical column of three sheets of paper produces one book. A line laid across the table fails. |
| C143 | In either order, one melon slice and one gold nugget produce one glistering melon. |
| F06 | Smelt a log with fuel and collect item 263 with metadata 1, charcoal. Coal shares the same numeric ID with metadata 0. |

The readable names help with browsing. Use the numeric columns to resolve an ambiguous variant. The two registry columns preserve useful historical surprises. Item 264 uses the key `item.emerald` and displays **Diamond**. A generic block-item entry can exist for a portal, piston part or paired on/off state. Registration alone says nothing about obtaining it in Survival or finding it on the Creative menu. Air is the empty block slot at ID 0. An empty string in a registry column means there was no entry in that registry. The literal `null` records an occupied entry with no lookup key.

The eleven music discs, sixteen wool and dye colors, six slab materials, three wood species and potion metadata illustrate different ways variants were represented. The content table is an ID census with the item key at metadata zero. The recipes preserve the metadata that they consume or produce. Natural access, special interactions, block orientations, damage values, alchemy recipes and every possible potion bit pattern require separate behavioral tests. [Launch changes · `wiki:Java_Edition_1.0.0`](../../roadmap/citations.md) · [Item chronology · `wiki:List_of_items_by_version`](../../roadmap/citations.md) · [Block chronology · `wiki:List_of_blocks_by_version`](../../roadmap/citations.md)

## Provenance and reproduction

1. Look up release `1.0` in the publisher’s version index. The matching JSON has SHA-1 `75062586b830dd5160f13f1c9130eb365e01f1b9`. The release JSON identifies the client, archive size **2,362,837 bytes**, and SHA-1 **b679fea27f2284836202e9365e13a82552092e5d**. Both the checksum and size were checked. Its downloads object supplies a client. [Launcher version index](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json) · [Pinned version JSON](https://piston-meta.mojang.com/v1/packages/75062586b830dd5160f13f1c9130eb365e01f1b9/1.0.json)
2. Inspect the local archive. `lang/en_US.lang` supplies short labels. `lang/stats_US.lang` contains the achievement keys. The initialized client reports 27 achievements and 174 recipes. Headless registry inspection ran on a JDK 21 in a temporary directory. The game window, launcher and multiplayer services were never started.
3. Read the following fields from this exact archive. Record the slot index of each non-null entry. For item lookup keys, construct a count-one stack at metadata zero. For entity IDs, join the numeric-ID-to-class and class-to-name maps. Classify the returned records using launch histories. [Mob chronology · `wiki:List_of_mobs_by_version`](../../roadmap/citations.md) · [Release record · `wiki:Java_Edition_1.0.0`](../../roadmap/citations.md)
4. Visit crafting records in the returned list order. Sort furnace conversions by ascending input ID. For a shaped record use the native width, height and row-major ingredient array. Record the literal input and output counts even when multiple recipes share an output. IDs like C043 identify a row of this snapshot.

| Observation | Exact 1.0 member or resource |
| --- | --- |
| Blocks and items | `yy.k` and `acy.d`. Block key via `p()`, item key via `a(dk)`. |
| Crafting registry | `sl.a().b()`. A shaped `aga` has width `b`, height `c` and input array `d`. Shapeless `bc` has input list `b`. The common `ue.a()` gives the output. |
| Stack facts | `dk.c` holds ID, `dk.e` metadata and `dk.a` count. |
| Stack limits and fuel | On a count-one, metadata-zero stack, `dk.c()` gives maximum stack size and `dk.j()` the stored maximum damage value. The furnace’s `oe.a(dk)` returns fuel duration in game ticks; zero means the furnace rejects that item as fuel. |
| Achievements | `ut.e` contains the registered nodes. `ws.j` points to the prerequisite, `h` and `i` give grid coordinates. Join the localized description to its key in `lang/stats_US.lang`, skipping the empty placeholder. |
| Furnace | `mt.a().b()` maps input IDs to output stacks. Fuel and burn time live outside this table. |
| Biomes and entities | `sr.a` indexes biomes and `sr.r` names them. Entity maps are `afw.c` and `afw.b`. |
| Enchantments | `aef.b` gives occupied slots, `b()` the lookup key, `d()` minimum level and `a()` maximum level. |

An independent check can be run with just a local JDK and a checksum-verified copy named `client.jar`. Save the following as `CountLaunch.java` beside it and run `java -Djava.awt.headless=true --class-path client.jar CountLaunch.java` from that directory. These are optional research tools. The RustCraft build requires no JDK.

```java
import java.util.Arrays;
import java.util.Objects;

class CountLaunch {
    static long occupied(Object[] entries) {
        return Arrays.stream(entries).filter(Objects::nonNull).count();
    }

    public static void main(String[] args) {
        System.out.println("blocks " + occupied(yy.k));
        System.out.println("items " + occupied(acy.d));
        System.out.println("biomes " + occupied(sr.a));
        System.out.println("enchantments " + occupied(aef.b));
        java.util.List<?> recipes = sl.a().b();
        long shaped = recipes.stream().filter(aga.class::isInstance).count();
        System.out.println("shaped " + shaped);
        System.out.println("shapeless " + (recipes.size() - shaped));
        System.out.println("furnace " + mt.a().b().size());
    }
}
```

The census answers what was registered. The [launch catalog](../launch-catalog.md) covers what players could do with it. The [release gates](../roadmap.md) cover how to verify a Rust implementation.
