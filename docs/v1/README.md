# RustCraft v1 • the November 2011 target

The reference is the public desktop release of **Minecraft Java Edition 1.0.0**, launched on November 18, 2011 at MINECON in Las Vegas. The launcher calls the build `1.0`. A player could begin with an empty inventory, build a home, survive the night, travel through three dimensions, defeat the dragon, and return to keep building. Creative construction, redstone machines and playing on a persistent server were independent reasons to play. All four experiences belong in a feature-parity target. [Mojang/Xbox retrospective](https://news.xbox.com/en-us/2024/05/17/minecraft-15-years-most-important-moments/) · [Launch-day PCWorld walkthrough](https://www.pcworld.com/article/478402/getting_started_with_minecraft.html) · [GameSpot’s November 2011 PC review](https://www.gamespot.com/reviews/minecraft-review/1900-6346734/)

| Read next | What it answers |
| --- | --- |
| [Creature behavior](mob-behavior.md) | What does each creature do, and how can I check its behavior in solo and multiplayer worlds? |
| [Copper Lake build and performance](lantern.md) | What changed in the native game since the published preview, and how did the movement and crowd tests perform? |
| [Held items and block feedback](creative-visuals.md) | How do I check the grip, swing, block selection, break effects and pickup lighting? |
| [Moving blocks and inventory](moving-blocks.md) | Which timing, save, placement and transfer checks run for the browser and host? |
| [Simulation and multiplayer stress tests](simulation-stress.md) | How do I load-test TNT, moving redstone machines, farms and a dedicated server with up to 32 players? |
| [Native preview playtest record](native-candidate.md) | What can I play in RustCraft 1.0.0-preview.1, what does seed 64 demonstrate, and where does launch fidelity remain open? |
| [Launch catalog](launch-catalog.md) | Which modes, materials, world rules, creatures, machines, interfaces and multiplayer behaviors could a player encounter? |
| [Content and recipe census](reference/README.md) | Which numeric records, ingredient grids, stack limits, fuel times, achievement prerequisites, furnace conversions, biomes and enchantment levels did this exact client register? |
| [RustCraft gap analysis and release gates](roadmap.md) | Which parts of the native preview can carry forward? What would demonstrate parity on Windows, macOS and Linux? |

## Fixing the reference version

| Event or artifact | How to use it |
| --- | --- |
| September 2011, Beta 1.8 | The Adventure Update already supplied hunger, sprinting, a Creative mode, ravines, villages, strongholds and mineshafts. A checklist made solely from 1.0 additions misses the first-night game. [Beta 1.8 release record](https://minecraft.wiki/w/Java_Edition_Beta_1.8) |
| Autumn 2011, six Beta 1.9 prereleases and two release candidates | These explain when brewing, enchanting, breeding and the End developed. Verify the shipped behavior against the final build. The separately archived MINECON demonstration build also differs from the public client. [1.0.0 release history](https://minecraft.wiki/w/Java_Edition_1.0.0) |
| November 17, 22:00 UTC | Mojang’s version record gives this value for both its release-time field and the build’s historical timestamp. This is an archive identifier. [Pinned launcher metadata](https://piston-meta.mojang.com/v1/packages/75062586b830dd5160f13f1c9130eb365e01f1b9/1.0.json) |
| November 18, public launch | The Las Vegas audience saw the lever pulled at MINECON. Contemporary coverage describes entering a seed, harvesting wood, managing hunger, building shelter, playing Creative and hosting with friends. [IGN event footage](https://www.youtube.com/watch?v=B_14UuARmIs) · [PCWorld](https://www.pcworld.com/article/478402/getting_started_with_minecraft.html) · [GameSpot](https://www.gamespot.com/reviews/minecraft-review/1900-6346734/) |
| November 24, 1.0.1 | A server-only patch addressed login/crash issues. Keep recordings identified by client **and** server build. The launch wire protocol was 22. [1.0.1](https://minecraft.wiki/w/Java_Edition_1.0.1) · [1.0.0](https://minecraft.wiki/w/Java_Edition_1.0.0) |

## What the evidence establishes

The strongest evidence for a fixed table is the publisher’s archive. We verified the client SHA-1, measured its initialized registries headlessly, and cross-checked historical recipes. For public behavior we used contemporary footage and reporting. For changes between versions we used the release and individual mechanic histories. For RustCraft we inspected the native preview at commit `3f4aaa3f9cdb0e28f26b407f4bdd2d16a9f60189`. [Archive and measurement method](reference/README.md) · [Native preview source](https://github.com/Breadstick-Labs/RustCraft/tree/3f4aaa3f9cdb0e28f26b407f4bdd2d16a9f60189)

| Verified launch census | Count | Meaning |
| --- | ---: | --- |
| Block IDs | 122 | Includes flowing/still fluids, placed forms and technical states. Air occupies an empty registry slot at zero. |
| Item IDs | 260 | Includes the 122 block-item slots. Metadata can distinguish several variants within one ID. |
| Crafting recipes | 174 | 137 shaped and 37 shapeless entries. An individual registration can match multiple arrangements or materials. |
| Furnace conversions | 15 | Additional to the crafting table. Brewing and the special repair operation have their own rules. |
| Biome definitions | 16 | Twelve ordinary Overworld generator entries, two dimension entries and two unused definitions. |
| Entity IDs | 39 | Includes 22 normal-play mob types, plus objects, projectiles and internal/unused entries. |
| Enchantments / achievements | 17 / 27 | The enchantment table and the launch achievement tree are separate progression systems. |

## The proposed RustCraft target

A fidelity run should start in a seeded **3D first-person block world** and reach the credits entirely through ordinary Survival actions. The same build should support Creative construction, single-player Hardcore, persistent multiplayer, and the activities in the catalog. Use original Rust code, presentation, sounds and ending text. The reference quantities, progression dependencies and observable interactions provide acceptance criteria. The proposed contract does not require matching Java saves, its network protocol or the terrain at Mojang’s exact numeric coordinates.

The native preview already has a working game with materially different rules. Its side-view island runs on structural loads, ice fracture and daily thaw, with no rainfall or spontaneous material spawning. Keep that save lineage playable under a named island ruleset. A proposed, separately versioned **launch ruleset** uses 3D terrain, ordinary blocks that stay where placed, and historical mob and weather behavior. Weather in this ruleset does not continuously pour water blocks into the world. The [roadmap](roadmap.md) spells out the remaining product decision and how to test both paths.

No interactive side-by-side playthrough or original dedicated-server session was conducted for this study. Loot weights, procedural distributions, some metadata subvariants, exact AI and event order still need reference measurements. The [verification backlog](roadmap.md#reference-measurements-still-needed) assigns those measurements to playable milestones.
