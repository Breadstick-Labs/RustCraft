# Java release history

[Roadmap](README.md) · [Bedrock, Pocket and New Nintendo 3DS](bedrock.md) · [Water and lava](fluids.md) · [Source keys and direct links](citations.md)

Each row cites the evidence for that version. The middle column names an observed change or a published fix. The proposed RustCraft check is a design or regression question. The stage links to the work that would use it. See the [existing launch study](../v1/README.md) for the starting inventory and the [block ID history · `wiki:Flattening`](citations.md) for the migration behind 1.13.

**Sources.** The [old launcher news archive](https://mcupdate.tumblr.com/page/6) covers 34 release rows through 1.11. Seven archived Mojang.com articles cover a further 12. Archived developer notices identify server-only 1.0.1 and the changes in 1.8.9. Feedback and publisher announcements cover all 57 rows from 1.11.1 onward. Years follow the [public release chronology · `wiki:Java_Edition_version_history`](citations.md). [Mojang’s launcher manifest](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json) uses build timestamps, which can be earlier. See the [source audit](sources.md#older-java-notes) and [build inventory](java-builds.csv).

**Numbering.** The launcher uses `1.0` for 1.0.0 and omits server-only 1.0.1. The old launcher labels the [1.2.1 launch · `archive:20120302113924`](citations.md) simply 1.2. The manifest classifies the shipped [1.5 · `launcher:45267771887/15`](citations.md) as a snapshot and lists [1.7.3 · `wiki:Java_Edition_1.7.3`](citations.md) as a release even though it was a test build for 1.7.4. [One announcement · `launcher:69579395178/173-174`](citations.md) covers both 1.7.3 and 1.7.4. The latter receives the release row. The 1.11.1 and 1.11.2 rows likewise share an announcement.

## 2011

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.0 · `launcher:13198722495/10`](citations.md) | Brewing, enchanting, animal breeding and a final dimension accompany fixes to lava and light. | Repeat the first-night route and keep existing saves playable. | [R1](README.md#r1) |
| [1.0.1](https://web.archive.org/web/20130731192133/https://twitter.com/jeb_/status/139688276922613761) | A server-only patch corrects a login key error and a null pointer failure. | Join the patched host with the unchanged client. | [R2](README.md#r2) |

## 2012

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.1 · `launcher:15724702913/11`](citations.md) | Flat worlds, selectable languages and Creative spawn eggs arrive. | Keep a flat fixture for reproducible block tests. | [R4](README.md#r4) |
| [1.2.1 · `launcher:18550138324/12`](citations.md) | The 1.2 release doubles the build limit to 256 and adds jungles, cats and village defenders. | Exercise the top layer and the previous height limit. | [R4](README.md#r4) |
| [1.2.2 · `archive:20120302113924`](citations.md) | Birch and pine trees return after going missing in the 1.2 release. | Check biome populations across seeds. | [R4](README.md#r4) |
| [1.2.3 · `launcher:18600004768/123`](citations.md) | A crash near the height limit and sapling growth above the old ceiling get fixes. | Place and grow a tree above the old ceiling. | [R4](README.md#r4) |
| [1.2.4 · `launcher:19734344120/124`](citations.md) | Chat gains history and editing. Placing one half block on another becomes easier. | Round-trip slab variants through inventory and saves. | [R3](README.md#r3) |
| [1.2.5 · `launcher:20471062706/125`](citations.md) | Furnaces gain quick transfers. Creative gains block picking. Use and attack give different results on TNT when holding flint and steel. | Check use versus attack and repeat a transfer with a full hotbar. | [R1](README.md#r1) |
| [1.3.1 · `launcher:28481708267/131`](citations.md) | An internal server supports LAN sharing. Creative gains inventory search, while trading and adventure play expand. | Run the same interaction locally and on a host. | [R2](README.md#r2) |
| [1.3.2 · `launcher:29554961741/132`](citations.md) | Fixes address crossing dimensions and unexpected suffocation while submerged. | Make two portal round trips before quitting. | [R4](README.md#r4) |
| [1.4.2 · `launcher:34289020110/142`](citations.md) | New crops, beacons and a boss arrive. Number keys transfer the hovered item to a hotbar slot. | Design rewards that remain useful at home. | [R6](README.md#r6) |
| [1.4.4 · `launcher:35704186352/144`](citations.md) | A music disc arrives alongside fixes to falling objects, duplication, and fall damage in shallow water. | Test a jukebox empty, loaded and mined. | [R3](README.md#r3) |
| [1.4.5 · `launcher:36134682905/145`](citations.md) | LAN sharing and particle placement receive corrections. | Rejoin from the same network after restart. | [R2](README.md#r2) |
| [1.4.6 · `launcher:38375290540/146`](citations.md) | An optional touch mode covers buttons and inventory. Enchanting books becomes possible. | Cancel a touch drag, reopen the pack and count the items. | [R1](README.md#r1) |

## 2013

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.4.7 · `launcher:40091043515/147`](citations.md) | Automated effects and multiplayer fireworks get crash fixes. Server lookup waits less. | Apply device effects with no player owner. | [R3](README.md#r3) |
| [1.5 · `launcher:45267771887/15`](citations.md) | Hoppers, comparators, droppers, quartz and scoreboards expand automation. | Test full outputs, signal strength and item conservation. | [R3](README.md#r3) |
| [1.5.1 · `launcher:45905956059/151`](citations.md) | Performance improves and fixes address Mac crashes and placing paintings. | Track frame times on both low and high settings. | [R1](README.md#r1) |
| [1.5.2 · `launcher:49436600302/152`](citations.md) | High-resolution packs run faster and the hosting service receives fixes. | Replay the same workshop under load. | [R3](README.md#r3) |
| [1.6.1 · `launcher:54337149404/161`](citations.md) | Horses, leads, carpets, compressed fuel and resource packs arrive. | Save and reload a tethered animal and cargo. | [R5](README.md#r5) |
| [1.6.2 · `launcher:54905639217/162`](citations.md) | Horses clipping walls, animals escaping pens and sprint behavior receive fixes. | Ride next to a wall and dismount into a safe spot. | [R5](README.md#r5) |
| [1.6.4 · `launcher:62046814967/164`](citations.md) | A world-generation fix comes with guidance to reload important regions before upgrading. | Keep landmark identity across a generator upgrade. | [R4](README.md#r4) |
| [1.7.2 · `launcher:65040832258/172`](citations.md) | New biomes, trees, flowers and red sand change terrain. Fishing gains more variety. | Walk a route through three biome borders. | [R4](README.md#r4) |
| [1.7.4 · `launcher:69579395178/173-174`](citations.md) | Changes include streaming support, service menus and rendering beyond eight chunks. | Check that a distant settlement appears as the view distance increases. | [R5](README.md#r5) |

## 2014

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.7.5 · `launcher:77895831027/175`](citations.md) | Hosted mini-games arrive with server performance improvements. | Check discovery, direct join and reconnect separately. | [R2](README.md#r2) |
| [1.7.6 · `archive:20140413185151`](citations.md) | A profile change separates this release from servers running 1.7.5 and earlier. | Keep ownership attached to the player key. | [R2](README.md#r2) |
| [1.7.7 · `archive:20140413185151`](citations.md) | Profile migration at first server startup depends on the host’s online or offline mode. | Restart a populated host with previously saved identities. | [R2](README.md#r2) |
| [1.7.8 · `archive:20140413185151`](citations.md) | A patch addresses server crashes and player skin handling. | Reconnect with and without custom appearance data. | [R2](README.md#r2) |
| [1.7.9 · `launcher:82203913927/179`](citations.md) | The client prepares for account renaming before the service allows changes. | Keep ownership stable when a display name changes. | [R2](README.md#r2) |
| [1.7.10 · `launcher:89960443749/1710`](citations.md) | Hosted worlds gain uploads, player activity monitoring and extra settings. | Document the client and server compatibility boundary. | [R2](README.md#r2) |
| [1.8 · `launcher:96439224994/18-the-bountiful-update`](citations.md) | Ocean monuments, banners and armor stands arrive. Sponges absorb water again. | Visit a submerged landmark near a border. | [R4](README.md#r4) |
| [1.8.1 · `launcher:103461921734/181`](citations.md) | A performance and maintenance patch stays compatible with 1.8. | Switch views, dimensions and display modes in sequence. | [R1](README.md#r1) |

## 2015

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.8.2 · `archive:20150219205751`](citations.md) | Seven test builds lead to a maintenance release compatible with 1.8 and 1.8.1 servers. | Retest client and host combinations while recording slow frames. | [R1](README.md#r1) |
| [1.8.3 · `launcher:113776184629/183`](citations.md) | Further optimizations and fixes preserve compatibility with earlier 1.8 builds. | Open known-good saves as a release check. | [R2](README.md#r2) |
| [1.8.4 · `launcher:116645435739/184`](citations.md) | A security maintenance release addresses several issues. | Publish the supported host and client combinations. | [R2](README.md#r2) |
| [1.8.5 · `archive:20150523180752`](citations.md) | Security and scoreboard fixes ship together. | Retain the scoreboard state across host upgrades. | [R2](README.md#r2) |
| [1.8.6 · `launcher:119922807899/186`](citations.md) | A maintenance patch addresses security issues while preserving compatibility with 1.8. | Verify that ordinary players cannot perform operator actions. | [R2](README.md#r2) |
| [1.8.7 · `launcher:120767178164/187`](citations.md) | Another security update retains the previous network compatibility. | Exercise operator and guest roles after migration. | [R2](README.md#r2) |
| [1.8.8 · `launcher:125341593429/188`](citations.md) | The update combines security fixes with changes to hosted play. | Check error recovery and checkpoint integrity. | [R2](README.md#r2) |
| [1.8.9](https://web.archive.org/web/20180610213249/https://twitter.com/SeargeDP/status/674573431317405696) | Hosted-world notifications reach the main screen. | Read and dismiss a world notice without disrupting sign-in. | [R2](README.md#r2) |

## 2016

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.9 · `launcher:140212919664/19-combat-update`](citations.md) | A second hand, action cooldowns, gliding and an expanded destination change travel and equipment. | Check hand priority and give players a way home. | [R6](README.md#r6) |
| [1.9.1 · `archive:20160330191727`](citations.md) | Gliding audio and equipment toughness change. Server performance and memory usage improve. | Keep equipment effects legible in motion. | [R1](README.md#r1) |
| [1.9.2 · `archive:20160330191727`](citations.md) | A same-day correction restores connections to affected servers and hosted worlds. | Pair the exact client and server builds in release checks. | [R2](README.md#r2) |
| [1.9.3 · `archive:20160516005559`](citations.md) | Server memory usage, biome caching, pathfinding and sound controls change. | Verify operator actions across world boundaries. | [R2](README.md#r2) |
| [1.9.4 · `archive:20160516005559`](citations.md) | Loading an older world no longer triggers a mistaken snapshot warning. | Load a known-good checkpoint and reserve warnings for actual incompatibilities. | [R2](README.md#r2) |
| [1.10 · `launcher:145610638294/110-the-frostburn-update`](citations.md) | Polar wildlife, regional hostile variants, magma, fossils and structure tools arrive. | Tie hazards and visual clues to a biome. | [R4](README.md#r4) |
| [1.10.1 · `archive:20160623134608`](citations.md) | Updates address farmland positioning and damage to entities when opening old worlds. | Compare outline, step height and standing position. | [R3](README.md#r3) |
| [1.10.2 · `archive:20160623134608`](citations.md) | A hotfix addresses a crash in 1.10.1 involving missing piston state. | Load historic and mid-motion states. | [R3](README.md#r3) |
| [1.11 · `launcher:153295057254/111-the-exploration-update`](citations.md) | Maps point to new landmarks. Llamas, portable storage, observers and extra travel exits arrive. | Carry discovered goods across a save and travel boundary. | [R6](README.md#r6) |
| [1.11.1 · `release:1112-released`](citations.md) | Boosted gliding and new equipment options extend mobility. | Check a fast route across streaming boundaries. | [R6](README.md#r6) |
| [1.11.2 · `release:1112-released`](citations.md) | The revised launch notice reports a small crash and bug patch. | Retain the preceding client build in upgrade tests. | [R2](README.md#r2) |

## 2017

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.12 · `news:world-color-released`](citations.md) | Colored building materials, parrots, a recipe book and advancements arrive. | Find an unfamiliar recipe without leaving the game. | [R1](README.md#r1) |
| [1.12.1 · `release:1121-released`](citations.md) | A multiplayer recipe-book issue and credits are corrected. | Have the host validate recipe availability. | [R2](README.md#r2) |
| [1.12.2 · `release:1122-released`](citations.md) | A multiplayer fix and a revised edition logo close the series. | Show the exact edition and build at join time. | [R2](README.md#r2) |

## 2018

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.13 · `feedback:360007323492`](citations.md) | Aquatic habitats, swimming, waterlogged blocks, new commands and a block-state overhaul ship together. | Round-trip fluid and solid state in one cell. | [R3](README.md#r3) |
| [1.13.1 · `release:1131-released`](citations.md) | Performance, aquatic behavior and compatibility fixes follow. Support loss and chest ordering receive corrections. | Upgrade an oriented double container. | [R3](README.md#r3) |
| [1.13.2 · `release:java-edition-1132`](citations.md) | World upgrades, startup and creature navigation get faster. | Benchmark both cold migration and ordinary reload. | [R4](README.md#r4) |

## 2019

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.14 · `feedback:360027306551`](citations.md) | Village professions, raids, workstations, bamboo and accessibility improvements reshape settlements. | Make a lost job site recoverable. | [R5](README.md#r5) |
| [1.14.1 · `feedback:360028025252`](citations.md) | Signal updates, spawning near borders and performance are corrected. | Put a circuit on both sides of a chunk edge. | [R3](README.md#r3) |
| [1.14.2 · `feedback:360028919851`](citations.md) | Old lighting is recalculated and region-load diagnostics improve. | Reopen a lit cave after a format change. | [R4](README.md#r4) |
| [1.14.3 · `feedback:360030771451`](citations.md) | Crafting repairs return and narrow supports accept more fixtures. | Check placement and removal above a pane. | [R3](README.md#r3) |
| [1.14.4 · `feedback:360030780172`](citations.md) | Restocking and pathfinding change. Fast chunk loading and the first-person camera pivot improve. | Revisit a trader after a fast detour. | [R5](README.md#r5) |
| [1.15 · `feedback:360037384972`](citations.md) | Bees, hives, honey materials, pollination and dispenser changes arrive. | Observe resource production through one day. | [R5](README.md#r5) |
| [1.15.1 · `feedback:360038054332`](citations.md) | Rendering diverse block states gets faster, with improved handling of invalid biome data. | Measure a chunk densely filled with variants. | [R4](README.md#r4) |

## 2020

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.15.2 · `feedback:360038800232`](citations.md) | Hive disturbance, patrol and trader spawn options and inventory lighting change. | Verify each world option after restart. | [R5](README.md#r5) |
| [1.16 · `feedback:360044911972`](citations.md) | New Nether regions, materials, travel creatures and ruined portals create new routes. | Check return travel across differently generated terrain. | [R4](README.md#r4) |
| [1.16.1 · `feedback:34595576709133`](citations.md) | Hosted-world stability receives a quick patch. | Rejoin while others remain online. | [R2](README.md#r2) |
| [1.16.2 · `feedback:360047630831`](citations.md) | Camera effects and chat rate become adjustable. A new bastion guard appears in the Nether. | Check reduced motion when sprinting or traveling. | [R1](README.md#r1) |
| [1.16.3 · `feedback:34595687730829`](citations.md) | An item duplication problem and navigation for several Nether creatures are fixed. | Track a gift through creature removal. | [R5](README.md#r5) |
| [1.16.4 · `feedback:360052100531`](citations.md) | A social screen and chat filtering controls arrive. | Distinguish a session mute from saved permissions. | [R2](README.md#r2) |

## 2021

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.16.5 · `feedback:360055096392`](citations.md) | Two stability fixes preserve the preceding network protocol. | Record supported versions alongside the host update. | [R2](README.md#r2) |
| [1.17 · `feedback:4402626897165`](citations.md) | Copper, dripstone, crystals, powder snow, cauldrons and new cave wildlife arrive before the full terrain overhaul. | Exercise slow changes and scheduled fluid collection. | [R3](README.md#r3) |
| [1.17.1 · `feedback:4404449719949`](citations.md) | Breeding, drops and powder-snow behavior receive adjustments. | Count products across breeding and resource collection. | [R5](README.md#r5) |
| [1.18 · `feedback:4415128577293`](citations.md) | Wider vertical limits, new mountains, aquifers, cave shapes and terrain blending transform exploration. | Travel through old and new terrain after migration. | [R4](README.md#r4) |
| [1.18.1 · `feedback:4416161161101`](citations.md) | Slow connections get fewer timeouts and fog uses a new distance calculation. | Test slow joins and view distance separately. | [R2](README.md#r2) |

## 2022

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.18.2 · `feedback:4531177623437`](citations.md) | Tags, feature placement, seed handling and experimental generation options change. | Keep zero a reproducible seed. | [R4](README.md#r4) |
| [1.19 · `feedback:6731464524941`](citations.md) | Mangroves, mud, frogs, deep ruins, vibration-sensitive hazards and a recovery compass arrive. | Offer an understandable way back to lost gear. | [R6](README.md#r6) |
| [1.19.1 · `feedback:34593554333197`](citations.md) | Chat trust and reporting arrive alongside music-driven creature duplication. | Make moderation state clear to each participant. | [R2](README.md#r2) |
| [1.19.2 · `feedback:8204540058253`](citations.md) | Chat disconnects and a crash in the social screen are fixed. | Keep a multiplayer session alive through menu changes. | [R2](README.md#r2) |
| [1.19.3 · `feedback:11280166737293`](citations.md) | The Creative inventory is reorganized. Feature experiments, skins, wood sounds and accessibility controls change. | Search for a variant and switch tabs without losing selection. | [R1](README.md#r1) |

## 2023

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.19.4 · `feedback:13987663727757`](citations.md) | Held gear can replace worn gear directly. Jukeboxes, horse breeding and damage camera tilt change. | Keep both stacks during an equipment swap. | [R1](README.md#r1) |
| [1.20 · `feedback:16499677456781`](citations.md) | Archaeology, decoration, camels, new plants and equipment trims expand ways to personalize a journey. | Return with a persistent, displayable reward. | [R6](README.md#r6) |
| [1.20.1 · `feedback:34595082538637`](citations.md) | Disk permissions, joining cancellation and invitation menus get fixes. | Cancel and retry a join without restarting. | [R2](README.md#r2) |
| [1.20.2 · `feedback:19703470383757`](citations.md) | Player reporting expands and networking, creature reach and vibration rules change. | Verify a delayed action still has a valid target. | [R2](README.md#r2) |
| [1.20.3 · `feedback:21968446892173`](citations.md) | Decorated pots accept contents and break on impact. A held shield tracks look direction in third person. | Test break, drop and observer agreement. | [R3](README.md#r3) |
| [1.20.4 · `feedback:22046600558221`](citations.md) | An urgent patch stops pots losing their contents after reload. | Restore a filled container and count every item. | [R2](README.md#r2) |

## 2024

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.20.5 · `feedback:26136167989005`](citations.md) | Armadillos, wolf equipment and variants arrive alongside structured item components. | Preserve custom item data when splitting stacks. | [R3](README.md#r3) |
| [1.20.6 · `feedback:26295913311885`](citations.md) | An upgrade fix preserves carried items and their slot positions on trader animals. | Check occupied and empty slots through conversion. | [R2](README.md#r2) |
| [1.21 · `feedback:27547857163917`](citations.md) | Underground trials, wave spawners, individual reward vaults and automated crafting introduce new loops. | Award a shared challenge once per eligible player. | [R6](README.md#r6) |
| [1.21.1 · `feedback:29100721259021`](citations.md) | Server stability and additional language support follow. | Reconnect using a localized client. | [R2](README.md#r2) |
| [1.21.2 · `feedback:31261174284557`](citations.md) | Bundles hold mixed items and expose their contents inside inventory. | Check mixed stack capacity and removal order. | [R1](README.md#r1) |
| [1.21.3 · `feedback:31289611893645`](citations.md) | Pack-dependent joins and fish sizing in upgraded saves are fixed. | Load an older entity and join with a custom pack. | [R2](README.md#r2) |
| [1.21.4 · `feedback:32385811139085`](citations.md) | A new forest has pale wood, resin, flowers and a creature linked to a block. | Keep linked terrain and creature state consistent. | [R4](README.md#r4) |

## 2025

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [1.21.5 · `feedback:35298208390797`](citations.md) | Animal variants depend on climate. Plants, ambient sound and spawn-egg readability change. | Recognize species and habitat without relying on color. | [R5](README.md#r5) |
| [1.21.6 · `feedback:37432144057997`](citations.md) | A flying mount, harnesses and a locator bar support group travel. | Separate group navigation cues from private location. | [R6](README.md#r6) |
| [1.21.7 · `feedback:37749451341965`](citations.md) | A painting and a rare music reward accompany crash fixes. | Verify a collectible stays available after a reload. | [R6](README.md#r6) |
| [1.21.8 · `feedback:38129892058893`](citations.md) | A graphics hotfix addresses freezes and texture corruption on specific Intel hardware. | Run a long session on integrated graphics. | [R1](README.md#r1) |
| [1.21.9 · `feedback:39966147272589`](citations.md) | Copper storage, sorting, shelves and equipment arrive along with server management and chat drafts. | Interrupt sorting and verify counts on reconnect. | [R3](README.md#r3) |
| [1.21.10 · `feedback:40290064247693`](citations.md) | Piston contact, movement through slow blocks and chunk loads during teleport are corrected. | Move cargo at a streaming boundary. | [R3](README.md#r3) |
| [1.21.11 · `feedback:41809981427213`](citations.md) | Aquatic and desert mounts, natural undead riders and texture filtering options arrive. | Test a mounted transition between water and shore. | [R5](README.md#r5) |

## 2026

| Version and source | What changed | RustCraft check | Stage |
| --- | --- | --- | --- |
| [26.1 · `feedback:44551668333837`](citations.md) | Young animals receive distinct looks and sounds, and growth can be paused. | Save, reload and resume a growth state. | [R5](README.md#r5) |
| [26.1.1 · `feedback:44759148669325`](citations.md) | A hotfix restores chat reporting when chat is enabled. | Check chat settings against available actions. | [R2](README.md#r2) |
| [26.1.2 · `release:java-edition-26-1-2`](citations.md) | The publisher reports critical corrections without listing individual changes. | Track the patch without inferring a particular feature. | [R2](README.md#r2) |
| [26.2 · `feedback:46690753273997`](citations.md) | Sulfur caves and springs add reactive materials and a creature that absorbs blocks. A friends list arrives. | Check terrain interaction and feedback near pools. | [R4](README.md#r4) |
| [26.3 · `feedback:48913133328013`](citations.md) | A forest, abandoned camps, new maps, bedding and trail discoveries expand overland trips. | Find a destination from environmental clues. | [R6](README.md#r6) |
| [26.4 · `feedback:51002078163085`](citations.md) | Ice caves, brittle surfaces, new masonry, cold hazards and jukebox playlists arrive. | Check that dangerous surfaces read clearly in low light. | [R4](README.md#r4) |
