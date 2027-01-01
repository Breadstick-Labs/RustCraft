# Playing RustCraft by touch

Using an [Xbox-style gamepad](gamepad.md) hides the touch overlay automatically. Tap once to bring it back, or change this behavior under **Settings → Pad**.

Select food or a drink, then hold **Eat** or **Drink** above **Use** until the progress bar fills. Let go to cancel. This works even when you're looking at an animal or a station. To rest, tap **Use** on a bed at night or during a thunderstorm. Tap **Use** again to wake early.

Open [Play in browser](https://rustcraft.breadsticklabs.com/play/) in a browser with WebGPU and site storage enabled. On an iPhone or iPad, use [Safari 26 or newer](https://webkit.org/blog/17333/webkit-features-in-safari-26-0/). The game needs HTTPS or localhost. If the device cannot start WebGPU, the loading screen links to the desktop game.

Tap **New game**, choose a mode and tap **Generate world**. Tap a text field to bring up the on-screen keyboard. Landscape gives you more room to look around. You can rotate during play.

| Control | How to use it |
| --- | --- |
| Left stick | Push to walk, including diagonally. Push all the way forward to sprint when your hunger allows. |
| Open space | Drag to turn and aim the crosshair. You can move and look at the same time. The name of the targeted block appears below the top controls. |
| **Mine** | Tap to attack or hold to break a block. Drag while holding to adjust your aim. |
| **Use** | Place the selected block, board a vehicle, interact with a station or use an item. Stop rowing before using a station from a boat. A click-only accessibility control can send one tap, including to wake up. Hold to place repeatedly or draw a bow. |
| **Eat** or **Drink** | Hold for 1.6 seconds. This button appears for food, milk, water and drinkable potions. Tap **Use** to feed animals or put items into a dispenser. |
| **Jump** | Jump or swim up. Double-tap in Creative to toggle flight. Hold while flying to rise. |
| **Crouch** | Hold to sneak or fly downward. Tap to leave a minecart or boat. |
| Bottom row | Tap a slot to select it. |
| Backpack | Open inventory. In Creative, choose a slot, tap a stack and tap **×**. In Survival, select a transfer mode below. |
| **Pick** | In Creative, put a copy of the targeted block in the selected slot. |
| **Drop** | Toss one item from the selected stack, even in Creative. Walk over it after two seconds to pick it up. |
| Speech bubble | Tap to open chat in any world. Use the keyboard’s Return key to send or **Close chat** to cancel. |
| Pause | View or copy the world seed, resume, change settings, leave a server or **Save and return to title**. |

### Looking up a recipe

Open your backpack and tap the green recipe book below the crafting squares. The crafting table, Creative inventory, furnace, blast furnace and smoker have the same icon in the top row. Search for **pickaxe** or tap **Wooden Pickaxe** in the starter list. Tap a stick to see how to make it, then **Back** to return to the pickaxe. Scroll for ingredient totals on a short screen. Tapping the book again returns to your open inventory with everything still in place.

### Moving items in Survival

The highlighted button shows what a tap does. **Stack** picks up or places the whole stack. **Split** picks up half, then changes to **Place 1** while you carry items. Tap each destination once. **Place 1** leaves both stacks alone if the destination holds a different item. Hold an item for half a second to inspect it without moving it. While carrying a stack, hold an empty slot to place one. **Quick** moves a stack between the hotbar and bag or into an open container. Use it on a crafting result to collect as many as your materials and storage allow.

Try making a crafting table. Mine a log and walk up to the stump. Open the backpack, tap the log, then tap an empty crafting square. Tap the four planks on the right. Choose **Place 1**, tap all four squares, select **Quick** and tap the table. Tap **×** and use the table from your hotbar.

Under **Settings → Display → World resolution**, choose **Auto** to let the game adjust how many pixels it draws for the world. Choose a percentage for a fixed resolution. Try **50%** on slower devices. The hotbar and menus stay sharp at every setting. **Mouse sensitivity** and **Invert mouse Y** also affect finger drags.

Save and return to the title before closing the tab. Use **Load world → World tools** to [check an older world and restore a copy](world-upgrades.md). Solo worlds and recovery copies stay in this browser profile on this site. Before clearing site data, use **Export** for the current world and **Download original** in World tools for any older copy you want to keep.

## Checking a release

Follow the [browser build instructions](delivery.md), then run `npm run test:browser -- tests/game.spec.js` from `site/`. The touch checks use Chromium and WebGPU. They enter worlds, move and look while jumping, cancel touches, collect and craft, toss an item, place and mine a block, rotate the viewport and check saved state.

For a physical device check, run over HTTPS in Safari, try the seed and search fields with the system keyboard, and turn the device with the backpack open. Check that the hotbar clears the home indicator and that the controls stay inside both sides of the display. Switch apps while holding the stick and confirm movement stops. Resume, save and reopen the world.
