# RustCraft Studio

**[Download RustCraft Studio](https://rustcraft.breadsticklabs.com/#studio)** · [Write your first shot](shot-scripting.md#your-first-shot) · [Inspect actors](#inspect-actors) · [Paint a mob](mob-art.md) · [Inspect structures](#inspect-structures) · [Test a texture pack](#test-a-terrain-pack) · [Compare catalog exports](#compare-a-change) · [Work with an agent](studio-agents.md)

To browse items, actors and structures, edit scripts and export previews without installing the desktop app, see [Studio in the browser](browser-studio.md).

Studio is an optional desktop app. Use **Items** to inspect blocks, inventory icons, outfits and hand poses. Choose **Actors** to explore mobs and projectiles. Use **Structures** to tour generated landmarks. Use **Scripts** to stage a scene, direct a camera and export a sequence of frames or a [video](shot-scripting.md#make-a-video). All four views use RustCraft’s renderer and a temporary world in memory. You can work offline without installing the game, choosing a player profile, opening a save or connecting to a server.

## Customize Classic

The game and Studio use Classic artwork. Open a terrain PNG in **Terrain** or a folder of [mob repaints](mob-art.md) in **Mob skins**. Press **F5** to reload your edits. Use **Terrain → Use original** or **Mob skins → Use built-in skins** to restore one layer at a time.

Studio reads its own files independently of the game. To try an edit in the desktop game, open **Settings → Packs**, select a terrain PNG or update the mob folder, then choose **Done**.

## Try a scene

1. Extract the archive for your computer. Open **RustCraft Studio.app** on macOS, **rustcraft-studio.exe** on Windows or **rustcraft-studio** on Linux. The window and image exports need a graphics adapter supported by WGPU.
2. Select **Scripts** and press **Play**. In **Workshop**, Ada approaches the wood, breaks a log and puts a torch in its place. Pause and step from frame 29 to 30 to see the chips.
3. Choose **Examples → Before Nightfall** for the homepage film. Select **Prepare** to render all previews in advance, then press **Play**. **Jump to shot → Timber** goes straight to the trees. Drag the timeline to inspect the action.
4. Choose **Save as…** to keep a copy of the script. With FFmpeg installed, click **Export…** to save a WebM movie. The arrow beside it offers MP4 and separate PNG captures. See [Export Gallery at 1440p](shot-scripting.md#export-gallery-at-1440p) for a walkthrough.

To work with a coding agent, open **Scripts → Agent**. Choose **Copy Codex setup…** for TOML or **Copy MCP setup…** for JSON and pick a scripts folder. The [agent guide](studio-agents.md) explains how to connect a client and request a change.

## Run commands

For batch renders, open a terminal in the extracted folder. Whenever a command begins with `./rustcraft-studio`, use the launcher for your platform.

| Platform | Example |
| --- | --- |
| Linux | `./rustcraft-studio edit examples/shots/workshop.shot` |
| Windows PowerShell | `.\rustcraft-studio.exe edit examples/shots/workshop.shot` |
| macOS Terminal | `"./RustCraft Studio.app/Contents/MacOS/rustcraft-studio" edit examples/shots/workshop.shot` |

Run `./rustcraft-studio --help` for usage, `--version` for the release number or `--smoke-test` to rehearse the bundled scripts without a GPU. For a source checkout, see [Build from source](#build-from-source). The release includes scripts and these guides alongside the app. The catalog HTML report and gameplay checks later in this guide use additional tools from the [source repository](https://github.com/Breadstick-Labs/RustCraft).

## Inspect a case

In **Items**, search by name, decimal item ID (`35`), exact stack (`35:9`) or serialized block state (`#301`). The default scope includes items outside the Creative palette. Click either key beside the heading to copy the stack or state ID.

The inspector uses the selected variant. Compare wood slab `44:2` (150 fuel ticks) with crimson planks `5:10` (no fuel). For a potion or tipped arrow, **Base duration** shows the effect at full strength for its delivery method. Try `373:16386` for 3,600 ticks of swiftness before splash distance reduces the duration. Instant effects and formulas without effects have no timer.

Select **Placed states** to browse the serialized registry, or type `#` followed by a state number to enter that list. Clear the search to step through orientations, fill levels and growth stages with the arrow keys. In this scope a bare number also selects a state. Search for an exact material such as `35:2` to see just the matching variant. The other views show that material stack. **Browse material stack** returns to the item list. `#0` shows the empty stage and has no inventory stack.

Search **Placed states** for `snow layers 6`, `vines west up north`, `frame facing west`, `wire dot lit` or `tnt unstable`. The short captions show the pose. For example, `#78` is one layer of snow and `#11790` is six layers. Both use stack `78:0`. Search for `repeater facing east unpowered` to inspect `#12111`. Compare it with `#12115` to see the same repeater when powered.

| Control | Action |
| --- | --- |
| Ctrl/Cmd + F, Esc | Focus search, clear it |
| Arrow keys, Prev, Next | Move through filtered results outside the search field |
| 1–4 or the thumbnails | Select placed/model, ground pickup, first person or explorer |
| First-person menu | Choose 16:9, 4:3, 9:16 or 21:9 to inspect the full frame |
| Pin in first person | Keep the current placed block in front of the player while changing stacks. Scroll to step closer or back, then choose Unpin block or Reset to clear it. |
| Drag, scroll | Orbit and zoom. In first person, drag changes the background and the hand retains its game projection. |
| Space, Night, R | Animate the selected view, switch lighting, reset camera and pose |
| Hover or click a source tile | Magnify raw pixels or find all related stacks |
| Placed state | Override the world model while retaining the same stack in the other panes. Choose Air for an empty stage. |
| Layout | Inspect a 3 × 3 wall or floor for full blocks. Connected blocks offer rows, a corner or a four-way join where applicable. |
| U or Inspect underside | Lift a block above the floor and look up at it. Drag to orbit or press U again to return to placement. |
| Inspect grip model | Center the carried mesh instead of placing a block or a vehicle |
| Pose | Scrub the swing and try the alternate pose where available |

Select **Wearable armor** to inspect an equipped piece. **Wear matching set** puts on all four pieces from the same material and keeps them together as you browse. The **Inventory player** panel uses the in-game inventory drawing code, while **Explorer** uses the world renderer. Hover over the inventory figure to change its angle. The exported explorer still wears the individual piece so a change can be traced to its slot.

The **Item** and **Worn** tiles show the loose sprite and the material sampled by the worn panels. For example, search `sprite:151` to find all four articles of chain armor. In both viewers, selecting a tile finds its other uses.

For a paired bed, the source list includes the plank frame and wool pillow. Try `terrain:105` to find wool and every bed with a pillow. The original single-cell bed (`#26`) only displays the mattress. Where code supplies the placed colors, Studio names the drawing function. For instance, editing a rail's assigned terrain tile leaves the colors drawn by `machine_art::device` unchanged.

Select a chest in **Items** to see **Lid** in the inspector. Drag from 0° to 90° to set a still pose. **Open** and **Close** animate the lid silently. Toggle **Large chest** for a shared lid on normal, trapped and copper chests. Selecting either half in **Placed states** shows the pair. Ender chests, chest boats, rafts and minecarts have one size.

Select **Food and drinks**, then switch on **Eat**, **Drink** or **Drink milk**. The progress slider scrubs the same action in first person and on the explorer. Space plays the meal at game speed. Browse to another food to compare at the same tick, or choose another kind of item to leave the pose. Studio drives the hand and observer gesture without consuming an item.

To compare held items against a particular block, search for a state such as `#312` and select **Pin in first person**. Studio returns to the stack list. Choose `374:0` for the empty glass, then `373:0` and **Drink**. The background keeps the selected water level while the other panes follow the current item. A pin uses the standing player's camera and a single placed block at ground height. It leaves the exported regression sheets unchanged. In portrait, the close view crops the sides of the cauldron to keep the lowest waterline visible.

The inventory area uses the game slot painter at ordinary and enlarged sizes. The second slot shows the maximum stack or a partially worn item where applicable. The explorer wears armor in its slot and carries other items. For planting, pouring, signs, pictures and vehicles, the main view shows the corresponding world object. A centered model uses the unposed grip geometry and hand material. Texture tiles show source pixels before shading, tint and procedural additions. A tile alone can differ from the finished object.

## Preview a ride

In **Items**, search for `333:0` (oak boat), `641:0` (raft) or `328:0` (minecart). Choose the placed model and turn off **Inspect grip model**. Set **Seat 0** to a player with a tool. In an ordinary boat or raft, set **Seat 1** to a chicken or piglet. Use **Swap seats** to change the order or choose **Empty** to remove a rider. Chest variants have one seat. A utility cart has none. If you change to a smaller vehicle, clear the unavailable seats or go back to a larger vehicle.

In a rideable minecart, try **Creeper** or **Glow squid** in **Seat 0**. A boat has a narrower passenger list. Switching to an incompatible vehicle keeps the selection and shows a warning until you choose a valid rider or **Empty**. Chest, furnace, TNT and hopper carts have no passenger seats.

Drag to orbit and zoom to inspect the pose. Select **Moving ride** and advance the preview to inspect paddling. **Open ride in Scripts** creates an editable path with the selected vehicle, riders and held items. Save any current script first or cancel the replacement prompt to keep editing it. Try **Passengers** in Scripts for a [seated camera cut and a cart exit](shot-scripting.md#seats-and-passenger-cameras).

## Inspect structures

Use the [structure catalog and sample routes](structures.md) to find each example in a fresh world.

Open **Structures** and filter by realm or search by family name. Choose **Copy location** to record the sample seed, origin, block count and point of interest. The preview isolates blocks from the generator so you can inspect buried rooms without digging. It does not open or change a saved world.

| Preset | What to inspect |
| --- | --- |
| **1 · Global** | The entire layout in parallel projection. Compare wings and connecting paths. |
| **2 · Outside** | The facade from a lower perspective. |
| **3 · Inside** | A cutaway around a room or the central area of an open site. |
| **4 · Special** | A close cutaway around the named point of interest. |

In a cutaway, use **Layers above** to move the ceiling from the target level to six blocks above it. Drag to orbit, scroll to zoom or start **Orbit** for a continuous tour. Double-click the preview to reset. **Save PNG…** writes a 1024 × 768 image to a new file.

Choose **Pieces** to browse individual templates and alternate palettes. Search by path, for example `end_city/ship`. Choose **All** to return to the assembled structures. Run `structures pieces` to list renderable templates and `structures substitutions` to audit material replacements.

For repeatable captures, `structures list` prints JSON with each name, realm, point of interest and preview key. Pass the key to `preview` and quote it if it contains spaces. The default preset is `global`.

```sh
./rustcraft-studio structures list
./rustcraft-studio preview "structure:Stronghold" stronghold.png special
```

To inspect block states, run `./rustcraft-studio structures data 0 sample.json`. Replace `0` with the index from `structures list` and use a new filename. See [Compare a structure sample](structure-qa.md) to check a local template against the exported positions.

## Inspect actors

Choose **Actors → Mobs** and search for `mob:Sheep`. Switch between **Adult** and **Young**. Studio keeps the adult framing so you can judge the change in size. Hover over the wool swatches to see each color’s name and number, then select color 3. Choose the **Side** view, select **Walk** and press **Play**. Pause on frame 7 and toggle **Shorn** to compare the same stride with and without wool. On an adult, switch between red and blue to see the stubble change color. A shorn lamb has no visible stubble, so choose **Adult** or switch off **Shorn** to edit the color.

Choose **Field** to see the animal against terrain, or **Isolated** for a plain background. Try **Day** and **Night**. **Save PNG…** writes the current view at 1024 × 768 without controls. Choose a fresh filename.

| Control | Action |
| --- | --- |
| **All**, **Mobs**, **Projectiles** | Filter the list. Click the key in the inspector to copy it for the command line. |
| Ctrl/Cmd + F, Esc | Focus search, clear the search text |
| Arrow keys, **Prev**, **Next** | Browse the filtered list outside text fields |
| 1–5 or the thumbnails | Select **Angle**, **Front**, **Side**, **Back** or **Iso** |
| Drag, scroll | Orbit the model, zoom in or out |
| Space, frame slider | Play or pause at 20 frames per second. Scrub the full length of the selected motion. |
| R, double-click, **Reset** | Reset the view and animation while keeping the chosen actor and appearance |

**Iso** uses parallel projection. The far side stays at the same scale as the near side, making it easier to compare the proportions of the head, shoulders and legs. The readout below the preview gives width, height and depth in blocks. Studio fits each species to its own frame. To compare sizes across species, place them together in a script.

**Turntable** takes four seconds per revolution. **Walk** keeps the camera still and repeats a stride every 20 frames. The motion list changes with the model, age and equipment.

### Replay an encounter

- Choose **Skeleton** and **Shoot**. Use the side view to compare frame 9 at rest, 10 at the start of the draw, 29 at full draw and 30 at release. Check the arrow against the grip on frame 31. Switch hands and compare the front view. **Bogged** and **Parched** take longer between shots.
- Choose **Pig** and **Watch**. Follow the eyes from the front and the head tilt from the side. Try **Tempt** and **Flee**, then switch to **Saddled Pig**.
- Choose **Creeper** or **Charged Creeper**. In **Prime** the approach ends at frame 10 and the blast begins at frame 40. **Cancel** lets the fuse wind down after frame 25.
- Use **Cast** on a guardian, evoker or warden. The slider includes the last frames of the longer attacks. Use **Volley** on a blaze to see each fireball leave.
- Try **Volley** on a snow golem. Step from frame 19 to 20 to see the release, then to 40 for the second throw. Try a llama or trader llama at frames 40 and 80. Switch to **Young** to see the lower launch point.
- Choose **Sit** for a cat, wolf or parrot. Their heads follow the viewer as they sit still. Choose **Bonded** for a standing pet. Dye a cat or wolf collar, then switch to **Young** to see how it fits a smaller animal.
- Pick a parrot and try **Flight** from frames 8 to 61. Switch to **Dance** for a sidestep and head bob from 10 to 64. In **Mimic**, watch the beak during the skeleton call at 12–19 and the creeper call at 46–53. The preview is silent.
- Select **Rear** on an adult polar bear. Step from frame 18 to 23 for the rise, then to 28 for the first swipe and 48 for the second. Cubs can watch the encounter.
- Choose an iron golem and select **Lift**. Compare frames 28, 33 and 38 from the side to see both arms rise and settle. Switch to **Offer** for a poppy in the right hand. Try all four crack levels.
- For a cat or ocelot, choose **Pounce**. Watch the low stalk at frame 4, the sprint at 18 and the strikes at 28 and 48. Cats can also **Nap** or **Hiss**. Try **Shake**, **Beg** and **Bite** on a wolf.
- For a slime, magma cube or empty sulfur cube, try **Hop**. The camera holds still so you can compare launch and landing across sizes. An adult sulfur cube carrying **Tnt** can **Ignite**. Its fuse runs from frame 10 through 129 and the blast starts at 130.

These are repeatable pose previews on a fixed stage. Play Survival to test detection, cover, collision and damage.

For fish, switch from **Turntable** to **Swim** and press Space to repeat a 20-frame stroke from your chosen angle. Compare three salmon sizes or watch how the pufferfish silhouette changes with **Inflation**. Choose a tropical preset and change **Pattern**, **Base** or **Accent** to mix your own colors. In scripts, the color numbers run from 0 (white) through 15 (black) in menu order.

For a glow squid, choose **Adult** or **Young**. Switch to **Swim** to see all eight arms open and close over 40 frames. Use **Night** to compare **Glow**, **Dim** and **Ink**. The selected appearance stays fixed as the model moves.

For a bee, switch between **Adult** and **Young**, then turn on **Hover**. Scrub a few frames from the side to compare the two wings. Choose **Nectar** to mark the abdomen. **Angry** changes the eyes, and **Spent** removes the stinger. The two ages and all six markings are available in shot scripts.

Search for a hive or nest in the item viewer. The placed state shows the entrance direction and honey level. Search for **ready** to find the level 5 fronts. The first five levels share a dry entrance.

The catalog contains **93 mob entries** and **19 projectile entries**. Some entries share a species. Select a row to see its supported combinations.

| Actors | Previews |
| --- | --- |
| Villagers and zombie villagers | 112 each. Each of seven regions has 15 adult roles and one child. |
| Horses | 70 across two ages, seven coats and five markings. Adult equipment is optional. |
| Young companions | Select **Young** and **Bonded** for a cat, wolf, fox, ocelot or nautilus. Cats and wolves can wear a colored collar. |
| Lantern Moth | Scrub **Hover** to follow the wing tips. Turn to the back at night to see the glowing tail. |
| Glow squid | Two ages. The three lighting and ink choices share those models. |
| Bee | 12 across two ages, calm, angry and spent appearances with and without nectar. |
| Slimes and magma cubes | Use **Small** for the smallest body and **Variant** for the larger sizes. |
| Sheep | Two sizes, 16 dyes and two fleece states. **Rainbow (jeb_)** cycles the visible wool colors while preserving the dye. |
| Fish | Four species. Tropical fish have 22 named presets within 3,072 pattern and color combinations. |
| **Saddled Pig** and **Charged Creeper** | Two special adult forms |
| **Ender Dragon** | One flying model. Scrub the wings independently of the game’s encounter. |
| **Projectiles** | Includes the flying Eye and the egg from [First Flight](../examples/shots/flight.shot) |

**Open in Scripts** starts a two-second example with your chosen actor. **Copy shot** puts the complete example on the clipboard. Both use a preset camera. Studio asks before replacing an unsaved script. To add the actor to a film you’re already writing, choose **Copy actor**, switch to **Scripts** and paste the declaration and pose into your shot. If the name is taken, rename it on both lines. See [Cast and actions](shot-scripting.md#cast-and-actions) to move the actor or change its appearance mid-shot.

### Reproduce a view from a terminal

Use `./rustcraft-studio actors` to open this tab directly. The following commands list the available keys and save individual previews.

```sh
./rustcraft-studio actors list
./rustcraft-studio preview mob:Wolf wolf.png iso
./rustcraft-studio preview mob:Villager librarian.png biome Taiga job Librarian walk frame 7
./rustcraft-studio preview mob:Villager child.png young biome Snowy
./rustcraft-studio preview mob:ZombieVillager patient.png biome Desert job Cleric curing front frame 3
./rustcraft-studio preview mob:Wolf wolf.png iso
./rustcraft-studio preview mob:Sheep lamb.png young dye 3 walk side frame 7
./rustcraft-studio preview mob:Sheep shorn.png young dye 3 shorn walk side frame 7
./rustcraft-studio preview mob:Sheep rainbow.png dye 14 jeb_ side frame 275
./rustcraft-studio preview mob:SaddledPig saddle.png walk field front frame 10
./rustcraft-studio preview mob:Horse foal.png young coat Creamy marking Dots side
./rustcraft-studio preview mob:Llama pack.png carpet 9 walk side frame 7
./rustcraft-studio preview mob:HappyGhast flight.png harness 9 goggles hover frame 7
./rustcraft-studio preview mob:Horse riderless.png coat Brown marking Stockings saddle armor Leather tint 2A65BD walk frame 7
./rustcraft-studio preview mob:ChargedCreeper charged.png night field prime frame 39
./rustcraft-studio preview mob:Pig watch.png watch front frame 20
./rustcraft-studio preview mob:Wolf pup.png young sit collar LightBlue frame 20
./rustcraft-studio preview mob:Skeleton bow.png shoot side frame 29
./rustcraft-studio preview mob:Warden spell.png cast iso frame 90
./rustcraft-studio preview mob:MagmaCube hop.png variant Big hop side frame 17
./rustcraft-studio preview mob:SulfurCube fuse.png carrying Tnt ignite frame 129
./rustcraft-studio preview mob:Salmon salmon.png size Small side swim frame 8
./rustcraft-studio preview mob:GlowSquid squid.png young ink night swim frame 18
./rustcraft-studio preview mob:LanternMoth lantern.png hover back field night frame 3
./rustcraft-studio preview mob:Pufferfish puffer.png puff Full front
./rustcraft-studio preview mob:TropicalFish tang.png preset Blue_Tang
./rustcraft-studio preview mob:TropicalFish reef.png pattern Kob base 0 accent 7 side
./rustcraft-studio preview projectile:Egg egg.png side
```

`actors list` prints JSON with case-sensitive keys and the `young`, `fleece` and `walk` options supported by each mob. The default view is isolated in daylight at the angled preset, frame 0. Pick one of `front`, `side`, `back` or `iso` to change the starting angle. On a turntable, `frame N` rotates the camera from that angle. Use `young` for either a young or small form. Only sheep accept `dye 0` through `dye 15`, `shorn` and `jeb_`. The last option fixes the camera and cycles the wool through all 16 colors over frames 0–399. Shorn adults keep small colored patches. In the game, name the sheep exactly `jeb_` to see this effect.

Select an adult **Happy Ghast** and choose **Harness** and **Lower goggles** to inspect the flight gear. Use `harness 0` through `harness 15` on the command line. Add `goggles` to show the lenses lowered as they are during a ride.

Select an adult **Llama** or **Trader Llama** and choose **Carpet** to compare the sixteen colors. The preview command accepts `carpet 0` through `carpet 15`. In the world, use a carpet on a tame adult or sneak and use it to open the gear slot. A carpet adds no armor.

For a [horse](horse-care.md), choose **Coat** and **Marks**. An adult can wear a saddle and any of six armor materials. Choose **Leather** to pick a tint or **Clear dye** to restore the hide. On the command line, use the case-sensitive names from the horse’s `coats`, `markings` and `armor` lists. Give `tint` six hexadecimal digits. Scripts keep the age, coat and markings. Equipment is a preview control.

For a villager or zombie villager, choose **Appearance** in Actors to change the region and the adult job. The `biomes` and `professions` arrays in `actors list` give the accepted names. A young villager wears the regional outfit without a job. The default adult is unemployed and wears the plains outfit. Use **Curing** to preview the shudder of a [recovering resident](villagers.md#rescue-a-zombie-villager). It holds the camera steady as you scrub. Copying a cast member into Scripts keeps the outfit and age. The recovery animation is a viewer control.

## Test a terrain pack

Choose **Terrain → Save original PNG…**. Save a new file called `wood.png`. This gives you RustCraft’s unmodified 256 × 384 terrain atlas, with 16 × 16 tiles. Studio refuses to overwrite an existing template.

Open the new PNG in a pixel editor. For a bark test, edit tile `terrain:51`, the fourth tile in the fourth row. Counting from zero at the top left, that is X = 48–63 and Y = 48–63. The next two tiles hold the log’s cut ends. Retain the atlas dimensions and transparency. The game fills missing workshop tiles when loading older packs.

Concrete and concrete powder use two grayscale tiles in the top row. All 16 colors share `terrain:1` for the smooth surface and `terrain:2` for the grainy powder. Edit the brightness of the mask to adjust the shading. Keep every pixel opaque with equal red, green and blue values. Leave the top left pixel of each tile unchanged (134 for concrete, 136 for powder). If a tile is transparent, colored or missing that marker, Studio and the game substitute its Classic mask in memory. Older packs can leave those slots empty.

To inspect a stonecutter, run `./rustcraft-studio preview 149:0 cutter.png`. The saw uses iron from `terrain:126`, stone from `terrain:3` and planks from `terrain:15`. Studio and the game generate the blade frames from those tiles. To try it in Survival, put one iron ingot above the middle of a row of three stone blocks at a crafting table. Place the cutter and use the base to open it. Add stone on the left, choose a shape in the middle and take the result on the right. One stone makes two stone slabs. Shift-click the result to process as many whole batches as fit.

Compare the [door, gate and fence families](farming.md#grow-bamboo-and-build-a-gate) with their placed shapes. Run `./rustcraft-studio preview 324:7 cherry.png` to see a cherry door or `./rustcraft-studio preview 85:12 corner.png corner` for a bamboo fence turning a corner. Select the trapdoors at `96:0` through `96:12` to check both mounting heights. The panels and rail details come from the active pack. Keep the same 256 × 384 file size.

Compare the [lush cave plants](farming.md#find-a-lush-cave) with their inventory art. Try `./rustcraft-studio preview 196:0 blossom.png` for the spore blossom and `./rustcraft-studio preview 199:0 berries.png` for the glow berries that start a cave vine.

To inspect the [seed 0 reef](farming.md#visit-a-coral-reef), enter `#5798` in **Placed states**. This north-facing bubble coral fan is underwater. Search `217:2` to compare its floor and wall positions, wet and dry. All ten states share one inventory stack. Search `bubble_coral_wall_fan` to narrow the results to wall mounts. Studio lists `textures::reef` as the source of the procedural art.

The Studio archive includes [Fields and flowing water](farming.md) and its flood harvester picture. Extract the whole archive to keep the picture beside the guide. Links from that guide to the main controls and server instructions open online.

To inspect a cobblestone wall, run `./rustcraft-studio preview 150:1 post.png` and `./rustcraft-studio preview 150:1 joints.png wall`. Try `row-x`, `corner` or `cross` in place of `wall`. The variants from `150:0` to `150:8` use brick, cobblestone, End stone brick, mossy cobblestone, mossy stone brick, Nether brick, red Nether brick, sandstone and stone brick. Each uses the corresponding block faces in your texture pack. Cut one block into one wall at a stonecutter, or arrange six matching blocks in two full rows at a crafting table for six walls. Posts and sides change when you build next to them or add a block above.

To inspect the [stone available to masons](villagers.md#sell-stone-to-a-mason), run `./rustcraft-studio preview 173:3 joints.png corner` for a polished deepslate wall, or `./rustcraft-studio preview 178:0 button.png` for a polished blackstone button. Select its mounted and pressed states in Studio. Quarry faces combine the pack's stone, sand or Nether textures with the finish of each rock. Nether Quartz uses `sprite:288`, separate from the block of quartz and its cut forms.

Studio draws masonry finishes from the active pack each time you load it. To change the stone grain, edit `terrain:3` for smooth stone or `terrain:294` for chiseled stone bricks. Sandstone finishes use `terrain:72`, with `terrain:73` and `terrain:74` for the top and bottom of cut and chiseled blocks. End Stone Bricks use `terrain:363`. Red, cracked and chiseled Nether bricks use `terrain:336`. Smooth stone slab edges use `terrain:3`. Transparent pixels in these sources use the original stone underneath. These patterns occupy a separate row in memory, so exported packs stay 256 × 384.

Carpet shares the matching wool faces at `terrain:105`, `terrain:106` and `terrain:107`. Choose `171:10` to compare the top and underside of purple carpet with purple wool at `35:10`.

Stained glass uses the three clear glass faces at `terrain:60` through `terrain:62`. Each stained pane uses the matching pane faces at `terrain:306` through `terrain:308`. The dye fills transparent areas and the painted frame stays denser. Keep highlights in the PNG to see both effects. Choose `160:14` under block states, then switch between **Isolated** and **Four-way** to check how a red pane meets its neighbors. Search for `wet pane` to inspect each waterlogged color with its water surface. Both the wet and dry states use the same item.

Terracotta uses the clay faces at `terrain:246`, `terrain:247` and `terrain:248` for its grain. Glazed terracotta takes its fine shading from the clay top at `terrain:247`. Studio generates the 16 patterns in memory. To inspect all four directions of magenta glaze, search for `235:2` in the block states. Leave the PNG dimensions unchanged.

Choose **Terrain → Open PNG…** to preview `wood.png`. Use **Terrain → Use original** to return to Classic terrain at the same frame. You can also load the pack at startup.

```sh
./rustcraft-studio --pack wood.png
./rustcraft-studio --pack wood.png actors
```

In **Items**, search for `17:0` to inspect a log or `terrain:51` for the items that use its bark. Hover over the source tiles to see the unlit pixels. Switch to **Scripts** and play **Workshop**. Save a change to `wood.png` in your pixel editor, then press **F5** in Studio. The new terrain appears in **Items**, **Scripts** and the **Field** stage in **Actors**. A failed reload leaves the last valid texture in place. [Compare two takes](shot-scripting.md#compare-two-takes) to check that the new artwork kept the staging and timing.

Leaves illustrate the difference between source art and final shading. Oak uses the pack’s colors directly. Spruce and birch use the same cutouts and derive their brightness from the pack. Their cool and yellow-green hues come from the game palette.

A terrain pack changes block faces. Keep the script fixed when comparing artwork. For example, changing a sheep’s `dye` number in First Flight changes the actor’s state, so even `compare --art` will report a different scene.

Use **Mob skins → Open folder…** for a mob repaint. Try `native/assets/mobs/examples/bluebell` in Classic, then inspect `mob:Cow` from the side. **F5** reloads both open terrain and mob textures. You can combine `--pack wood.png` and `--skins DIRECTORY`. See [Paint a RustCraft mob](mob-art.md) for editable PNGs, named parts, offline model conversion and matched captures.

## Save one view or a full baseline

Use a new filename in an existing directory for a preview or an empty directory for an export. Quote `#` keys in the terminal so the shell passes them to Studio. An item or block preview captures the viewer with the chosen case selected. The batch export and HTML report cover **Items**. Use [actor previews](#reproduce-a-view-from-a-terminal) for mobs and projectiles.

```sh
./rustcraft-studio preview 355:0 bed.png
./rustcraft-studio preview '#301' slice.png
./rustcraft-studio preview '#312' low-water.png
./rustcraft-studio preview '#0' empty.png
./rustcraft-studio preview 32:0 portrait.png 9:16
./rustcraft-studio preview 260:0 bite.png 9:16 meal
./rustcraft-studio preview 335:0 sip.png explorer meal
./rustcraft-studio preview 373:8193 drink.png 9:16 meal
./rustcraft-studio preview 374:0 glass.png 16:9 at '#314'
./rustcraft-studio preview 373:0 raised.png 9:16 meal at '#312'
./rustcraft-studio preview '#286' base.png underside
./rustcraft-studio preview 66:0 bend.png corner
./rustcraft-studio preview 85:0 fence.png row-x
./rustcraft-studio preview 45:0 brick-wall.png wall
./rustcraft-studio preview 98:0 stone-floor.png floor
./rustcraft-studio preview 303:0 chain.png explorer set
./rustcraft-studio export target/studio/baseline
```

### Build the optional HTML report

Run the Python steps from a source checkout. If you exported from a downloaded app, substitute the full path to that export for `target/studio/baseline`.

```sh
python3 scripts/validation/item_report.py target/studio/baseline
```

Open `target/studio/baseline/index.html` in a browser. No web server or external resources are needed. Click a case heading for a direct link. Back restores the current filters and page, including after a tile lookup. Zoom enlarges both strips of a comparison. Scrolling either strip moves the other to the same position.

Day and night cards link to one another. To connect blocks to the exact stack and Creative pick result, run the gameplay probes from the same checkout and supply their report to Studio.

```sh
python3 -B scripts/validation/run.py
python3 -B scripts/validation/item_report.py target/studio/baseline \
  --simulation target/validation/report/report.json
```

For example, `#301` links to both the cake block (`92:0`) and its picked item (`354:0`). Each stack links back to all matching states. The optional check rejects failed probes, version differences, mismatched registry keys or state names, and missing variants, picks, recipe outputs or reachable bottles. It permits extra variants from the Creative palette. The page records the simulation revision. Builds from separate commits can pass if the version and catalogs match.

Use the **Meal poses** filter and expand the meal under a day card. The export captures the midpoint of the game's meal action in all four ratios plus the explorer view, each with its own fingerprint. The optional `meal` argument captures this same instant in a single preview. The 80 previews cover 23 foods, milk, a honey bottle and 55 drinkable potions, including older labels restored from saves. The honey bottle reaches its midpoint at tick 20 of 40. The other servings reach it at tick 16 of 32. The 63 splash bottles and 49 lingering bottles launch on the first press and have no held sip. The **Gap at frame edge** filter checks both the resting grip and the active bite or sip. Expand either set of frames for the distance at each aspect ratio.

The bottle opens during the sip. Its inventory and pickup remain sealed. If the simulation records completed meals and bottle use, `--simulation` also checks that each held action has a preview at its midpoint and that thrown bottles have none.

Expand **Source tiles** to see the assigned sprite and terrain faces. Click a tile to find its other uses or enter `sprite:22` or `terrain:135` in either search field. The latter includes bricks and both kinds of brick slabs. Shared material assignments can include faces that are hidden, tinted or replaced by procedural details. A **source** change marks an edit to an assigned tile or a change in the mapping, even when the printed angle hides that face.

The viewer also indexes 16 derived faces in `variants.png`, a 256 × 16 strip. Try `variant:3` for the fern or `variant:15` for the base of cracked stone bricks. The game uses the detailed variant when its source face matches the built-in art. If a pack changes that face, the variant inherits the pack's pixels and transparency with a material tint. The pack format remains a single 256 × 384 PNG.

The export includes the viewer snapshot, the atlases and three sets of contact sheets. Each item card shows slots, enlarged icon, placement or model, ground pickup, the lower-right quarter of a 448 × 252 first-person frame, and an explorer. Night uses the same camera positions. State cards show the day view, the opposite view, night and the underside. The fourth pane removes supports in the test scene so the game can draw otherwise hidden faces. Older baselines still compare the three shared panes.

`catalog.json` lists stable keys, source hashes, render adapter, sheet names, rectangles, per-pane pixel hashes and first-person coverage. Keep generated evidence under `target/` or another local scratch directory.

To check texture seams, select **Wall 3 × 3** or **Floor 3 × 3** in the live layout menu. Each uses nine real cells so you can inspect joints, shadows and repeats while turning the camera. Browse another full block to keep that layout, or select **Isolated** to return to one cell. The `wall` and `floor` preview commands capture these layouts on demand. The batch export keeps the single-block views for comparisons.

Select **Connected blocks** and expand **Connected views** for the matching state. Studio places neighboring cells in the test world and lets the game choose the geometry. Fences, bars and panes support `row-x`, `row-z`, `corner` and `cross`. Standard rails support both rows and a bend. Detector and powered rails support straight rows. Use the two rows of spawners (`#52`) to check the interior lattice where cages touch. The optional `connections.png` sheet records these level arrangements with separate hashes. Older exports still compare the shared isolated views.

Stair states have four **Connected views**. Try `preview "#67" turn.png outer-left` or `preview "#936" wet.png inner-right`. Select `inner-left`, `inner-right`, `outer-left` or `outer-right` to put a perpendicular stair beside the selected block. The direction is relative to the high end of the step. The upper or lower half and the water stay fixed. The numbered sheets starting at `stairs-01.png` hold up to 16 rows per page. The catalog records the page, row and four individual hashes in `stair_turns`.

For rails and redstone dust, select a **Rise** layout in the live menu to inspect a supported one-block step. The preview commands accept `rise-east`, `rise-west`, `rise-south` and `rise-north`. Try `./rustcraft-studio preview 66:0 slope.png rise-east` for a standard rail or `./rustcraft-studio preview 331:0 dust.png rise-west` for wire. These layouts are available on demand and leave the export sheet unchanged.

The empty cauldron (`#118`) and its three water levels (`#312` through `#314`) share one iron shell. Select **Placed states** and search `terrain:28` to include each filled basin alongside the standing water that supplies its surface. The portable item always places an empty cauldron.

## Compare a change

For scripted captures, [compare takes](shot-scripting.md#compare-two-takes). To compare the item catalog, export the candidate to a new directory, then run the report from the source checkout. The tool matches cases by identity, independent of sheet order. Keep both directories together when sharing a local comparison.

```sh
./rustcraft-studio export target/studio/candidate
python3 scripts/validation/item_report.py target/studio/candidate --baseline target/studio/baseline --check
```

The page initially shows added, removed and changed views. When all views match, it opens on the day catalog. Filter to a single changed pane or the smallest first-person coverage. Run without `--check` to review expected changes interactively. The report checks file digests, crop bounds, day/night identity sets, state numbering and required panes. A non-air state matching the entire empty reference fails the export. Malformed input exits with code 2. With `--check`, any changed row or source atlas, an empty hand crop, missing requested notes, or different GPU name/backend exits with code 1 and still writes the report. Compare like hardware and drivers. A hash difference tells you where to look. It does not determine artistic quality.

Expand **Full hand frames** on a day card to compare the entire 16:9, 4:3, 9:16 and 21:9 views at 448 × 252, 320 × 240, 144 × 256 and 448 × 192. Each frame has its own pixel hash. The report layers unchanged scenery from `grip-bg.png` under the item pixels in the numbered grip sheets. Keep them together. Earlier exports without these sheets still support comparisons by count.

Compare from the older baseline to the newer candidate. Adding a camera leaves comparisons of the shared views intact. A candidate that loses a previously recorded view, hand measurement or source fingerprint fails `--check`.

Coverage counts pixels whose RGB differs by more than four levels in at least one channel from a matching empty view. Day and night cards use the 16:9 crop. Day rows also include `grip_pixels` counts and the distance in pixels from the nearest bottom or right edge (`grip_gap`) for each full frame. **Gap at frame edge** finds resting items that may appear to float and puts the largest gaps first. A gap is a review cue. Zero coverage fails `--check` even without a baseline. Compare counts only at the same resolution. Small or dark objects can register few pixels. These scenes do not simulate block behavior, every neighboring connection, biome, animation phase or player skin.

## Carry review notes across exports

The [1.5.0 audit](https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/docs/validation/item-audit-1.5.0.md) includes a [CSV review](https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/docs/validation/item-audit-1.5.0.csv) with observations and follow-ups for stacks and placed states from an earlier build. Check the keys against your export before carrying notes forward.

Pass `--notes path/to/review.csv` to the report. Use the following header and one observation per related group. Each key must appear at most once. Stack notes cover both lighting conditions. State IDs start with `#`, including `#0` for air. The optional follow-up records how a later pass addressed the finding.

```csv
keys,subject,verdict,observation,follow_up
1:0 #1,Stone,Pass,The stone grain reads in the slot and on the floor.,
```

The catalog combines the live item registry, Creative palette, block variants, crafting and smelting outputs, and the reachable brewing graph. Stack counts, wear and enchantments do not create extra model identities. Facing, activation and growth belong to the separate block-state list. For a new material, add any new metadata source to `renderer/studio/catalog.rs` and extend its coverage tests. Keep new mesh and icon logic in the game so both viewers see it.

## Build from source

Run the following from the repository root with the [development prerequisites](https://github.com/Breadstick-Labs/RustCraft#development).

```sh
cargo run --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
cargo run --locked --profile desktop -p rustcraft-native --features item-studio -- --item-studio
```

These are alternative launch commands. The first starts the standalone tool. Use `target/desktop/rustcraft-studio` in place of `./rustcraft-studio` in these guides. The second opens Studio through the existing `target/desktop/rustcraft-native --item-studio` entry point. Append the same subcommands to either launcher. Add `.exe` to binary names on Windows. Building the default game again can replace that local binary, so specify `--features item-studio` when rebuilding the development viewer. The regular player downloads and browser game omit the Studio tools.

## Add a generated material

Terrain and inventory now share the painted sheets for one pack change. To add a finish, define its painter, row and tile lookup together in `FINISHES` in `native/src/textures/finishes.rs`. The table position supplies the sheet number to Studio. Check the allocated rows against `finish_origin` in `native/src/voxel.wgsl`. A facing can reuse an existing tile when the shader rotates its coordinates.

`TerrainSheets` in `native/src/textures/sheets.rs` supplies the same source pixels to the terrain atlas and the inventory. The inventory applies its own tint, transparency and backing color. The game releases the temporary sheets after building the atlas. Use this test to catch a missing sheet, an overlapping selector or a tile in the wrong texture column.

```sh
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native every_generated_face_has_one_owner
```

## Verify changes to the viewer

```sh
cargo test --locked --profile desktop -p rustcraft-native --features item-studio renderer::studio::
python3 -B -m unittest discover -s scripts/validation -p 'test_item_report.py'
```

The input, pack reload, pinned waterline, actor preview and scripted rendering checks need a local WGPU adapter. Include them when a GPU is available.

```sh
cargo test --locked --profile desktop -p rustcraft-native --features item-studio renderer::studio:: -- --include-ignored --skip studio::cinema::capture
```

The [website recorder](https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/site/HERO.md#direct-and-capture) writes a separate sequence of frames and needs its own empty output folder. Run it separately to reproduce the film or gallery.
