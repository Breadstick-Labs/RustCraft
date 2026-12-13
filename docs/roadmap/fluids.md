# Water and lava through the releases

[Roadmap](README.md) · [Java release history](java.md) · [Pocket and Bedrock releases](bedrock.md) · [Falling blocks](falling.md)

**Start with a timed channel.** At 20 simulation steps per second, the modern community reference for [water](https://minecraft.wiki/w/Water) gives one new cell every five steps, or a quarter second, up to seven cells sideways on flat ground. [Overworld lava](https://minecraft.wiki/w/Lava) takes about 30 steps for one cell. These are useful starting measurements for RustCraft. The linked release notices do not establish an exact Java 1.0 timer.

For [R3](README.md#r3), record the first step each cell changes in a flat trough and an open vertical shaft. Cover a lip, a lower basin, two adjacent sources, a removed source and a checkpoint halfway down. Repeat with a second player at a chunk boundary. Compare the host step, the moment the browser learns of the change and the first frame that displays it. Those measurements distinguish simulation rate from delayed rendering.

**Two easy mistakes.** Bedrock [1.20.40](https://feedback.minecraft.net/hc/en-us/articles/20637099144333) added a short wait for picking up newly placed liquid. [1.20.80](https://feedback.minecraft.net/hc/en-us/articles/26107776674445) restored immediate pickup. That wait concerned the bucket. It says nothing about how quickly a waterfall should grow. And Java [1.18](https://feedback.minecraft.net/hc/en-us/articles/4415128577293) distinguishes local underground water levels from the distance within which cells receive updates. An aquifer can be present as soon as terrain loads.

The tables cover every numbered release row matching the [catalog](catalog.csv) topic `fluids` in this edition of the study. Each row links to a publisher notice and describes one or more relevant observations. A mention can concern presentation, generation or a creature without changing fluid spread. Shared notices may cover more than one build.

## Java

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.0](https://mcupdate.tumblr.com/post/13198722495/minecraft-10) | Flow | The launch notes flag a correction to lava spreading downward into water and a separate underwater lighting fix. |
| [1.3.1](https://mcupdate.tumblr.com/post/28481708267/minecraft-131) | Rendering | Rainwater can visibly drip through tree leaves. |
| [1.3.2](https://mcupdate.tumblr.com/post/29554961741/minecraft-132) | Contact | A fix addresses unexpected suffocation while submerged. |
| [1.4.4](https://mcupdate.tumblr.com/post/35704186352/minecraft-144) | Contact | Changes include fall damage in shallow water, slimes on water and the appearance of sand descending into lava. |
| [1.8](https://mcupdate.tumblr.com/post/96439224994/minecraft-18-the-bountiful-update) | Flow | Sponges regain the ability to absorb water and become wet. Ocean monuments add underwater terrain. |
| [1.13](https://feedback.minecraft.net/hc/en-us/articles/360007323492) | Flow | Water can share a cell with selected blocks. Bubble columns and swimming change vertical travel. |
| [1.13.1](https://www.minecraft.net/en-us/article/minecraft-1131-released) | Flow | Fixes cover blocking water with slabs, opening wet trapdoors and contact with concrete powder. |
| [1.14](https://feedback.minecraft.net/hc/en-us/articles/360027306551) | Data | The entity-tag discussion mentions existing fluid tags. No flow change is identified there. |
| [1.14.1](https://feedback.minecraft.net/hc/en-us/articles/360028025252) | Terrain | A village trough’s recessed water appears on the fix list. |
| [1.14.2](https://feedback.minecraft.net/hc/en-us/articles/360028919851) | Contact | A submerged campfire should stay unlit when struck. |
| [1.14.3](https://feedback.minecraft.net/hc/en-us/articles/360030771451) | Flow | Water above a source no longer causes unwanted outward flow from neighboring sources. |
| [1.14.4](https://feedback.minecraft.net/hc/en-us/articles/360030780172) | Contact | Falling concrete powder should preserve the waterlogged block below it. |
| [1.15](https://feedback.minecraft.net/hc/en-us/articles/360037384972) | Use | Dispensers can fill bottles with water. Bees avoid entering it. |
| [1.15.2](https://feedback.minecraft.net/hc/en-us/articles/360038800232) | Contact | Falling powder should harden alongside water and when dropped into deep water. |
| [1.16](https://feedback.minecraft.net/hc/en-us/articles/360044911972) | Flow | Lava currents push entities. The release fixes lava and water mixing at an intermediate depth and adds basalt formation. |
| [1.16.2](https://feedback.minecraft.net/hc/en-us/articles/360047630831) | Contact | Lanterns can hold water. Bubble columns affect additional moving objects. |
| [1.17](https://feedback.minecraft.net/hc/en-us/articles/4402626897165) | Flow | Water can occupy rails without breaking them. Dripstone slowly collects water or lava from a source above. |
| [1.17.1](https://feedback.minecraft.net/hc/en-us/articles/4404449719949) | Movement | Crossing flowing water should no longer cause rapid swimming state changes. |
| [1.18](https://feedback.minecraft.net/hc/en-us/articles/4415128577293) | Scheduling | Aquifers set local water levels, pending fluid updates have distinct storage and simulation distance bounds the update area. |
| [1.18.2](https://feedback.minecraft.net/hc/en-us/articles/4531177623437) | Rendering | The fixes include water appearing to move uphill and gaps in cave water generation. |
| [1.19](https://feedback.minecraft.net/hc/en-us/articles/6731464524941) | Use | Leaves can hold water. Rapid bucket use receives a synchronization fix. |
| [1.19.1](https://feedback.minecraft.net/hc/en-us/articles/34593554333197) | Habitat | Frog breeding fixes distinguish moving water from flooded blocks. |
| [1.19.3](https://feedback.minecraft.net/hc/en-us/articles/11280166737293) | Flow | Separate game rules control water and lava source creation. The defaults enable water and disable lava. |
| [1.19.4](https://feedback.minecraft.net/hc/en-us/articles/13987663727757) | Movement | Underwater dismounting depends on the mount. Sitting cats and first-person fire rendering receive fixes. |
| [1.20](https://feedback.minecraft.net/hc/en-us/articles/16499677456781) | Use | Flooding a noise-making block changes its sound. Placement and collection produce distinct vibration events. |
| [1.20.2](https://feedback.minecraft.net/hc/en-us/articles/19703470383757) | Use | Creative players can put water into barriers. State matching for fluids becomes stricter. |
| [1.20.3](https://feedback.minecraft.net/hc/en-us/articles/21968446892173) | Data | An entity tag governs underwater breathing, and the trial-site experiment notes cave and aquifer intersections. |
| [1.20.5](https://feedback.minecraft.net/hc/en-us/articles/26136167989005) | Contact | The fix list covers eye height above water and bucket actions beyond normal reach. |
| [1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917) | Terrain | Structure generation can apply or ignore waterlogging. Trial sites get fixes for unintended flooding. |
| [1.21.2](https://feedback.minecraft.net/hc/en-us/articles/31261174284557) | Movement | Bubble columns interact differently with squid, minecarts and Creative flight after corrections. |
| [1.21.4](https://feedback.minecraft.net/hc/en-us/articles/32385811139085) | Contact | Resin can hold water. Rising columns receive corrections for moving objects. |
| [1.21.5](https://feedback.minecraft.net/hc/en-us/articles/35298208390797) | Movement | Bubble effects and sound change for unaffected entities. Boats and shallow columns receive fixes. |
| [1.21.6](https://feedback.minecraft.net/hc/en-us/articles/37432144057997) | Scheduling | One block’s growth now depends on remaining submerged through several timed stages. |
| [1.21.7](https://feedback.minecraft.net/hc/en-us/articles/37749451341965) | Rendering | A correction restores darkness effects underwater. |
| [1.21.9](https://feedback.minecraft.net/hc/en-us/articles/39966147272589) | Use | Crouch-use with a bucket can target the neighboring block beside a waterloggable surface. |
| [1.21.11](https://feedback.minecraft.net/hc/en-us/articles/41809981427213) | Flow | A dimension attribute controls faster, longer lava spread and stronger current. |
| [26.1](https://feedback.minecraft.net/hc/en-us/articles/44551668333837) | Data | Fluid tags govern plant support and occupancy of bubble columns. |
| [26.2](https://feedback.minecraft.net/hc/en-us/articles/46690753273997) | Contact | Pool reactions depend on source depth and what lies underneath the water. |
| [26.3](https://feedback.minecraft.net/hc/en-us/articles/48913133328013) | Flow | Block tags describe obstacles and materials washed away by fluids. Aquifer configuration changes separately. |
| [26.4](https://feedback.minecraft.net/hc/en-us/articles/51002078163085) | Flow | Fluid metadata uses level and source properties. Water meeting blue ice can form brittle ice. |

## Pocket

| Version and source | Area | Observation |
| --- | --- | --- |
| [0.15.2](https://feedback.minecraft.net/hc/en-us/articles/360004168771) | Rendering | Still lava textures in a pack receive a correction. |
| [0.15.7](https://feedback.minecraft.net/hc/en-us/articles/360004166471) | Rendering | Distant water in a headset mirror gets a texture fix. |
| [0.16](https://feedback.minecraft.net/hc/en-us/articles/360004125932) | Rendering | Underwater textures change. |
| [0.16.2](https://feedback.minecraft.net/hc/en-us/articles/360004125832) | Rendering | A visible seam at the waterline receives a headset fix. |
| [1.0.3](https://feedback.minecraft.net/hc/en-us/articles/360004127812) | Terrain | Spawn selection tries to avoid lava. |
| [1.0.4](https://feedback.minecraft.net/hc/en-us/articles/360004168711) | Flow | A village building should keep lava contained. |
| [1.0.7](https://feedback.minecraft.net/hc/en-us/articles/360004168671) | Contact | A submerged explosive receives a player-damage correction. |
| [1.1](https://feedback.minecraft.net/hc/en-us/articles/360004125192) | Flow | Nether lava spread distance and selection of unreachable drops are corrected. |

## Bedrock

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.2](https://feedback.minecraft.net/hc/en-us/articles/360004127432) | Flow | The release broadly reports corrections to flowing water in the world. |
| [1.2.3](https://feedback.minecraft.net/hc/en-us/articles/360004168411) | Movement | Items carried by water move more smoothly. The flow animation becomes clearer. |
| [1.2.5](https://feedback.minecraft.net/hc/en-us/articles/360004168331) | Movement | Creative sprinting in water with automatic jumping no longer activates flight unexpectedly. |
| [1.2.13](https://feedback.minecraft.net/hc/en-us/articles/360004167331) | Contact | A nearby lava source should not ignite a player standing on partial blocks. Creative bottle filling changes too. |
| [1.4.0](https://feedback.minecraft.net/hc/en-us/articles/360004203351) | Flow | A player can place water inside many non-solid blocks. Flowing water does not automatically enter them. |
| [1.4.1](https://feedback.minecraft.net/hc/en-us/articles/360005021491) | Flow | The Switch launch notice carries the same distinction between placing water and receiving flow. |
| [1.5.0](https://feedback.minecraft.net/hc/en-us/articles/360007164271) | Flow | Cave flow, descending surfaces and the dry face of flooded stairs receive fixes. Upward and downward columns arrive. |
| [1.6.0](https://feedback.minecraft.net/hc/en-us/articles/360015202451) | Rendering | Visibility adapts in flowing water. Moving through flooded blocks preserves underwater fog. |
| [1.7.0](https://feedback.minecraft.net/hc/en-us/articles/360017865652) | Contact | Moving water breaks rails again in this edition. |
| [1.8.0](https://feedback.minecraft.net/hc/en-us/articles/360020386452) | Flow | Kelp growth depends on water depth and direction and stops creating a source as a side effect. |
| [1.9.0](https://feedback.minecraft.net/hc/en-us/articles/360021523671) | Flow | A horizontal current above soul sand no longer turns into a bubble column. |
| [1.10.0](https://feedback.minecraft.net/hc/en-us/articles/360025059512) | Habitat | Kelp no longer grows into sideways currents. |
| [1.11.0](https://feedback.minecraft.net/hc/en-us/articles/360026977492) | Movement | Creature routes can pass through flooded plants. |
| [1.11.3](https://feedback.minecraft.net/hc/en-us/articles/360028439431) | Movement | Creatures unable to float can walk along the bottom. |
| [1.11.4](https://feedback.minecraft.net/hc/en-us/articles/360028691471) | Movement | The follow-up notice also lists bottom-walking behavior. |
| [1.12.0](https://feedback.minecraft.net/hc/en-us/articles/360030428752) | Flow | Water and moving lava form cobblestone correctly again. Water crossing string no longer leaves a stray flow. |
| [1.13.0](https://feedback.minecraft.net/hc/en-us/articles/360035247792) | Contact | Updating a flooded cell no longer causes a spurious signal in the same chunk. |
| [1.14.0](https://feedback.minecraft.net/hc/en-us/articles/360037105792) | Habitat | Sugar cane remains supported when a neighboring water cell becomes waterlogged. |
| [1.16.0](https://feedback.minecraft.net/hc/en-us/articles/360044928311) | Flow | Lava pushes entities. A piston moving a flooded block removes its stored water. Buckets can collect from bubble columns. |
| [1.16.1](https://feedback.minecraft.net/hc/en-us/articles/360045602971) | Contact | Specific heat-resistant items stop disappearing in fire or lava. |
| [1.16.20](https://feedback.minecraft.net/hc/en-us/articles/360046901272) | Habitat | Several aquatic creatures can spawn in bubble columns again. |
| [1.16.100](https://feedback.minecraft.net/hc/en-us/articles/360052592091) | Flow | Column water spreads again and underwater lanterns stay in place. |
| [1.16.210](https://feedback.minecraft.net/hc/en-us/articles/360057677072) | Movement | Riders avoid landing in liquid when dismounting. Submerged blasts affect motion again. |
| [1.17.0](https://feedback.minecraft.net/hc/en-us/articles/4402427632013) | Scheduling | A source above dripstone can fill a cauldron slowly. |
| [1.17.10](https://feedback.minecraft.net/hc/en-us/articles/4404454406285) | Contact | Falling heavy objects can affect creatures when landing in liquid. Cave water generation is still experimental here. |
| [1.17.30](https://feedback.minecraft.net/hc/en-us/articles/4409292961677) | Use | Stored structures restore columns and a dispenser collecting water removes the bubbles. |
| [1.17.40](https://feedback.minecraft.net/hc/en-us/articles/4411311573133) | Use | Fish colors survive bucket transport. |
| [1.18.0](https://feedback.minecraft.net/hc/en-us/articles/4414284658701) | Terrain | Aquifers add underground lakes at local levels independent of the surface. |
| [1.18.10](https://feedback.minecraft.net/hc/en-us/articles/4422385469837) | Flow | Water near edges resumes correct flow. Underground lakes receive missing cells. |
| [1.18.30](https://feedback.minecraft.net/hc/en-us/articles/5520890863245) | Contact | Creative flight resists currents, dripstone needs a source and certain plants break in moving water. |
| [1.18.31](https://feedback.minecraft.net/hc/en-us/articles/5842521639693) | Rendering | An iOS fix corrects the appearance of flowing lava and water. |
| [1.19.0](https://feedback.minecraft.net/hc/en-us/articles/6613754674829) | Habitat | Amphibian life cycles use water, and adaptable underwater fog becomes configurable. |
| [1.19.10](https://feedback.minecraft.net/hc/en-us/articles/7463497138829) | Use | Bucket targeting on flooded interactive blocks changes. The update also fixes diagonal liquid corners and plant support. |
| [1.19.20](https://feedback.minecraft.net/hc/en-us/articles/8268517593485) | Use | A failed attempt to fill a partial block no longer consumes lava. |
| [1.19.30](https://feedback.minecraft.net/hc/en-us/articles/9272494067469) | Movement | Drops stop getting stuck at a current’s edge. An iOS texture animation issue is also fixed. |
| [1.19.40](https://feedback.minecraft.net/hc/en-us/articles/10108618123405) | Movement | Column force is adjusted. A trapdoor at the surface no longer causes accumulating fall damage. |
| [1.19.50](https://feedback.minecraft.net/hc/en-us/articles/10833168748557) | Scheduling | Sugar cane waits for a later random update after losing its water supply. Columns regenerate over magma. |
| [1.19.60](https://feedback.minecraft.net/hc/en-us/articles/12708273043341) | Rendering | A stranded luminous creature’s particles and a scripting interface mention water. |
| [1.19.70](https://feedback.minecraft.net/hc/en-us/articles/13857979785613) | Movement | A cart can eject a rider into liquid, and scripts gain a liquid check. |
| [1.19.80](https://feedback.minecraft.net/hc/en-us/articles/15171804661005) | Rendering | Submerged sponges lose inappropriate drip particles. Entering lava in third-person no longer blacks out the camera. |
| [1.20.0](https://feedback.minecraft.net/hc/en-us/articles/16421714461453) | Contact | A roofed upward column receives a fall-damage fix. Flooding a noise source can silence it. |
| [1.20.10](https://feedback.minecraft.net/hc/en-us/articles/17381681401357) | Data | Creator APIs expose container contents and fluid types. |
| [1.20.30](https://feedback.minecraft.net/hc/en-us/articles/19545277817357) | Flow | Changing a signal in a repeater or comparator no longer disrupts the current. |
| [1.20.40](https://feedback.minecraft.net/hc/en-us/articles/20637099144333) | Flow | Water and moving lava mix differently. A newly placed liquid gains a brief collection delay. |
| [1.20.50](https://feedback.minecraft.net/hc/en-us/articles/21750153148173) | Movement | Touch users can crouch in water. |
| [1.20.60](https://feedback.minecraft.net/hc/en-us/articles/23875745708557) | Contact | Mining frosted ice with the preservation effect should leave no water. Lighting after exiting water gets a fix. |
| [1.20.70](https://feedback.minecraft.net/hc/en-us/articles/24797348001037) | Use | The shared update corrects building over water and submerged target detection. |
| [1.20.71](https://feedback.minecraft.net/hc/en-us/articles/24797348001037) | Use | The same rollout covers both platform numbers. No separate flow-speed change is listed. |
| [1.20.80](https://feedback.minecraft.net/hc/en-us/articles/26107776674445) | Use | Immediate bucket collection returns, reversing the delay in 1.20.40. |
| [1.21](https://feedback.minecraft.net/hc/en-us/articles/27451789924237) | Data | A targeting option lets liquid block an entity query. |
| [1.21.20](https://feedback.minecraft.net/hc/en-us/articles/29110275666957) | Habitat | Drowned can spawn in flooded underground areas beneath dripstone. |
| [1.21.30](https://feedback.minecraft.net/hc/en-us/articles/30220110283533) | Flow | Vertical piston retraction no longer leaves phantom water visible on the client. |
| [1.21.40](https://feedback.minecraft.net/hc/en-us/articles/31222183227149) | Data | Creator options include underwater effects. Hot liquid changes one creature’s cooked drops. |
| [1.21.50](https://feedback.minecraft.net/hc/en-us/articles/32344904160397) | Rendering | Liquid surfaces under metal grates receive a geometry fix. |
| [1.21.60](https://feedback.minecraft.net/hc/en-us/articles/34034576387469) | Flow | Water placed over magma or soul sand can spread again. Ravines interact more consistently with underground water. |
| [1.21.70](https://feedback.minecraft.net/hc/en-us/articles/35256043330189) | Use | Rapidly placing adjacent blocks under liquid no longer briefly replaces the second placement. |
| [1.21.80](https://feedback.minecraft.net/hc/en-us/articles/36236281562637) | Contact | Basalt formation works with another placement order. Sprint and swim speeds are adjusted. |
| [1.21.90](https://feedback.minecraft.net/hc/en-us/articles/37393460002957) | Use | A failed dispenser action on a submerged block leaves the lava bucket intact. Timed water-dependent growth ships. |
| [1.21.100](https://feedback.minecraft.net/hc/en-us/articles/38581287884557) | Terrain | Frozen oceans gain open areas, swamps get shallow pools and isolated liquid hits register in queries. |
| [1.21.111](https://feedback.minecraft.net/hc/en-us/articles/39932063411213) | Use | Retrieval near buttons and levers, mining through water and liquid sensing get fixes. |
| [1.21.120](https://feedback.minecraft.net/hc/en-us/articles/40566672351885) | Rendering | Reflections and surface noise get corrections. Underwater ambience changes. |
| [1.21.130](https://feedback.minecraft.net/hc/en-us/articles/41446685014669) | Contact | Roots can hold water. Light loss through water decreases. |
| [26.0](https://feedback.minecraft.net/hc/en-us/articles/43274629736717) | Movement | Dropped items travel with water again. |
| [26.10](https://feedback.minecraft.net/hc/en-us/articles/44418129038733) | Flow | Corner stairs next to other stair types stop leaking in newly targeted worlds. Prolonged lava activity receives a save-size and stability fix. |
| [26.20](https://feedback.minecraft.net/hc/en-us/articles/45400537384333) | Audio | Underwater block placement sounds return and an upcoming pool effect enters testing. |
| [26.30](https://feedback.minecraft.net/hc/en-us/articles/46570672409997) | Contact | At the edge of a shallow fluid, an entity above the surface no longer receives liquid effects. |
| [26.40](https://feedback.minecraft.net/hc/en-us/articles/47787720931213) | Flow | A spring effect can rise through moving liquid. |
| [26.50](https://feedback.minecraft.net/hc/en-us/articles/48826825649933) | Rendering | Water geometry closes gaps at banks and lips. The editing interface distinguishes still and flowing forms. |
| [26.60](https://feedback.minecraft.net/hc/en-us/articles/49852828563853) | Movement | Landing on solid ground at a water boundary, crouching while entering water and dismounting near lava receive changes. |
| [26.63](https://feedback.minecraft.net/hc/en-us/articles/50306516691853) | Contact | Uploaded editor worlds restore drops from environmental changes such as flooded crops. |
| [26.70](https://feedback.minecraft.net/hc/en-us/articles/50315932701837) | Flow | Water meeting blue ice can form brittle ice. A cold creature can frost surface sources. |
