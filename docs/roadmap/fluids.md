# Water and lava through the releases

[Roadmap](README.md) · [Java release history](java.md) · [Pocket and Bedrock releases](bedrock.md) · [Falling blocks](falling.md) · [Source keys and direct links](citations.md)

**Start with a timed channel.** At 20 simulation steps per second, the modern community reference for [water · `wiki:Water`](citations.md) gives one new cell every five steps, or a quarter second, up to seven cells sideways on flat ground. [Overworld lava · `wiki:Lava`](citations.md) takes about 30 steps for one cell. These are useful starting measurements for RustCraft. The linked release notices do not establish an exact Java 1.0 timer.

For [R3](README.md#r3), record the first step each cell changes in a flat trough and an open vertical shaft. Cover a lip, a lower basin, two adjacent sources, a removed source and a checkpoint halfway down. Repeat with a second player at a chunk boundary. Compare the host step, the moment the browser learns of the change and the first frame that displays it. Those measurements distinguish simulation rate from delayed rendering.

**Two easy mistakes.** Bedrock [1.20.40 · `feedback:20637099144333`](citations.md) added a short wait for picking up newly placed liquid. [1.20.80 · `feedback:26107776674445`](citations.md) restored immediate pickup. That wait concerned the bucket. It says nothing about how quickly a waterfall should grow. And Java [1.18 · `feedback:4415128577293`](citations.md) distinguishes local underground water levels from the distance within which cells receive updates. An aquifer can be present as soon as terrain loads.

The tables cover every numbered release row matching the [catalog](catalog.csv) topic `fluids` in this edition of the study. Each row links to a publisher notice and describes one or more relevant observations. A mention can concern presentation, generation or a creature without changing fluid spread. Shared notices may cover more than one build.

## Java

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.0 · `launcher:13198722495/10`](citations.md) | Flow | The launch notes flag a correction to lava spreading downward into water and a separate underwater lighting fix. |
| [1.3.1 · `launcher:28481708267/131`](citations.md) | Rendering | Rainwater can visibly drip through tree leaves. |
| [1.3.2 · `launcher:29554961741/132`](citations.md) | Contact | A fix addresses unexpected suffocation while submerged. |
| [1.4.4 · `launcher:35704186352/144`](citations.md) | Contact | Changes include fall damage in shallow water, slimes on water and the appearance of sand descending into lava. |
| [1.8 · `launcher:96439224994/18-the-bountiful-update`](citations.md) | Flow | Sponges regain the ability to absorb water and become wet. Ocean monuments add underwater terrain. |
| [1.13 · `feedback:360007323492`](citations.md) | Flow | Water can share a cell with selected blocks. Bubble columns and swimming change vertical travel. |
| [1.13.1 · `release:1131-released`](citations.md) | Flow | Fixes cover blocking water with slabs, opening wet trapdoors and contact with concrete powder. |
| [1.14 · `feedback:360027306551`](citations.md) | Data | The entity-tag discussion mentions existing fluid tags. No flow change is identified there. |
| [1.14.1 · `feedback:360028025252`](citations.md) | Terrain | A village trough’s recessed water appears on the fix list. |
| [1.14.2 · `feedback:360028919851`](citations.md) | Contact | A submerged campfire should stay unlit when struck. |
| [1.14.3 · `feedback:360030771451`](citations.md) | Flow | Water above a source no longer causes unwanted outward flow from neighboring sources. |
| [1.14.4 · `feedback:360030780172`](citations.md) | Contact | Falling concrete powder should preserve the waterlogged block below it. |
| [1.15 · `feedback:360037384972`](citations.md) | Use | Dispensers can fill bottles with water. Bees avoid entering it. |
| [1.15.2 · `feedback:360038800232`](citations.md) | Contact | Falling powder should harden alongside water and when dropped into deep water. |
| [1.16 · `feedback:360044911972`](citations.md) | Flow | Lava currents push entities. The release fixes lava and water mixing at an intermediate depth and adds basalt formation. |
| [1.16.2 · `feedback:360047630831`](citations.md) | Contact | Lanterns can hold water. Bubble columns affect additional moving objects. |
| [1.17 · `feedback:4402626897165`](citations.md) | Flow | Water can occupy rails without breaking them. Dripstone slowly collects water or lava from a source above. |
| [1.17.1 · `feedback:4404449719949`](citations.md) | Movement | Crossing flowing water should no longer cause rapid swimming state changes. |
| [1.18 · `feedback:4415128577293`](citations.md) | Scheduling | Aquifers set local water levels, pending fluid updates have distinct storage and simulation distance bounds the update area. |
| [1.18.2 · `feedback:4531177623437`](citations.md) | Rendering | The fixes include water appearing to move uphill and gaps in cave water generation. |
| [1.19 · `feedback:6731464524941`](citations.md) | Use | Leaves can hold water. Rapid bucket use receives a synchronization fix. |
| [1.19.1 · `feedback:34593554333197`](citations.md) | Habitat | Frog breeding fixes distinguish moving water from flooded blocks. |
| [1.19.3 · `feedback:11280166737293`](citations.md) | Flow | Separate game rules control water and lava source creation. The defaults enable water and disable lava. |
| [1.19.4 · `feedback:13987663727757`](citations.md) | Movement | Underwater dismounting depends on the mount. Sitting cats and first-person fire rendering receive fixes. |
| [1.20 · `feedback:16499677456781`](citations.md) | Use | Flooding a noise-making block changes its sound. Placement and collection produce distinct vibration events. |
| [1.20.2 · `feedback:19703470383757`](citations.md) | Use | Creative players can put water into barriers. State matching for fluids becomes stricter. |
| [1.20.3 · `feedback:21968446892173`](citations.md) | Data | An entity tag governs underwater breathing, and the trial-site experiment notes cave and aquifer intersections. |
| [1.20.5 · `feedback:26136167989005`](citations.md) | Contact | The fix list covers eye height above water and bucket actions beyond normal reach. |
| [1.21 · `feedback:27547857163917`](citations.md) | Terrain | Structure generation can apply or ignore waterlogging. Trial sites get fixes for unintended flooding. |
| [1.21.2 · `feedback:31261174284557`](citations.md) | Movement | Bubble columns interact differently with squid, minecarts and Creative flight after corrections. |
| [1.21.4 · `feedback:32385811139085`](citations.md) | Contact | Resin can hold water. Rising columns receive corrections for moving objects. |
| [1.21.5 · `feedback:35298208390797`](citations.md) | Movement | Bubble effects and sound change for unaffected entities. Boats and shallow columns receive fixes. |
| [1.21.6 · `feedback:37432144057997`](citations.md) | Scheduling | One block’s growth now depends on remaining submerged through several timed stages. |
| [1.21.7 · `feedback:37749451341965`](citations.md) | Rendering | A correction restores darkness effects underwater. |
| [1.21.9 · `feedback:39966147272589`](citations.md) | Use | Crouch-use with a bucket can target the neighboring block beside a waterloggable surface. |
| [1.21.11 · `feedback:41809981427213`](citations.md) | Flow | A dimension attribute controls faster, longer lava spread and stronger current. |
| [26.1 · `feedback:44551668333837`](citations.md) | Data | Fluid tags govern plant support and occupancy of bubble columns. |
| [26.2 · `feedback:46690753273997`](citations.md) | Contact | Pool reactions depend on source depth and what lies underneath the water. |
| [26.3 · `feedback:48913133328013`](citations.md) | Flow | Block tags describe obstacles and materials washed away by fluids. Aquifer configuration changes separately. |
| [26.4 · `feedback:51002078163085`](citations.md) | Flow | Fluid metadata uses level and source properties. Water meeting blue ice can form brittle ice. |

