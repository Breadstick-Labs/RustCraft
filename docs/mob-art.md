# Paint a RustCraft mob

The desktop Studio archive and the source checkout contain the same editable artwork. The game, Studio and their browser builds carry both built-in looks, so a player can use either look offline once the game has loaded. Use a pixel editor and desktop Studio to try a local repaint. The original sheets, masks and model example ship under the [RustCraft license](../LICENSE).

## Put a bluebell on a cow

1. In **Actors**, select **Classic** in **Look**. Search for `mob:Cow`, choose **Side**, then **Walk**. Pause on frame 7.
2. Copy the folder `native/assets/mobs/examples/bluebell` to a writable location. Keep the two filenames [Cow.coat.png](../native/assets/mobs/examples/bluebell/Cow.coat.png) and [Cow.mask.png](../native/assets/mobs/examples/bluebell/Cow.mask.png). Choose **Mob skins → Open folder…** and select your copy. A blue flower now sits on the flank. Switch to **Young** to see it on the calf.
3. Open `Cow.coat.png` in a pixel editor. Replace all 32 light blue pixels (`#678de7`) with tangerine (`#f5842f`). Keep the transparent pixels and original canvas size. Save, switch back to Studio and press **F5**. Check for orange petals with dark blue edges on the cow and calf.
4. Keep the orange petals and replace the 48 dark blue pixels (`#384aa9`) with cream (`#fff3bf`). Save and press **F5** again. Check the other side and turn the actor through a full stride. Choose **Save PNG** for a clean frame. To compare with the unpainted cow, choose **Mob skins → Use built-in skins**.
5. For another species, copy its PNG from `native/assets/mobs/classic` or `native/assets/mobs/storybook` to an empty folder. Use the matching look and exact filename. You can also open the entire source folder for that look.

Studio remembers one folder per look during the session. Save all layers before pressing **F5**. Studio keeps the previous frame’s artwork visible while it prepares the new terrain, mob art and any changed inventory icons. If you refresh several times during a load, Studio keeps only your latest request. To cancel a pending change, select the look that’s still on screen. A bad file leaves the last good set visible and reports the problem. Wait for the new coat to appear before starting an export. An active export finishes with the artwork it started with.

In the desktop game, open **Settings → Packs**. Hover over the mob folder hint to see its full path. Put only the PNGs for that look in `mobpacks/classic` or `mobpacks/storybook` next to the separate `texturepacks` folder. Choose **Done** to publish the edit. Return to Packs and choose **Done** again after each change. Remove the override folder to restore the built-in look. On a fresh launch, a broken override falls back to built-in mobs and leaves working terrain intact. A missing terrain pack likewise leaves valid repaints in place. Overrides stay local to your device.

Browser play and [browser Studio](browser-studio.md) use the packaged looks. They have no desktop folder picker. To ship a new built-in skin, update the corresponding source files and rebuild both web modules.

## Render matching frames

