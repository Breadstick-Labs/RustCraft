# Item art review for 1.5.0

The [review ledger](item-audit-1.5.0.csv) covers **699 unique keys** in 137 groups. Each of the 384 stacks and 315 serialized states has an observation and a follow-up. The verdict records the first inspection. Read the follow-up for the result of the art pass.

Use `ID:meta` for a stack and `#N` for a state in [RustCraft Studio](../item-studio.md). The number spaces differ. For example, `#123` is live wire. The historical stacks 123–127 and states 243–265 are no longer listed in current builds. One stack key covers the day and night cards.

## Scope of the review

The ledger records an earlier 1.5.0 build. Its totals cover the cases exported at that time. Later additions include 30 coral stacks and 130 placed states. To inspect them, start with the [bubble coral fan](../item-studio.md#test-a-terrain-pack) and [compare fresh exports](../item-studio.md#compare-a-change) in both looks. The earlier verdicts apply only to the views listed below.

## Results

The review found no outstanding visual blockers in the sampled views on Apple M2 Pro with Metal. Of the original 690 keys, 304 stacks and 161 states changed in at least one shared view. This includes all 150 stacks and 13 states marked **Fix**. Shared rendering changes can affect many cases. Use the notes to identify what changed for each family.

| Check | Result after the art pass |
| --- | --- |
| Inventory and ground pickup | Across 384 stacks, distinct inventory images increased from 319 to 360 and distinct pickups from 320 to 360. Five double slabs match their parent blocks and 19 bottle aliases reuse another bottle's art. The button and pressure plate now differ. |
| Resting hand | All 384 stacks show in the day and night crops and in all four full-frame daylight aspect ratios. In the daylight crop the dead bush went from 0 to 6,291 visible pixels, the stone button from 436 to 2,742 and each half slab from 1,752 to 3,383. |
| Eating and drinking | All 16 foods, milk and 32 drinkable bottles have a pose at tick 16. Every first-person pose meets the frame edge. Bottles open during the sip. The 37 throwable variants and empty glass have no sip. |
| Placed models | Each of 314 non-air states differs from air in all four views. Nearby blocks expose corner joins, bends and the inside of cages. A three-by-three wall exposed doubled mortar that a single brick hid. The new joint stays one texel wide across walls, floors and half slabs. |
| Texture sources | The report fingerprints 384 terrain faces, 256 sprite slots and 16 derived faces. The stacks use 203 distinct sprite slots and five worn materials. Tests with replacement faces checked cutouts, foliage tint, bed parts, water and the brick pattern. |

The export has 1,083 cards on 24 day, 24 night and 11 state sheets. The 6,910 image fingerprints cover 3,840 stack panes, 1,260 state panes, 1,536 full resting frames, 245 meal views and 29 connected layouts across 10 states. Wall and floor previews are separate on-demand checks. To verify a build against an approved export on the same hardware, use [the comparison command](../item-studio.md#compare-a-change) with `--check` and the ledger.

### What to watch

- **Deliberate similarities.** The 69 bottle stacks have 50 visual identities. Aliases for the same effect can match. The oak log is the reference for the new spruce and birch bark. Stone, sandstone, wood and cobble half slabs retain their placed shapes. Their original framing problem concerned the portable models.
- **Small or dark details.** Wire (`55:0`) is the thinnest resting grip at 176 visible pixels in the compact portrait frame. Check it against clutter. Dark wool, obsidian and dark brick have limited contrast at night. A back view can hide a stair tread.
- **Scope.** The stills use fixed lighting, a blank sign and one explorer. Check motion between samples, other graphics drivers and player palettes separately. For derived faces, the game tints a pack's replacement pattern. Compact portrait previews crop the sides of a pinned cauldron to show the low waterline.

## States added during review

### Water levels

The empty shell (`#118`) and three fills (`#312`, `#313`, `#314`) initially looked alike. Studio now looks into the basin and indexes the water source (`terrain:28`). The surface rises to 8, 11 and 14 sixteenths of a block. Against the empty shell, 817, 1,239 and 1,830 pixels change respectively in each of the day, reverse and night views. The four undersides match. Replacing just the water tile changes those same pixels and leaves the empty shell untouched. It also changes the supporting water under the lily pad. The source search indexes the material itself and excludes stage supports. Check an empty glass (`374:0`) and a raised water bottle (`373:0`) with the lowest fill pinned in first person.

### Directional heads

The six new plates face east, west, up, down, south and north in order from `#306` through `#311`. They are distinct at both daytime angles, at night and from below. All four panes of `#308` match the legacy upward head `#34` exactly. All seven states refer to `34:0`.

## Initial review

The following findings describe the original 690 keys at `79dcca5`, before the new directional heads, filled cauldrons and visual fixes. The first 128 rows of the ledger preserve the observations.

[RustCraft Studio](../item-studio.md) enumerated 265 item definitions, 270 Creative choices and 384 unique stacks, including 69 reachable bottle variants. The review covered 24 day sheets, 24 night sheets and eight state sheets. Each stack was checked in both light settings at slot size and enlarged, placed or centered, on the ground, in the first-person crop and on an explorer. The 306 state cards show two daytime angles and a night view. Air is the reference.

| Baseline finding | Stacks | States | Meaning |
| --- | ---: | ---: | --- |
| Fix | 150 | 13 | Missing details, misleading appearance, visibility problem or severe confusion with another object |
| Polish | 116 | 77 | Recognizable but flat, poorly framed or hard to read |
| Pass | 101 | 185 | Shape and material hold up in the sampled views |
| Intentional | 17 | 31 | Shared appearance, internal state or empty control |
| Total | 384 | 306 | All keys accounted for |

These counts measure affected cases. One shared sprite or model can account for many findings. The verdict column describes the baseline. Follow-up notes record later work without erasing the original observation.

### Highest impact findings

- **First person.** Dead Bush (`32:0`) contributes zero pixels in the resting hand crop in both light settings. Stone button contributes 436 in daylight. Both stems and both mushrooms show very little of their identifying shape. Recheck the full frame and the moving hand after changes.
- **Model parity.** The sign blocks (`63:0`, `68:0`) become planks outside the world. The lever (`69:0`) loses its handle, repeaters (`93:0`, `94:0`) lose their posts, and wire (`55:0`) and tracks acquire solid backing. Compare the loose object against the placed form.
- **Recognizability.** A bed (`355:0`), a repeater (`356:0`), a brewing stand (`379:0`) and a cauldron (`380:0`) inherit the cake profile. The clock and compass share one diagonal. Armor materials have flat solid silhouettes, with no mesh on the chain set.
- **Variants.** The 69 stacks under `373` yield only ten distinct inventory panes. Water and every base are purple, and a splash and drinkable pair look alike. All 16 dyes reuse the gemstone shape. Weathered bricks show tint but no cracks or moss. Different surfaces and forms need cues in addition to hue.
- **Keep.** Preserve the pickaxe bevels, crop growth progression, thin glass edges, framed workshop emblems and Tideglass brightness ramp. Matching double-slab materials, the infested stone disguise, paired bed views and equivalent bottle aliases can share artwork.

### Evidence and limits

The initial review used the native Metal renderer on an Apple M2 Pro with RustCraft's built-in art. A second export from the exported terrain PNG reproduced all 1,074 case rows and 4,758 pane hashes. There were 319 distinct inventory panes and 320 distinct pickup panes. Beyond the bottle aliases, the only exact inventory matches were the five double slabs against their parent materials and stone button against stone pressure plate. All 305 non-air state records differed from air.

An additional 1,536 daylight frames tested the resting hand across four aspect ratios. Dead Bush was absent from the entire 16:9 and 4:3 views. Only 110 pixels were visible in portrait and 137 on ultrawide. Every other stack was visible at all four ratios. These counts measure contrast at rest. They cannot prove visibility throughout a motion.

Directional lower door cells include their upper partners. Upper-only samples deliberately show a single panel. Signs use empty inscriptions. Supports obscure the underside of downward devices. This initial pass only exercised isolated blocks. This pass does not validate gameplay rules, animations in every frame, shader equivalence across drivers or every possible custom pack.

### Reproduce the comparison

The pre-change export used the [viewer](../item-studio.md) at `6d3bb2f` (`20f23be` on the integration branch). Export that version into `target/studio/baseline`. Rebuild and export the revision under review into `target/studio/candidate`. Use the current report script and apply the expanded notes to the candidate.

```sh
python3 scripts/validation/item_report.py target/studio/candidate \
  --baseline target/studio/baseline \
  --notes docs/validation/item-audit-1.5.0.csv
```

Open `target/studio/candidate/index.html` to compare the before and after renders. For a single revision omit `--baseline`. Select **All entries** to see unchanged cases too. The original evidence intentionally fails `--check` for the two invisible Dead Bush crops. Keep PNGs, manifests and generated HTML local.
