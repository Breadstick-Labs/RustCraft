# Direct a film with RustCraft Studio

[Open Studio](item-studio.md#try-a-scene) · [Play and edit](#play-and-edit) · [Change packs](#change-packs-during-a-shot) · [Make a video](#make-a-video) · [Compare two takes](#compare-two-takes) · [Language reference](#language-reference)

A `.shot` file describes a film as a sequence of shots. You choose a seed, place blocks, cast actors and tell the camera where to look. Studio rebuilds each shot in memory, including the movement and edits before the frame you request. Keep the script to film the same action with new artwork.

## Your first shot

Open **Scripts** and choose **New**. Press **Play** to try the starter shot from **Help**. Pause, select all the text in the left pane and replace it with the script below. Choose **Save as…** and name it `lamplight.shot`.

```text
film 1
fps 24
size 960 540

shot Lamplight 72
world 16427 805 69 -660 4
stage meadow 10 10
stage tree -5 -5 4
stage tree 3 -4 4
fill -1 0 0 1 0 0 Planks

clock 11600
at 72 clock smooth 13300
camera 2.4, 2.4, 4 | -0.3, 1, 0 | 46
at 72 camera smooth -0.6, 1.65, 3.5 | -0.3, 1.2, 0 | 42

player Kai grove
pose Kai -1.45, 0, 1.1 | 0.92, -0.2
hold Kai 50
at 20 swing Kai
at 24 place 0 1 0 Torch
at 24 expect 0 1 0 Torch
at 24 hold Kai none
```

Choose **Apply**, **Check all**, then **Start** and **Play**. The three-second film moves from daylight to dusk. At frame 20 Kai starts to reach out. At frame 24 a torch appears on the middle plank and leaves Kai’s hand.

- **Change the move.** On the second `camera` line, change the last number from `42` to `32` for a tighter finish. Apply and play again.
- **Change the timing.** Move `at 20` to `at 32` and all three `at 24` lines to `at 36`. The action happens half a second later.
- **Catch a mistake.** Change just the `expect` line from `Torch` to `Log` and run **Apply → Check all**. The error identifies the shot, frame and line where Studio found a torch instead of a log. Undo the change and apply again.

The first camera key sets the starting position. The `smooth` on the destination key eases the move in and out. Frame 72 marks the end of the move. The film has 72 frames, numbered 0 through 71.

## Play and edit

| To do this | Use |
| --- | --- |
| Start with a working scene | **New** loads a short starter. Choose **Examples** or **Open…** for an existing scene. Use **Save as…** to keep a copy. |
| Preview edits | **Apply** or Ctrl/Cmd + Enter. Editing pauses playback. Apply updates the preview without saving the file. |
| Check a long script | **Check all** rehearses every frame, including camera clearance at each shutter sample. It writes no images. |
| Prepare playback | **Prepare** renders every preview frame to a temporary file. **Cancel** stops preparation. Once the button says **Prepared**, the film is paused on your selected frame. |
| Watch the whole film | **Start** selects output frame 0. **Play** loops the film. **Pause** stops it. Space toggles playback outside text fields. |
| Find a moment | Click or drag the timeline, change **Frame** or choose **Jump to shot**. **Prev** and **Next** step one frame. Left and right arrows work outside text fields. |
| Find the matching line | Dots show `at` cues within the shot. Amber dots include camera keys. Hover to see the frame and line. **Show line N** in the source pane scrolls to the latest cue or the shot header. |
| Check a camera | The shot name shows its local frame. **Frame** shows the output number. Hover over FOV and clock for the first camera sample and scene fingerprint. The displayed X and Z include the half-block centering offset. |
| Change the terrain | **Terrain → Open PNG…** loads the same terrain pack in Scripts, Items and the Field stage in Actors. Press **F5** to reload that file, or choose **Use original** to switch back. |
| Save a movie | Choose **Export…**, pick a filename and click **Save**. The arrow beside **Export…** also offers MP4 and separate PNG exports. |

During playback, **Check all** and **Prepare** pause the film. Opening **Export…** or **Agent** also pauses it at the selected frame. Studio finishes any frame already in progress before starting a job. Use **Cancel** to stop the job. Press **Play** or use Space outside text fields to resume.

A dot beside the script name marks unsaved edits. Studio asks before replacing a changed script or closing it. Choose **Keep editing** when switching scripts or **Keep Studio open** when closing to return and save your work.

You can play immediately. If the preview slows down at a cut, choose **Prepare**. Playing and seeking then use the prepared frames without rebuilding the terrain. Editing the script, choosing **Apply**, changing looks, successfully reloading a texture pack with **F5** or closing Studio discards this temporary file.

Preview frames are at most 640 pixels on the longer side. Movie exports, **PNG sequence…** and **Current frame…** use the script’s resolution. Playback speed on your machine never changes the exported timing. To open a film and begin preparing it automatically, use the [launcher for your platform](item-studio.md#run-commands).

```sh
./rustcraft-studio edit examples/shots/before-nightfall.shot --prepare
```

### Work with a coding agent

1. Open **Agent** and choose **Copy Codex setup…** for a TOML entry or **Copy MCP setup…** for JSON. Select an existing folder of scripts your agent can read and save. Follow the [Studio agent guide](studio-agents.md) to connect your Model Context Protocol (MCP) client.
2. Save your script directly in that folder or open a built-in example. Go to the frame you want to change and choose **Agent → Copy request**. Paste the prompt into your agent chat and describe the edit. The prompt includes the filename or example ID and the current frame. For saved files it also includes the source hash so the agent can check it has the same version. It asks the agent to check the film, preview the change and save a new copy.
3. Use **Open…** to inspect that copy. If your current file changed on disk, choose **Agent → Reload from disk**. Studio asks before replacing an unsaved draft.

### Examples to borrow from

| Script | What to look for |
| --- | --- |
| [Workshop](../examples/shots/workshop.shot) | A moving camera, two hand actions, wood chips at frame 30 and a torch at 53. |
| [Homecoming](../examples/shots/doorway.shot) | First person. Open a door, walk inside, close it and start a meal. Check both halves of the door after opening. |
| [Pack changes](../examples/shots/swatches.shot) | A six-second camera move between a custom terrain PNG and Classic, ending with a diagonal return to Classic. |
| [First Flight](../examples/shots/flight.shot) | A four-second camera move follows an egg over a farm and settles at the chick’s height. |
| [Before Nightfall](../examples/shots/before-nightfall.shot) | The 24-second homepage film. Six staged shots, an orbit around a time-lapse build and a loop point inside a moving shot. |
| [Gallery](../examples/shots/gallery.shot) | A flock, a meal, a bed pose and single-frame stills. The chick appears at frame 74. |

### Change packs during a shot

In desktop Studio, open a custom terrain PNG in **Terrain**. Choose **Examples → Pack changes**. Pause at frame 42 and choose **Pack changes…**. Set the target to **classic**, select **Swipe Left** and set the duration to 18 frames. Choose **Update change**. Step through frames 42, 51 and 60 to see the custom terrain, the halfway point and Classic. **Go to change** selects another cue in the current shot. You can also move the local frame to add a cue or select **Remove change**. These controls edit the source. Use **Save as…** to keep your changes.

```text
pack classic
at 18 pack current instant
at 42 pack classic left 18
at 74 pack current right 18
at 106 pack classic diagonal 24
```

Each shot begins with `current`, the artwork and terrain override in Studio when you apply a script or start a batch job. `classic` restores the original terrain and creature artwork. Open a custom terrain PNG before playing Swatches to see the transition. A cue stays in effect until the next change or the cut. Swipes reveal two synchronized renders of the same frame. The camera, cast, clock, lighting, effects and shutter samples keep moving together.

| Form | What happens |
| --- | --- |
| `at F pack NAME` or `at F pack NAME instant` | The new image fills frame F. |
| `at F pack NAME left N` | The new image enters from the right, moving left. |
| `at F pack NAME right N` | The new image enters from the left, moving right. |
| `at F pack NAME diagonal N` | The new image spreads from the top left to the bottom right. |

A swipe starts with the old image at F and ends with the complete new image at F + N. Use at least two frame intervals and keep both endpoints inside the shot. A change can start on the frame after the previous change ends. Duplicate or overlapping cues report their source lines. Omitting `at` schedules a change at frame 0. Seeking, exporting a range and rotating the film with `start` all use the same local timeline.

For custom artwork, enter a name in **Pack changes…** and choose **Bind PNG…**. Use a [terrain atlas](item-studio.md#test-a-terrain-pack). Named PNGs use the initial look’s creatures and replace its terrain. Names are case sensitive, start with an ASCII letter and may contain letters, digits and underscores up to 48 characters. The three built-in names are reserved. **Replace PNG…** reads a fresh copy. A running export keeps its original pixels.

A saved script carries names. Bind them again when you reopen it or repeat `--texture NAME FILE.png` before the command. For example, change the second line above to `at 18 pack autumn instant` in a copy named `grove.shot`. With two PNGs you can use `at 42 pack winter left 18` next.

```sh
./rustcraft-studio --texture autumn amber.png --texture winter snow.png check grove.shot
./rustcraft-studio --texture autumn amber.png --texture winter snow.png film grove.shot grove-take
```

An unknown name stops rehearsal and rendering before output begins. The error identifies the shot, line and missing name. A take records the look and terrain hash for each named pack it uses. Compare takes made with different bindings using `compare BASE TAKE --art`. The command can inspect saved takes without the original PNG files.

### Follow the egg in First Flight

Choose **Examples → First Flight**, set **Frame** to 53 and press **Next**. At frame 54, **Show line N** takes you to `at 54 recast pip young Chicken`. The egg becomes a chick. The next line puts its feet on the ground. The actor keeps the name `pip` and follows the remaining pose keys. Step back with **Prev** to see the egg again.

To change the sheep on the left, find `mob fern Sheep dye 3`, replace `3` with `14` and press **Apply**. Use the [Actors tab](item-studio.md#inspect-actors) to look up other wool colors or start a new film with a different species.

## Make a video

**Export…** saves one WebM video. Choose the arrow beside it and **MP4 video…** for H.264. Install [FFmpeg](https://ffmpeg.org/download.html) separately and put it on your PATH before launching Studio. WebM uses `libvpx-vp9` and MP4 uses `libx264`. On macOS, Studio also checks the usual Homebrew locations. See [Video export and licensing](studio-video.md) for setup and sharing guidance.

### Export Gallery at 1440p

1. Choose **Scripts → Examples → Gallery**. On line 4, change `size 1280 720` to `size 2560 1440` and choose **Apply**. Play or prepare a preview if you like.
2. Click **Export…**. Choose any writable folder, keep `Gallery.webm` or give it another name, then click **Save**.
3. Watch the frame count and percentage below the preview. Studio displays the saved path when it finishes. You get one silent, 7.3-second movie at 30 fps, with all 219 frames.

Studio feeds frames directly to FFmpeg. You can use **Cancel** while it renders or finishes the movie. If you confirmed replacing an existing movie, Studio keeps it until the new one is complete. If Studio quits unexpectedly, opening Studio again clears abandoned work. Reconnect an external drive first if it was disconnected during the save. Use **Save as…** separately to keep your script.

For a terminal export, use `movie` with a new filename in an existing directory. The extension picks the format. Both formats need an even width and height. Add `--preview` for a smaller movie.

```sh
./rustcraft-studio movie examples/shots/workshop.shot "Workshop.webm"
./rustcraft-studio movie examples/shots/workshop.shot "Workshop.mp4"
```

### Export frames for editing or comparison

Choose the arrow beside **Export…** and select **PNG sequence…**, **Current frame…** or **Preview PNGs · 640 px…**. These options work with Studio alone. Choose an empty folder for each take. Studio writes the numbered images, `source.shot` and `film.json`. A single frame keeps its output number, so frame 24 is `0024.png`. Cancelling a frame export leaves the images already written.

The `film` command keeps this folder workflow for [comparing takes](#compare-two-takes). Add `--webm` or `--mp4` to also encode a complete take into `film.webm` or `film.mp4` inside that folder. Reserve `--range` and `--step` for PNGs alone.

To add sound or edit a take, import the PNGs into a video editor as an image sequence. You can also encode existing frames directly. For Lamplight at 24 fps, run one of the following commands from the parent of the folder named `take`.

```sh
ffmpeg -framerate 24 -i take/%04d.png -an -c:v libvpx-vp9 -b:v 0 -crf 28 -pix_fmt yuv420p lamplight.webm
ffmpeg -framerate 24 -i take/%04d.png -an -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart lamplight.mp4
```

Match `-framerate` to the script. Use `30` for the bundled films. For the exact color grade of the website film, follow [the hero production guide](https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/site/HERO.md).

### Add a second shot

Save a copy of Lamplight, then append these lines at the end. Choose **Apply** and **Jump to shot → Together**. The output counter reads 72 and the local counter reads 0. You now have a six-second film.

```text
shot Together 72
world 16427 805 69 -660 3
stage meadow 10 10
stage tree -4 -3 4
stage tree -3 5 4
clock 1800
let walk = 5 * ease(u)
mob Fern Sheep
young Pip Sheep
pose Fern 0, 0, 1 - walk
pose Pip 0.55, 0, 2.4 - walk
camera 3.5, 1.2, -1.4 - walk | 0.25, 0.65, 1.55 - walk | 43
```

The adult sheep, lamb and camera all use `walk`. It travels from 0 toward 5 over the shot, easing into and out of the move. Subtracting the same value from each Z coordinate keeps the camera beside the pair. Try changing `5` to `3` for a shorter walk.

To change the fleece during the walk, append two cues to Together. At local frame 24 (output 96) the adult loses its wool. At local frame 48 (output 120) it gets a red coat. The lamb and camera keep moving on the same paths.

```text
at 24 recast Fern mob Sheep shorn
at 48 recast Fern mob Sheep dye 14
```

## Compare two takes

Use a terminal in the extracted Studio folder. Replace `./rustcraft-studio` with the [launcher for your platform](item-studio.md#run-commands). Each output path below must be new or empty.

```sh
./rustcraft-studio check examples/shots/workshop.shot
./rustcraft-studio film examples/shots/workshop.shot original
./rustcraft-studio film examples/shots/workshop.shot repeat
./rustcraft-studio compare original repeat
```

`check` runs the script without a GPU. `film` uses the game renderer. `compare` checks the saved script against its own hash, verifies the PNGs and compares timing, staging, cameras and decoded pixels for the requested frames. It exits with an error on a mismatch.

To try a [new wood texture](item-studio.md#test-a-terrain-pack), keep the script and change only the atlas. Put `--pack` before the command.

```sh
./rustcraft-studio --pack wood.png edit examples/shots/workshop.shot
./rustcraft-studio --pack wood.png film examples/shots/workshop.shot new-wood
./rustcraft-studio compare original new-wood --art
```

`--art` allows pixel differences and reports the number of changed images. It still checks the scene and timing. Inspect changed frames to judge the artwork. Other rendering changes can also affect pixels.

For fast checks use `--range FIRST LAST` (inclusive output numbers), `--step N` (every Nth frame from the first) or `--preview` (smaller images). A partial take can be compared against a longer reference at the same resolution. This example writes only frames 18, 21, 24, 27 and 30.

```sh
./rustcraft-studio film examples/shots/workshop.shot picked --range 18 31 --step 3
./rustcraft-studio compare original picked
./rustcraft-studio film examples/shots/before-nightfall.shot proof --preview --step 15
```

For repeat captures, keep the Studio build, source, look, atlas and graphics environment the same. `film.json` records the operating system, CPU architecture of the app, graphics adapter, backend, built-in look, film settings and hashes of the source and terrain atlas. It also records the graphics driver and build revision when available. Each frame includes its output number, shot, local frame, tick, first camera sample, cumulative scene hash and decoded RGBA hash. The scene hash covers the starting terrain, edit history, actor state and shutter samples. The actual atlas stays separate. Save your pack alongside the takes.

Studio flags differences in the recorded environments and still runs the same comparison. Even on one Mac, an Intel build running under Rosetta can round camera calculations differently from an Apple silicon build. For an exact match, reuse the same native build on the same machine. GPU, driver, compiler and math library changes can affect the result. The renderer and world generator can change between releases. Video encoders can vary even when every PNG matches.

## Language reference

Write UTF-8 text, one command per line. Blank lines are fine. `//` starts a comment. Keywords, names and block states are case-sensitive. Choose names up to 48 characters long starting with an ASCII letter, followed by letters, digits or underscores. In the syntax below, brackets mark optional arguments.

### Film and shots

| Command | Meaning |
| --- | --- |
| `film 1` | Required first line, apart from comments and blank lines. |
| `fps RATE` | Positive integer frames per second. Default 30. Use a rate your encoder and player support. |
| `size WIDTH HEIGHT` | Output dimensions in pixels. Default 1280 × 720. |
| `shutter SAMPLES FRACTION` | A positive number of camera samples over a fraction of a frame, from 0 to 1. Default `1 0`. Try `3 0.55` for a moving camera. |
| `start OFFSET` | Rotate the output so this frame in production order becomes output frame 0. Default 0. |
| `shot NAME FRAMES` | Begin a uniquely named shot with a positive duration in frames. It ends at the next `shot` or end of file. |
| `world SEED X Y Z [RADIUS]` | Required first command in each shot. Choose a nonnegative integer seed, a world cell as origin and a positive draw radius in chunks. Default radius 6. |

Put film settings before the first shot. Each shot starts a fresh Uplands wilderness world. Actors, variables, effects and edits start over. To cut between views of the same action without resetting the world, use a `camera cut` key inside one shot.

Prefix a timed command with `at FRAME`. Omitting the prefix means local frame 0. Use `at` on camera, lighting and pose keys, actor actions, [pack changes](#change-packs-during-a-shot), block edits, checks and builds. Put declarations, `stage`, `pov`, `let` and `remesh` directly in the shot. In a 90-frame shot, the last action can occur at 89. Camera, pose, clock and daylight can also have a destination key at 90. The frame count in `at` always belongs to the current shot, including when `start` rotates the exported order.

For example, Before Nightfall uses `start 15`. Output frame 719 is Dawn frame 14, followed by Dawn frame 15 at output 0. **Jump to shot → Dawn** goes to the beginning of the shot at output 705.

### Stage and blocks

Stage presets build in the order written, before any timed commands. `stage meadow 10 10` prepares grass underfoot, clearing ten blocks each way from the center on X and Z. The surface is at local Y = 0. The grass cells sit at Y = −1. `stage tree 3 -4 4` grows a four-block tree at X = 3, Z = −4.

| Command | Meaning |
| --- | --- |
| `stage meadow RX RZ` | Positive half-width and half-depth in blocks, within the stage. |
| `stage tree X Z HEIGHT` | Local trunk position and height, at least 3 blocks. Leave room for the canopy. |
| `stage NAME` | Choose `ridge`, `grove`, `lot`, `cottage`, `interior`, `bridge`, `gate`, `farm` or `portal`. Use radius 3 or more for the bridge and 2 or more for the other named sets. |
| `stage breakwater` or `stage loom` | Install a [live circuit](#film-a-live-circuit) and start its game clock. |
| `place X Y Z BLOCK` | Set an exact cell. Use `Air` to clear it silently. |
| `fill X Y Z X2 Y2 Z2 BLOCK` | Fill a box including both corners. Give minimum coordinates first. |
| `break X Y Z BLOCK` | Check the expected non-air state, remove the block and create debris. |
| `expect X Y Z BLOCK` | Check the exact state at that point in the script. Live circuits check after the frame’s inputs and simulation. A mismatch stops the take. |
| `lid X Y Z open` or `lid X Y Z close` | Move a placed chest lid toward the requested position. |
| `use X Y Z` | Toggle a chest lid, wooden door, trapdoor or gate. |
| `build cottage FRAMES` | Assemble the cottage over the given span. Start on `stage lot` and leave enough frames in the shot. |
| `remesh N` | Set the shot’s geometry refresh interval in whole frames, at least 1. Default 1. Edits still run on time. Geometry refreshes on multiples of N and on the last frame. |

Use integer offsets for cells. For `BLOCK`, use an engine name like `Log` or a state number like `#7`. The **Items → Placed states** catalog lets you copy a state number. A stack is an inventory item with an ID and optional metadata, like `17` or `35:9`. Omitting metadata means zero. Use stacks with `hold`, `drop` and `meal`.

Cell commands for the same frame run in source order before the camera samples. A hand motion and its effect are separate. For example, `swing` moves an arm, while `break` changes a cell. Scripted poses and actions are for directing a scene. The actors follow their tracks. Studio does not simulate player input, mob decisions, inventory rules or a live multiplayer session.

A lid takes 0.28 seconds to travel between closed and fully open. It holds its position until the next cue. Reversing it partway continues from the current angle. For a large chest, place both matching states and direct either half. Up to 32 lids can be open or moving at once. Studio previews and scripted films are silent.

```text
place 0 0 0 Chest
at 5 lid 0 0 0 open
at 30 lid 0 0 0 close
```

### Film a live circuit

**Examples → Breakwater** runs a bank of sticky pistons. **Examples → Lantern Loom** shifts a pattern across eight rows of redstone repeaters. Both use the same machine simulation as the game. The camera, clock and lever presses are scripted. You can change the input timing and see the output change.

Use `stage breakwater` or `stage loom` as the last stage in a shot. Leave at least 31 blocks on X, 18 on Z, 10 below and 20 above the origin. A radius of 6 keeps the deck clear of fog in a wide shot. This pulse raises the first bank after four game ticks and releases it four ticks after the switch goes off.

```text
film 1
fps 20
shot Pulse 60
world 16427 805 76 -660 6
stage breakwater
camera -28,5,5 | -22,0,0 | 46
at 10 use -26 0 0
at 14 expect -21 1 1 PistonHeadUp
at 30 use -26 0 0
at 34 expect -21 1 1 GoldBlock
```

On these stages, `use` also operates levers, stone buttons and repeaters. Placing `Repeater` points it east. Use `RepeaterNorth`, `RepeaterEast`, `RepeaterSouth` or `RepeaterWest` to choose its output face. In `expect` and `break`, the old names `Repeater` and `PoweredRepeater` check only power. Directional names such as `PoweredRepeaterWest` check both power and facing. Place a wire, break one or insert a repeater to change the circuit. For each frame Studio advances any intervening game ticks, applies the edits and runs the current tick if due. An input on another frame within the same tick takes effect on the next tick. `expect` reads the resulting terrain after all edits on that frame. Additional shutter samples affect the camera and light only. The sky clock is independent of the 20 Hz simulation. A fresh shot starts the circuit again.

See the [wiring plans and timing checks](studio-video.md#reproduce-the-redstone-films) for both examples.

### Camera, lighting and movement

A shot needs one camera track or one player’s view. Separate coordinate components with commas. A vertical bar can replace a comma to group the fields. These lines can replace the two camera lines in Lamplight.

```text
camera 2, 1.8, 5 | 0, 1, 0 | 48
at 30 camera linear 0, 1.8, 5 | 0, 1, 0 | 48
at 60 camera smooth -2, 2, 4 | 0, 1, 0 | 42
at 70 camera cut 1, 1.5, 3 | 0, 1, 0 | 50
```

The first triple is the eye. The second is the point to look at. The final number is the vertical field of view in degrees, 1–160. Camera and actor coordinates are relative to the center of the origin block on X and Z and its bottom on Y. Keep the eye inside drawn columns and out of solid cells throughout the move. Give the eye and aim different positions. For an overhead shot, try `camera 0, 7, 0 | 0, 0, 0 | 45`. In a perfectly vertical view, −Z points to the top of the frame.

For a first-person shot in Lamplight, remove both camera lines and insert `pov Kai 70` just after `pose Kai`. Declare the player before using `pov`. The optional field of view defaults to 70°. The view follows the player’s pose. Standing eye height is 1.62 blocks, crouching height 1.50. Keep the viewpoint player visible and awake.

`clock VALUE` controls the sky. It defaults to 6000, accepts values from 0 to 16,777,216 and truncates to whole ticks. Try 700 for morning or 12800 for dusk. Studio derives clear-weather brightness from this clock. To specify brightness separately, use `daylight VALUE` in the range 0–1.

A track starts at 0. Add keys in increasing frame order for that track. On the **destination** key, use `linear` for even movement or `smooth` for an eased transition. The default `cut` keeps using the previous expression until the new key. With moving endpoints, both expressions use the current sample time. For poses, put the curve after the actor name, as in `at 60 pose Kai smooth -1, 0, 1 | pi/2, 0`. Angles interpolate numerically, so choose the sign and number of turns you want.

### Seats and passenger cameras

Open **Passengers** in Scripts or load [passengers.shot](../examples/shots/passengers.shot). The first shot follows a boat with a player at the bow and a chicken behind. The second cuts to the player’s eyes. The station scene boards at frame 12 and exits onto the platform at frame 78.

```text
film 1
shot Crossing 90
world 16427 805 69 -660 2
stage meadow 10 10
fill -3 -1 -7 3 -1 7 Water
vehicle ferry 333
pose ferry 0,-0.1,-3 | 0,0
at 90 pose ferry smooth 0,-0.1,3 | 0.25,0
player guide keeper
mob bird Chicken
board guide ferry 0
board bird ferry 1
gaze guide 0.2*sin(t/18),0
hold guide 280
pov guide 72
```

| Cue | Effect |
| --- | --- |
| `vehicle NAME STACK` | Use a placed model. Oak is 333, other boats and the bamboo raft are 632–641, chest variants are 621–631 and the rideable minecart is 328. Chest, furnace, TNT and hopper carts (342, 343, 407, 408) carry no riders. |
| `pose NAME X,Y,Z \| YAW,PITCH` | Set the vehicle’s path with the usual timed poses and easing. The bow points along positive Z at yaw zero. The author supplies the path, including changes of elevation. |
| `[at FRAME] board ACTOR VEHICLE SEAT` | Attach to the named vehicle. Seat 0 is the front or sole seat. Seat 1 is available on ordinary boats and rafts. Omit the time for a seated start. |
| `[at FRAME] gaze ACTOR TURN,TILT` | Offset a seated player’s view in radians. The last angle in the vehicle pose adds a shared camera tilt. The cart body follows the track grade automatically. Use `pov ACTOR FOV` for a player’s eye camera. |
| `at FRAME leave ACTOR` | Release the seat and supply a `pose` for that actor at the same frame to locate the exit. Another actor can claim the released seat immediately. |

Rideable minecarts accept a player or any creature in the mob catalog, including a charged creeper. Boats and rafts accept players, chickens, pigs, wolves, cows, sheep, mooshrooms, villagers, zombies and skeletons. The actor catalog determines the available ages and variants. Use a separate pose before boarding mid-shot. Keep the vehicle and its occupants visible while seated. While attached, move the vehicle and use the rider’s gaze or held-item cues. Leave before hiding an occupied vehicle, switching to a smaller variant that lacks the seat, or giving the actor an independent path. Seat assignments are evaluated at the requested frame on every seek.

### Cast and actions

Declare each actor before its first cue. Every actor who starts outside a seat needs an initial `pose`, even if you hide it at first. In [Actors](item-studio.md#inspect-actors), choose **Open in Scripts** for a complete 60-frame example or **Copy actor** to paste just the declaration and pose into a shot. A preview key such as `mob:Sheep` becomes `mob Fern Sheep` in the script, where `Fern` is a name you choose.

| Command | Meaning |
| --- | --- |
| `wear NAME ITEM ...` or `wear NAME none` | Replace a player’s armor, including while seated. Use one item per slot, in any order. For a full iron set use `wear scout 306 307 308 309`. Held items are independent. |
| `player NAME OUTFIT` | Choose `keeper`, `coast` or `grove`. |
| `mob NAME KIND` or `young NAME KIND` | Cast an adult or young creature. Use `young` for the small slime and magma cube. |
| `mob NAME Cod` or `mob NAME Salmon [size SIZE]` | Salmon come in `Small`, `Medium` and `Large`. |
| `mob NAME GlowSquid [dim or ink]` | Cast a luminous squid. Use `young` for a hatchling, `dim` for an unlit mantle or `ink` to show a spray of turquoise droplets. The chosen appearance stays fixed until a `recast`. |
| `mob NAME Pufferfish [puff STATE]` | Choose `Calm`, `Warning` or `Full`. Change the silhouette during a shot with `recast`. |
| `mob NAME TropicalFish preset PRESET` | For example, `mob Finn TropicalFish preset Blue_Tang`. Find the 22 names in `actors list`. |
| `mob NAME TropicalFish pattern PATTERN base N accent N` | Use a pattern such as `Stripey` and two colors from 0 to 15 in the order shown in [Actors](item-studio.md#inspect-actors). |
| `mob NAME Sheep [dye N] [shorn] [jeb_]` | Choose wool color 0–15 (default 0) and optionally remove the fleece. Add `jeb_` to cycle the visible wool through all colors every 20 seconds. The same options work with `young`. |
| `mob NAME Shulker [SIDE] [open] [dye N]` | Attach to `floor` (default), `ceiling`, `north`, `south`, `west` or `east`. Use the wool color order from 0 to 15, or omit the dye for an undyed shell. |
| `mob NAME Villager [biome REGION] [job ROLE]` | Set regional clothing and an adult trade, for example `mob Ellis Villager biome Taiga job Librarian`. A child takes a region only, as in `young Pip Villager biome Snowy`. |
| `mob NAME ZombieVillager [biome REGION] [job ROLE]` | Keep the same clothing choices after infection. Use `young NAME ZombieVillager biome Taiga` for a child. |
| `mob NAME SaddledPig` or `mob NAME ChargedCreeper` | Cast a special adult model. Each has a single form. |
| `mob NAME Dragon` | Stage one visible dragon at a time. Its center follows the pose, starting toward +Z and turning with horizontal motion. The wings follow the shot clock. This pose leaves the terrain intact and omits encounter crystals. |
| `projectile NAME KIND` | Stage a moving prop, such as `projectile pip Egg`. Use `pose` to draw its path. |
| `drop NAME STACK` | Put an item in the scene as an actor. |
| `pose NAME X,Y,Z` | Position a creature, projectile or drop. For a player use `pose NAME X,Y,Z,YAW,PITCH`. |
| `show NAME on` or `off` | Show or hide an actor. Actors start visible. |
| `recast NAME TYPE VALUE` | After frame 0, switch a non-player actor to `mob`, `young`, `projectile` or `drop` on its existing track. Include the new kind or stack and any appearance options. |
| `hearts NAME on` or `off` | Show or clear hearts on an ordinary adult creature. Turn them off before switching to a young, special or non-creature model. |
| `hold NAME STACK` or `none` | Equip or clear a player’s hand. |
| `swing NAME [PHASE]` | Start a six-tick swing. An optional expression can drive the phase from 6 down to 0. |
| `crouch NAME on` or `off` | Toggle the crouching pose. |
| `meal NAME STACK` | Start a 32-tick eating or drinking gesture with food, milk or a drinkable bottle. The hand clears after the gesture unless another cue takes over. |
| `sleep NAME HX HY HZ FX FY FZ` | Use the head then foot of an existing paired bed. See `Rest` in Gallery. |
| `wake NAME` | End the sleeping pose. |

Player poses use feet position and radians. Yaw 0 faces −Z. Yaw `pi/2` faces +X. Positive pitch looks up. Keep pitch between `-pi/2` and `pi/2`. Use a single cue per property per actor per frame. `hold` and `meal` share the hand track.

Choose a creature in [Actors](item-studio.md#inspect-actors). Select **Copy actor** to add it to a scene or **Open in Scripts** for a complete shot. For example, put these lines in a shot after the camera cue to have a Lantern Moth bob as it flies.

```text
mob Wick LanternMoth
pose Wick 0.37-0.26*u,1.47+0.16*sin(2*pi*u),0.55-0.56*u
```

For a list of accepted kinds, run `./rustcraft-studio actors list`. Use the case-sensitive `name` in each `mobs` entry. Entries with `young` set to `true` also accept the `young` command. For example, use `young Fern Cow` for a calf. Give it a separate `pose` line.

Use a name from `projectiles` in the same list for a moving prop, such as `projectile pip Egg`. The model follows its pose keys. Studio uses the direction of travel for models with a heading. Script landings and transformations explicitly, as in [First Flight](../examples/shots/flight.shot). There is no automatic gravity, collision or hatching.

### Expressions and timing

Use expressions in camera, pose, clock, daylight and swing values. Name a calculation with `let NAME = expression` before using it. Variables are local to the shot. A variable like `let x = 5*u` updates at every sample. For an orbit, replace Lamplight’s camera lines with the following.

```text
let angle = 0.9*ease(u) - 0.3
let s, c = sincos(angle)
camera 4*s, 2, 4*c | 0, 1, 0 | 44
```

| Name | Meaning |
| --- | --- |
| `frame` | Whole local frame, starting at 0. |
| `tick` | Local game tick, `floor(frame * 20 / fps)`. |
| `t` | Local time in frames including this shutter sample. |
| `u` | `t` divided by shot length. |
| `pi` | Half a turn in radians. |

Use decimal numbers, parentheses, unary minus, `+`, `-`, `*`, `/` and remainder `%`. Functions are `sin(x)`, `cos(x)`, `abs(x)`, `floor(x)`, `min(a,b)`, `max(a,b)` and `ease(x)`. Ease clamps its input to 0–1 and applies a smooth transition. `sincos` binds paired sine and cosine values. Expressions use single-precision arithmetic and must produce finite numbers.

For shutter sample `i` starting at 0, Studio evaluates `t = frame + (i + 0.5) * fraction / samples`. It evaluates camera and light at every sample and advances the cast once using the first sample. It renders each exposure at twice the output width and height and averages the samples before rounding. A seek replays earlier changes in that shot, including the actor history behind motion and debris.

### Large scenes and long takes

Start with a few frames of your busiest shot. For example, use `film crowd.shot sample --preview --range 0 11`. Inspect the front and back of the formation and time a second pass at full size. A crowd of players with equipment can need much more memory than the same number of identical creatures.

Studio batches player and prop geometry and shares creature models. Costumes use one layer per style. The live server's player and entity counts do not apply to a film. You can keep adding shots, actors, stage commands, bindings and cell edits while the compiled scene and its working data fit. Each actor still needs its own name and an initial pose or seat. The staged encounter has a single dragon.

- **Long scripts** open in editable pages. Use the page number or **Show line** to navigate. Apply, Check all and Save include every page. Split very long calculations with `let` before reaching 24 nested levels.
- **Long takes** use 32-bit frame indices, up to 4,294,967,295 frames across the film. Timing expressions use single precision. For fine motion or shutter sampling, use shorter shots to reset `t` before its fractional precision drops. A range skips unrelated shots but still replays the history of its first selected frame.
- **Disk space** matters for Prepare, PNG export and Compare. Studio keeps frame records and prepared images in temporary files, then removes them when the job or preview closes. Use ordinary Play or a streamed movie to avoid preparing a complete PNG sequence.
- **Memory estimates** use a default budget of 1024 MiB per operation for source copies, compiled instructions, stage columns, image buffers and visible actor geometry. Actual process and driver memory can exceed the estimate. The stage grows with the square of its radius. To change the budget on a machine with room, set `RUSTCRAFT_STUDIO_MEMORY_MIB` to a positive whole number before starting Studio. For example, `RUSTCRAFT_STUDIO_MEMORY_MIB=2048 ./rustcraft-studio check crowd.shot` in a POSIX shell. Allow headroom for the OS, GPU and encoder.
- **Resolution** starts at 16 pixels on each side. The GPU needs textures twice as wide and high and a buffer for aligned readback. Lower the dimensions on an adapter error. Above 64 shutter samples Studio uses a wider color buffer. More samples take more time, and very close shutter times can coincide at single precision.
- World origins allow X and Z within ±1,000,000 and Y from 0 through 127. Keep edits inside the world height and within `16 × radius` blocks of the origin on X and Z. Leave vertical room for the whole stage.
- For a camera error, inspect the reported local frame and the keys on either side. Move the eye, add an intermediate key or make a cut through an obstacle. For an unknown block or stack, copy the correct key from **Items**.
- If a movie fails to save, check that FFmpeg supports the [encoder for your format](studio-video.md#choose-an-export). Choose a writable folder and check free space on both the system drive and the destination drive. You can save a movie alongside other files.
- For a PNG sequence, choose an empty folder with enough space for all frames. Try a preview or a short range before the full take.