Run commands from the extracted Studio folder with the [launcher for your platform](item-studio.md#run-commands). From a source checkout, build with `cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio` and substitute `target/desktop/rustcraft-studio`. Choose fresh output names.

```sh
./rustcraft-studio --look classic --skins native/assets/mobs/examples/bluebell preview mob:Cow cow.png side
./rustcraft-studio --look classic --skins native/assets/mobs/examples/bluebell preview mob:Cow calf.png young side
./rustcraft-studio --look storybook preview mob:Sheep shorn.png dye 14 shorn walk side frame 7
./rustcraft-studio --look storybook preview mob:Salmon fin.png side swim frame 8
./rustcraft-studio --look classic preview mob:Dragon wing.png front frame 6
```

Use `actors list` for the live choices. **Shorn** lets you see the adult sheep’s sparse colored stubble. Compare red (14), blue (11) and white (0) on the same stride. To move a fleck, edit the `AdultShornCoat` panels of `Sheep.mask.png`. Mark the new spot red and reset the old spot to black. White leaves the skin color visible. A shorn lamb has no colored stubble. Regrowth reveals the selected color. **Rainbow** cycles the visible hue while keeping the selected dye.

## Read the sheets

Use [Classic parts](../native/assets/mobs/classic/parts.csv) or [Storybook parts](../native/assets/mobs/storybook/parts.csv) with the matching PNG. Each row names one painted part. Several variants can use the same rectangle. Two variants at the same location can also have separate art. For example, the four Classic Cow parts containing `Coat` cover the calf and adult flanks. Temperate and warm cows share one panel for each age. Cold cows use two panels of their own. The [manifest](../native/assets/mobs/manifest.json) groups sheets by their nominal pixels per block.

| File | What to paint |
| --- | --- |
| `Cow.png` | Base RGB. Use opaque pixels or complete cutouts. A full replacement must leave some paint on a mapped face. |
| `Cow.mask.png` | Use red for tint, green for emission, yellow for both, black to reset to fixed paint. Use exact 0 or 255 channel values. Transparent pixels preserve the underlying operation. |
| `Cow.coat.png` | Color over the covered parts of the base. Transparent pixels do nothing. Intermediate alpha blends the color while keeping the material and silhouette. |

The loader starts with the built-in page, then applies base, mask and coat, in that order. Leave a file out to inherit its built-in appearance. On a tinted patch, paint shading in pale neutrals so the selected color still reads. Bluebell uses black on its mask beneath the colored flowers. Equipment has its own sheets for Armor, Equipment, Tack, TraderDrink, Weapons and WolfArmor. Active effects such as a hit flash, outline or enchantment remain part of the animation.

For a sword hand, paint the fingers on the body sheet and the grip on the weapon sheet. When two surfaces share an exact depth, the renderer draws the body first, armor from head to feet, then the held item. A mount’s blanket or plate goes on before the saddle. Check the overlap on a moving frame as well as at rest.

Keep each look in its own flat folder. Use the shipped spelling, case and dimensions. Only matching PNG files are accepted. Hidden files and `parts.csv` are ignored. Use regular files under 4 MiB each, at most 1024 pixels wide and high, with at most 512 directory entries and 32 MiB of PNG data. No links or subdirectories. Keep drawing projects and backups outside the folder.

### Locate a face

Open the [offline face map](mob-face-map.html) from the extracted archive or checkout. Choose `classic/parts.csv` under **Part list** and `classic/Cow.png` under **Paint sheet**. Click the eye at (37,78) to highlight the front of `CowEyes_02`. To find the other side of a coat, type `AdultColdCoat` in **Find a part** and select **West**. The highlight runs from (84,43) to (99,52), including both endpoints. Open the example’s `Cow.coat.png` in the second picker to locate its flower on that same panel.

On Storybook `Dragon.png`, select `WingWestMembrane_01`. A two-sided sail uses only the **lower-left triangle** of its front panel. Keep marks below the diagonal. The shaded corner at (58,54) is outside the wing. The opposite corner at (43,86) is painted on both sides.

The map reads local files without modifying or uploading them. You can use the part selector and face buttons with the keyboard. For cutouts, masks or overlapping details, inspect the same coordinates on each layer. For a cropped or mirrored attachment, the box marks the full panel available to the model.

The PNG origin is the top left. Count pixels from zero, rightward and downward. Read `u,v,width,height,depth` as U, V, W, H and D. The net spans **2(W + D)** columns by **D + H** rows. In this table, each coordinate is an offset from (U,V).

| Face | Top left | Size |
| --- | --- | --- |
| Top | D, 0 | W × D |
| Bottom | D + W, 0 | W × D |
| East (+X) | 0, D | D × H |
| Front (−Z) | D, D | W × H |
| West (−X) | D + W, D | D × H |
| Back (+Z) | 2D + W, D | W × H |

For Storybook `Cow,Fringe_02`, the front starts at (6,121) and spans **16 × 4**. The top starts at (6,115) and spans **16 × 6**. Check both views with `variant Cold`. Let a lock of hair cross the edge between them, preserving the width of each strand. A square patch spread over that front would compress it fourfold.

### Change an eye or one coat

For a Classic adult cow, copy [Cow.png](../native/assets/mobs/classic/Cow.png) into an empty folder. In `CowEyes_02`, the front panel runs from (36,75) to (43,82) inclusive. Keep the dark pupils at (36,78) and (43,78). Change only the cream highlights at (37,78) and (42,78) to pale gold, preserving full opacity. Open the folder, choose **Front**, then toggle **Young**. The calf still uses its own panel, `CowEyes_01`.

To paint just the shaggy adult, start with the Bluebell folder. Work on both the coat and its mask. Erase everything outside the two `AdultColdCoat` flank panels, columns 56–71 and 84–99 in rows 43–52. Draw a new mark in those panels on the coat. Paint opaque black below it on the mask to keep its color independent of the hide. Check `mob:Cow variant Cold side`, then `mob:Cow side` and `mob:Cow variant Cold young side`. Only the first cow should carry the mark. `CalfColdCoat` is the cold calf. The other two panels, `CalfCoat` and `AdultCoat`, cover the ordinary calf and adult.

### Follow an archer’s hand

Open Storybook `Skeleton.png` with its part list. Select `AdultBowWestHand` to paint the hand on the string. Its front panel runs from (209,161) to (213,165). Use `AdultBowEastHand` for the grip. Select `AdultMeleeWestHand` for the same side without a bow. The smaller rig has separate panels such as `YoungBowWestHand`. Check the wrist against its wrap with `preview mob:Skeleton draw.png shoot side frame 29`.

### Map a variant in source

For a warm pig, the two flank selectors are `Russet` for the adult and `RussetPiglet` for the piglet. Look for `AdultWarmCoat` or `PigletWarmCoat` on `Pig.png` in the face map. The ridden adult uses `SaddledPig.png`. Check the saddle fit with `preview mob:SaddledPig warm.png variant Warm side walk frame 7`. Try the same motion on `mob:Pig` with and without `young`.

To give an existing form a separate set of panels in a source checkout, follow `flank` in `native/src/avatars/animals/pig.rs`. Give the form an unused marking value from 1 to 255 in `animals/coats.rs` and return it from the matching arm of the selector. Make a copy of the original coat row for each affected age, skin and look. Give it a unique part name and move the UV origin to a free area of the PNG. Enlarge the sheet and its mask together if needed. Copy the full box net before repainting.

In `marks`, the six hexadecimal bytes select West, East, Bottom, Top, Front and Back, in order. Change only the bytes for the selected faces. For example, the adult warm flanks both use `5d` (93), and the piglet uses `5e` (94). Keep every address in use. Rebuild and run the coverage checks below. The renderer reads this choice from the existing creature form. A paint change needs no new saved identifier.

### Change a model

The `cx,cy,cz` and `sx,sy,sz` columns identify center and size in a quantized rest grid of 32 units per block. Y points up. East is +X and West is −X in the animal’s local coordinates. The front of an ordinary model faces −Z. These directions rotate with the body. The dragon uses its own +Z encounter coordinates.

Typed motion profiles define the joint and socket. In the face map, try `AdultArm3Root`, `AdultArm3Elbow` and `AdultArm3Tip` on GlowSquid. Their paint stays together on the same arm as it sweeps. For a companion, compare `PupCollar` and `AdultCollar` on Wolf. For the goat, follow `ThroatRuff` and `BeardTip` through the head turn. Keep the six marking bytes in `marks` intact when repainting. They distinguish surfaces with similar geometry. Keep the layout and model from the same release. For new geometry, update the part rows, artwork and model together in the checkout and rebuild.

## Import a rigid Blockbench attachment offline

The [Goat project](../native/assets/mobs/models/Goat.bbmodel) drives the Storybook adult’s beard. It demonstrates a tilted parent, an offset child, a mirrored tip and both box and directed UVs. Use the [standalone converter](../scripts/gameqa/mob-blockbench.mjs) with Node.js from the archive or checkout. It uses the local CSV and PNG dimensions. It needs no npm install, plugins or network.

```sh
node scripts/gameqa/mob-blockbench.mjs native/assets/mobs/models/Goat.bbmodel storybook > goat-new.rs
```

Keep the original project and generated file while experimenting. Open a copy as a free model in Blockbench. If asked to locate the texture, choose [Storybook Goat.png](../native/assets/mobs/storybook/Goat.png). Try changing the **Beard** group’s Z rotation from −6° to −3°. Save a new project and run the command on that file. A successful conversion writes the complete Rust definition to standard output. On error, fix the reported part before replacing any source.

In a source checkout, compare the output to `native/src/avatars/rig/imported/goat.rs`. Replace that definition with the reviewed result, keep the corresponding project in `native/assets/mobs/models`, then rebuild Studio. Check the side and front while walking and ramming. The tip should follow the throat through the whole turn. Repainting the PNG then needs only F5. Changing geometry always needs a rebuild.

### Supported subset

- Save a Blockbench 4.8–4.12 **free** project with a single root group. Its origin is the socket. For the goat, **Head** is joint 217 with pivot (0,28,−12). Use right-handed coordinates, 32 units per block, Y up and −Z forward. Rotations apply about each declared origin in X, Y, Z order. Children inherit the parent transform.
- The project name is the skin key. The single texture has id `0` and the filename `KEY.png`. Match the PNG resolution. External texture paths and embedded image data are ignored during conversion.
- Give every group and cube a distinct ASCII name and UUID. Use one named fixed slot per cube in the matching `parts.csv`, with all marking bytes zero. Dimensions must match the slot. Position, pivot and rest rotation can change. Group the entire attachment on one joint. Connect a new socket through the rig in Rust.
- For box UV, set the integer `uv_offset` to the slot origin. For per-face UV, set six directed rectangles with integer pixel edges, each inside its named face. Reversed edges flip an axis. `mirror_uv` flips U. The converter rejects empty faces, rotations of UV rectangles and per-face tints.
- Use at most 256 cubes, 512 total nodes, 16 levels of nesting and a 1 MiB project. Meshes, hidden or inflated cubes, animations, locators, multiple parents, duplicate names and unresolved references are unsupported. Reuse the engine’s motion profiles for animation.

## Check a source change

Run `rustcraft-studio actors coverage` to list gameplay and Studio selectors, young forms, spawn eggs, cages, motion words, sockets and measured rectangles in JSON. This command works without a graphics adapter. It checks that every expected part finds its UVs and that every baked part has a consumer. Look for the `DRAGON` family for the encounter model. A dragon row uses ordinal, shape and reserved value in the center columns. Shape 0 is a box, 1 a tapered link and 2 a two-sided sail using the front panel.

For a source build, the following checks cover both looks. Install the site test dependencies with `npm ci --prefix site` if needed. Keep the same Studio executable throughout each capture and report. Run from the repository root and choose new output directories. Use the shared GPU queue only for capture. Factory workers should use their assigned run, task and owner.

```sh
studio=target/desktop/rustcraft-studio
node --test scripts/gameqa/mob*.test.mjs
node scripts/gameqa/mob-coverage.mjs "$studio" target/fit
node scripts/gameqa/gpu.mjs status
node scripts/gameqa/gpu.mjs run standalone mob-art artist -- node scripts/gameqa/mob-frames.mjs capture "$studio" target/cast
node scripts/gameqa/mob-coverage.mjs "$studio" target/checked target/cast
```

Read `faces.csv` for the source face origin (`png_x`, `png_y`), physical units per texel, stretch, neighboring density, material and attachment data. The `mirror` column records horizontal (`u`), vertical (`v`) or combined (`uv`) reflection after the final UV transform. For example, the Classic cow’s east flank reflects the panel horizontally. The dragon has its own animated layout, marked `n/a`. Inspect rows marked `review`. A one-pixel trim, a painted detail and a moving sail have different sampling constraints. In `coverage.json`, **converted** means a matching live recipe and a fully mapped sheet. **Verified** adds a complete set of nonblank Studio captures from that binary. Check silhouette, orientation, repeated markings, held items and animation by eye. To compare two matching rosters at pixel level, run `node scripts/gameqa/mob-frames.mjs compare OLD_DIR NEW_DIR DIFF_DIR`. A difference returns 1. A failed check or bad input returns 2.

If Studio adds a mob between captures, compare the shared cases with `node scripts/gameqa/mob-frames.mjs compare-added OLD_DIR NEW_DIR DIFF_DIR mob:Name`. Supply each addition by its exact case. Include `"mob:Name young"` separately if that form is new too. The report counts valid new images as `added` and checks all existing cases even if they moved between batches. Missing, duplicated and unexpected cases fail the check. Review each added image in both looks.

The build validates the versioned manifest, sheet pairs, names, material masks and UV bounds. It packs sheets deterministically into one immutable page per look. The executable stores the box records losslessly compressed and decodes them once per selected look. A cuboid has its own motion word plus independent fixed-point U and V coordinates. Sharing a pose between paint layers leaves the socket unchanged. Replace a PNG for a color change, a named model part for a change in silhouette, or a joint profile for a new motion.

### Renderer contract

Each ordinary model uses two vertex buffers and twelve attributes. The vertex layout is 24 bytes, down from 28. The instance layout is 64 bytes, up from 60. Each value begins on a four-byte boundary.

| Buffer | Byte offset | Meaning |
| --- | --- | --- |
| Vertex | 0 | Three 32-bit position values in blocks |
| Vertex | 12 | Three normalized color or shading bytes. The fourth byte holds the face index above a three-bit pigment code |
| Vertex | 16 | Joint byte plus 24 motion bits for a pivot, tail hinge or arm socket |
| Vertex | 20 | Two unsigned 16-bit texel coordinates in sixteenths of a pixel |
| Instance | 0–59 | Current and previous pose, lighting, heading and attachment data |
| Instance | 60 | Four color bytes or two four-bit reef palette indices |

A single extra instance word costs 2,048 bytes for 512 bodies. A static per-color mesh would multiply the stored geometry. A separate palette table for arbitrary leather dyes would still need an instance index, along with an upload whenever the palette changed. The packed word permits one shared mesh across those dyes. Tropical fish reuse the palette in the top row of the same 2048-wide RGBA page. Fixed-point UVs have a sixteenth-pixel edge guard. Point reads preserve small markings and avoid sampling a neighboring panel.

During mesh upload the renderer checks both triangles of every face. Where the diagonal corners agree, it stores four vertices per face and reuses the same six indices, preserving winding. This costs 96 vertex bytes per face, down from 168. One 48 KiB index buffer serves up to 4,096 faces per mesh. Larger meshes and arbitrary triangles with distinct corners keep their full vertex streams. Both paths carry explicit face shading through color, depth and outline passes.

The baker and the desktop loader check opacity inside mapped panels, ignoring empty gutters. Only pages with actual cutouts need the alternate fragment pipeline. Repainted pages keep the same vertex addresses. Studio uploads the changed rows when the previous page is available. An identical terrain image keeps its mipmaps and item icons. The renderer retains up to 16 MiB of idle meshes between wardrobe changes and keeps visible actors and active outlines alive.

The moving dragon stays on the dynamic mesh path. Its skin coordinates are resolved once per look. Its moving boxes, spars and double-sided sails use the same skin page. The joint registry in `native/src/avatars/rig/joints.rs` defines the motion bands. A test checks their ranges against `native/src/voxel.wgsl`. Edit the matching profile and its documented sockets together.
