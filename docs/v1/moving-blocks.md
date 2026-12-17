# Moving blocks and inventory checks

[Source keys and direct links](../roadmap/citations.md)

RustCraft advances the game world at 20 ticks per second. The numbers below are tuning targets for an active, lightly loaded area. Save the simulation tick with a checkpoint so a clock change or reload cannot skip a delay. A busy area can defer work. Keep those measurements separate from frame rate and browser refresh rate.

## Fluids

Measure a new source over a clear shaft and on a level floor. The lookup references were the [fluid behavior history · `wiki:Fluid`](../roadmap/citations.md), [water · `wiki:Water_source`](../roadmap/citations.md) and [lava · `wiki:Lava`](../roadmap/citations.md). They describe multiple game versions. These are RustCraft’s chosen delays.

| Liquid | Delay per cell | Maximum horizontal reach on the floor |
| --- | ---: | ---: |
| Water | 5 ticks, or 0.25 s | 7 cells |
| Lava in the Overworld or End | 30 ticks, or 1.5 s | 3 cells |
| Lava in the Nether | 10 ticks, or 0.5 s | 7 cells |

The [scheduled updates](../../survival/src/environment.rs) keep the first deadline for a pending cell. Each step checks the live source again. Read all the due cells before writing changes so a left-to-right scan cannot fill a whole row at once. A floating source spills downward first. When the cell below fills, the source’s side outlets get their own delay. The stream spreads again on reaching a floor.

## Loose blocks

Remove the support under sand, gravel and sand. Each newly unsupported layer waits two ticks before leaving the terrain. A moving block gains 0.04 blocks per tick of downward speed, advances, then keeps 98% of that speed for the next tick. The motion follows the [falling block · `wiki:Falling_block`](../roadmap/citations.md) and [entity motion · `wiki:Entities`](../roadmap/citations.md) references. Watch the growing gaps. Replacing support during the delay should cancel the fall.

The [simulation](../../survival/src/environment/motion.rs) stores one moving record per detached block. It checks every cell crossed, lands the lower blocks first and pauses far from players. A torch breaks the falling block into a pickup. A checkpoint partway down must leave three recoverable materials. The client interpolates the last fraction of movement each frame.

## Inventory and block interactions

In Survival, mine the second log of a tree and walk up to the remaining stump. A loose item can enter your pack from chest height after half a second. Press **Q** or tap **Drop** to throw one item toward a friend. A thrown item has a two-second pickup delay for everyone. Walk out of reach before the delay expires to leave it behind. If the receiving pack has room for only part of the stack, the rest stays in the world. Both timings use the [item pickup reference · `wiki:Item_%28entity%29`](../roadmap/citations.md).

Check the [ground-item route](../../survival/tests/ground_items.rs) with a wall in front of the player, a half slab under a pickup and a save made while an item is airborne. The host tracks the motion and pickup delay across saves. A client draws between successive positions, including the last step down to the ground.

Use the [Creative playthrough](creative-visuals.md) to check grips and the `motion` smoke scene to see a waterfall, moving column and primed game block together. The [Java 1.2.5 launcher entry · `launcher:20471062706/125`](../roadmap/citations.md) records the distinct interactions for breaking and using the TNT block, plus furnace transfers and picking a block. In RustCraft the **Use** action with Flint and Steel starts the countdown. Plain Flint stays a crafting ingredient. The host sends nearby players a short history of visual and sound events so a delayed update can still present the result.

Run these checks from the repository root.

```sh
cargo test --locked --profile desktop -p rustcraft-survival --test block_matrix --test world_motion --test inventory_gestures --test ground_items -- --nocapture
cargo test --locked --profile desktop -p rustcraft-net --lib creative_use_reaches
cargo test --locked --profile desktop -p rustcraft-native held::
```

[Block coverage](../../survival/tests/block_matrix.rs) uses the registry for save/load and pick checks, including states without an inventory form. It separately drives every building stack through Creative selection, placement, picking and breaking. In Survival, an obstructed placement must preserve the last item and a successful one must consume it. Separate checks cover seeds, signs and filled buckets.

The 1.1.1 run covered 243 saved states and 122 standard building stacks among 265 Creative entries. The counts come from the registry at test time. The rest of the palette includes tools, ingredients and items with special placement rules.

These checks exercise common actions. Workstation recipes and specialized behaviors need their own tests. See the [browser suite](../../site/tests/game.spec.js) for a Creative countdown through a reload, the [inventory tests](../../survival/tests/inventory_gestures.rs) for full and invalid destinations, and the [stress suite](simulation-stress.md) for shared worlds under load.
