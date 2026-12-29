# Moving blocks and inventory checks

RustCraft advances the game world at 20 ticks per second. The numbers below are tuning targets for an active, lightly loaded area. Save the simulation tick with a checkpoint so a clock change or reload cannot skip a delay. A busy area can defer work. Keep those measurements separate from frame rate and browser refresh rate.

## Fluids

Measure a new source over a clear shaft and on a level floor. These are RustCraft’s chosen delays.

| Liquid | Delay per cell | Maximum horizontal reach on the floor |
| --- | ---: | ---: |
| Water | 5 ticks, or 0.25 s | 7 cells |
| Lava in the Overworld or End | 30 ticks, or 1.5 s | 3 cells |
| Lava in the Nether | 10 ticks, or 0.5 s | 7 cells |

The [scheduled updates](../../survival/src/environment.rs) keep the first deadline for a pending cell. Each step checks the live source again. Read all the due cells before writing changes so a left-to-right scan cannot fill a whole row at once. A floating source spills downward first. When the cell below fills, the source’s side outlets get their own delay. The stream spreads again on reaching a floor.

## Loose blocks

Remove the support under sand, gravel and sand. Each newly unsupported layer waits two ticks before leaving the terrain. A moving block gains 0.04 blocks per tick of downward speed, advances, then keeps 98% of that speed for the next tick. Watch the growing gaps. Replacing support during the delay should cancel the fall.

The [simulation](../../survival/src/environment/motion.rs) stores one moving record per detached block. It checks every cell crossed, lands the lower blocks first and pauses far from players. A torch breaks the falling block into a pickup. A checkpoint partway down must leave three recoverable materials. The client interpolates the last fraction of movement each frame.

## Inventory and block interactions

In Survival, mine the second log of a tree and walk up to the remaining stump. A loose item can enter your pack from chest height after half a second. Press **Q** or tap **Drop** to throw one item toward a friend. A thrown item has a two-second pickup delay for everyone. Walk out of reach before the delay expires to leave it behind. If the receiving pack has room for only part of the stack, the rest stays in the world.

Check the [ground-item route](../../survival/tests/ground_items.rs) with a wall in front of the player, a half slab under a pickup and a save made while an item is airborne. The host tracks the motion and pickup delay across saves. A client draws between successive positions, including the last step down to the ground.

Use the [Creative playthrough](creative-visuals.md) to check grips and the `motion` smoke scene to see a waterfall, moving column and primed game block together. In RustCraft the **Use** action with Flint and Steel starts the countdown. Plain Flint stays a crafting ingredient. The host sends nearby players a short history of visual and sound events so a delayed update can still present the result.

Run these checks from the repository root.

```sh
cargo test --locked --profile desktop -p rustcraft-survival --test block_matrix --test world_motion --test inventory_gestures --test ground_items -- --nocapture
cargo test --locked --profile desktop -p rustcraft-net --lib creative_use_reaches
cargo test --locked --profile desktop -p rustcraft-native held::
```

[Block coverage](../../survival/tests/block_matrix.rs) uses the registry for save/load and pick checks, including states without an inventory form. It separately drives every building stack through Creative selection, placement, picking and breaking. In Survival, an obstructed placement must preserve the last item and a successful one must consume it. Separate checks cover seeds, signs and filled buckets.

The 1.1.1 run covered 243 saved states and 122 standard building stacks among 265 Creative entries. The counts come from the registry at test time. The rest of the palette includes tools, ingredients and items with special placement rules.

These checks exercise common actions. Workstation recipes and specialized behaviors need their own tests. See the [browser suite](../../site/tests/game.spec.js) for a Creative countdown through a reload, the [inventory tests](../../survival/tests/inventory_gestures.rs) for full and invalid destinations, and the [stress suite](simulation-stress.md) for shared worlds under load.

## Water and lava in 1.6.0

An empty bucket can reach a source through a current or waterfall. A wall still stops the ray. The crosshair and the host use the same target. A full-looking fall is still a stream. A bottle or boat continues to target the visible surface.

Two neighboring sources can refill a supported cell, even under a waterfall. This is enabled for water and disabled for lava by default. On a dedicated server, use `--water-source-conversion false` or `--lava-source-conversion true` to change either rule. The corresponding environment variables are `RUSTCRAFT_WATER_SOURCE_CONVERSION` and `RUSTCRAFT_LAVA_SOURCE_CONVERSION`. Each setting is saved with the world. Changing it affects subsequent updates and leaves existing sources intact.

Lava destroys ordinary dropped items. Netherite equipment, including spears, and fire-resistant materials float. If you want to retrieve a drop, check whether it survived before draining the pool. A shallow flow only burns a body that touches the liquid. The camera follows the surface and gains underwater visibility over 30 seconds, with most of the improvement in the first five seconds.

### Implementation and comparison

The reference is [Horizon at cf84c3b](https://github.com/horizon-rust/horizon/tree/cf84c3b02eadb85192d12885216e9a70aab54a55). The comparison used its source code. No Java client or Horizon binary is needed to run the RustCraft tests.

| Reference behavior | RustCraft check |
| --- | --- |
| [Levels, sources and falls](https://github.com/horizon-rust/horizon/blob/cf84c3b02eadb85192d12885216e9a70aab54a55/crates/horizon-world/src/fluid.rs) | [Level and timing checks](../../survival/tests/world_motion.rs) and [replicated depth](../../multiplayer/src/realm/fluid_tests.rs) |
| [Renewal before falling, slope search, three adjacent sources and cooling](https://github.com/horizon-rust/horizon/blob/cf84c3b02eadb85192d12885216e9a70aab54a55/crates/horizon-world/src/level/fluids.rs) | [Channels, spring targeting and repeated generation](../../survival/tests/fluid_parity.rs) and [natural springs](../../survival/src/life/validation/liquids.rs) |
| [Item contact after movement](https://github.com/horizon-rust/horizon/blob/cf84c3b02eadb85192d12885216e9a70aab54a55/crates/horizon-client/src/entities/item_environment.rs) | [Drain and recover after a checkpoint](../../survival/tests/ground_items.rs) |
| [Underwater adaptation](https://github.com/horizon-rust/horizon/blob/cf84c3b02eadb85192d12885216e9a70aab54a55/crates/horizon-client-render/src/fog.rs) | [Viewer clock](../../native/src/game_app/view.rs) and [shared surface](../../voxel/src/water.rs) |

Runtime and saved lava states follow the same distance convention as water. Level zero is a source, 1–7 are decreasing depths and 8 is a fall. The seven appended states preserve the historical registry prefix. On the first environment tick in each dimension, matching legacy lava edits take their depth from the saved flow map. This does not generate terrain or restart pending updates. Use matching 1.6.0 builds on all peers because earlier builds cannot decode the new states.

RustCraft keeps its bounded batches, deterministic delays, one-health ordinary drops and quantized surface mesh. It uses a shared triangle surface for body contact and camera immersion. Horizon separates the physical height from its weighted mesh interpolation. RustCraft's underwater fog uses the adaptation curve with its own lighting and render distance. The checks above do not establish pixel, audio or exact tick parity across the two engines.
