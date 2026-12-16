# QA Studio roadmap

These are proposals for releases after 1.5.0. For the tools available today, see [QA Studio](item-studio.md) and the [shot scripting guide](shot-scripting.md).

The terrain editor and the mob catalog can start in parallel. Give creators a way to repaint bark, replay the same log break and share a working pack. Give artists a way to inspect every mob from a fixed camera before changing the game’s models. Combine the tools once the first mob textures are ready.

| Area | In 1.5.0 | Next deliverable |
| --- | --- | --- |
| Terrain | Save an original template, preview a local atlas in **Terrain** or with `--pack`, reload with F5 and export review sheets. | Open, edit, compare and export a playable PNG in Studio. |
| Mobs | Stage a `mob` or `young` actor in a shot, move it with `pose` and change its role with `recast`. | Browse species and forms without writing a script. Export repeatable views for art review. |
| Mob materials | The engine builds colored meshes in Rust. The terrain PNG has no mob faces. | Define editable parts and texture coordinates, then support optional mob art in packs. |

## Texture packs

### 1. Open a working copy

Extend the existing **Terrain** menu with an editable working copy based on the original template or the open PNG. Keep it independent of game installations. Show the source file, unsaved changes and a side-by-side comparison with the last saved version. Keep the source untouched until the creator explicitly saves.

Separate decoding from fallback in the game’s loader, `native/src/textures.rs`. Read one bounded file into memory and check its PNG format and dimensions before decoding, following `native/src/skin/files.rs`. Keep the original RGBA pixels for editing and show the resolved art in the preview. A pack has 384 tiles, each 16 × 16 pixels, in a 256 × 384 PNG. The game fills fully transparent tiles 369–383 with built-in artwork. Mark those tiles as inherited. Show the 16 derived faces from `native/src/textures/variants.rs` as read-only and link each one to its editable source.

**Test the import** by opening an unmodified pack, saving a copy and checking that every decoded source pixel matches, including transparent pixels under inherited tiles. Reject corrupt files, excessive input and wrong dimensions without losing the document, preview or undo history. If an external edit conflicts with local work, offer to keep the draft, save a copy or reload.

### 2. Paint and test a tile

Open a tile directly from the catalog. Start with a pixel grid, pencil, eraser, eyedropper, fill, undo, redo and reset for the selected face. Show the effect on adjacent repeats at 1× and enlarged. Support replacing a face from an exact 16 × 16 PNG. A stroke should be one undo step.

Reuse the catalog’s source mappings to list affected stacks, placed states, alternate materials and shared parts. Distinguish editable pixels, tinted variants, generated item sprites and procedural details. Preview **Original** and **Draft** with matching camera, light, pose and frame across the existing placed, inventory, pickup, hand and explorer views. Offer the wall, floor and connected layouts where supported.

**Test a shared texture** by painting the log side (`terrain:51`). Check oak, spruce and birch, including the derived side faces. The top and underside source tiles stay unchanged. Scrub [Workshop](../examples/shots/workshop.shot) through frames 29–31 to see the log break, then 52–54 to see the torch appear. Undo restores the original tiles and renders. Also test leaf cutouts, a joined fence, a shared bed frame and a procedural rail. Studio should explain why some assigned tiles have no visible effect.

### 3. Export a playable pack

Give **Export terrain PNG** its own action alongside the existing review export. Warn about missing visible faces, accidental transparency and inherited tiles. Write the editable atlas alone. Keep generated variants, sprites, review sheets and shot captures outside the player PNG. Offer a separate review folder with version, affected keys, source and rendered hashes, and before/after views.

Write to a temporary file beside the destination, reopen it through the game loader and compare the resolved pixels with the preview. Move the file into place only after validation succeeds. Default to a fresh name and confirm replacements. A failed or cancelled export must leave prior work intact.

**Test the export** by opening the PNG in a fresh Studio process. In a disposable desktop profile, place the PNG in `texturepacks`, use **Settings → Packs → Refresh packs** and select it. Inspect the same log and variants in game. The standalone tool must complete the whole authoring workflow without accessing a player profile. Include external editor reload, interrupted writes and a destination with spaces in the tests.

## Mobs

### 1. Catalog the models before changing them

Add a **Mobs** view with species search, a form selector, orbit, zoom, day/night and a one-block scale reference. Include front, side, rear and three-quarter presets. Let creators pause a walk or turn on a precise frame and copy the selected actor into a shot. Feed scripted positions and ticks through the game’s `CreatureModel`, `Motion` and instanced renderer so reopening a frame recreates the same gait.

