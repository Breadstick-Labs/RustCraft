# Held items and block feedback

Use these checks after changing the camera, item art or mining animation. The same RustCraft renderer runs on desktop and in the browser.

## Play through the changes

1. Start a Creative world with seed `64`. Use **E** and the numbered slots to equip a pickaxe, shovel, full block, glass pane, torch, half slab, apple and rose. Keep one slot empty.
2. Look at a tree and switch between items. At rest, the pickaxe handle extends below the screen and its head sits near the right edge. The empty sleeve points into the scene. The torch has a visible shaft and the flower faces up. Check a narrow window and a wide one.
3. Turn quickly, then stop. The hand should settle without moving the crosshair. Turn off **Walking motion** to disable the walking and turning sway. Place a slab and check that the outline stops at the slab top. **F1** hides the outline and hand with the HUD.
4. Use **F5** to inspect the grip from the front, then crouch and switch items. Ask another player to watch from the side during a swing. The item should move with the arm. Both players should see fragments when the block breaks. Try the same sequence after saving and reopening the world.
5. Break a log in Creative. It should disappear on the first hit and scatter small pieces of bark. In Survival, release partway through mining a log, aim elsewhere, then hold until it breaks. Watch the cracks spread and clear. The dropped log should stay lit beneath the rest of the trunk.

## Repeat a capture

Run the [native smoke scenes](lantern.md#repeating-the-checks) with `pickaxe`, `empty`, `builder`, `grip`, `mining` and `outfit`. Use the [mining loop](../../site/ARTWORK.md#mining-clip) to check the whole swing. Compare the first contact, the last intact frame and the first frames of debris.

The visual reference was a playthrough of Java Edition 1.0.0 Creative. It informed framing, movement and how impacts read in motion. RustCraft renders its own models, procedural sprites, texture atlas and effects. The playthrough supplies no game files or artwork.
