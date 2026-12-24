# RustCraft v1 data tables

These UTF-8 fixtures use historical reference IDs. Match the registry and metadata before comparing them with current gameplay.

| File | Contents |
| --- | --- |
| [content.csv](content.csv) | 260 distinct item slots, with the matching block key for all 122 occupied block slots. Numeric ID, readable name and observed lookup keys, stack capacity, maximum damage value and furnace fuel ticks. |
| [recipes.csv](recipes.csv) | 174 crafting registrations and 15 furnace conversions, each with ingredient IDs, metadata, dimensions, output count and readable names. |
| [world-registry.csv](world-registry.csv) | 16 biome definitions, 39 entity IDs and 17 enchantments with their minimum and maximum levels. Launch-role annotations distinguish reachable mobs, other entities and unused definitions. |
| [achievements.csv](achievements.csv) | The 27 registered achievement goals, prerequisite links and map positions. The inventory goal has no parent. |
