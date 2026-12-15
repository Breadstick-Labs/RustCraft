# Item art review for 1.5.0

The [review ledger](item-audit-1.5.0.csv) covers 384 portable identities and 312 serialized block states. It groups the original review at `79dcca5` in 128 rows and records six later states individually. Each key occurs once. A plain `ID:meta` identifies a stack and `#N` identifies a serialized block state. The two number spaces differ. For example, `123:0` is Tideglass and `#123` is live wire.

## Directional states added during review

The 1.5.0 branch added six piston heads in `b28443d`. Studio at `97d674e` rendered each at two daytime angles, at night and from below. The new plates face east, west, up, down, south and north in order from `#306` through `#311`. The six orientations are distinct in each view. All four panes of `#308` match the legacy upward head `#34` exactly. All seven states refer to `34:0`. The original 306 state cards stayed identical to the 306-state build at `f0d2f5a`.

The simulation and visual catalogs agreed on the material and name of all 312 states. The added states bring the ledger to 696 keys. The counts in the initial review below describe the earlier registry.

## Initial review

[Item Studio](../item-studio.md) enumerated 265 item definitions, 270 Creative choices and 384 unique stacks, including 69 reachable bottle variants. The review covered 24 day sheets, 24 night sheets and eight state sheets. Each stack was checked in both light settings at slot size and enlarged, placed or centered, on the ground, in the first-person crop and on an explorer. The 306 state cards show two daytime angles and a night view. Air is the reference.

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

Directional lower door cells include their upper partners. Upper-only samples deliberately show a single panel. Signs use empty inscriptions. Supports obscure the underside of downward devices. Only isolated connectivity is exercised. This pass does not validate gameplay rules, animations in every frame, shader equivalence across drivers or every possible custom pack.

To reproduce the initial comparison, build the [viewer](../item-studio.md) at this review revision before art changes and export into a new baseline folder. Then rebuild the revision under review and export a candidate. Keep both in the same parent directory.

```sh
python3 scripts/validation/item_report.py target/studio/candidate \
  --baseline target/studio/baseline \
  --notes docs/validation/item-audit-1.5.0.csv
```

Open `target/studio/candidate/index.html` to compare the before and after renders. For a single revision omit `--baseline`. Select **All entries** to see unchanged cases too. The original evidence intentionally fails `--check` for the two invisible Dead Bush crops. Keep PNGs, manifests and generated HTML local.
