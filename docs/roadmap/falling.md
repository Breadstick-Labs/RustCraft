# Sand, gravel and falling blocks

[Roadmap](README.md) · [Java release history](java.md) · [Pocket and Bedrock releases](bedrock.md) · [Water and lava](fluids.md) · [Source keys and direct links](citations.md)

A cascade has three observable moments. Support disappears, individual blocks start moving and the landing surface receives the material. The [community description of falling blocks · `wiki:Falling_Block`](citations.md) distinguishes the moving object from a placed block. The [1.5.0 Bedrock release · `feedback:360007164271`](citations.md) calls out delays in animating large stacks. [Java 26.3 · `feedback:48913133328013`](citations.md) separately addresses descent that looks slow and momentary disappearance on landing. Neither establishes the interval between two grains leaving a stack in Java 1.0.

For [R3](README.md#r3), stack alternating sand and gravel on one removable block above a clear shaft. Repeat for heights 1, 2 and 8. Film the view from the side while recording the tick of every support loss and landing. Count the original cells, moving pieces, settled cells and drops. The visible cascade should stay in order and the final mass should agree on a second client. Repeat at a chunk seam, with water in the shaft and with a checkpoint mid-fall.

Every release row tagged `gravity` in the [catalog](catalog.csv) has an entry below. Use **Motion**, **Landing** and **Rendering** for a cascade study. Sand also appears as terrain, artwork, sound and a crafting material. Keeping those mentions separate helps avoid misreading an art update as a physics change. All table entries link to publisher notes. For a separate historical edge case, the [1.4.6 community history · `wiki:Java_Edition_1.4.6`](citations.md) describes duplication involving falling blocks at distant coordinates.

## Java

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.3.1 · `launcher:28481708267/131`](citations.md) | Rendering | Gravel changes appearance. |
| [1.4.4 · `launcher:35704186352/144`](citations.md) | Motion | The fix list includes duplicating sand and gravel, anvils losing orientation and a misleading fire effect on sand falling into lava. |
| [1.7.2 · `launcher:65040832258/172`](citations.md) | Material | Red sand joins the terrain palette. |
| [1.12 · `news:world-color-released`](citations.md) | Material | Concrete powder joins the selection of colored building materials. |
| [1.13.1 · `release:1131-released`](citations.md) | Motion | Multiple falling layers breaking and sticky pistons failing to update affected blocks appear in the fixes. |
| [1.14.4 · `feedback:360030780172`](citations.md) | Landing | Falling powder no longer erases a submerged block on contact. |
| [1.15.2 · `feedback:360038800232`](citations.md) | Landing | Powder receives corrections for movement beside water and into deeper pools. |
| [1.16 · `feedback:360044911972`](citations.md) | Rendering | Lighting and transparency fixes cover moving blocks. |
| [1.17 · `feedback:4402626897165`](citations.md) | Landing | A directional bias in breakage from contact with a creature is addressed. |
| [1.18 · `feedback:4415128577293`](citations.md) | Terrain | Stone shores can contain gravel strips. |
| [1.18.2 · `feedback:4531177623437`](citations.md) | Rendering | Invisible sand, phantom cells and excessive falling entities during terrain generation receive fixes. |
| [1.19.3 · `feedback:11280166737293`](citations.md) | Persistence | The loader excludes disabled block states in moving sand. |
| [1.19.4 · `feedback:13987663727757`](citations.md) | Material | An archaeology experiment uses brushable sand. |
| [1.20 · `feedback:16499677456781`](citations.md) | Persistence | Fragile sand and gravel enter the game. The fixes cover saving and reopening a falling specimen. |
| [1.20.2 · `feedback:19703470383757`](citations.md) | Data | Concrete powder and sandy footstep surfaces get explicit tags. |
| [1.20.3 · `feedback:21968446892173`](citations.md) | Motion | Extracting an object from a deposit should leave gravity working. |
| [1.20.5 · `feedback:26136167989005`](citations.md) | Rendering | Fog distance is corrected for falling blocks. A separate general gravity attribute affects entities. |
| [1.21 · `feedback:27547857163917`](citations.md) | Motion | Portal traversal and gateway cooldowns are corrected for airborne blocks. |
| [1.21.5 · `feedback:35298208390797`](citations.md) | Data | Stored block states on moving entities change. An invalid air value should no longer yield sand. |
| [1.21.6 · `feedback:37432144057997`](citations.md) | Audio | Ambient sand sounds change their frequency and environment requirements. |
| [1.21.9 · `feedback:39966147272589`](citations.md) | Rendering | Particles under unsupported sand and gravel are restored. |
| [1.21.11 · `feedback:41809981427213`](citations.md) | Audio | A creature gains a footstep sound for sand. |
| [26.1 · `feedback:44551668333837`](citations.md) | Rendering | A broader revision of displayed block states explicitly exempts falling blocks. |
| [26.2 · `feedback:46690753273997`](citations.md) | Rendering | A missing glow outline on moving blocks is corrected. |
| [26.3 · `feedback:48913133328013`](citations.md) | Rendering | Slow-looking descent, clipping in upward columns and brief gaps on landing are addressed, including a stacked case. |
| [26.4 · `feedback:51002078163085`](citations.md) | Terrain | Cave gravel and turtle sounds on sand are mentioned. |

