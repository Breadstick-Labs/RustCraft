# RustCraft behavior checks

A passing run tells you which interactions the game exercised on this checkout. A reference check answers a narrower question, such as how many ticks elapsed before water crossed a chunk seam. Neither count establishes a percentage of game parity.

## Run the checks

Use the [pinned Rust toolchain](../README.md#development) and Python 3.10 or newer from the repository root.

```sh
python3 -m unittest discover -s scripts/validation
python3 scripts/validation/run.py
```

On Windows, use `python` in place of `python3`. The runner uses the Python standard library and Cargo's locked desktop profile. Cargo needs the workspace dependencies on the first build. The tests and report run without a game installation, network service or wiki download.

Open `target/validation/report/index.html` in a browser. Search a name, item ID, direction or field, then expand a case to see its observations. **Link to this case** opens that entry directly, even on a later page. To share a case from an offline report, send the HTML file and the fragment beginning at `#`, such as `#group=meal_cue&case=366%2F32`. Select a group such as `circuit` or `loot` to narrow the results. The companion `report.json` contains the same data. Both files are local build output. Running the command again replaces them.

Open `#group=item&case=278` for a diamond pickaxe. The equipment panel compares the compiled point budget with the observed break point and shows how many points remain after combining pieces with one and two points left. Use the link to jump between the item metadata and wear experiment. Search for a name, a numeric ID, or a source key such as `item.pickaxeDiamond`.

Each item gets its identifiers, stack limit, total durability and fuel value at build time from `docs/v1/reference/content.csv` or `survival/content.csv`. A durable item also needs one row in `survival/equipment.csv`. The row specifies its kind, harvest tier, speed, wear costs and armor points. A zero cost means the action does not wear that item. Special uses include firing a bow, stripping wood and lighting a fire. The simulation applies exceptions such as Creative mode, instant mining and enchantments. Adding a durable item also requires an independent reference budget in `scripts/validation/durability.py`.

The build also reads these tables from `survival/` and compiles their contents into the game, server and Studio. You can edit them without changing the inventory painter or the network handlers. Keep fields unquoted and free of commas.

| Table | What to edit | What must stay stable |
| --- | --- | --- |
| [current.csv](../survival/current.csv) | Update the display name, stack limit or furnace burn time for an original item. | Match its ID and launch name. The original content file still describes the launch set. |
| [variants.csv](../survival/variants.csv) | Pair an item and metadata value with a unique key and an optional display name. A blank slot keeps a variant out of Creative. | Append selectable stacks in slot order. Multiplayer sends the slot number. You can search for an exact key such as `cobbled_deepslate_slab`. |
| [stonecutting.csv](../survival/stonecutting.csv) | Reference two variant keys and give the output count. | Keep the choices in menu order for each input. A result must fit in one stack. |
| [formulas.csv](../survival/formulas.csv) | Set the kind, grade, ticks and amplifier. List alternate bottle codes separated by `\|`. | Each index identifies a lingering potion and a tipped arrow. Keep existing numbers and the four matching variant keys. |

For a new item, start with its row in [content.csv](../survival/content.csv). Add a [recipe](../survival/recipes.csv) or another way to obtain it, and check its inventory name, appearance, placement or use, and drops. A durable item also needs an [equipment profile](../survival/equipment.csv). The build rejects duplicate identities, missing profiles, unknown cutter keys and ambiguous bottle codes. Runtime checks still cover behavior such as whether a bow can draw and which arrow it consumes.

Open `#group=mining_state&case=1` for stone or choose **Compare break times by tool** from a state or harvest result. Switch between ticks and seconds. Each row records the first dry break, dry airborne work, grounded underwater work, both penalties together, the interval until a second dry break and the first tool wear. Tool speed and the harvest requirement come from the game. The checker independently applies them to hardness using fractions, then rounds up to whole ticks. A linked harvest sample records what actually fell.

The Rust probes also run in `cargo test --locked --profile desktop --workspace`. The Python runner checks coverage independently against live registries, checked-in [content tables](v1/reference/README.md) and explicit scenario lists. The checker verifies item and species names against their IDs, matches circuit keys to their directions and rejects duplicate fields or non-finite numbers. Missing and duplicate identities fail even when the total is unchanged. Changing commits during a run invalidates the report. A failed simulation, coverage check or reference load produces an **Incomplete run** with any available observations and a nonzero exit code. The failed run has no comparison score.

## What the validation suite exercises

| Area | Checks | Limits |
| --- | --- | --- |
| Blocks | Every serialized state, all 16 horizontal neighbor masks for selection and collision, light, picking, a held mining action and a sticky piston stroke. Each state also gets a bare hand, shears and five tiers of four tools under four conditions. | A single state in isolation cannot stand in for a whole structure. Separate tests cover doors, attachments and shared cake. |
| Digging through pickups | Pick up one item or a stream of matching items while breaking stone. Compare the finish tick with an undisturbed break, a new selection and an item variant change. | The stream reaches the hand every ten ticks on a flat, dry floor. |
| Note blocks | Tune above every saved block state, cover the instrument with glass, stone or water and reload mid-scale. Check a fresh press, held mining, two distinct power pulses and local playback during a distant burst. | Simulation checks pitch, voice, timing and delivery. Mixer and playback tests run separately. |
| Dispenser saves | Power a relay above the dispenser. Wake the device at tick 8 and save both the terrain and simulation before, on and after tick 12. Remove the case and account for all three original stacks. | Each of the 48 layouts must preserve the single released item on the ground. The fixture saves at the end of a simulation step after transient events have run. |
| Dispenser inputs | Aim at the space above a dispenser across four chunk seams with air, glass, stone or a slab in that space. Test two switches, straight and parallel dust, and two repeater orientations. Save during both pulses and change a neighbor while the input is live. | Check 24 signal levels and the exact item and time of both releases. A passing line and a reversed repeater keep their cargo. |
| Supports and attachments | Try nine floor items on 30 supports and five fixtures on all six sides of 22 blocks. Swap a solid support for a pane, save, reload and remove the pane. Aim torches at a fence above a valid floor, then remove each possible anchor. | A refused placement leaves the item in hand. Each lost support releases one pickup. These trials use a fixed target and exclude open gates and moving assemblies. |
| Plates and detector rails | Sample the edges of plates with players, animals, loose items and projectiles. Pass a riderless cart over a detector or leave one parked during a reload. | These cases check body overlap and signal timing, including a change of occupant. |
| Mechanism sounds | Check each opening and closing action, both pressure plate materials, timed release, piston travel and blocked strokes, empty and loaded dispensers and the edge of hearing range. Reload a powered fixture and check nearby listeners. | Each listener receives up to 32 recent events from an eight-tick window. Simultaneous copies of the same sound mix once at the closest distance. |
| Dust endpoints | Send a full signal and the last unit through a block in four directions. Add a side branch, reload, remove it and count every note or dispenser action. Check placement on sixteen surfaces. | The placement rule applies to new lines. Existing builds keep their supports. |
| Circuits | Test each of eight inputs against every [receiver in the circuit suite](../survival/src/validation/circuits.rs) in four horizontal directions across chunk seams. A separate probe sends a pulse through every saved state from each side. The middle cell is passive so its own device logic cannot supply the signal. A separate setup drives a dispenser and a note block across a chunk seam and checks the first and second receivers. Full-size receivers also get a direct check with and without a registered controller. Probes follow release edges, repeater delays, inverters, transmission through supports, cart contact and strokes in six directions. Mounted parts are checked after a wall falls or a piston moves the floor. Tests place complete doors and beds, aim a piston at either half, save, reload and remove the support. A second setup gives two pistons one shared destination. Each piston type gets six directional collision and aiming tests, a reload, and an upgrade from the old head state. A separate test checks the first landing when a moving platform lifts the player in the same tick. | The source and receiver cases cover direct arrangements. They do not enumerate arbitrary circuits or simultaneous update orders. |
| Cauldrons | Try each water level with bottles and buckets in Survival, Creative and Hardcore. Check the item in hand and the neighboring block after holding Use. Test rain, cover, snow, distance, dimension, rim contact and falls. Check that a burning guest changes the water level once for both visitors. | A cauldron holds three bottles. A water bucket tops up either partial water level. Pouring a powder snow bucket against a partial powder snow cauldron places the snow beside it. |
| Boats and water | Aim from three heights at seven materials over six depths in two game modes with five different items. Compare an unobstructed lane, pads and four obstacles with and without a checkpoint. | The steering replay uses straight channels over stone and soul sand. |
| Flooded switches | Replace a flooded part with a button or a loaded dispenser. Move its support, swap the supply and reload at a pending update. | The tests count drops, deliveries and the tick when water reaches the part. |
| Falling blocks | Drop each loose material near the world floor and ceiling. Test contact with feet, head, edges and corners, stepping away, and a player just outside the shaft. Reload around changes to a torch, chest, wall or piston. | Rejoining players need a clear place to stand beside or above the column. A sealed room can prevent recovery. |
| Water and lava | Cross a seam in each direction, reload before the first wave, check every arrival and remove the source. Check floor material, all nonempty arrangements of adjacent sources, cooling and flooded controls. | The lanes have a flat floor. The Nether cases use lava. |
| Tree clearance | Oak, spruce and birch saplings meet the person using bone meal, a visitor across the chunk edge and a cow. Each obstruction must preserve the soil, sapling and dose. A loose item lets the matching trunk grow. | Separate host and environment tests cover rejoining, natural growth, fruit, cactus and dry soil. |
| Fishing | Cast in four regions with open sky, glass, stone, leaves or ice. Check the saved deadline, the 22-, 30- and 34-tick bite windows on seed 79 and the next draw after a missed bite. Move cover between waits. | The float samples its own column at the start of each wait. A paired clear draw checks the speed change separately from the random draw. |
| Local weather | Check open sky, glass cover and bed entry in 367 generator and biome combinations. Check the weather timer in all dimensions and test exposed and covered fires, residual heat, cauldron water and direct hazards. Check animal shelter at body height on the damage tick before and after a reload. | Seed 79 covers 19 generators, including Warm Ocean in both modes of Reefs and Apiaries. The weather check does not cover Fields. A shared storm can allow daytime rest in a dry region. The fire fixture controls for ordinary fuel loss on the first update. |
| Shelter | Check which roof three species choose, reload and check their actual position at tick 55. Vary daylight, flooding, a missing floor and removal of a chosen roof or floor. | Two nearby options on open terrain. A dry spot under cover can still be unreachable behind a wall. |
| Following | Regroup two, three and five wolves at 128 different starting times and check for overlaps. Lead six species along a flooded lane and reload on the way to dry land. | The swim tests start in shallow water and cover an open bank, a fence, a wall and a gap. |
| Chickens in water | Check hatchlings and adults in still, flowing and falling water, at the bank and inside basins. Track heat, water and raw or cooked drops across a save. At 23,999, 24,000 and 24,001 ticks check the form, health and next egg, including on a lethal tick. | These are short, controlled contacts. A distant pen keeps its timer if its column is unloaded. |
| Farm pairs | Lead two adults through an open gate or a narrow lane. Reload on the way, aim at each parent, check the food cost and count the young. Try all 13 food and species combinations in three modes. | The spacing check uses same-species adult followers on level ground. Separate tests fill the view with drops and check what a second visitor sees. |
| Room at birth | Check the last steps toward a mate at normal speed and with Swiftness. Try a diagonal approach, a narrow lane and a save with visitors filling the pen. Check all six species for overlap with their parents, the two food charges and the timing of the reward and cooldowns. | The alternate spots are on the same surface within one block of the midpoint. A pair can wait while ready if there is no free spot. |
| Feeding aim | Try all six chick foods at five body heights, three ground levels, two postures and three game modes with and without a wall. Aim at six young faces in front of a dispenser. | The care target covers a turning head. The renderer checks the ends of the movement independently. |
| Animal care | Test all 16 dyes, shearing and regrowth. Fill buckets and bowls in Survival and Creative with belt space, bag space or a full pack. Check journal credits, pickups and sounds in two-player races. | The seeded wool counts check a fixed sequence. The mixer uses original synthesized sounds. |
| Body clearance | Each adult and 15 young or split forms, including foals, cross an open path and water in both directions. Test solid walls, fences below foot level, two ceiling heights and narrow shoulder gaps along the way. | This tests a short push from a valid position. Navigation and vertical motion have separate tests. |
| Farm yields | Compare 65,536 pairs of raw and cooked trials for each of four species and four bonus levels. Check every food count and the feather and leather counts, including trials that leave none. | The same draw must give the same quantities in either form. Each bin is checked against its expected probability with a margin of six binomial standard deviations. Impossible outcomes fail on the first occurrence. |
| Creatures | Every registered ordinary species gets a health and behavior check, including target choice, blocked sight, a reopened path, Peaceful mode and 256 seeded loot trials. The dragon has a separate encounter check. | A sample can reveal an impossible result. It cannot establish an exact probability distribution. |
| Bees | Follow the same bee from flower to nest and back. Check nectar before and after the 401st visit tick. Save mid-visit, during a downpour and with the exit blocked. At level 5, compare player and dispenser shears, then repeat after the colony fills the home again. |
| Bee homes | Match all 48 combinations of home, entrance direction and honey level against the hand, axe, Silk Touch and piston probes. Break an occupied home and follow its single stack through storage, a dimension change and a reload. |
| Glow squid | Check movement of adults and young in both directions through the same seven paths. Both fit below a one-block ceiling. The adult needs more shoulder room at the side obstacle. | Separate game tests exercise dark water, group size, a cold restart, air, growth and the glow timer. Studio checks visibility with a graphics adapter. |
| Catalog exchanges | Run a return and a replacement on each of nine Creative slots. Change the live ID, variant or count after release. Check cursor and slot on rejection and on a fresh retry. | The graphical client also exercises interrupted drags and the host runs the two-player single-item deposit race. |
| [Lush caves](farming.md#find-a-lush-cave) | Check the two terrain modes, smelt leaves, stack litter, harvest and clip a vine, and stand on a dripleaf through a reload. | A leaf retains its water and tilt timer. |
| Join a shared world | Try a different revision and a different palette size over QUIC and WebSocket, then use a matching build. | Each mismatch is rejected before join. The matching client can still use the invite. |
| [Bamboo and wooden fixtures](farming.md#grow-bamboo-and-build-a-gate) | Cross positive and negative chunk edges in a jungle. Grow bamboo, cut the stalk, strip a bundle and make a gate. Check all thirteen wood types, both hinges of a paired door, a gate alongside a wall and both halves of a waterlogged trapdoor. Reload and repeat the interaction. | Dedicated tests cover placement and loading. The report records mining, collision and piston behavior for each saved pose. |
| Quarry | Place stonework across chunk edges, turn each pillar, join walls, combine slabs and reload. Activate each blackstone button mount and step on and off a polished blackstone plate. Try the same stone as a crafting ingredient and as a stonecutter input. | The desktop tests check both the pick surface and the half-texel drop of the pressed plate. The menu includes all 17 cuts of deepslate. |
| Inventory and recipes | Every item, all distinct placements for every recipe, both crafting grids, six ways to take the result with four different capacities, full destinations, returned containers, fuels and furnace conversions. Every durable item is worn out one point at a time and repaired in all 72 ordered slot pairs, including 12 in the inventory grid. The runner independently counts arrangements, accounting for symmetry and repeated ingredients. | A wildcard ingredient uses a representative metadata value. Repair pairs have distinct damage values. They do not enumerate every possible pair of damage values. |
| Generated storage | Change the floor under sealed structure chests in nine legacy generators from Launch through Bamboo. Test both halves of a pair, removal, replacement and reload. | These fixed seeds include a corridor and overlapping sites. They check ownership once the world generator has placed a chest. |
| Cart targeting and journal | Place a cart in front of each of six devices. Check both the depositor and collector. Reload between two visitors’ withdrawals from shared storage. | The goals require their usual parents. Creating a stack in the Creative palette is separate. |
| Action audio | Repeat each serving at all 36 arrangements of replies one through eight simulation ticks apart. Verify earlier bites and sips survive cancellation, a repeated snapshot is silent and a short tap never finishes. | Longer gaps can lose a cue. Playback tests are separate from simulation. |
| Hopper | Craft the five-ingot recipe. Check five outlets, two power states and six harvesting tools. Route 150 items through each outlet over 1,200 ticks, save and reload after tick 597, and compare every delivery tick and all 321 inventory fullness levels. | Read the signal from the container. A comparator circuit still needs a separate device test. |
| Activator rail | Compare 24 combinations of route, power and water with a bare hand and five pickaxes. Craft six rails and check the remaining ingredients. Test ramps, power propagation and rider ejection. | A connected track uses the supported neighboring rails to set its slope. |
| Minecart with Hopper | Craft the cart in both orders. Follow a chest transfer for 40 ticks, pause the collector for ticks 11 through 20, withdraw an item on tick 16, save twice and account for all 40 items at every step. | The 40-tick trial uses a parked cart. Separate tests exercise moving carts and two simultaneous visitors. |
| Brewing stand | Craft all 27 combinations of the three stone bases. Swap bottles between two players and inspect all eight arrangements during mining. Read back 16 map samples across a reload. Check six empty bottle gestures and all 321 inventory fullness totals, with and without fuel charges. Check the commands for both mouse buttons, Shift-click and keys 1–9. Send touch events in Stack, Split and Quick mode on both menu versions. Use a single powder for twenty batches at each bottle count. | The native tests simulate touch input. Check the browser on a touch screen separately. The stand reports the signal a comparator would read. Use a powered hopper below the stand to keep the bottles in place until brewing ends. Older saves can finish a brew already in progress. |
| Shared stations | Cook twenty of each product, divide the output between two visitors, exit and reload. Collect through six inventory routes with four amounts of free space. Try every pair of hot inputs just before completion. A single deposit can top up a match but cannot swap a different item into the slot. For each recipe that turns one drinkable potion into another, exchange, insert, remove or restore a bottle or ingredient with one tick left. Check all 334 current conversions across a save and reload, including the charge spent by each batch. Try seven withdrawal paths with all 167 bottle forms, awarding Local Brewery to the collector only. Use each bottle at full hunger in all three modes, testing every release tick from 1 through 33 for drinks and immediate dispatch for splash and lingering bottles. | Experience uses twentieths of a point. Only whole points are paid on collection or when the furnace is removed. Legacy output earns no new credit. |
| Bed placement | Try both item IDs facing four directions in three modes with an obstructed pillow or missing floor. Retry after clearing the space. Click between the legs and then aim at the mattress. | A refused placement keeps the item. Only the mattress starts a rest. A separate check opens a crafting table under the frame. |
| Rest | Check both sides of the clear and rainy sleep windows and daytime thunder, each with the sun running or paused. Test every registered ordinary species in four conditions, early wake, lost beds and blocked exits. Two simulated clients claim beds and wait for each other across serialized frames. | The threat tests check selected positions. Wake tests cover interrupted sleep and several layouts. |
| Movement and food | Compare 26 routes including accepted and blocked jumps, eating, low hunger, walls, water currents, slow ground and forced travel. Repeat prediction and solo controls at thirteen frame rates. | Only the simulation spends food. Check input expiry, a midair rejoin, menus and riding on the host. |
| Cycle perspective (desktop F5, browser V) | Approach a wall with an open side, then two close walls. Fly to the underside of a glass ceiling while looking down slightly. | The front view tries both sides. The rear view keeps the reticle aligned with the interaction. In a tight spot the local model disappears until the camera clears it. The native tests check the line of sight and body clearance. |
| Movement | Contact with full and partial floors, fluid edges, ladders, and a bed rebound. Landing cases vary the drop height in sixteenths and test one or three movement steps per world tick. | These checks model physics and health. Separate graphical checks cover prediction and input. |
| Return after edits | Compare 17 terrain versions from Uplands through Apiaries when a chest and a low ceiling replace the original spawn. Check the nearest clear landing after a missing bed and reload. A saved throw resumes on the same visit and expires on return, leaving another player’s pending throw intact. | The fallback searches 17 × 17 columns. A world without standable ground in that area can still be unsafe. |
| Item use | Place both signs and a painting, saddle a pig and play each of the eleven records. Check refusals, repeats, available items and saved counts in all three modes. | Separate tests check opening a bed with food in hand, blocked boat launches and fishing. |
| Signs | Two editors race each row of both sign shapes, commit a different line, retry with the current text and reload. The old editor must close on replacement. | The host also tests a third player placing a new sign. Widget tests cover drafts, retry and length limits. |
| Maps | Survey, switch, travel and return across all nine dimension pairs, with equal sheet numbers and saved terrain. Check old sheet adoption and Creative use in all three dimensions. | Older unmarked sheets can only be associated with the available local atlas. |
| Travel | Exit platforms, portal clearance, overworld return points and furnace cart power across bends, inclines and checkpoint saves. | The launch surface and current generator have separate fixtures. |
| Meal sounds | For every cue in `meal_cue` and `bottle_use`, measure the first silent block in `cutoffs`. Check the native mixer queue just inside, on and beyond the boundary, including muted, late and duplicate replies. | The shared listener path fades linearly to silence at 16 blocks. Bite, sip and completion sounds are original. The probes measure scheduling and gain before speakers and system volume. |
| Meals beside storage | Face a chest cart on a raised track, then place a dispenser in front. Check cooked chicken, milk, water and five feeds. Compare **Use** with the direct meal action for all three consumables. | **Use** opens the cart without spending the item or deposits it in the nearer dispenser. The direct action bypasses both. Check both containers after loading the save and verify the held item, hunger and journal. |
| Direct meals | Release **Eat** or **Drink** one tick before completion and again at completion for each serving. Dried kelp takes 16 ticks, honey takes 40 and the other servings take 32. Check the held stack, hunger, container and journal against every state and every ordinary creature form in front of a dispenser. Include a shorn sheep, a saddled pig and an injured tame wolf. | The fixture supplies the block hit directly and checks creature targeting with an aim ray. Targets stand still while the action clock runs. |
| Eating and drinking | Release Use at each tick from the first through one tick after completion for each tested food and drink, including milk, honey and the default forms of suspicious stew and ominous bottle. Check the raised hand tick, timestamps for bites, sips and completion, the item left in the slot, and the actual hunger gain. | These probes check the shared cues and inventory. Mixer tests and graphical sessions cover the resulting audio and frames. |
| Survival | Timed conditions, brewing transitions, enchantment ranks, goal prerequisites, grazing, breeding and ownership. | Each case names a particular setup. A goal dependency check alone cannot prove an entire playthrough. |

### Additional workspace tests

Run `cargo test --locked --profile desktop --workspace --features rustcraft-native/item-studio` for the following checks alongside the report probes. These tests include save, network and rendering cases that have no separate row in the HTML report.

- **Reefs.** [Terrain tests](../voxel/tests/reefs.rs) visit four seeds with structures on and off. [Survival tests](../survival/src/environment/reef_tests.rs) cover support, water, drying across reloads and Silk Touch drops. [Multiplayer tests](../multiplayer/src/realm/coral_tests.rs) compare all 130 states on older terrain and check admission to new worlds. Use [Studio](item-studio.md#test-a-terrain-pack) to inspect the 30 stacks and their placed forms in both looks.
- **Fishing and water.** [Fishing tests](../multiplayer/src/realm/fishing_tests.rs) check switching rods, dropping a rod and selecting an empty slot with a second angler present. Compare [Luck rewards](../survival/src/life/splash/luck.rs) for the same draw. Without Luck, the open pool yields a pufferfish. With Luck, both the open and obstructed pools yield ten ink sacs. [Furnace tests](../survival/tests/rod_fuel.rs) exercise every valid wear value. [Irrigation tests](../survival/tests/irrigation.rs) distinguish a floating stack, a falling block and a drop carried onto dry ground.
- **Planting and placement.** [Wheat tests](../survival/tests/wheat.rs) check the light threshold and bone meal on supported, unripe plants. [Sign tests](../survival/tests/inscriptions/placement.rs) keep legacy block stacks `63:0` and `68:0` usable as fuel while refusing placement. Ordinary signs still need a valid support.
- **Storage.** [Cargo tests](../survival/src/life/cargo.rs) reload full dispensers and chest carts, then inject one extra stack into each save and require rejection. [Host tests](../multiplayer/src/realm/storage_tests.rs) distinguish unsupported cargo in the targeted dispenser from cargo stored next door.

## Replay the registered servings in Chromium

First run the simulation above and [build the browser client](delivery.md#check-a-release-locally) from the same checkout. Install the site dependencies and Playwright Chromium as in that guide. From `site`, run the optional sweep with a fresh report.

```sh
RUSTCRAFT_SERVINGS_REPORT=../target/validation/report/report.json npm run test:browser -- --grep @servings
```

In PowerShell, use the following commands in `site`.

```powershell
$env:RUSTCRAFT_SERVINGS_REPORT = "../target/validation/report/report.json"
try {
    npm run test:browser -- --grep @servings
} finally {
    Remove-Item Env:RUSTCRAFT_SERVINGS_REPORT
}
```

To check only cooked chicken, change the filter to `--grep '@servings .* 366:0$'`. The 1.5.3 report defines 97 servings, including milk, honey and drinkable potions. It uses only the default variants of suspicious stew and ominous bottle. The replay generates one keyboard trial and one emulated touch trial for each serving, for 194 trials in total. Each trial starts with a fresh browser profile and a Survival world. The test places a dispenser, cancels a serving after the first audible cue, saves and reloads, then finishes the serving while aiming at the dispenser. In 192 trials, a final ordinary Use must move a stone from the hotbar into the dispenser. The two chorus fruit trials skip this step because the fruit can teleport the player. They check that the stone stays in the hotbar and the dispenser remains empty.

The replay cross-checks the simulation's serving list, saved stack shape and cue schedule. Each numeric key in `serving_stack` maps to the exact stack used for the trial. Check that the material, aquatic and alchemy tags survive cancellation and reload. It checks the action label, the order and nonzero signal of the audio buffers, the saved inventory, hunger, use count and returned container. Use the simulation for exact tick boundaries. Chromium may paint several game ticks in one frame. These tests use emulated controls and Web Audio buffers and cannot detect a muted speaker or a physical touchscreen fault.

## Replay feeding and breeding in Chromium

With the same setup, change the filter to `--grep @families`. The 48 trials include 38 breeding checks across mouse and touch. Each input method covers 13 farm animal and feed combinations and tests six meats for owned wolves. Each breeding check tries to feed the first adult twice before aiming at the second one. Both mouse and touch must leave the hungry player's food bar unchanged. The save and reload must preserve a single youngster, the parents' cooldowns and any inherited ownership.

The remaining ten trials use cooked chicken while facing a wolf. Use must respect ownership and sitting, heal an injured pet first and advance a pup's growth. The dedicated **F** or touch **Eat** action must feed the player. To run both sweeps, use `--grep '@servings|@families'`.

## Compare local references

A local SQLite graph and a separate file of manually reviewed expectations are optional. Keep them, their source material and generated reports outside version control. The public tests use synthetic fixtures. To generate the comparison without a review file, omit `--reviews`.

```sh
python3 scripts/validation/run.py --graph /path/to/graph.sqlite --reviews /path/to/reviews.json
```

The report shows the tested Git revision and flags a graph indexed from a different commit. The graph is opened read-only. Source links open a revision in a new tab only when selected. No comparison fetches a page.

**All cases** counts completed simulation records. **Matches**, **Different**, **Unknown** and **Stale reviews** count individual measurements. A case can have several measurements and appear under several filters. Select **Different** and then a field to see just the differences for that property. The field list counts checks after applying the other filters. Expand a result to see the full simulation alongside the selected measurements. A comparison can describe one property shared by many variants. **Simulation only** counts cases without an external check, including original RustCraft mechanics.

- **Page property** compares a linked material, item or creature form. An explicit state or subtype mapping takes precedence over its parent. Missing or ambiguous values stay unknown. The wear probe counts the point that breaks an item. The Java durability check compares both the compiled budget and measured break point against independent material and equipment values, even when no reference database is supplied. A known stone sword infobox conflict remains visible in the report.
- **Breaking time** uses an unmodified Java time column with a known tool family. Seconds must convert to whole 20 Hz ticks.
- **Recipe diagram** checks a unique quantity in an acquisition table. The runner accepts Java and unmarked rows, excludes historical examples and other editions, preserves internal gaps and treats mirroring explicitly. A different layout rule can appear separately. An article shared by several colors only supports a family-level comparison.
- **Reviewed section** compares a field against an independently recorded expectation at one revision and section. A missing section or changed revision makes the review stale. A current review can fill an unknown for the same group, case, field and observed value. For recipe quantities the field is `output.count`. An automatic measurement with a known expectation stays visible, even when the historical and current rules conflict.

The [project reference](v1/README.md) describes the launch era. Current article tables can describe later rules. Check the revision and scope before treating a difference as a bug. One historical trial and one current trial can legitimately disagree. With `--strict`, differences and stale reviews return a failing status **after** writing the comparison. Unknown values and simulation-only cases remain visible and never count as matches.

### Graph and review format

The reader uses `node`, `edge`, `property`, `section`, `alias` and `meta` tables. See [the reader](../scripts/validation/reference.py) and its [synthetic SQLite tests](../scripts/validation/test_validation.py) for exact lookups. A `related_page` edge maps a key such as `item:9`, `variant:9:1`, `state:TileEast` or `entity:7` to a single page. Diagram records need a station, input and output alternatives, layout, acquisition section and edition scope. An older graph without scope information cannot support a recipe match.

Each element of the optional JSON array identifies one observation by group, case and dotted field path. For example, this synthetic fixture checks an output count.

```json
[
  {
    "group": "craft",
    "case": "8",
    "field": "output.count",
    "expected": 3,
    "page": "wiki:Tile",
    "anchor": "Making",
    "revision": 7,
    "scope": "A single batch using an unmodified tile."
  }
]
```

For a documented numerical range, replace `"expected": 3` with `"interval": [1, 5]`. Both endpoints count. Use this to check one observed quantity such as an experience reward. One observation in the interval cannot establish how often a quantity occurs. A list under `expected` still requires the same list in the same order.

For a fact in an article’s opening summary or infobox use `"anchor": ""`. This requires an actual lead section with nonempty text at the pinned revision. Omitting the anchor is an error.

Read the source before choosing an expectation. Deriving it from the observed result makes the comparison circular. The runner rejects duplicate reviews, absent observations and null expectations. A stale review needs a fresh reading of the source.

## Replay the shared workshop

The restored workshop test compares solo, WebSocket and native observations, including the pulse along a redstone wire. Follow the [browser build instructions](delivery.md#check-a-release-locally) to compile the WebAssembly client and server, refresh the site assets and install Playwright Chromium. Playwright initializes its own [local traffic table](../site/TRAFFIC.md) when it starts Wrangler. Then run the hosted browser check from the repository root.

```sh
RUSTCRAFT_WORKSHOP_BROWSER=1 cargo test --locked --profile desktop -p rustcraft-net --lib recovered_workshop
```

For [load testing](v1/simulation-stress.md) use `scripts/stress-server.ps1`. For world upgrades use [the upgrade check](../scripts/check-world-upgrade.mjs) with the old server and matching client, the candidate server and matching client, and the source version family from `1.1` through `1.4`. It creates a temporary world, tests restoration and a restart, then checks the untouched original with its old client.
