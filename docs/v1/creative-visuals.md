# Held items and block feedback

Use these checks after changing the camera, item art or mining animation. The same RustCraft renderer runs on desktop and in the browser.

## Play through the changes

1. Start a Creative world with seed `64`. Use **E** and the numbered slots to equip a pickaxe, shovel, full block, glass pane, torch, half slab, apple and rose. Keep one slot empty.
2. Look at a tree and switch between items. At rest, the pickaxe handle extends below the screen and its head sits near the right edge. The empty sleeve points into the scene. The torch has a visible shaft and the flower faces up. Check a narrow window and a wide one.
3. Turn quickly, then stop. The hand should settle without moving the crosshair. Turn off **Walking motion** to disable the walking and turning sway. Place a slab and check that the outline stops at the slab top. **F1** on desktop or **H** in a browser hides the outline and hand with the HUD.
4. Use **F5** on desktop or **V** in a browser to inspect the grip from the front, then crouch and switch items. Ask another player to watch from the side during a swing. The item should move with the arm. Both players should see fragments when the block breaks. Try the same sequence after saving and reopening the world.
5. Break a log in Creative. It should disappear on the first hit and scatter small pieces of bark. In Survival, release partway through mining a log, aim elsewhere, then hold until it breaks. Watch the cracks spread and clear. The dropped log should stay lit beneath the rest of the trunk.

## Repeat a capture

For a fixed Creative camera, set `RUSTCRAFT_PREVIEW_SCENE` to `hand-<item ID>` or `hand-<item ID>-<variant>`. Use `hand-0` for an empty hand and `hand-35-14` for red wool. This runs the regular renderer in a disposable world. For example, to capture a pickaxe from PowerShell, run the following from the repository root.

```powershell
cargo build --locked --profile desktop -p rustcraft-native
$env:RUSTCRAFT_PREVIEW_SCENE = 'hand-278'
$env:RUSTCRAFT_PREVIEW_DIR = Join-Path $PWD 'target/visual-check/hand-278'
./target/desktop/rustcraft-native.exe --window-smoke
```

Run the [native smoke scenes](lantern.md#repeating-the-checks) with `pickaxe`, `empty`, `builder`, `grip`, `mining` and `outfit`. Use the [mining loop](../../site/ARTWORK.md#mining-clip) to check the whole swing. Compare the first contact, the last intact frame and the first frames of debris.

## First-person review for 1.1

The comparison used two Creative worlds in Java Edition 1.0.0 and 26.4 at 854 × 480 and a fixed camera in RustCraft at 1280 × 720. Let the equip motion settle, then check the leftmost and highest points of the grip. Count from the left and top of the viewport, ignoring the hotbar. The two numbers can describe different corners.

The Java values are visual estimates. The RustCraft values come from projecting the models at rest, rounded to the nearest percent. Clipping and transparent texels can shift the visible edge by a few percent. The flower measurement uses the opaque part of its texture.

| Held object | Java 1.0.0 | Java 26.4 | RustCraft | What to check in RustCraft |
| --- | --- | --- | --- | --- |
| Empty hand | 71% / 70% | 71% / 70% | 69% / 71% | Sleeve widens toward the bottom. The hand leaves the center open. |
| Stone | 65% / 73% | 65% / 73% | 65% / 73% | Look down onto a shallow top face. Both side faces extend offscreen. |
| Log | 65% / 73% | 65% / 74% | 65% / 73% | The end grain stays visible. |
| Slab | 66% / 87% | 67% / 87% | 65% / 89% | Its base stays aligned with the cube on the palm. |
| Torch | 82% / 75% | 84% / 75% | 83% / 75% | The lit end leans slightly to the left. |
| Red flower | 80% / 70% | 81% / 69% | 80% / 76% | The flower sits lower. Check the petals against the horizon. |
| Apple | 76% / 52% | 77% / 52% | 75% / 53% | Stem and leaf show above the fruit. The bottom and right are cropped. |
| Diamond pickaxe | 77% / 54% | 79% / 52% | 73% / 56% | The colored head sits farther left and its outer end crosses the right edge. |
| Iron shovel | 81% / 49% | 83% / 47% | 78% / 47% | The spade extends higher than the pickaxe. |

The 26.4 pass used Normal field of view, an oak slab and a poppy. Compare the shape of those last two with the stone slab and rose. The hotbar partly covers the slab. Both Java versions agree most closely on the camera, empty hand and full blocks. Tool heads vary more, so check that each remains easy to identify during a swing.

Recompute the RustCraft column with the following command.

```sh
cargo test --locked --profile desktop -p rustcraft-native resting_grips_have_distinct_readable_silhouettes -- --nocapture
```

New players start looking level. Look lag affects the wrist, leaving the camera and picking ray in sync. The tests in [held.rs](../../native/src/held.rs) exercise these silhouettes, tool wear, the swing and the whole Creative palette at portrait, tablet, desktop and ultrawide sizes. Repeat the visual pass after changing the art. Projection tests alone cannot assess color, texture direction or how the grip feels in motion.

The Creative playthroughs informed framing, movement and how impacts read in motion. RustCraft renders its own models, procedural sprites, texture atlas and effects. The comparisons use no game files or artwork from Java Edition.