## Pocket

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.1 · `feedback:360004125192`](citations.md) | Landing | Piston contact should no longer break and duplicate material. A visual sand glitch is fixed. |
| [1.1.5 · `feedback:360004168591`](citations.md) | Material | Concrete and powder colors get more vivid. |

## Bedrock

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.2 · `feedback:360004127432`](citations.md) | Motion | An upward-moving piston no longer breaks gravity-sensitive blocks. |
| [1.4.0 · `feedback:360004203351`](citations.md) | Terrain | Gravel returns to Nether terrain. |
| [1.5.0 · `feedback:360007164271`](citations.md) | Rendering | The animation delay for tall falling stacks is reduced. |
| [1.9.0 · `feedback:360021523671`](citations.md) | Data | Commands can remove moving block entities. |
| [1.12.0 · `feedback:360030428752`](citations.md) | Trade | A roaming merchant stops selling sand. |
| [1.13.0 · `feedback:360035247792`](citations.md) | Motion | An impact can trigger sand and gravel to fall again. Red sand keeps its identity on a creature drop. |
| [1.16.0 · `feedback:360044928311`](citations.md) | Landing | Ice, glass and retracted pistons receive sand without shattering it. |
| [1.16.100 · `feedback:360052592091`](citations.md) | Landing | Piston support changes, prolonged falls and duplication near portals receive corrections. |
| [1.16.210 · `feedback:360057677072`](citations.md) | Persistence | An upgrade fix concerns boats that lost gravity. |
| [1.17.10 · `feedback:4404454406285`](citations.md) | Landing | A narrow rod no longer breaks a landing block. Heavy objects can affect creatures in water. |
| [1.17.30 · `feedback:4409292961677`](citations.md) | Landing | A parity correction expands which surfaces receive moving blocks intact. |
| [1.17.40 · `feedback:4411311573133`](citations.md) | Terrain | A mountain variant uses exposed gravel. |
| [1.18.10 · `feedback:4422385469837`](citations.md) | Rendering | Animation updates target moving sand and gravel. |
| [1.18.30 · `feedback:5520890863245`](citations.md) | Landing | Full collision bounds return. Material above shallow snow falls instead of hovering. |
| [1.19.0 · `feedback:6613754674829`](citations.md) | Landing | Replaceable blocks now receive gravity-sensitive materials correctly. |
| [1.19.40 · `feedback:10108618123405`](citations.md) | Landing | Double slabs stop breaking falling blocks. |
| [1.19.70 · `feedback:13857979785613`](citations.md) | Material | An archaeology experiment introduces special sand. |
| [1.19.80 · `feedback:15171804661005`](citations.md) | Material | The experiment expands to gravel and ruins. |
| [1.20.0 · `feedback:16421714461453`](citations.md) | Material | Fragile sand and gravel can be brushed in generated structures. |
| [1.20.10 · `feedback:17381681401357`](citations.md) | Rendering | Buried deposits display correctly on maps. |
| [1.20.30 · `feedback:19545277817357`](citations.md) | Landing | Boats break falling blocks. A landing on a cocoa plant produces a drop. |
| [1.20.50 · `feedback:21750153148173`](citations.md) | Terrain | Cold ocean ruins no longer contain the wrong sand variant. |
| [1.20.70 · `feedback:24797348001037`](citations.md) | Audio | The shared update covers sounds when an entity lands on sand and gravel. |
| [1.20.71 · `feedback:24797348001037`](citations.md) | Audio | The alternate platform number refers to the same landing sounds. |
| [1.21.20 · `feedback:29110275666957`](citations.md) | Data | Red and ordinary sand receive separate identities. |
| [1.21.40 · `feedback:31222183227149`](citations.md) | Inventory | Gravel moves next to sand in the catalog. |
| [1.21.70 · `feedback:35256043330189`](citations.md) | Audio | Nearby sandy surfaces can produce ambient sounds. |
| [1.21.80 · `feedback:36236281562637`](citations.md) | Audio | Playback of ambient sounds on sand and related blocks gets a correction. |
| [1.21.90 · `feedback:37393460002957`](citations.md) | Audio | Sand sound frequency and sky visibility rules change. |
| [26.30 · `feedback:46570672409997`](citations.md) | Rendering | The client now shows the slowing effect of cobwebs during descent. |
| [26.40 · `feedback:47787720931213`](citations.md) | Material | A crash during powder conversion gets a fix. |
| [26.70 · `feedback:50315932701837`](citations.md) | Audio | Completing a brush action on special sand now has a caption. |

## New Nintendo 3DS

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.9 · `feedback:360022028351`](citations.md) | Material | Concrete powder appears in the final handheld content update. |