| Coverage | Review cases |
| --- | --- |
| Species | All 21 entries of `Creature` in `survival/src/life.rs`. Use stable species names and form keys. Cross-check against `survival/src/life/wildlife/tests/validation.rs`. |
| Size | Adult and young render paths. Label forms that only exist for staging. Slime and magma cube use half-size split forms. |
| Appearance | Sheep in all 16 colors, shorn and woolly, at both sizes. Include the saddled pig and charged creeper. Keep visually identical states individually addressable. |
| Motion and environment | Walking and turning, courtship markers, water for squid, open air for flying creatures and a close-up of the feet on level ground. |
| Encounter | Give the dragon a separate fixture using `ending::mesh` and an encounter snapshot. Its wings and crystals follow encounter state outside the ordinary creature list. |

Reuse `mob`, `young` and `pose` when adding actors to a script. Extend the language with explicit appearance cues for dye, shearing, saddles and charge. Reject unsupported combinations with a line number. Keep previous scripts and actor IDs stable, and include appearance changes in the scene fingerprint.

**Test all 106 current model keys** for visible geometry. These cover 20 non-sheep species at two sizes, 32 fleece states at two sizes and two special bodies. Export keyed views, camera settings, mesh and image fingerprints into a separate mob report. Keep the existing item sheets compatible with `scripts/validation/item_report.py`, which validates a fixed set of filenames. Verify that the live preview, a single-frame seek and sequential playback agree. [Gallery](../examples/shots/gallery.shot) frames 73–75 cover the chick’s arrival and the change in courtship markers.

### 2. Prepare the base art refresh

Start with sheep and chickens from Gallery. They exercise wool tint, moving legs, a compact bird silhouette and a change of age. Name each model part, define its pivot and mark the texture rectangle for every face. Let artists select a face in 3D, see its pixels on a flat template and switch between original and revised art. Review silhouettes at gameplay distance, facial detail up close, leg separation in motion, seams, fleece tint and readability against daylight and dusk.

The creature shader in `native/src/voxel.wgsl` uses the vertex tile field for leg joints. Preserve joint data independently of texture coordinates. Keep per-instance lighting, facing, stride and damage tint, and share geometry across repeated creatures. Use one model definition for Studio, desktop and browser rendering. Keep actor identity, collision, movement, saved worlds and network messages stable throughout the art pass.

**Review each family** with before/after sheets and a short walking shot. Check ground contact, interaction targets and the clearance between hearts and heads. Check saddle alignment when the pig joins the art pass. Run the existing young-animal targeting, split-body and shared-model tests. Measure frame time, draw calls and GPU memory on a repeated herd and a mixed crowd before expanding to more species.

### 3. Add mob textures to packs

Before publishing templates, decide which faces can be transparent, how dye colors combine with hand-painted shading, and how a revised model reads artwork from a previous layout. Test the proposed rules on the pilot species and document them alongside each template.

Start with a versioned pack folder containing a small manifest, the existing terrain PNG and optional per-species PNGs keyed to a model layout version. Keep single-PNG terrain packs supported. Missing overrides inherit the game’s original mob art. Show an explicit warning for incompatible layouts and preserve the last valid preview.

Accept local PNG art and a declarative manifest only. Resolve known relative filenames beneath the selected folder, reject path escapes and links, and bound image dimensions, file counts and total decoded bytes. Keep model geometry and animation in the engine for this first format. Confirm the format with both the game and Studio loaders before offering combined export.

**Test a single species** by changing its texture, exporting and reopening the pack in the desktop game and Studio. Check that the change is visible on that mob and that isolated views of other species keep their original pixels. Test missing files, bad versions, invalid paths and incompatible textures. Reloading must replace cached artwork without altering the active shot.

## Shared replay checks

- Freeze a copy of the script and artwork for each export. Refresh affected icons, GPU textures and cached script previews together when a draft changes. A running export must use one revision throughout.
- Retain separate fingerprints for scene state, terrain, mob artwork, model versions and rendered pixels. Shearing a sheep changes the scene. Repainting the wool changes the artwork.
- On one adapter, backend, driver and toolchain, repeat a take across launches and compare the decoded frames strictly. For an intentional art update, use `compare --art` to check staging and timing, then inspect changed regions and unaffected controls. This option allows any pixel difference, so it cannot establish the cause of a visual change on its own.
- Before accepting a base art update, replay all 720 frames of [Before Nightfall](../examples/shots/before-nightfall.shot). Review the tree cuts, the sheep in Dawn, the crowd in Charge and the loop seam. Keep the approved reference until the differences have been reviewed. Check other GPUs visually and record their adapter details separately.
