# RustCraft Studio roadmap

**1.6.0 update** · [Paint a RustCraft mob](mob-art.md) covers the editable Classic sheets, local repaint folders, model conversion and actor comparisons. The proposals below describe the earlier 1.5.0 baseline. The current game accepts separate terrain PNGs and mob skin folders.

In 1.5.0, you can [try a terrain pack](item-studio.md#test-a-terrain-pack), [inspect actors](item-studio.md#inspect-actors) and [stage a film](shot-scripting.md). This roadmap proposes what to build next.

Build terrain painting and model comparisons in parallel. A creator should be able to repaint bark, replay the same log break and share a working pack. An artist should be able to compare every mob from a fixed camera before changing the game’s models. Bring the two workflows together once the first mob textures are ready.

| Area | In 1.5.0 | Next deliverable |
| --- | --- | --- |
| Terrain | Save a Classic template, preview a local atlas in **Terrain** or with `--pack`, reload with F5 and export review sheets. | Open, edit, compare and export a playable PNG in Studio. |
| Actors | Inspect 403 initial mob previews and ten projectile models. Save a clean PNG or open the actor in Scripts. Use `recast` to change its appearance or role. | Export the full catalog and compare two builds at matching scale and pose. |
| Mob materials | Classic models have named faces and repaintable PNGs. Terrain overrides are separate. | Connect the offline map to a 3D inspector and package compatible overrides together. |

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

### 1. Compare models between builds

Start from the [Actors catalog](item-studio.md#inspect-actors). Studio already offers search, fixed views, turntables, a walk cycle for 14 models, a swim cycle for four fish and script examples. The next step is a batch comparison that lets an artist answer two questions. Did the intended model improve at gameplay distance? Did an unrelated model change?

Record the existing **Angle**, **Front**, **Side**, **Back** and **Iso** views for every form. Store each baseline’s camera, floor height and frame and reuse them for the candidate. Fitting a camera to the new mesh could conceal a change in scale. Show a one-block reference and allow a temporary close-up. Compare daylight and night views side by side. Give the report a stable key for each species, size, fleece state or projectile. Include the model version, mesh fingerprint, image hash and render environment. Keep this report separate from the [item sheets](item-studio.md#build-the-optional-html-report) so the current item comparisons keep working.

| Coverage | Review cases |
| --- | --- |
| Species | Check the 26 species against `Creature` in `survival/src/life.rs` and the wildlife validation tests. Flag new species missing from the catalog. |
| Size | Compare adult and young models at the same scale. Label forms only available for staging. Include half-size slime and magma cube forms. |
| Appearance | Review all 16 colors on woolly and shorn sheep of both sizes, plus the saddled pig and charged creeper. Retain separate keys for visually identical states. |
| Motion and environment | Pause at the same point in a stride, check ground contact and courtship markers, and review squid in water and flying creatures in open air. |
| Projectiles | Check all ten models from fixed angles and in motion. Include the transition from egg to chick. |
| Encounter | Keep the staged dragon and flying Eye in sync with the encounter renderer. Add an island scene to test crystal positions and beams alongside the wing cycle. |

**Test all 413 starting previews** for visible geometry and consistent framing. Verify that seeking directly to a scripted frame and playing through it yield the same pose. Use [First Flight](../examples/shots/flight.shot) frames 53–55 for a change between model families and [Gallery](../examples/shots/gallery.shot) frames 73–75 for a new chick and a change in courtship markers. Run a second comparison with one deliberately altered model to confirm the report identifies every affected view.

### 2. Make the built-in art inspectable

Studio and the game share Classic artwork. Use the [offline face map](mob-face-map.html) and [repaint guide](mob-art.md) as the basis for 3D inspection. Start with sheep and chickens from Gallery. They exercise wool tint, moving legs, a compact bird silhouette and a change of age. Read part names, pivots and texture rectangles from the existing definitions. Let artists select a face in 3D, see its pixels on a flat template and switch between original and revised art. Review silhouettes at gameplay distance, facial detail up close, leg separation in motion, seams, fleece tint and readability against daylight and dusk.

The creature shader in `native/src/voxel.wgsl` uses the vertex tile field for leg joints. Preserve joint data independently of texture coordinates. Keep per-instance lighting, facing, stride and damage tint, and share geometry across repeated creatures. Use one model definition for Studio, desktop and browser rendering. Keep actor identity, collision, movement, saved worlds and network messages stable throughout the art pass.

**Review each family** with before/after sheets and a short walking shot. Check ground contact, interaction targets and the clearance between hearts and heads. Check saddle alignment on saddled pigs. Run the existing young-animal targeting, split-body and shared-model tests. Measure frame time, draw calls and GPU memory on a repeated herd and a mixed crowd before expanding to more species.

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
