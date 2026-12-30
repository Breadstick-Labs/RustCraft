# RustCraft

[RustCraft by Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft) · [Noncommercial license](LICENSE)

RustCraft is an independent project by Breadstick Labs. All third-party trademarks belong to their respective owners.

RustCraft is a first-person voxel game for desktop and WebAssembly, written in Rust. Start with an empty pack in a seeded Overworld, mine and craft your first shelter, build railways and redstone machines, and venture through the Nether to the End. Play solo, host from the game, or run a persistent dedicated server. [What has been playtested](https://github.com/Breadstick-Labs/RustCraft/blob/v1.0.0-preview.1/docs/v1/native-candidate.md)

[Download RustCraft](https://rustcraft.breadsticklabs.com/#download) · [Play in a browser](https://rustcraft.breadsticklabs.com/play/) · [RustCraft Studio](#make-a-film-with-rustcraft-studio) · [Controls](#play) · [Play with AI agents](#play-with-ai-agents) · [Host a world with Docker](#multiplayer) · [Creature behavior](docs/v1/mob-behavior.md) · [Build and release](docs/delivery.md)

## In this checkout

Start a **RustCraft 1.5** world with seed **0** and [visit a coral reef](docs/farming.md#visit-a-coral-reef) at **125, 58, −97**. Look for a bubble coral fan on the wall. Take a Silk Touch pickaxe to bring it home and keep it in water.

For a walk on land, [explore the Uplands](docs/uplands.md) in a world created in 1.4 with seed **64**. Aim at a block within reach to see its material and icon. Press **F1** on desktop or **H** in a browser to hide the HUD.

Share a cake with friends. Each serving restores two hunger points, and aiming at the cake shows how many slices remain.

Select food on the hotbar and **hold F** or the touch **Eat** button until the progress bar fills. Drinks show **Drink**. Most servings take 1.6 seconds. Dried kelp takes 0.8 seconds and a honey bottle takes 2 seconds. Release early to cancel or keep holding for another serving. Holding right-click or touch **Use** also works when you're aiming away from stations, animals and vehicles. Ordinary food needs room in the food meter.

Use a bed at night or during a thunderstorm. Rest takes just over five seconds. Move or use it again to get up early. Using a nearby bed sets your return point at the pillow, even in daylight.

Watch the belt for Hunger after eating raw chicken or rotten flesh. Drink milk to clear active effects. Feed an injured tame wolf meat to help it recover, or bring shorn sheep to grass so their wool can grow back.

Try [a flood harvester](docs/farming.md#build-a-flood-harvester). Send a stream across a row of golden wheat and press the button again to return the water to the dispenser. Loose items float in a still pool. Open **Pause** to see or copy your world seed.

When [fishing](docs/farming.md#fish-from-the-bank), switch directly to another rod to keep your line out. Selecting an empty slot or another kind of item ends the cast. A worn rod still gives a furnace 15 seconds of fuel.

Start a new world with structures enabled and seed **3905553**. Follow the [sample routes](docs/structures.md) to explore a village, a stronghold and an ocean monument. Use [Studio](docs/item-studio.md#inspect-structures) for a cutaway view of each site.

The game includes **Copper Lake**, an animated title scene with an original score. Open **Settings → Audio** to adjust **Music** and **Sound effects** separately. In **Display**, lower **View distance** to four chunks on smaller systems or raise it to twelve in single-player. The default is eight, also the maximum online.

Choose **Settings → Display → World resolution** to render the 3D scene at 100%, 75% or 50% per axis. Choose **Auto** to let the game adjust that scale during play. A desktop frame cap below 60 FPS keeps the manual setting. Text, inventory and the hotbar always use the full display resolution.

Choose **Character** before entering a world. Select Lantern keeper, Shore scout or Orchard hand. Drag the preview to rotate it or choose **Turn around**. Press **F5** on desktop or **V** in a browser during play to see the same outfit from different angles.

- On desktop, drop a 64×32 or 64×64 PNG up to 1 MiB onto the Character screen. The classic layout mirrors the limbs. The square layout supports independent limbs and outer layers. Both use four-pixel arms.
- On desktop, to draw your own, select one of the three built-in outfits and choose **Export template**. Choose **Copy path** and paste the path into your file manager. Edit a copy of the PNG, choose **Refresh**, then select the file. Imports and exports preserve existing files.
- Your profile remembers your selection. On joining a multiplayer game, the host receives the outfit pixels so nearby players can see them. This works without an external account or skin service.

Press **E** in Survival to see your character, equipment, backpack and crafting grid. Click a stack and its destination or drag it across. Right-click to split a stack or place one item. If another item occupies the destination, your stack stays in your hand. While carrying a stack, hold the right button and drag over slots. Release to place one in each highlighted slot, even if you cross it twice. Hover over a slot and press **1–9** to swap it with a hotbar slot. **Shift-click** moves items between your bag and hotbar, equips armor or transfers items into and out of a station. Click a crafting result to pick it up. Shift-click to craft as many as fit.

Select the green recipe book in your inventory, at a crafting table, or at a furnace, smoker or blast furnace. Search for an item or ID. **Make** shows the ingredients, layout, station and output. **Uses** shows recipes that accept the item. Select an ingredient to follow it, **Back** to retrace your steps or the book again to return to your grid. The guide counts items in your bag, hotbar, crafting grid and hand. Ingredients such as **Any Log** accept all variants. Other recipes require an exact match. Equipment shows remaining durability points, including the last one. In a furnace, smoker or blast furnace, the flame shrinks as fuel burns. The arrow shows cooking progress.

Smelt stone or sandstone for a **smooth** surface. Stack two matching stone brick, sandstone or Nether brick slabs vertically for a **chiseled** block. A square of four sandstone blocks makes four cut sandstone blocks. A square of four End Stone blocks makes four End Stone Bricks.

Cut three matching blocks or planks in a row at a crafting table for six **slabs**. Mixed planks make the original wooden slab. Aim at the upper or lower half of a side to choose the height. Place a matching slab in the empty half to make a double slab.

Arrange six blocks in rows of one, two and three at a crafting table for four **stairs**. The high end faces away from you. Aim above the middle of a side or at the underside of a block to place inverted stairs. Turn a stair at either end of a run to make a corner. Different materials connect on the same half. Fill or drain a stair with a bucket.

Grow an oak sapling on open ground in a swamp to get **vines**, even in an older world. Give the canopy two clear blocks on each side. Use shears to gather a vine, then combine it with cobblestone or plain stone bricks for a mossy finish.

Smelt netherrack to get a loose **Nether Brick**. Arrange four in a square to make a block of **Nether Bricks**. For red Nether bricks, put two loose bricks on one diagonal and Nether wart on the other. For six fences, fill two crafting table rows with a loose brick between two Nether brick blocks. Smelt a block of plain stone bricks or Nether bricks to crack it.

For **concrete powder**, fill a crafting table with four sand, four gravel and one dye. Put one ingredient in each square in any order to make eight blocks. The dye sets the color. Use a shovel to gather dry powder quickly. Place it beside water or let it fall into water to make **concrete**. Mine the hardened block with a pickaxe to keep it. Loose items stay dry, even in water.

To make **stained glass**, surround one dye with eight glass blocks at the crafting table. Fill two rows with six matching stained glass blocks for sixteen panes. You can also dye eight clear panes at once by putting the dye in the middle. Use Silk Touch to recover either material. A single pane forms a narrow post and joins nearby panes, bars and walls.

Place two matching wool blocks side by side in the crafting grid to make three **carpets**. Combine one carpet with a different dye to change its color. Lay carpet over a lamp to keep the light. To place it over water, aim at the side of a neighboring block just above the surface. A current crossing over the carpet washes it away.

Place a stained pane in a water source or pour a water bucket onto the pane. An empty bucket drains it. Breaking a wet pane leaves the water behind. A piston moves just the pane.

Smelt a **clay block** in a furnace for terracotta. Surround one dye with eight plain terracotta blocks at the crafting table to color them, then fire a colored block again for **glazed terracotta**. Turn before placing the block to rotate its pattern. Try placing four matching blocks from different sides to create a medallion. Mine both kinds with a pickaxe. A sticky piston can push glazed terracotta and leaves it in place when it retracts.

In Creative, press **E** to browse the catalog. Search by name or numeric item ID. Click an item and then a hotbar slot, drag a stack to the hotbar, or hover and press **1–9**. Shift-click a catalog item to assign a stack to the selected slot. Shift-click a hotbar slot or drag it back to the catalog to clear it. On a touch screen, select a slot and tap an item. Tap **×** to return.

With a Creative stack on the cursor, click an empty slot to move it there. To keep the original stack, drag across multiple slots. Left-drag shares the stack evenly (at least one per slot), right-drag adds one per slot and middle-drag fills each slot to its limit.

Press **Q** or tap **Drop** to toss one item from the selected stack, even in Creative. Walk over it after two seconds to pick it up. Anything that won't fit stays on the ground.

Middle-click a block to pick its inventory form in Creative. Hold the secondary mouse button to place at 200 ms intervals. Switching slots stops the repeat. While mining, cracks spread as you make progress. Changing the block or tool resets progress. Stay on solid ground to work faster.

To trigger the in-game TNT block, select **Flint and Steel** (item 259), aim at the block itself and right-click or tap **Use**. The block flashes for four seconds. Plain **Flint** (318) is a crafting ingredient.

Face the direction you want your stairs to rise. Click the top of a matching slab to make a full block. Place a bed on two clear, level blocks and aim at the mattress to use it. Click a wall to attach a ladder, torch or hatch. Removing a support releases the attached item. Furnaces face you when placed and glow while smelting.

**Playing together.** Use the same build for the [server](docs/server.md), game and agents. Even builds with the same version can disagree on item or block numbers. If the connection check fails, update both ends to the same build. [Back up your world](docs/server.md#keep-and-manage-your-world) before changing builds. Start a new world to explore the latest terrain and structures.

When you [place the last block in a stack](docs/multiplayer-interactions.md#placement), you can step onto it while the host checks the move. If another player places theirs first, you keep your block.

## Make a film with RustCraft Studio

[Download RustCraft Studio](https://rustcraft.breadsticklabs.com/#studio) separately for Windows, macOS or Linux. It runs on its own. Choose **Scripts → Examples → Before Nightfall** to load the homepage film. Select **Prepare** to render a preview on your computer, then **Play**. Start with **Workshop** to change a camera move or time a block break. Use **Actors** to inspect mobs and projectiles and open a shot with the selected model. With FFmpeg installed separately, choose **Export…** to save a single WebM video. The arrow beside it offers MP4 and separate PNG captures. PNGs work with Studio alone.

[Repaint a cow and calf](docs/mob-art.md#put-a-bluebell-on-a-cow) · [Inspect items and try a texture pack](docs/item-studio.md) · [Write your first shot](docs/shot-scripting.md#your-first-shot) · [Browse example scripts](examples/shots/) · [Direct a film with an agent](docs/studio-agents.md) · [Video export](docs/studio-video.md) · [Studio roadmap](docs/studio-roadmap.md)

## Play with AI agents

Run `rustcraft-agent --mcp` as a local MCP server and ask your agent to call **play** with `{}`. For a script, run `rustcraft-agent` and send one JSON object per line on stdin. Each action returns a text view of what the player can see. No graphics card, desktop session, model subscription or game window is required by the client.

By default you play a private Survival world. To share a game, start one server and give each agent its own name and process. Humans can join the same address. Use the host from this checkout or a package that includes `rustcraft-agent`.

```sh
cargo build --locked --profile desktop -p rustcraft-net
cd target/desktop
# Run each command in its own terminal or controller.
./rustcraft-server --bind 127.0.0.1:45210 --no-lan --world shared-world
./rustcraft-agent --name Ada --join 127.0.0.1:45210
./rustcraft-agent --name Lin --join 127.0.0.1:45210
```

For private servers, set `RUSTCRAFT_JOIN_CODE` in the agent's environment. Use `--fingerprint` with the host's verified certificate fingerprint to check its identity before sending the invite.

[Agent setup, controls and fairness](docs/agents.md) includes an MCP configuration and a [multi-agent example](examples/agent_party.py). The examples live in the repository.

## Play

Use an [Xbox-style controller](docs/gamepad.md) on desktop or in a compatible browser. Press a button to navigate menus. On phones, the touch controls hide when you use the controller and return when you tap the screen. Change bindings and touch visibility under **Settings → Pad**.

[Play in your browser](https://rustcraft.breadsticklabs.com/play/) with WebGPU. Choose **New game** for Survival, Creative or Hardcore. On iPhone or iPad use Safari 26 or newer. Move with the left stick, drag to look and tap **Mine**, **Use** or **Jump**. See the [touch controls](docs/touch.md) for flying, inventory, chat and rotation.

With a mouse, click the scene to capture the pointer and press **Esc** to pause. If the browser declines mouse capture, use the arrow keys or hold **Alt** (Option on Mac) and move the mouse to look around. Use **Save and return to title** before closing the tab. Worlds stay in this browser profile’s IndexedDB on this site. Clearing site data removes them. To move a copy of a solo world between browser and desktop, choose **Export** in the world list, then choose **Import world** on the other device and select the `.rcworld` file. The copies save independently. The browser offers the built-in outfits and textures. Desktop supports local PNGs, texture packs and hosting.

[Download the latest version](https://rustcraft.breadsticklabs.com/#download) or open [GitHub’s latest release](https://github.com/Breadstick-Labs/RustCraft/releases/latest). Choose the player archive for your computer below. To run a dedicated server or headless agent, download the matching [standalone tools](https://rustcraft.breadsticklabs.com/#tools) separately. Verify the archive against the matching `SHA256SUMS.txt` before extracting it. `RustCraft-web.tar.gz` contains the browser engine used by the website.

| Computer | Archive | Start the game |
| --- | --- | --- |
| Windows x64 | `RustCraft-windows-x64.zip` | Open `RustCraft.exe` |
| Mac with Apple silicon | `RustCraft-macos-arm64.tar.gz` | Open `RustCraft.app` |
| Mac with Intel processor | `RustCraft-macos-x64.tar.gz` | Open `RustCraft.app` |
| Linux x64 | `RustCraft-linux-x64.tar.gz` | Run `./rustcraft` from the extracted folder |

Check the SHA-256 value with `Get-FileHash <archive>` in PowerShell, `shasum -a 256 <archive>` on macOS or `sha256sum <archive>` on Linux. Replace `<archive>` with the filename above. The Mac app is ad hoc signed and has no Apple notarization. Windows builds have no publisher signature.

On Windows, the game prefers DirectX 12 among graphics adapters of the same class and keeps other supported backends available. An explicit `WGPU_BACKEND` setting overrides that choice. If a previous version closes before the title appears, try `$env:WGPU_BACKEND='dx12'` and then `.\RustCraft.exe` in the same PowerShell window.

Choose **New game**, give your world a name, and enter seed `64` to try the verified first-night route. Choose **Survival**, keep structure generation on for the campaign, and select **Generate world**. The same seed and settings reproduce the initial terrain. Leave the seed empty for a random world. Return to a saved session from **Open world** on desktop or **Load world** in a browser.

Before opening an older world, use **World tools** to [inspect, upgrade or restore a copy](docs/world-upgrades.md).

To move a singleplayer world between desktop and browser, save and return to the title screen. Open the world list and choose **Export** beside the world. On the other device, choose **Import world…** and select the `.rcworld` file. Each import creates an independent copy in the current folder or browser. Transfers support files up to 64 MiB. Shared worlds with guest records stay on desktop.

Hold the primary mouse button on a log until it breaks and walk over the drop. Open inventory with **E**, turn the log into planks, and use four planks to make a crafting table. Place and use the table to craft a pickaxe. Mine cobblestone, build a furnace, smelt charcoal and make torches for your shelter. Day and night span 20 minutes. [First-night walkthrough and seed landmarks](https://github.com/Breadstick-Labs/RustCraft/blob/v1.0.0-preview.1/docs/v1/native-candidate.md#try-the-first-night)

### Keyboard and mouse

Use **Settings → Controls** to search by action, group or current key. Select a binding and press a key, mouse button or scroll the wheel. **Esc** cancels. If a key is taken, choose **Swap**, **Replace** or **Cancel**. Replace unbinds the other action. Choose **Unbind**, **Reset** for a single action or **Reset all keys** for the defaults below. Double-tap gestures follow your new Forward and Jump controls.

| Action | Desktop | Browser |
| --- | --- | --- |
| Move forward / left / back / right | W / A / S / D | W / A / S / D |
| Look around | Mouse or arrow keys | Mouse or arrow keys |
| Jump, swim up or fly up | Space | Space |
| Sneak, descend or dismount | Left Shift | Left Shift |
| Sprint or fly faster | Ctrl + forward | R + forward |
| Attack or hold to mine | Left-click | Left-click |
| Use, place, mount or hold to draw a bow or guard with a sword | Right-click | Right-click |
| Pick block in Creative | Middle-click | Middle-click |
| Hold to eat or drink | F | F |
| Drop one item | Q | Q |
| Open or close inventory | E | E |
| Quick move in inventory | Shift-click | Shift-click |
| Select a hotbar slot | 1–9 or wheel | 1–9 or wheel |
| Open chat / start a command in any world | T or / | T or / |
| Open or close achievements | L | L |
| Toggle advanced item details | I | I |
| Turn book pages | Page Up / Page Down | Page Up / Page Down |
| Hide or show the HUD | F1 | H |
| Take a screenshot | F2 | P |
| Show frame and terrain statistics | F3 | G |
| Cycle perspective (first / third person) | F5 | V |
| Toggle fullscreen | F11 | M |
| Pause or release the mouse | Esc | Esc |

Double-tap **Forward** to sprint when sufficiently fed. Double-tap **Jump** to toggle Creative flight. From a minecart or boat, aim at a nearby station and press **Use** to open it. Stop rowing first if you’re steering a boat. Press **Sneak** to get out. See [Minecarts and rails](docs/minecarts.md) for cargo, passengers, engines and TNT triggers.

**Quick move** can share a key with an action used outside inventory. Hold it while clicking a stack to transfer it or a crafting result to make as many as fit. Choose a different key from Inventory, Advanced tooltips and your hotbar slots. Inventory clicks and drags, text editing and menu navigation keep their usual controls. **Esc** always works, even if you assign an extra pause key. Browser shortcuts can take priority over game keys.

When updating, your saved movement, jump and inventory keys take priority over new defaults. For example, if you used **V** for Inventory in a browser, search for **Cycle perspective** to give it a free key. Desktop profiles and browser site storage remember bindings separately.

The game and Studio use Classic art. On desktop, open **Settings → Packs** to export the terrain atlas. Save your edited PNG under a new name in the profile’s `texturepacks` directory, choose **Refresh packs**, select the file and choose **Done**. [Mob repaints](docs/mob-art.md) use a separate folder. Dedicated hosts can start a fresh Creative world with `--creative` and disable structure generation with `--no-structures`.

Hardcore uses Hard difficulty and ends on death. You can review your journal and return to the title. Deleting a fallen world requires confirmation.

### Achievements and statistics

Press **L** to check achievements and press it again to return to play. You can also open **Achievements** or **Statistics** from the pause menu. Expand a section and select an unfinished checklist to see what you still need. **Hide completed** keeps only the goals you have left.

Turn on **Paths** to see how achievements connect. You can earn them in any order. Icons have a gray rim for tasks, gold for goals and purple for challenges. Hover over an icon to check its type. Each challenge pays its listed XP once per completion, even when several finish in the same turn.

- **Crafting** counts when you take the recipe result. You can earn **Make a wooden pick** while the pick is still on your cursor.
- **Inventory** goals check your belt, bag, armor and offhand, including in Creative. Put your workbench, stone pick or iron ingot into a player slot to earn its goal. When you unpack a diamond block, depositing just one diamond is enough. For sets such as netherite armor, carry every piece at the same time.
- **Logs and leather** count when you pick them up or take them from storage. Copying them from the Creative catalog skips those two goals.

Achievement and recipe notices stay on screen for five seconds by default. In **Settings → Display**, change **Notice time** (**Notices** on small screens) to any half-second interval from 2.5 to 50 seconds. Each notice gets the full time you choose. Opening a menu or hiding the HUD pauses the timer.

The journal records **Obtain a workbench**, **Finish a meal or drink** and **Defeat a creature or fall in combat** without a notice or chat message.

### Chat and server operators

Press **T** or tap the speech bubble in any world. **Enter** sends once. **Escape** closes the editor. In an empty editor press **Down** to recover a canceled draft. **Up** recalls a sent line and **Down** returns to your draft. Scroll the open log to read older messages. Each session keeps up to 100 messages and 100 sent lines. The limit per message is 256 UTF-8 bytes. Time continues while you type. In a solo world your messages stay on this device and appear under **Owner**.

Press **/**, type `he` and press **Tab** to complete `/help`. Choose suggestions with the arrows or tap one. **Enter** runs a completed command. Try `/help me`, `/me waves` and `/list` in any world. Private Creative owners can also use `/give @s 4390:8`, `/logic` and `/test`. Opening a world to guests changes which commands are available. In multiplayer, whisper with `/tell Scout hello`, `/msg` or `/w`. See the [server guide](docs/server.md#chat-and-commands) for operators, console commands and ambiguous names.

### Inspect an item

Hover over an item, focus its slot or hold a finger still on it. Longer descriptions page automatically. A plain stone sword gives **5 Attack Damage** at full charge and **1.6 Attack Speed** in the main hand. Rapid swings can deal less damage. Use **I** for extra details such as wear, registry keys and numeric IDs. **Settings → Controls** lets you rebind **Open chat**, **Open command** and **Advanced tooltips** or set the detail level directly. Advanced details respect private container contents.

### Update the desktop game

If you’re playing 1.3.0 or earlier, [download the latest release](https://rustcraft.breadsticklabs.com/#download) once. From 1.3.1 onward, RustCraft checks GitHub Releases in the background at launch. Choose **Download and verify** to fetch the matching build, then **Install and restart** on the title screen. **Later** lets you keep playing. Click the version button at the bottom left to return or check again. Quitting discards an uninstalled download.

Back up your worlds before upgrading. Only the client changes. Your worlds, settings, server tools and guides stay in place. The title screen shows the installed client version. The archive’s `Version.txt` still describes the original download. For a renamed or read-only installation or a failed check, use the [manual download](https://rustcraft.breadsticklabs.com/#download). You can keep playing offline.

### Desktop world folders

Choose **Open world** to see your most recent saves first. Use **Browse** to select a folder on another drive or **Use profile** to return to the original `voxel-worlds` folder. Choose **Rename** to change a world’s display name.

- In **Settings → Folders**, choose separate defaults for **Open** and **Save As**. New games use the Save As folder. **Done** remembers both choices. **Use profile** resets one folder and **Restore defaults** resets all settings. Changing these defaults leaves existing worlds in place.
- In a solo game, press **Esc → Save As**. Name the copy, choose **Browse** for a one-time location, then **Save copy**. If the name matches an existing world there, check its path before choosing **Replace world**. Future autosaves follow the copy. To find it, use **Open world → Browse** or the **Save As folder** shortcut.
- If a drive is unavailable, reconnect it or choose another location. Keep each world’s whole folder together when backing it up. Two clients cannot write the same world at once. Set `RUSTCRAFT_DATA_DIR` for a portable profile.

Gameplay requests uncapped frames by default. On desktop, choose a **Frame limit** in **Settings → Display** to cap gameplay immediately. Enable **Settings → Display → VSync** and restart to reduce tearing and GPU use. **FOV effects** adjusts how much the view widens during sprinting and Creative flight. Set it to 0% to keep the field of view fixed. **Walking motion** toggles first-person camera roll and hand sway. Press **F3** on desktop or **G** in a browser to check average FPS and the 99th percentile frame time over the last sampling interval. See the [performance guide](docs/v1/performance.md) for repeatable benchmarks.

## Multiplayer

On desktop, choose **Host game** to run a world while you play. Copy the generated invitation before starting and share it privately with friends along with your LAN or VPN address and UDP port. For a world that stays online without the player, use the dedicated server.

### Start a private server with Docker

Choose [Pull and run directly](https://rustcraft.breadsticklabs.com/#server) for copyable Docker commands or use Compose below. Both routes use the public Linux AMD64 and ARM64 image. Download the [settings template](server.env.example) to change world rules, capacity, access and browser connections. Use `--env-file server.env` with Docker or save it as `.env` beside Compose.

For a server pinned to your game version, save [compose.yaml](https://github.com/Breadstick-Labs/RustCraft/releases/latest/download/compose.yaml) from the matching release in an empty folder. Run these commands there.

```sh
docker compose up -d --wait
docker compose exec server cat /data/join-code
```

From a source checkout, use `docker compose up -d --build --wait` for the first command to build locally. On the same computer, open **Join game** and enter `127.0.0.1:45210` in **Game address**. Expand **Private game code**, paste the invite and choose **Direct connect**. Run `docker compose down` to save and stop. Keep the same project folder and volume to resume.

In a browser on the host computer, open **Join game**, enter `ws://127.0.0.1:45211` and the same invite, then choose **Connect**. From a second computer on a trusted LAN, use the [local browser launcher](docs/server.md#join-a-trusted-lan-without-a-certificate) to connect over unencrypted `ws://` without a certificate. For phones, tablets or the published site on a different device, use a trusted `wss://` address. Configure the dedicated server with `RUSTCRAFT_WEB_TLS_CERT` and `RUSTCRAFT_WEB_TLS_KEY` or use a TLS reverse proxy. The [server guide](docs/server.md) covers networking, certificates, administration, backups and troubleshooting. Download the [settings template](server.env.example) separately.

### Run without Docker

Launch `./rustcraft-server --world shared-world --seed Highlands --private` in the extracted standalone tools folder. On Windows use `.\rustcraft-server.exe`. The invitation is in `shared-world/join-code`. Type `stop` to checkpoint and shut down. Supply `--import PATH_TO_TERRAIN_RCV` on first creation to import terrain edits. A non-loopback bind requires an explicit access choice.

Desktop players can choose **Join game → Find LAN games** for open games announced on the local network. For a private game, ask the host for the address and invite. Desktop connections use QUIC. The client accepts `--join IP:PORT` for open servers. Set different `RUSTCRAFT_DATA_DIR` profiles for multiple clients on one machine.

When starting a dedicated server, use `--difficulty peaceful|easy|normal|hard`, `--spawn-animals true|false`, `--spawn-monsters true|false`, `--pvp true|false`, and `--advance-time true|false` to change its gameplay rules. Omitted values come from the saved world. New worlds default to Normal with spawning and player combat enabled.

### Server status and remote console

For a status dashboard, add `--query` to serve GameSpy4 status over UDP on `127.0.0.1:25565`. Pass `--query <address:port>` for another interface. The challenge and both status formats report the game name, player count and gameplay address. Full status also lists connected names.

To enable an RCON console, put the password in the server process environment variable `RUSTCRAFT_RCON_PASSWORD` and start with `--rcon`. A Source-compatible RCON client can run the console commands over TCP on `127.0.0.1:25575`. The password travels as plaintext in this protocol. For remote administration, keep the loopback listener and connect through an SSH tunnel. The password must be 12–1024 bytes. The optional `--rcon <address:port>` argument accepts only loopback addresses. Both administrative listeners default to off.

## Development

Explore the [v1 playtest guides](docs/v1/README.md) or follow upcoming work on [GitHub milestones](https://github.com/Breadstick-Labs/RustCraft/milestones).

### Add content or change a save

| Change | Example to follow |
| --- | --- |
| [Add an item or recipe](.agents/guides/gameplay.md#find-the-source-of-an-item-or-recipe) | Follow both soul campfire fuels from the recipe table to the crafting grid. |
| [Add a creature](.agents/guides/gameplay.md#add-a-creature) | Follow the Lantern Moth from its species entry to its egg, cage preview and first flight. |
| [Give a creature a new look](docs/mob-art.md#map-a-variant-in-source) | Map the warm pig and piglet to separate coat panels. Preview both ages in Studio. |
| [Change saved data](docs/world-upgrades.md#add-a-save-change) | Follow the migration that pairs each visited dimension with its terrain checksum. Check a second open and restore the original copy. |

### Keeping game menus in sync with Studio

The native game and browser Play share the [egui theme](native/src/game_app/theme.rs). When changing [Studio controls](site/public/studio/studio.css), update the shared widgets and [touch controls](site/public/play/game.css) together. The `studio_palette_and_type_are_shared_by_play` test compares six colors with the [site theme](site/src/theme.css) and checks glyph fallback. The game embeds licensed fonts from [native/assets/fonts](native/assets/fonts) for offline use. A final fallback covers common Chinese, Japanese and Korean characters. Rare characters and some emoji may still be missing.

Check the Studio search field and selected row alongside **New game → Generate world → Pause → Settings** in both clients. Compare pointer and keyboard focus, pressed buttons, disabled controls and text wrapping at desktop and phone sizes.

### Install Rust on Windows with WinGet

Run these commands in PowerShell. If Visual Studio already has **Desktop development with C++** and a Windows SDK, Rustup is the only required installation.

```powershell
winget --version
winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --source winget --override "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --exact --id Rustlang.Rustup --source winget
```

Accept Rustup's Windows MSVC toolchain and open a fresh PowerShell window. Run `rustc --version` and `cargo --version` inside the checkout to select the pinned toolchain. If the linker cannot find the Windows SDK or MSVC libraries, use the Developer PowerShell for the Visual Studio installation with the C++ workload.

### Install Rust on macOS

In Terminal, run `xcrun --find clang` to check for an Apple compiler. If it fails, install the Xcode Command Line Tools with `xcode-select --install` and wait for the installer to finish.

Install Rust with Rustup, then load Cargo into the current shell. [Rust installation guide](https://rust-lang.org/install)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

If you use Homebrew, you can install Rustup with these commands instead. [Homebrew formula](https://formulae.brew.sh/formula/rustup)

```sh
brew install rustup
export PATH="$(brew --prefix rustup)/bin:$PATH"
```

Add the `export` line to `~/.zshrc` to make Rustup available in new Terminal sessions.

From the repository root, install the Rust toolchain and components listed in `rust-toolchain.toml`.

```sh
rustup toolchain install
rustc --version
cargo --version
```

### Install Rust on Linux

On Debian or Ubuntu install Rustup and `build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libgl1-mesa-dev libasound2-dev libudev-dev`.

### Build and test

Run these commands from the repository root.

```sh
cargo run --locked --profile desktop -p rustcraft-native
cargo build --locked --profile desktop --workspace
cargo test --locked --profile desktop --workspace
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets -- -D warnings
```

Run `python3 scripts/validation/run.py` to exercise blocks, creatures, circuits, crafting and survival. Open `target/validation/report/index.html` to explore the results. The [behavior guide](docs/validation.md) explains how to compare a local reference and replay the shared workshop.

The source tree includes camera, flight and crowd measurements in `docs/v1/lantern.md`. See `docs/v1/performance.md` to repeat them on another GPU.