## Pocket

| Version and source | Area | Observation |
| --- | --- | --- |
| [0.15.2 · `feedback:360004168771`](citations.md) | Rendering | Still lava textures in a pack receive a correction. |
| [0.15.7 · `feedback:360004166471`](citations.md) | Rendering | Distant water in a headset mirror gets a texture fix. |
| [0.16 · `feedback:360004125932`](citations.md) | Rendering | Underwater textures change. |
| [0.16.2 · `feedback:360004125832`](citations.md) | Rendering | A visible seam at the waterline receives a headset fix. |
| [1.0.3 · `feedback:360004127812`](citations.md) | Terrain | Spawn selection tries to avoid lava. |
| [1.0.4 · `feedback:360004168711`](citations.md) | Flow | A village building should keep lava contained. |
| [1.0.7 · `feedback:360004168671`](citations.md) | Contact | A submerged explosive receives a player-damage correction. |
| [1.1 · `feedback:360004125192`](citations.md) | Flow | Nether lava spread distance and selection of unreachable drops are corrected. |

## Bedrock

| Version and source | Area | Observation |
| --- | --- | --- |
| [1.2 · `feedback:360004127432`](citations.md) | Flow | The release broadly reports corrections to flowing water in the world. |
| [1.2.3 · `feedback:360004168411`](citations.md) | Movement | Items carried by water move more smoothly. The flow animation becomes clearer. |
| [1.2.5 · `feedback:360004168331`](citations.md) | Movement | Creative sprinting in water with automatic jumping no longer activates flight unexpectedly. |
| [1.2.13 · `feedback:360004167331`](citations.md) | Contact | A nearby lava source should not ignite a player standing on partial blocks. Creative bottle filling changes too. |
| [1.4.0 · `feedback:360004203351`](citations.md) | Flow | A player can place water inside many non-solid blocks. Flowing water does not automatically enter them. |
| [1.4.1 · `feedback:360005021491`](citations.md) | Flow | The Switch launch notice carries the same distinction between placing water and receiving flow. |
| [1.5.0 · `feedback:360007164271`](citations.md) | Flow | Cave flow, descending surfaces and the dry face of flooded stairs receive fixes. Upward and downward columns arrive. |
| [1.6.0 · `feedback:360015202451`](citations.md) | Rendering | Visibility adapts in flowing water. Moving through flooded blocks preserves underwater fog. |
| [1.7.0 · `feedback:360017865652`](citations.md) | Contact | Moving water breaks rails again in this edition. |
| [1.8.0 · `feedback:360020386452`](citations.md) | Flow | Kelp growth depends on water depth and direction and stops creating a source as a side effect. |
| [1.9.0 · `feedback:360021523671`](citations.md) | Flow | A horizontal current above soul sand no longer turns into a bubble column. |
| [1.10.0 · `feedback:360025059512`](citations.md) | Habitat | Kelp no longer grows into sideways currents. |
| [1.11.0 · `feedback:360026977492`](citations.md) | Movement | Creature routes can pass through flooded plants. |
| [1.11.3 · `feedback:360028439431`](citations.md) | Movement | Creatures unable to float can walk along the bottom. |
| [1.11.4 · `feedback:360028691471`](citations.md) | Movement | The follow-up notice also lists bottom-walking behavior. |
| [1.12.0 · `feedback:360030428752`](citations.md) | Flow | Water and moving lava form cobblestone correctly again. Water crossing string no longer leaves a stray flow. |
| [1.13.0 · `feedback:360035247792`](citations.md) | Contact | Updating a flooded cell no longer causes a spurious signal in the same chunk. |
| [1.14.0 · `feedback:360037105792`](citations.md) | Habitat | Sugar cane remains supported when a neighboring water cell becomes waterlogged. |
| [1.16.0 · `feedback:360044928311`](citations.md) | Flow | Lava pushes entities. A piston moving a flooded block removes its stored water. Buckets can collect from bubble columns. |
| [1.16.1 · `feedback:360045602971`](citations.md) | Contact | Specific heat-resistant items stop disappearing in fire or lava. |
| [1.16.20 · `feedback:360046901272`](citations.md) | Habitat | Several aquatic creatures can spawn in bubble columns again. |
| [1.16.100 · `feedback:360052592091`](citations.md) | Flow | Column water spreads again and underwater lanterns stay in place. |
| [1.16.210 · `feedback:360057677072`](citations.md) | Movement | Riders avoid landing in liquid when dismounting. Submerged blasts affect motion again. |
| [1.17.0 · `feedback:4402427632013`](citations.md) | Scheduling | A source above dripstone can fill a cauldron slowly. |
| [1.17.10 · `feedback:4404454406285`](citations.md) | Contact | Falling heavy objects can affect creatures when landing in liquid. Cave water generation is still experimental here. |
| [1.17.30 · `feedback:4409292961677`](citations.md) | Use | Stored structures restore columns and a dispenser collecting water removes the bubbles. |
| [1.17.40 · `feedback:4411311573133`](citations.md) | Use | Fish colors survive bucket transport. |
| [1.18.0 · `feedback:4414284658701`](citations.md) | Terrain | Aquifers add underground lakes at local levels independent of the surface. |
| [1.18.10 · `feedback:4422385469837`](citations.md) | Flow | Water near edges resumes correct flow. Underground lakes receive missing cells. |
| [1.18.30 · `feedback:5520890863245`](citations.md) | Contact | Creative flight resists currents, dripstone needs a source and certain plants break in moving water. |
| [1.18.31 · `feedback:5842521639693`](citations.md) | Rendering | An iOS fix corrects the appearance of flowing lava and water. |
| [1.19.0 · `feedback:6613754674829`](citations.md) | Habitat | Amphibian life cycles use water, and adaptable underwater fog becomes configurable. |
| [1.19.10 · `feedback:7463497138829`](citations.md) | Use | Bucket targeting on flooded interactive blocks changes. The update also fixes diagonal liquid corners and plant support. |
| [1.19.20 · `feedback:8268517593485`](citations.md) | Use | A failed attempt to fill a partial block no longer consumes lava. |
| [1.19.30 · `feedback:9272494067469`](citations.md) | Movement | Drops stop getting stuck at a current’s edge. An iOS texture animation issue is also fixed. |
| [1.19.40 · `feedback:10108618123405`](citations.md) | Movement | Column force is adjusted. A trapdoor at the surface no longer causes accumulating fall damage. |
| [1.19.50 · `feedback:10833168748557`](citations.md) | Scheduling | Sugar cane waits for a later random update after losing its water supply. Columns regenerate over magma. |
| [1.19.60 · `feedback:12708273043341`](citations.md) | Rendering | A stranded luminous creature’s particles and a scripting interface mention water. |
| [1.19.70 · `feedback:13857979785613`](citations.md) | Movement | A cart can eject a rider into liquid, and scripts gain a liquid check. |
| [1.19.80 · `feedback:15171804661005`](citations.md) | Rendering | Submerged sponges lose inappropriate drip particles. Entering lava in third-person no longer blacks out the camera. |
| [1.20.0 · `feedback:16421714461453`](citations.md) | Contact | A roofed upward column receives a fall-damage fix. Flooding a noise source can silence it. |
| [1.20.10 · `feedback:17381681401357`](citations.md) | Data | Creator APIs expose container contents and fluid types. |
| [1.20.30 · `feedback:19545277817357`](citations.md) | Flow | Changing a signal in a repeater or comparator no longer disrupts the current. |
| [1.20.40 · `feedback:20637099144333`](citations.md) | Flow | Water and moving lava mix differently. A newly placed liquid gains a brief collection delay. |
| [1.20.50 · `feedback:21750153148173`](citations.md) | Movement | Touch users can crouch in water. |
| [1.20.60 · `feedback:23875745708557`](citations.md) | Contact | Mining frosted ice with the preservation effect should leave no water. Lighting after exiting water gets a fix. |
| [1.20.70 · `feedback:24797348001037`](citations.md) | Use | The shared update corrects building over water and submerged target detection. |
| [1.20.71 · `feedback:24797348001037`](citations.md) | Use | The same rollout covers both platform numbers. No separate flow-speed change is listed. |
| [1.20.80 · `feedback:26107776674445`](citations.md) | Use | Immediate bucket collection returns, reversing the delay in 1.20.40. |
| [1.21 · `feedback:27451789924237`](citations.md) | Data | A targeting option lets liquid block an entity query. |
| [1.21.20 · `feedback:29110275666957`](citations.md) | Habitat | Drowned can spawn in flooded underground areas beneath dripstone. |
| [1.21.30 · `feedback:30220110283533`](citations.md) | Flow | Vertical piston retraction no longer leaves phantom water visible on the client. |
| [1.21.40 · `feedback:31222183227149`](citations.md) | Data | Creator options include underwater effects. Hot liquid changes one creature’s cooked drops. |
| [1.21.50 · `feedback:32344904160397`](citations.md) | Rendering | Liquid surfaces under metal grates receive a geometry fix. |
| [1.21.60 · `feedback:34034576387469`](citations.md) | Flow | Water placed over magma or soul sand can spread again. Ravines interact more consistently with underground water. |
| [1.21.70 · `feedback:35256043330189`](citations.md) | Use | Rapidly placing adjacent blocks under liquid no longer briefly replaces the second placement. |
| [1.21.80 · `feedback:36236281562637`](citations.md) | Contact | Basalt formation works with another placement order. Sprint and swim speeds are adjusted. |
| [1.21.90 · `feedback:37393460002957`](citations.md) | Use | A failed dispenser action on a submerged block leaves the lava bucket intact. Timed water-dependent growth ships. |
| [1.21.100 · `feedback:38581287884557`](citations.md) | Terrain | Frozen oceans gain open areas, swamps get shallow pools and isolated liquid hits register in queries. |
| [1.21.111 · `feedback:39932063411213`](citations.md) | Use | Retrieval near buttons and levers, mining through water and liquid sensing get fixes. |
| [1.21.120 · `feedback:40566672351885`](citations.md) | Rendering | Reflections and surface noise get corrections. Underwater ambience changes. |
| [1.21.130 · `feedback:41446685014669`](citations.md) | Contact | Roots can hold water. Light loss through water decreases. |
| [26.0 · `feedback:43274629736717`](citations.md) | Movement | Dropped items travel with water again. |
| [26.10 · `feedback:44418129038733`](citations.md) | Flow | Corner stairs next to other stair types stop leaking in newly targeted worlds. Prolonged lava activity receives a save-size and stability fix. |
| [26.20 · `feedback:45400537384333`](citations.md) | Audio | Underwater block placement sounds return and an upcoming pool effect enters testing. |
| [26.30 · `feedback:46570672409997`](citations.md) | Contact | At the edge of a shallow fluid, an entity above the surface no longer receives liquid effects. |
| [26.40 · `feedback:47787720931213`](citations.md) | Flow | A spring effect can rise through moving liquid. |
| [26.50 · `feedback:48826825649933`](citations.md) | Rendering | Water geometry closes gaps at banks and lips. The editing interface distinguishes still and flowing forms. |
| [26.60 · `feedback:49852828563853`](citations.md) | Movement | Landing on solid ground at a water boundary, crouching while entering water and dismounting near lava receive changes. |
| [26.63 · `feedback:50306516691853`](citations.md) | Contact | Uploaded editor worlds restore drops from environmental changes such as flooded crops. |
| [26.70 · `feedback:50315932701837`](citations.md) | Flow | Water meeting blue ice can form brittle ice. A cold creature can frost surface sources. |
