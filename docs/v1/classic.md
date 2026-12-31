# Check a Classic repaint in 1.6

Each pair shows the same subject in RustCraft Studio before and after the Classic art changes during 1.6 development. Start with the built-in look. Load one override at a time and compare it from the same angle. Keep a copy of your older pack until you have checked it in motion.

## Compare the same moment

Save [First Light](first-light.shot) and open it in [Studio’s script editor](../shot-scripting.md#play-and-edit). The ten shots use the built-in assets. Set **Frame** to the first number in a row, then step forward and back. The frame counter starts at zero and runs through 839.

![The same three moments in First Light on the previous and current Classic builds](classic-scenes.webp)

| Frame | What to watch |
| ---: | --- |
| 46 | Compare the piglet’s nose and feet with the adult’s as both cross the grass. |
| 120–138 | Follow the oars from the gunwales to the blades. Check that the compass stays in the passenger’s hand. |
| 284–288 | Follow the turquoise chips from the first ore block. At frame 315, look for a loose diamond after the second block breaks. |
| 384 | Follow the gap between the book and the table as the camera turns. |
| 465–477 | Watch the wind charge pass in front of the Breeze. Look for gaps between the turning rings. |
| 718 | Follow the smoke up past the lantern moth. Check its edges against the leaves and the sky. |

## Mob skins

![RustCraft pigs, cows, skeletons, zombies, creepers and wind spirits before and after the Classic revisions](classic-creatures.webp)

The pig’s snout should stand out at a distance. On the cow, follow a patch from the side to the shoulder. Check for light between the skeleton’s ribs and the Breeze’s wind loops as they turn. Check that the zombie’s hands stay ahead of its shoulders as it walks.

Try the Creaking in **Watch**. Compare frames 7 and 8 for the moment its eyes light up. After frame 64, the trunk can move again and the three amber marks should stay lit until the loop restarts.

For the Sulfur Cube, choose **Watch** and compare frames 19 and 56. The face and the translucent shell turn together. Add a carried block and check that its corners stay visible through the shell. Switch to **Hop** with an empty cube to check the squash on landing.

1. Open the new [part list](../../native/assets/mobs/classic/parts.csv) and sheet in the [face map](../mob-face-map.html). Find the part by name. Use the old list in a second tab to identify the source face.
2. Start from the new base PNG. Transfer your paint face by face, preserving transparent holes. For a partial coat or mask, start from an empty transparent layer of the new dimensions. A coat changes color and a mask controls tint and emission. The [painting guide](../mob-art.md#locate-a-face) explains the six faces and the triangular dragon sails.
3. Try the files in a separate folder with **Mob skins → Open folder…**. Inspect both ages where available. Press **F5** after saving changes. Try a pose that turns the joint, such as a skeleton drawing its bow.

### Which sheets changed?

Compared with the preceding 1.6 development build, the widths stayed the same. These 39 sheets gained rows for new parts. The numbers below are the increases in image height in pixels. The matching base, mask and coat must all use the dimensions of the current base PNG. Stretching an entire sheet also stretches the original face positions.

| Extra rows | Skin names |
| ---: | --- |
| 8 | Bat, Bogged, Evoker, Goat, Llama, Parched, Piglin, PiglinBrute, PolarBear, SaddledPig, Sniffer, Spider, Stray, WanderingTrader, ZombieVillager |
| 16 | Cat, CopperGolem, Creaking, Frog, Illusioner, IronGolem, Nautilus, Ocelot, Panda, Skeleton, TraderLlama, Witch |
| 24 | CaveSpider, Fox, Ravager |
| 32 | MagmaCube, SulfurCube, Warden |
| 40 | Bee, Giant |
| 48 | Slime |
| 56 | Dragon, Phantom |
| 88 | Shulker |

Of the same-size sheets, Armor, Cow, Enderman, Equipment, Rabbit, Tack, TraderDrink, Turtle, Weapons and WolfArmor kept their named panel rectangles. The other 52 have changes to the part list or the rectangles. Check those layouts even when the file loads successfully.

If a panel kept the same name, width, height and depth, its coordinates stayed the same. Check the last column of both lists before copying an old mask. On Cat, Dolphin, Fox, GlowSquid, Llama, TraderLlama and Wolf, some panels switched between `fixed` and `tint` while staying in place.

The face map reports **Unused space past the last part** on three built-in sheets. Keep the margins on ArmorStand (160 × 160), Endermite (24 × 56) and Mannequin (128 × 128). Cropping those PNGs will stop Studio from loading the replacement.

## Placed models

![Oak boat, crafting table, enchantment table, diamond ore, red bed and sunflower shown in both Classic versions](classic-building.webp)

Terrain packs still use a **256 × 384** PNG with 16-pixel tiles. The game derives related surfaces from the source tiles. In [Studio](../item-studio.md#customize-classic), load the terrain pack and check a stone block next to its stair and wall. The grain should line up at the cut. For a front-facing block, turn it through four directions and watch which faces change. Honey should fill the entrance of a ready hive while the back and lid stay still.

Search for `#10563` in Studio and press **U** to inspect a sculk vein from below. You should see the same branching threads through the back of the layer. Try `#10565` for a vein on the ceiling.

To check all eight wheat stages in the game, [repeat a desktop capture](creative-visuals.md#repeat-a-capture) with `RUSTCRAFT_PREVIEW_SCENE` set to `wheat` and `RUSTCRAFT_PREVIEW_DIR` set to a fresh folder. The camera holds the field still while the horizon loads. In `explore.png`, follow the front row from the first green shoots on the left to the ripe heads on the right.

The book above the enchantment table, the boat’s oars and the bed frame are moving or separate model parts. A terrain tile alone cannot reposition them. Check the book edge-on and the boat with a rider before adjusting their shading.

## Inventory, hand and particles

![Six inventory icons before and after repainting, including a sheep egg, bundle and flight rocket](classic-inventory.webp)

Compare the same item in a slot, in the hand and on the ground. Use a narrow window as well as a wide one. The pickaxe handle should meet the edge of the frame and the sheep’s face should read at slot size. Try filling a bundle, changing the rocket’s flight time and launching it.

Check a struck block against its fragments in the [first-person playtest](creative-visuals.md#play-through-the-changes). Walk around a fire in daylight and at night. Smoke should rise through the flame tips and disappear behind solid walls.
