# Sand, gravel and falling blocks

[Roadmap](README.md) · [Java release history](java.md) · [Pocket and Bedrock releases](bedrock.md) · [Water and lava](fluids.md)

A cascade has three observable moments. Support disappears, individual blocks start moving and the landing surface receives the material. The [community description of falling blocks](https://minecraft.wiki/w/Falling_Block) distinguishes the moving object from a placed block. The [1.5.0 Bedrock release](https://feedback.minecraft.net/hc/en-us/articles/360007164271) calls out delays in animating large stacks. [Java 26.3](https://feedback.minecraft.net/hc/en-us/articles/48913133328013) separately addresses descent that looks slow and momentary disappearance on landing. Neither establishes the interval between two grains leaving a stack in Java 1.0.

For [R3](README.md#r3), stack alternating sand and gravel on one removable block above a clear shaft. Repeat for heights 1, 2 and 8. Film the view from the side while recording the tick of every support loss and landing. Count the original cells, moving pieces, settled cells and drops. The visible cascade should stay in order and the final mass should agree on a second client. Repeat at a chunk seam, with water in the shaft and with a checkpoint mid-fall.

Every release row tagged `gravity` in the [catalog](catalog.csv) has an entry below. Use **Motion**, **Landing** and **Rendering** for a cascade study. Sand also appears as terrain, artwork, sound and a crafting material. Keeping those mentions separate helps avoid misreading an art update as a physics change. All table entries link to publisher notes. For a separate historical edge case, the [1.4.6 community history](https://minecraft.wiki/w/Java_Edition_1.4.6) describes duplication involving falling blocks at distant coordinates.

## Java

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.3.1](https://mcupdate.tumblr.com/post/28481708267/minecraft-131) | Rendering | Gravel changes appearance. |
| [1.4.4](https://mcupdate.tumblr.com/post/35704186352/minecraft-144) | Motion | The fix list includes duplicating sand and gravel, anvils losing orientation and a misleading fire effect on sand falling into lava. |
| [1.7.2](https://mcupdate.tumblr.com/post/65040832258/minecraft-172) | Material | Red sand joins the terrain palette. |
| [1.12](https://www.minecraft.net/en-us/article/world-color-released) | Material | Concrete powder joins the selection of colored building materials. |
| [1.13.1](https://www.minecraft.net/en-us/article/minecraft-1131-released) | Motion | Multiple falling layers breaking and sticky pistons failing to update affected blocks appear in the fixes. |
| [1.14.4](https://feedback.minecraft.net/hc/en-us/articles/360030780172) | Landing | Falling powder no longer erases a submerged block on contact. |
| [1.15.2](https://feedback.minecraft.net/hc/en-us/articles/360038800232) | Landing | Powder receives corrections for movement beside water and into deeper pools. |
| [1.16](https://feedback.minecraft.net/hc/en-us/articles/360044911972) | Rendering | Lighting and transparency fixes cover moving blocks. |
| [1.17](https://feedback.minecraft.net/hc/en-us/articles/4402626897165) | Landing | A directional bias in breakage from contact with a creature is addressed. |
| [1.18](https://feedback.minecraft.net/hc/en-us/articles/4415128577293) | Terrain | Stone shores can contain gravel strips. |
| [1.18.2](https://feedback.minecraft.net/hc/en-us/articles/4531177623437) | Rendering | Invisible sand, phantom cells and excessive falling entities during terrain generation receive fixes. |
| [1.19.3](https://feedback.minecraft.net/hc/en-us/articles/11280166737293) | Persistence | The loader excludes disabled block states in moving sand. |
| [1.19.4](https://feedback.minecraft.net/hc/en-us/articles/13987663727757) | Material | An archaeology experiment uses brushable sand. |
| [1.20](https://feedback.minecraft.net/hc/en-us/articles/16499677456781) | Persistence | Fragile sand and gravel enter the game. The fixes cover saving and reopening a falling specimen. |
| [1.20.2](https://feedback.minecraft.net/hc/en-us/articles/19703470383757) | Data | Concrete powder and sandy footstep surfaces get explicit tags. |
| [1.20.3](https://feedback.minecraft.net/hc/en-us/articles/21968446892173) | Motion | Extracting an object from a deposit should leave gravity working. |
| [1.20.5](https://feedback.minecraft.net/hc/en-us/articles/26136167989005) | Rendering | Fog distance is corrected for falling blocks. A separate general gravity attribute affects entities. |
| [1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917) | Motion | Portal traversal and gateway cooldowns are corrected for airborne blocks. |
| [1.21.5](https://feedback.minecraft.net/hc/en-us/articles/35298208390797) | Data | Stored block states on moving entities change. An invalid air value should no longer yield sand. |
| [1.21.6](https://feedback.minecraft.net/hc/en-us/articles/37432144057997) | Audio | Ambient sand sounds change their frequency and environment requirements. |
| [1.21.9](https://feedback.minecraft.net/hc/en-us/articles/39966147272589) | Rendering | Particles under unsupported sand and gravel are restored. |
| [1.21.11](https://feedback.minecraft.net/hc/en-us/articles/41809981427213) | Audio | A creature gains a footstep sound for sand. |
| [26.1](https://feedback.minecraft.net/hc/en-us/articles/44551668333837) | Rendering | A broader revision of displayed block states explicitly exempts falling blocks. |
| [26.2](https://feedback.minecraft.net/hc/en-us/articles/46690753273997) | Rendering | A missing glow outline on moving blocks is corrected. |
| [26.3](https://feedback.minecraft.net/hc/en-us/articles/48913133328013) | Rendering | Slow-looking descent, clipping in upward columns and brief gaps on landing are addressed, including a stacked case. |
| [26.4](https://feedback.minecraft.net/hc/en-us/articles/51002078163085) | Terrain | Cave gravel and turtle sounds on sand are mentioned. |

## Pocket

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.1](https://feedback.minecraft.net/hc/en-us/articles/360004125192) | Landing | Piston contact should no longer break and duplicate material. A visual sand glitch is fixed. |
| [1.1.5](https://feedback.minecraft.net/hc/en-us/articles/360004168591) | Material | Concrete and powder colors get more vivid. |

## Bedrock

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.2](https://feedback.minecraft.net/hc/en-us/articles/360004127432) | Motion | An upward-moving piston no longer breaks gravity-sensitive blocks. |
| [1.4.0](https://feedback.minecraft.net/hc/en-us/articles/360004203351) | Terrain | Gravel returns to Nether terrain. |
| [1.5.0](https://feedback.minecraft.net/hc/en-us/articles/360007164271) | Rendering | The animation delay for tall falling stacks is reduced. |
| [1.9.0](https://feedback.minecraft.net/hc/en-us/articles/360021523671) | Data | Commands can remove moving block entities. |
| [1.12.0](https://feedback.minecraft.net/hc/en-us/articles/360030428752) | Trade | A roaming merchant stops selling sand. |
| [1.13.0](https://feedback.minecraft.net/hc/en-us/articles/360035247792) | Motion | An impact can trigger sand and gravel to fall again. Red sand keeps its identity on a creature drop. |
| [1.16.0](https://feedback.minecraft.net/hc/en-us/articles/360044928311) | Landing | Ice, glass and retracted pistons receive sand without shattering it. |
| [1.16.100](https://feedback.minecraft.net/hc/en-us/articles/360052592091) | Landing | Piston support changes, prolonged falls and duplication near portals receive corrections. |
| [1.16.210](https://feedback.minecraft.net/hc/en-us/articles/360057677072) | Persistence | An upgrade fix concerns boats that lost gravity. |
| [1.17.10](https://feedback.minecraft.net/hc/en-us/articles/4404454406285) | Landing | A narrow rod no longer breaks a landing block. Heavy objects can affect creatures in water. |
| [1.17.30](https://feedback.minecraft.net/hc/en-us/articles/4409292961677) | Landing | A parity correction expands which surfaces receive moving blocks intact. |
| [1.17.40](https://feedback.minecraft.net/hc/en-us/articles/4411311573133) | Terrain | A mountain variant uses exposed gravel. |
| [1.18.10](https://feedback.minecraft.net/hc/en-us/articles/4422385469837) | Rendering | Animation updates target moving sand and gravel. |
| [1.18.30](https://feedback.minecraft.net/hc/en-us/articles/5520890863245) | Landing | Full collision bounds return. Material above shallow snow falls instead of hovering. |
| [1.19.0](https://feedback.minecraft.net/hc/en-us/articles/6613754674829) | Landing | Replaceable blocks now receive gravity-sensitive materials correctly. |
| [1.19.40](https://feedback.minecraft.net/hc/en-us/articles/10108618123405) | Landing | Double slabs stop breaking falling blocks. |
| [1.19.70](https://feedback.minecraft.net/hc/en-us/articles/13857979785613) | Material | An archaeology experiment introduces special sand. |
| [1.19.80](https://feedback.minecraft.net/hc/en-us/articles/15171804661005) | Material | The experiment expands to gravel and ruins. |
| [1.20.0](https://feedback.minecraft.net/hc/en-us/articles/16421714461453) | Material | Fragile sand and gravel can be brushed in generated structures. |
| [1.20.10](https://feedback.minecraft.net/hc/en-us/articles/17381681401357) | Rendering | Buried deposits display correctly on maps. |
| [1.20.30](https://feedback.minecraft.net/hc/en-us/articles/19545277817357) | Landing | Boats break falling blocks. A landing on a cocoa plant produces a drop. |
| [1.20.50](https://feedback.minecraft.net/hc/en-us/articles/21750153148173) | Terrain | Cold ocean ruins no longer contain the wrong sand variant. |
| [1.20.70](https://feedback.minecraft.net/hc/en-us/articles/24797348001037) | Audio | The shared update covers sounds when an entity lands on sand and gravel. |
| [1.20.71](https://feedback.minecraft.net/hc/en-us/articles/24797348001037) | Audio | The alternate platform number refers to the same landing sounds. |
| [1.21.20](https://feedback.minecraft.net/hc/en-us/articles/29110275666957) | Data | Red and ordinary sand receive separate identities. |
| [1.21.40](https://feedback.minecraft.net/hc/en-us/articles/31222183227149) | Inventory | Gravel moves next to sand in the catalog. |
| [1.21.70](https://feedback.minecraft.net/hc/en-us/articles/35256043330189) | Audio | Nearby sandy surfaces can produce ambient sounds. |
| [1.21.80](https://feedback.minecraft.net/hc/en-us/articles/36236281562637) | Audio | Playback of ambient sounds on sand and related blocks gets a correction. |
| [1.21.90](https://feedback.minecraft.net/hc/en-us/articles/37393460002957) | Audio | Sand sound frequency and sky visibility rules change. |
| [26.30](https://feedback.minecraft.net/hc/en-us/articles/46570672409997) | Rendering | The client now shows the slowing effect of cobwebs during descent. |
| [26.40](https://feedback.minecraft.net/hc/en-us/articles/47787720931213) | Material | A crash during powder conversion gets a fix. |
| [26.70](https://feedback.minecraft.net/hc/en-us/articles/50315932701837) | Audio | Completing a brush action on special sand now has a caption. |

## New Nintendo 3DS

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.9](https://feedback.minecraft.net/hc/en-us/articles/360022028351) | Material | Concrete powder appears in the final handheld content update. |
