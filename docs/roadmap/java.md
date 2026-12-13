# Java release history

[Roadmap](README.md) · [Bedrock, Pocket and New Nintendo 3DS](bedrock.md) · [Water and lava](fluids.md)

Each row links to the evidence for that version. The middle column names an observed change or a published fix. The proposed RustCraft check is a design or regression question. The stage links to the work that would use it. See the [existing launch study](../v1/README.md) for the starting inventory and the [block ID history](https://minecraft.wiki/w/Flattening) for the migration behind 1.13.

**Sources.** The [old launcher news archive](https://mcupdate.tumblr.com/page/6) covers 34 release rows through 1.11. Seven archived Mojang.com articles cover a further 12. Archived developer notices identify server-only 1.0.1 and the changes in 1.8.9. Feedback and Minecraft.net cover all 57 rows from 1.11.1 onward. Years follow the [public release chronology](https://minecraft.wiki/w/Java_Edition_version_history). [Mojang’s launcher manifest](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json) uses build timestamps, which can be earlier. See the [source audit](sources.md#older-java-notes) and [build inventory](java-builds.csv).

**Numbering.** The launcher uses `1.0` for 1.0.0 and omits server-only 1.0.1. The old launcher labels the [1.2.1 launch](https://web.archive.org/web/20120302113924/http://www.mojang.com/2012/03/minecraft-1-2-is-out//) simply 1.2. The manifest classifies the shipped [1.5](https://mcupdate.tumblr.com/post/45267771887/minecraft-15) as a snapshot and lists [1.7.3](https://minecraft.wiki/w/Java_Edition_1.7.3) as a release even though it was a test build for 1.7.4. [One announcement](https://mcupdate.tumblr.com/post/69579395178/minecraft-173-174) covers both 1.7.3 and 1.7.4. The latter receives the release row. The 1.11.1 and 1.11.2 rows likewise share an announcement.

## 2011

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.0](https://mcupdate.tumblr.com/post/13198722495/minecraft-10) | Brewing, enchanting, animal breeding and a final dimension accompany fixes to lava and light. | Repeat the first-night route and keep existing saves playable. | [R1](README.md#r1) |
| [1.0.1](https://web.archive.org/web/20130731192133/https://twitter.com/jeb_/status/139688276922613761) | A server-only patch corrects a login key error and a null pointer failure. | Join the patched host with the unchanged client. | [R2](README.md#r2) |

## 2012

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.1](https://mcupdate.tumblr.com/post/15724702913/minecraft-11) | Flat worlds, selectable languages and Creative spawn eggs arrive. | Keep a flat fixture for reproducible block tests. | [R4](README.md#r4) |
| [1.2.1](https://mcupdate.tumblr.com/post/18550138324/minecraft-12) | The 1.2 release doubles the build limit to 256 and adds jungles, cats and village defenders. | Exercise the top layer and the previous height limit. | [R4](README.md#r4) |
| [1.2.2](https://web.archive.org/web/20120302113924/http://www.mojang.com/2012/03/minecraft-1-2-is-out//) | Birch and pine trees return after going missing in the 1.2 release. | Check biome populations across seeds. | [R4](README.md#r4) |
| [1.2.3](https://mcupdate.tumblr.com/post/18600004768/minecraft-123) | A crash near the height limit and sapling growth above the old ceiling get fixes. | Place and grow a tree above the old ceiling. | [R4](README.md#r4) |
| [1.2.4](https://mcupdate.tumblr.com/post/19734344120/minecraft-124) | Chat gains history and editing. Placing one half block on another becomes easier. | Round-trip slab variants through inventory and saves. | [R3](README.md#r3) |
| [1.2.5](https://mcupdate.tumblr.com/post/20471062706/minecraft-125) | Furnaces gain quick transfers. Creative gains block picking. Use and attack give different results on TNT when holding flint and steel. | Check use versus attack and repeat a transfer with a full hotbar. | [R1](README.md#r1) |
| [1.3.1](https://mcupdate.tumblr.com/post/28481708267/minecraft-131) | An internal server supports LAN sharing. Creative gains inventory search, while trading and adventure play expand. | Run the same interaction locally and on a host. | [R2](README.md#r2) |
| [1.3.2](https://mcupdate.tumblr.com/post/29554961741/minecraft-132) | Fixes address crossing dimensions and unexpected suffocation while submerged. | Make two portal round trips before quitting. | [R4](README.md#r4) |
| [1.4.2](https://mcupdate.tumblr.com/post/34289020110/minecraft-142) | New crops, beacons and a boss arrive. Number keys transfer the hovered item to a hotbar slot. | Design rewards that remain useful at home. | [R6](README.md#r6) |
| [1.4.4](https://mcupdate.tumblr.com/post/35704186352/minecraft-144) | A music disc arrives alongside fixes to falling objects, duplication, and fall damage in shallow water. | Test a jukebox empty, loaded and mined. | [R3](README.md#r3) |
| [1.4.5](https://mcupdate.tumblr.com/post/36134682905/minecraft-145) | LAN sharing and particle placement receive corrections. | Rejoin from the same network after restart. | [R2](README.md#r2) |
| [1.4.6](https://mcupdate.tumblr.com/post/38375290540/minecraft-146) | An optional touch mode covers buttons and inventory. Enchanting books becomes possible. | Cancel a touch drag, reopen the pack and count the items. | [R1](README.md#r1) |

## 2013

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.4.7](https://mcupdate.tumblr.com/post/40091043515/minecraft-147) | Automated effects and multiplayer fireworks get crash fixes. Server lookup waits less. | Apply device effects with no player owner. | [R3](README.md#r3) |
| [1.5](https://mcupdate.tumblr.com/post/45267771887/minecraft-15) | Hoppers, comparators, droppers, quartz and scoreboards expand automation. | Test full outputs, signal strength and item conservation. | [R3](README.md#r3) |
| [1.5.1](https://mcupdate.tumblr.com/post/45905956059/minecraft-151) | Performance improves and fixes address Mac crashes and placing paintings. | Track frame times on both low and high settings. | [R1](README.md#r1) |
| [1.5.2](https://mcupdate.tumblr.com/post/49436600302/minecraft-152) | High-resolution packs run faster and the hosting service receives fixes. | Replay the same workshop under load. | [R3](README.md#r3) |
| [1.6.1](https://mcupdate.tumblr.com/post/54337149404/minecraft-161) | Horses, leads, carpets, compressed fuel and resource packs arrive. | Save and reload a tethered animal and cargo. | [R5](README.md#r5) |
| [1.6.2](https://mcupdate.tumblr.com/post/54905639217/minecraft-162) | Horses clipping walls, animals escaping pens and sprint behavior receive fixes. | Ride next to a wall and dismount into a safe spot. | [R5](README.md#r5) |
| [1.6.4](https://mcupdate.tumblr.com/post/62046814967/minecraft-164) | A world-generation fix comes with guidance to reload important regions before upgrading. | Keep landmark identity across a generator upgrade. | [R4](README.md#r4) |
| [1.7.2](https://mcupdate.tumblr.com/post/65040832258/minecraft-172) | New biomes, trees, flowers and red sand change terrain. Fishing gains more variety. | Walk a route through three biome borders. | [R4](README.md#r4) |
| [1.7.4](https://mcupdate.tumblr.com/post/69579395178/minecraft-173-174) | Changes include streaming support, service menus and rendering beyond eight chunks. | Check that a distant settlement appears as the view distance increases. | [R5](README.md#r5) |

## 2014

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.7.5](https://mcupdate.tumblr.com/post/77895831027/minecraft-175) | Hosted mini-games arrive with server performance improvements. | Check discovery, direct join and reconnect separately. | [R2](README.md#r2) |
| [1.7.6](https://web.archive.org/web/20140413185151/https://mojang.com/2014/04/minecraft-1-7-6/) | A profile change separates this release from servers running 1.7.5 and earlier. | Keep ownership attached to the player key. | [R2](README.md#r2) |
| [1.7.7](https://web.archive.org/web/20140413185151/https://mojang.com/2014/04/minecraft-1-7-6/) | Profile migration at first server startup depends on the host’s online or offline mode. | Restart a populated host with previously saved identities. | [R2](README.md#r2) |
| [1.7.8](https://web.archive.org/web/20140413185151/https://mojang.com/2014/04/minecraft-1-7-6/) | A patch addresses server crashes and player skin handling. | Reconnect with and without custom appearance data. | [R2](README.md#r2) |
| [1.7.9](https://mcupdate.tumblr.com/post/82203913927/minecraft-179) | The client prepares for account renaming before the service allows changes. | Keep ownership stable when a display name changes. | [R2](README.md#r2) |
| [1.7.10](https://mcupdate.tumblr.com/post/89960443749/minecraft-1710) | Hosted worlds gain uploads, player activity monitoring and extra settings. | Document the client and server compatibility boundary. | [R2](README.md#r2) |
| [1.8](https://mcupdate.tumblr.com/post/96439224994/minecraft-18-the-bountiful-update) | Ocean monuments, banners and armor stands arrive. Sponges absorb water again. | Visit a submerged landmark near a border. | [R4](README.md#r4) |
| [1.8.1](https://mcupdate.tumblr.com/post/103461921734/minecraft-181) | A performance and maintenance patch stays compatible with 1.8. | Switch views, dimensions and display modes in sequence. | [R1](README.md#r1) |

## 2015

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.8.2](https://web.archive.org/web/20150219205751/https://mojang.com/2015/02/minecraft-1-8-2-is-now-available/) | Seven test builds lead to a maintenance release compatible with 1.8 and 1.8.1 servers. | Retest client and host combinations while recording slow frames. | [R1](README.md#r1) |
| [1.8.3](https://mcupdate.tumblr.com/post/113776184629/minecraft-183) | Further optimizations and fixes preserve compatibility with earlier 1.8 builds. | Open known-good saves as a release check. | [R2](README.md#r2) |
| [1.8.4](https://mcupdate.tumblr.com/post/116645435739/minecraft-184) | A security maintenance release addresses several issues. | Publish the supported host and client combinations. | [R2](README.md#r2) |
| [1.8.5](https://web.archive.org/web/20150523180752/https://mojang.com/2015/05/minecraft-1-8-5-security-release/) | Security and scoreboard fixes ship together. | Retain the scoreboard state across host upgrades. | [R2](README.md#r2) |
| [1.8.6](https://mcupdate.tumblr.com/post/119922807899/minecraft-186) | A maintenance patch addresses security issues while preserving compatibility with 1.8. | Verify that ordinary players cannot perform operator actions. | [R2](README.md#r2) |
| [1.8.7](https://mcupdate.tumblr.com/post/120767178164/minecraft-187) | Another security update retains the previous network compatibility. | Exercise operator and guest roles after migration. | [R2](README.md#r2) |
| [1.8.8](https://mcupdate.tumblr.com/post/125341593429/minecraft-188) | The update combines security fixes with changes to hosted play. | Check error recovery and checkpoint integrity. | [R2](README.md#r2) |
| [1.8.9](https://web.archive.org/web/20180610213249/https://twitter.com/SeargeDP/status/674573431317405696) | Hosted-world notifications reach the main screen. | Read and dismiss a world notice without disrupting sign-in. | [R2](README.md#r2) |

## 2016

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.9](https://mcupdate.tumblr.com/post/140212919664/minecraft-19-combat-update) | A second hand, action cooldowns, gliding and an expanded destination change travel and equipment. | Check hand priority and give players a way home. | [R6](README.md#r6) |
| [1.9.1](https://web.archive.org/web/20160330191727/https://mojang.com/2016/03/minecraft-191/) | Gliding audio and equipment toughness change. Server performance and memory usage improve. | Keep equipment effects legible in motion. | [R1](README.md#r1) |
| [1.9.2](https://web.archive.org/web/20160330191727/https://mojang.com/2016/03/minecraft-191/) | A same-day correction restores connections to affected servers and hosted worlds. | Pair the exact client and server builds in release checks. | [R2](README.md#r2) |
| [1.9.3](https://web.archive.org/web/20160516005559/http://www.mojang.com/2016/05/minecraft-193/) | Server memory usage, biome caching, pathfinding and sound controls change. | Verify operator actions across world boundaries. | [R2](README.md#r2) |
| [1.9.4](https://web.archive.org/web/20160516005559/http://www.mojang.com/2016/05/minecraft-193/) | Loading an older world no longer triggers a mistaken snapshot warning. | Load a known-good checkpoint and reserve warnings for actual incompatibilities. | [R2](README.md#r2) |
| [1.10](https://mcupdate.tumblr.com/post/145610638294/minecraft-110-the-frostburn-update) | Polar wildlife, regional hostile variants, magma, fossils and structure tools arrive. | Tie hazards and visual clues to a biome. | [R4](README.md#r4) |
| [1.10.1](https://web.archive.org/web/20160623134608/http://www.mojang.com/2016/06/minecraft-1101/) | Updates address farmland positioning and damage to entities when opening old worlds. | Compare outline, step height and standing position. | [R3](README.md#r3) |
| [1.10.2](https://web.archive.org/web/20160623134608/http://www.mojang.com/2016/06/minecraft-1101/) | A hotfix addresses a crash in 1.10.1 involving missing piston state. | Load historic and mid-motion states. | [R3](README.md#r3) |
| [1.11](https://mcupdate.tumblr.com/post/153295057254/minecraft-111-the-exploration-update) | Maps point to new landmarks. Llamas, portable storage, observers and extra travel exits arrive. | Carry discovered goods across a save and travel boundary. | [R6](README.md#r6) |
| [1.11.1](https://www.minecraft.net/en-us/article/minecraft-1112-released) | Boosted gliding and new equipment options extend mobility. | Check a fast route across streaming boundaries. | [R6](README.md#r6) |
| [1.11.2](https://www.minecraft.net/en-us/article/minecraft-1112-released) | The revised launch notice reports a small crash and bug patch. | Retain the preceding client build in upgrade tests. | [R2](README.md#r2) |

## 2017

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.12](https://www.minecraft.net/en-us/article/world-color-released) | Colored building materials, parrots, a recipe book and advancements arrive. | Find an unfamiliar recipe without leaving the game. | [R1](README.md#r1) |
| [1.12.1](https://www.minecraft.net/en-us/article/minecraft-1121-released) | A multiplayer recipe-book issue and credits are corrected. | Have the host validate recipe availability. | [R2](README.md#r2) |
| [1.12.2](https://www.minecraft.net/en-us/article/minecraft-1122-released) | A multiplayer fix and a revised edition logo close the series. | Show the exact edition and build at join time. | [R2](README.md#r2) |

## 2018

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.13](https://feedback.minecraft.net/hc/en-us/articles/360007323492) | Aquatic habitats, swimming, waterlogged blocks, new commands and a block-state overhaul ship together. | Round-trip fluid and solid state in one cell. | [R3](README.md#r3) |
| [1.13.1](https://www.minecraft.net/en-us/article/minecraft-1131-released) | Performance, aquatic behavior and compatibility fixes follow. Support loss and chest ordering receive corrections. | Upgrade an oriented double container. | [R3](README.md#r3) |
| [1.13.2](https://www.minecraft.net/en-us/article/minecraft-java-edition-1132) | World upgrades, startup and creature navigation get faster. | Benchmark both cold migration and ordinary reload. | [R4](README.md#r4) |

## 2019

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.14](https://feedback.minecraft.net/hc/en-us/articles/360027306551) | Village professions, raids, workstations, bamboo and accessibility improvements reshape settlements. | Make a lost job site recoverable. | [R5](README.md#r5) |
| [1.14.1](https://feedback.minecraft.net/hc/en-us/articles/360028025252) | Signal updates, spawning near borders and performance are corrected. | Put a circuit on both sides of a chunk edge. | [R3](README.md#r3) |
| [1.14.2](https://feedback.minecraft.net/hc/en-us/articles/360028919851) | Old lighting is recalculated and region-load diagnostics improve. | Reopen a lit cave after a format change. | [R4](README.md#r4) |
| [1.14.3](https://feedback.minecraft.net/hc/en-us/articles/360030771451) | Crafting repairs return and narrow supports accept more fixtures. | Check placement and removal above a pane. | [R3](README.md#r3) |
| [1.14.4](https://feedback.minecraft.net/hc/en-us/articles/360030780172) | Restocking and pathfinding change. Fast chunk loading and the first-person camera pivot improve. | Revisit a trader after a fast detour. | [R5](README.md#r5) |
| [1.15](https://feedback.minecraft.net/hc/en-us/articles/360037384972) | Bees, hives, honey materials, pollination and dispenser changes arrive. | Observe resource production through one day. | [R5](README.md#r5) |
| [1.15.1](https://feedback.minecraft.net/hc/en-us/articles/360038054332) | Rendering diverse block states gets faster, with improved handling of invalid biome data. | Measure a chunk densely filled with variants. | [R4](README.md#r4) |

## 2020

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.15.2](https://feedback.minecraft.net/hc/en-us/articles/360038800232) | Hive disturbance, patrol and trader spawn options and inventory lighting change. | Verify each world option after restart. | [R5](README.md#r5) |
| [1.16](https://feedback.minecraft.net/hc/en-us/articles/360044911972) | New Nether regions, materials, travel creatures and ruined portals create new routes. | Check return travel across differently generated terrain. | [R4](README.md#r4) |
| [1.16.1](https://feedback.minecraft.net/hc/en-us/articles/34595576709133) | Hosted-world stability receives a quick patch. | Rejoin while others remain online. | [R2](README.md#r2) |
| [1.16.2](https://feedback.minecraft.net/hc/en-us/articles/360047630831) | Camera effects and chat rate become adjustable. A new bastion guard appears in the Nether. | Check reduced motion when sprinting or traveling. | [R1](README.md#r1) |
| [1.16.3](https://feedback.minecraft.net/hc/en-us/articles/34595687730829) | An item duplication problem and navigation for several Nether creatures are fixed. | Track a gift through creature removal. | [R5](README.md#r5) |
| [1.16.4](https://feedback.minecraft.net/hc/en-us/articles/360052100531) | A social screen and chat filtering controls arrive. | Distinguish a session mute from saved permissions. | [R2](README.md#r2) |

## 2021

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.16.5](https://feedback.minecraft.net/hc/en-us/articles/360055096392) | Two stability fixes preserve the preceding network protocol. | Record supported versions alongside the host update. | [R2](README.md#r2) |
| [1.17](https://feedback.minecraft.net/hc/en-us/articles/4402626897165) | Copper, dripstone, crystals, powder snow, cauldrons and new cave wildlife arrive before the full terrain overhaul. | Exercise slow changes and scheduled fluid collection. | [R3](README.md#r3) |
| [1.17.1](https://feedback.minecraft.net/hc/en-us/articles/4404449719949) | Breeding, drops and powder-snow behavior receive adjustments. | Count products across breeding and resource collection. | [R5](README.md#r5) |
| [1.18](https://feedback.minecraft.net/hc/en-us/articles/4415128577293) | Wider vertical limits, new mountains, aquifers, cave shapes and terrain blending transform exploration. | Travel through old and new terrain after migration. | [R4](README.md#r4) |
| [1.18.1](https://feedback.minecraft.net/hc/en-us/articles/4416161161101) | Slow connections get fewer timeouts and fog uses a new distance calculation. | Test slow joins and view distance separately. | [R2](README.md#r2) |

## 2022

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.18.2](https://feedback.minecraft.net/hc/en-us/articles/4531177623437) | Tags, feature placement, seed handling and experimental generation options change. | Keep zero a reproducible seed. | [R4](README.md#r4) |
| [1.19](https://feedback.minecraft.net/hc/en-us/articles/6731464524941) | Mangroves, mud, frogs, deep ruins, vibration-sensitive hazards and a recovery compass arrive. | Offer an understandable way back to lost gear. | [R6](README.md#r6) |
| [1.19.1](https://feedback.minecraft.net/hc/en-us/articles/34593554333197) | Chat trust and reporting arrive alongside music-driven creature duplication. | Make moderation state clear to each participant. | [R2](README.md#r2) |
| [1.19.2](https://feedback.minecraft.net/hc/en-us/articles/8204540058253) | Chat disconnects and a crash in the social screen are fixed. | Keep a multiplayer session alive through menu changes. | [R2](README.md#r2) |
| [1.19.3](https://feedback.minecraft.net/hc/en-us/articles/11280166737293) | The Creative inventory is reorganized. Feature experiments, skins, wood sounds and accessibility controls change. | Search for a variant and switch tabs without losing selection. | [R1](README.md#r1) |

## 2023

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.19.4](https://feedback.minecraft.net/hc/en-us/articles/13987663727757) | Held gear can replace worn gear directly. Jukeboxes, horse breeding and damage camera tilt change. | Keep both stacks during an equipment swap. | [R1](README.md#r1) |
| [1.20](https://feedback.minecraft.net/hc/en-us/articles/16499677456781) | Archaeology, decoration, camels, new plants and equipment trims expand ways to personalize a journey. | Return with a persistent, displayable reward. | [R6](README.md#r6) |
| [1.20.1](https://feedback.minecraft.net/hc/en-us/articles/34595082538637) | Disk permissions, joining cancellation and invitation menus get fixes. | Cancel and retry a join without restarting. | [R2](README.md#r2) |
| [1.20.2](https://feedback.minecraft.net/hc/en-us/articles/19703470383757) | Player reporting expands and networking, creature reach and vibration rules change. | Verify a delayed action still has a valid target. | [R2](README.md#r2) |
| [1.20.3](https://feedback.minecraft.net/hc/en-us/articles/21968446892173) | Decorated pots accept contents and break on impact. A held shield tracks look direction in third person. | Test break, drop and observer agreement. | [R3](README.md#r3) |
| [1.20.4](https://feedback.minecraft.net/hc/en-us/articles/22046600558221) | An urgent patch stops pots losing their contents after reload. | Restore a filled container and count every item. | [R2](README.md#r2) |

## 2024

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.20.5](https://feedback.minecraft.net/hc/en-us/articles/26136167989005) | Armadillos, wolf equipment and variants arrive alongside structured item components. | Preserve custom item data when splitting stacks. | [R3](README.md#r3) |
| [1.20.6](https://feedback.minecraft.net/hc/en-us/articles/26295913311885) | An upgrade fix preserves carried items and their slot positions on trader animals. | Check occupied and empty slots through conversion. | [R2](README.md#r2) |
| [1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917) | Underground trials, wave spawners, individual reward vaults and automated crafting introduce new loops. | Award a shared challenge once per eligible player. | [R6](README.md#r6) |
| [1.21.1](https://feedback.minecraft.net/hc/en-us/articles/29100721259021) | Server stability and additional language support follow. | Reconnect using a localized client. | [R2](README.md#r2) |
| [1.21.2](https://feedback.minecraft.net/hc/en-us/articles/31261174284557) | Bundles hold mixed items and expose their contents inside inventory. | Check mixed stack capacity and removal order. | [R1](README.md#r1) |
| [1.21.3](https://feedback.minecraft.net/hc/en-us/articles/31289611893645) | Pack-dependent joins and fish sizing in upgraded saves are fixed. | Load an older entity and join with a custom pack. | [R2](README.md#r2) |
| [1.21.4](https://feedback.minecraft.net/hc/en-us/articles/32385811139085) | A new forest has pale wood, resin, flowers and a creature linked to a block. | Keep linked terrain and creature state consistent. | [R4](README.md#r4) |

## 2025

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.21.5](https://feedback.minecraft.net/hc/en-us/articles/35298208390797) | Animal variants depend on climate. Plants, ambient sound and spawn-egg readability change. | Recognize species and habitat without relying on color. | [R5](README.md#r5) |
| [1.21.6](https://feedback.minecraft.net/hc/en-us/articles/37432144057997) | A flying mount, harnesses and a locator bar support group travel. | Separate group navigation cues from private location. | [R6](README.md#r6) |
| [1.21.7](https://feedback.minecraft.net/hc/en-us/articles/37749451341965) | A painting and a rare music reward accompany crash fixes. | Verify a collectible stays available after a reload. | [R6](README.md#r6) |
| [1.21.8](https://feedback.minecraft.net/hc/en-us/articles/38129892058893) | A graphics hotfix addresses freezes and texture corruption on specific Intel hardware. | Run a long session on integrated graphics. | [R1](README.md#r1) |
| [1.21.9](https://feedback.minecraft.net/hc/en-us/articles/39966147272589) | Copper storage, sorting, shelves and equipment arrive along with server management and chat drafts. | Interrupt sorting and verify counts on reconnect. | [R3](README.md#r3) |
| [1.21.10](https://feedback.minecraft.net/hc/en-us/articles/40290064247693) | Piston contact, movement through slow blocks and chunk loads during teleport are corrected. | Move cargo at a streaming boundary. | [R3](README.md#r3) |
| [1.21.11](https://feedback.minecraft.net/hc/en-us/articles/41809981427213) | Aquatic and desert mounts, natural undead riders and texture filtering options arrive. | Test a mounted transition between water and shore. | [R5](README.md#r5) |

## 2026

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [26.1](https://feedback.minecraft.net/hc/en-us/articles/44551668333837) | Young animals receive distinct looks and sounds, and growth can be paused. | Save, reload and resume a growth state. | [R5](README.md#r5) |
| [26.1.1](https://feedback.minecraft.net/hc/en-us/articles/44759148669325) | A hotfix restores chat reporting when chat is enabled. | Check chat settings against available actions. | [R2](README.md#r2) |
| [26.1.2](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-1-2) | The publisher reports critical corrections without listing individual changes. | Track the patch without inferring a particular feature. | [R2](README.md#r2) |
| [26.2](https://feedback.minecraft.net/hc/en-us/articles/46690753273997) | Sulfur caves and springs add reactive materials and a creature that absorbs blocks. A friends list arrives. | Check terrain interaction and feedback near pools. | [R4](README.md#r4) |
| [26.3](https://feedback.minecraft.net/hc/en-us/articles/48913133328013) | A forest, abandoned camps, new maps, bedding and trail discoveries expand overland trips. | Find a destination from environmental clues. | [R6](README.md#r6) |
| [26.4](https://feedback.minecraft.net/hc/en-us/articles/51002078163085) | Ice caves, brittle surfaces, new masonry, cold hazards and jukebox playlists arrive. | Check that dangerous surfaces read clearly in low light. | [R4](README.md#r4) |
