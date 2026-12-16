# Direct a film with RustCraft QA Studio

[Open QA Studio](item-studio.md#try-a-scene) · [Play and edit](#play-and-edit) · [Make a video](#make-a-video) · [Compare two takes](#compare-two-takes) · [Language reference](#language-reference)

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

The first camera key sets the starting position. The `smooth` on the destination key eases the move in and out. Frame 72 marks the end of the move. The 72 images you export are numbered 0 through 71.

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
| Change the terrain | **Terrain → Open PNG…** loads the same terrain pack in Scripts and Items. Press **F5** to reload that file, or choose **Use original** to switch back. |
| Capture | **Export → Current frame**, **Preview film**, **Full film** or **MP4 + frames**. Choose an empty folder for each take. |

A dot beside the script name marks unsaved edits. Studio asks before replacing a changed script or closing it. Choose **Keep Studio open** to return and save your work.

You can play immediately. If the preview slows down at a cut, choose **Prepare**. Playing and seeking then use the prepared frames without rebuilding the terrain. Editing the script, choosing **Apply**, successfully reloading a texture pack with **F5** or closing Studio discards this temporary file.

Preview frames are at most 640 pixels on the longer side. Full film and current frame use the script’s resolution. Playback speed on your machine never changes the exported timing. To open a film and begin preparing it automatically, use the [launcher for your platform](item-studio.md#run-commands).

```sh
./rustcraft-studio edit examples/shots/before-nightfall.shot --prepare
```

### Examples to borrow from

| Script | What to look for |
| --- | --- |
| [Workshop](../examples/shots/workshop.shot) | A moving camera, two hand actions, wood chips at frame 30 and a torch at 53. |
| [Homecoming](../examples/shots/doorway.shot) | First person. Open a door, walk inside, close it and start a meal. Check both halves of the door after opening. |
| [Before Nightfall](../examples/shots/before-nightfall.shot) | The 24-second homepage film. Six staged shots, an orbit around a time-lapse build and a loop point inside a moving shot. |
| [Gallery](../examples/shots/gallery.shot) | A flock, a meal, a bed pose and single-frame stills. The chick appears at frame 74. |

## Make a video

For a ready-to-share video, choose **Export → MP4 + frames** and an empty folder. Studio writes a silent H.264 video called `film.mp4` alongside the original PNGs and script. This option requires an even width and height and a separate installation of FFmpeg with libx264. Put `ffmpeg` on your PATH before launching Studio. On macOS, Studio also checks the usual Homebrew locations.

```sh
./rustcraft-studio film examples/shots/workshop.shot workshop-video --mp4
```

Use `--preview --mp4` for a small movie. MP4 export needs the entire sequence, so leave off `--range` and `--step`. Only the operator can request encoding. Opening a script never runs FFmpeg. For the exact color grade of the website film, follow [the hero production guide](https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/site/HERO.md).

To work without FFmpeg or use your own encoder, export a lossless image sequence.

1. Apply your script and run **Check all**. Choose **Export → Full film** and select a fresh folder called `take`.
2. Wait for Studio to finish. The folder contains numbered PNGs, a copy of the exact script as `source.shot` and a `film.json` manifest. The manifest marks a complete image sequence, even if later video encoding fails. A single-frame export keeps its output number, so frame 24 is `0024.png`. Cancellation or an error may leave a partial folder. Use a new folder for the next attempt.
3. Import the PNGs as an image sequence at the script’s `fps` in a video editor. Add audio there if you like. With FFmpeg and libx264 installed separately, the following command makes a silent MP4 for Lamplight. Run it from the parent of `take`.

```sh
ffmpeg -framerate 24 -i take/%04d.png -an -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart lamplight.mp4
```

Match `-framerate` to the script. Use `30` for the bundled films. Choose even dimensions for this MP4 format. A sparse export leaves gaps in its numbering, so use a full export for this command.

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

For repeat captures, keep the Studio build, source, atlas and graphics environment the same. `film.json` records the operating system, CPU architecture of the app, graphics adapter, backend, film settings and hashes of the source and terrain atlas. It also records the graphics driver and build revision when available. Each frame includes its output number, shot, local frame, tick, first camera sample, cumulative scene hash and decoded RGBA hash. The scene hash covers the starting terrain, edit history, actor state and shutter samples. The actual atlas stays separate. Save your pack alongside the takes.

Studio flags differences in the recorded environments and still runs the same comparison. Even on one Mac, an Intel build running under Rosetta can round camera calculations differently from an Apple silicon build. For an exact match, reuse the same native build on the same machine. GPU, driver, compiler and math library changes can affect the result. The renderer and world generator can change between releases. Video encoders can vary even when every PNG matches.

## Language reference

Write UTF-8 text, one command per line. Blank lines are fine. `//` starts a comment. Keywords, names and block states are case-sensitive. Choose names up to 48 characters long starting with an ASCII letter, followed by letters, digits or underscores. In the syntax below, brackets mark optional arguments.

### Film and shots

| Command | Meaning |
| --- | --- |
| `film 1` | Required first line, apart from comments and blank lines. |
| `fps RATE` | Integer frames per second, 1–120. Default 30. |
| `size WIDTH HEIGHT` | Output dimensions in pixels. Default 1280 × 720. |
| `shutter SAMPLES FRACTION` | 1–8 camera samples over a fraction of a frame, from 0 to 1. Default `1 0`. Try `3 0.55` for a moving camera. |
| `start OFFSET` | Rotate the output so this frame in production order becomes output frame 0. Default 0. |
| `shot NAME FRAMES` | Begin a uniquely named shot with a positive duration in frames. It ends at the next `shot` or end of file. |
| `world SEED X Y Z [RADIUS]` | Required first command in each shot. Choose a nonnegative integer seed, a world cell as origin and a draw radius of 1–8 chunks. Default radius 6. |

Put film settings before the first shot. Each shot starts a fresh Uplands wilderness world. Actors, variables, effects and edits start over. To cut between views of the same action without resetting the world, use a `camera cut` key inside one shot.

Prefix a timed command with `at FRAME`. Omitting the prefix means local frame 0. Use `at` on camera, lighting and pose keys, actor actions, block edits, checks and builds. Put declarations, `stage`, `pov`, `let` and `remesh` directly in the shot. In a 90-frame shot, the last action can occur at 89. Camera, pose, clock and daylight can also have a destination key at 90. The frame count in `at` always belongs to the current shot, including when `start` rotates the exported order.

For example, Before Nightfall uses `start 15`. Output frame 719 is Dawn frame 14, followed by Dawn frame 15 at output 0. **Jump to shot → Dawn** goes to the beginning of the shot at output 705.

### Stage and blocks

Stage presets build in the order written, before any timed commands. `stage meadow 10 10` prepares grass underfoot, clearing ten blocks each way from the center on X and Z. The surface is at local Y = 0. The grass cells sit at Y = −1. `stage tree 3 -4 4` grows a four-block tree at X = 3, Z = −4.

| Command | Meaning |
| --- | --- |
| `stage meadow RX RZ` | Half-width and half-depth in blocks, 1–40 each. |
| `stage tree X Z HEIGHT` | Local trunk position and height, 3–24. Leave room for the canopy. |
| `stage NAME` | Choose `ridge`, `grove`, `lot`, `cottage`, `interior`, `bridge`, `gate`, `farm` or `portal`. Use radius 3 or more for the bridge and 2 or more for the other named sets. |
| `place X Y Z BLOCK` | Set an exact cell. Use `Air` to clear it silently. |
| `fill X Y Z X2 Y2 Z2 BLOCK` | Fill a box including both corners. Give minimum coordinates first. |
| `break X Y Z BLOCK` | Check the expected non-air state, remove the block and create debris. |
| `expect X Y Z BLOCK` | Check the exact state at that point in the script. A mismatch stops the take. |
| `use X Y Z` | Toggle a wooden door, trapdoor or gate using the game’s interaction logic. |
| `build cottage FRAMES` | Assemble the cottage over the given span. Start on `stage lot` and leave enough frames in the shot. |
| `remesh N` | Set the shot’s geometry refresh interval, 1–60 frames. Default 1. Edits still run on time. Geometry refreshes on multiples of N and on the last frame. |

Use integer offsets for cells. For `BLOCK`, use an engine name like `Log` or a state number like `#7`. The **Items → Placed states** catalog lets you copy a state number. A stack is an inventory item with an ID and optional metadata, like `17` or `35:9`. Omitting metadata means zero. Use stacks with `hold`, `drop` and `meal`.

Cell commands for the same frame run in source order before the camera samples. A hand motion and its effect are separate. For example, `swing` moves an arm, while `break` changes a cell. Scripted poses and actions are for directing a scene. The actors follow their tracks. Studio does not simulate player input, mob decisions, inventory rules or a live multiplayer session.

### Camera, lighting and movement

A shot needs one camera track or one player’s view. Separate coordinate components with commas. A vertical bar can replace a comma to group the fields. These lines can replace the two camera lines in Lamplight.

```text
camera 2, 1.8, 5 | 0, 1, 0 | 48
at 30 camera linear 0, 1.8, 5 | 0, 1, 0 | 48
at 60 camera smooth -2, 2, 4 | 0, 1, 0 | 42
at 70 camera cut 1, 1.5, 3 | 0, 1, 0 | 50
```

The first triple is the eye. The second is the point to look at. The final number is the vertical field of view in degrees, 1–160. Camera and actor coordinates are relative to the center of the origin block on X and Z and its bottom on Y. Keep the eye inside drawn columns and out of solid cells throughout the move. Give the eye and aim different positions. For an overhead shot, try `camera 0, 7, 0 | 0, 0, 0 | 45`. In a perfectly vertical view, −Z points to the top of the frame.

For a first-person shot, declare a player and use `pov Kai 70` in place of the camera track. The optional field of view defaults to 70°. The view follows the player’s pose. Standing eye height is 1.62 blocks, crouching height 1.50. Keep the viewpoint player visible and awake.

`clock VALUE` controls the sky. It defaults to 6000, accepts values from 0 to 16,777,216 and truncates to whole ticks. Try 700 for morning or 12800 for dusk. Studio derives clear-weather brightness from this clock. To specify brightness separately, use `daylight VALUE` in the range 0–1.

A track starts at 0. Add keys in increasing frame order for that track. On the **destination** key, use `linear` for even movement or `smooth` for an eased transition. The default `cut` keeps using the previous expression until the new key. With moving endpoints, both expressions use the current sample time. For poses, put the curve after the actor name, as in `at 60 pose Kai smooth -1, 0, 1 | pi/2, 0`. Angles interpolate numerically, so choose the sign and number of turns you want.

### Cast and actions

Declare each actor before its first cue. Every actor needs an initial `pose`, even if you hide it at first.

| Command | Meaning |
| --- | --- |
| `player NAME OUTFIT` | Choose `keeper`, `coast` or `grove`. |
| `mob NAME KIND` or `young NAME KIND` | Cast an adult or young creature. |
| `drop NAME STACK` | Put an item in the scene as an actor. |
| `pose NAME X,Y,Z` | Position a creature or drop. For a player use `pose NAME X,Y,Z,YAW,PITCH`. |
| `show NAME on` or `off` | Show or hide an actor. Actors start visible. |
| `recast NAME TYPE VALUE` | Replace a creature or drop on its existing track. For example, `at 74 recast third young Chicken`. |
| `hearts NAME on` or `off` | Show or clear hearts on an adult creature. |
| `hold NAME STACK` or `none` | Equip or clear a player’s hand. |
| `swing NAME [PHASE]` | Start a six-tick swing. An optional expression can drive the phase from 6 down to 0. |
| `crouch NAME on` or `off` | Toggle the crouching pose. |
| `meal NAME STACK` | Start a 32-tick eating or drinking gesture with food, milk or a drinkable bottle. The hand clears after the gesture unless another cue takes over. |
| `sleep NAME HX HY HZ FX FY FZ` | Use the head then foot of an existing paired bed. See `Rest` in Gallery. |
| `wake NAME` | End the sleeping pose. |

Player poses use feet position and radians. Yaw 0 faces −Z. Yaw `pi/2` faces +X. Positive pitch looks up. Keep pitch between `-pi/2` and `pi/2`. Use a single cue per property per actor per frame. `hold` and `meal` share the hand track.

Creature kinds are `Blaze`, `CaveSpider`, `Chicken`, `Cow`, `Creeper`, `Enderman`, `Ghast`, `MagmaCube`, `Mooshroom`, `Pig`, `Pigman`, `Sheep`, `Silverfish`, `Skeleton`, `Slime`, `SnowGolem`, `Spider`, `Squid`, `Villager`, `Wolf` and `Zombie`.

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

### Limits and fixes

- Keep scripts within 512 KiB, a command within 2048 bytes, a film within 128 shots and 36,000 frames. A shot can have up to 32 players, 512 other actors and 64 stage commands. Keep the total number of cell edits across the film within two million.
- Use 16–4096 pixels per side and at most 8,847,360 pixels per frame. A graphics adapter with lower texture or readback limits may require a smaller size.
- World origins allow X and Z within ±1,000,000 and Y from 0 through 127. Keep edits inside the world height and within `16 × radius` blocks of the origin on X and Z. Leave vertical room for the whole stage.
- For a camera error, inspect the reported local frame and the keys on either side. Move the eye, add an intermediate key or make a cut through an obstacle. For an unknown block or stack, copy the correct key from **Items**.
- If an export fails, check the destination is empty and has space for all frames. Try a preview or a short range before the full take.
