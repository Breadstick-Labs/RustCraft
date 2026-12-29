# Rendering, HUD and input

Run commands from the repository root. For a wrong or missing action, trace the input through a simulation tick. For a correct saved result with the wrong appearance, start at the view or HUD.

## Follow one frame

1. [Desktop startup](../../native/src/main.rs) and [browser startup](../../native/src/web.rs) both reach [`Desktop`](../../native/src/game_app.rs). In `raw_input_hook`, inspect controller events, desktop play keys and browser touch conversion. In `update`, check focus, menu transitions and network updates before `play`. The UI owns events delivered with a resume or online station close.
2. [`play`](../../native/src/game_app/play.rs) resolves bindings, inventory shortcuts and look movement. For normal play, [`PlayInput::sample_actions`](../../native/src/game_app/input.rs) produces a `FrameInput` for [`advance_private`](../../native/src/game_app/embedded.rs) or [`send_network_input`](../../native/src/game_app/network.rs).
3. [`backdrop`](../../native/src/game_app/view.rs) prepares the scene and submits a `Landscape` callback. [`TerrainGpu`](../../native/src/renderer.rs) holds resources across frames. Check `upload_actors` and `ActorFrame` for missing peers, entities and animation inputs.
4. Trace overlays through [HUD](../../native/src/game_app/hud.rs), [inventory](../../native/src/survival_ui/inventory.rs) and [belt](../../native/src/survival_ui/belt.rs). The belt scales independently from the inventory grid. Shared widget colors live in [theme](../../native/src/game_app/theme.rs). [Station layouts](../../native/src/survival_ui/classic.rs) use a 176-pixel sheet and 18-pixel cells. Use the same rectangle for drawing, interaction and drag targets. Check [rendered journeys](../../native/src/survival_ui/inventory/journeys.rs) and the browser coordinates in [game.spec.js](../../site/tests/game.spec.js) together.

## Check both hands

The personal pack accepts any valid stack in the offhand. [Use dispatch](../../survival/src/life.rs) tries the target and main hand before the other stack. A shield takes priority over a sword guard. Attack and mining stay on the hotbar. Both clients and the host use [the same targeting stack and visible equipment](../../survival/src/life/offhand.rs). Keep count, wear and private storage references out of the public hand view.

[Hand selection](../../survival/src/life/offhand.rs) leaves inventory slots in place during Use. Read and mutate the acting stack through `held` and `held_mut`. Use `stack_in` for a stored action that outlives the press. The rebindable **Swap hands** action (X) cancels held actions and exchanges the complete stacks. F still eats or drinks directly.

[First-person equipment](../../native/src/held.rs) lowers each wrist independently. Drawing a bow or crossbow hides the opposite item. A charged main-hand crossbow hides the idle offhand until it starts another action.

Run `cargo test --locked -p rustcraft-survival -p rustcraft-net -p rustcraft-native --lib --bin rustcraft-native -- offhand world_resolves_pvp creative_drag_requires`. Check a torch with a pickaxe, a shield with a sword, and a serving interrupted by changing slots.

## Diagnose input regressions

A quick press and release can both arrive before a 20 Hz survival tick. Preserve the priority in `next_command`. Drain inventory clicks first, then one-shot commands, then queued use edges. Check `suspend` and `cancel_use` when a gesture survives focus loss, pause or a slot switch.

For example, test switching slots and using the new item in one frame. Also test pressing Use, switching slots before the next tick and releasing. The pending action for the old slot must clear.

| Symptom | First code to inspect |
| --- | --- |
| Pointer lock or wheel changes after opening a panel | [Browser events](../../native/src/web/platform.js), `capture` and `inventory_key` in `play.rs` |
| Touch hold acts twice or misses release | [Touch event collection](../../native/src/web/touch.js), [Rust translation](../../native/src/web/touch.rs) and `PlayInput::touch_meal` |
| Controller selects a menu item while moving | [Controller mapping](../../native/src/game_app/gamepad.rs) and [UI focus](../../native/src/game_app/pad_ui.rs) |

## Diagnose drawing regressions

- **Terrain stops arriving in the browser.** Trace [job ownership](../../native/src/web/workers.rs), [transfers](../../native/src/streaming/packet.rs) and [Worker startup](../../native/src/web/terrain.js). Check a fresh release build with [terrain.spec.js](../../site/tests/terrain.spec.js) in the GPU queue. The original tickets must still guard publication after a fallback.
- **A tunnel opens onto a missing view.** Check [enclosure invalidation](../../native/src/streaming/enclosure.rs) and [column drawing](../../native/src/renderer/columns.rs). An opening or an uncertain result must restore the full frustum on the next draw. Visibility never gates world data.
- **A seam appears after an edit.** Follow [edit invalidation](../../native/src/streaming/edits.rs), [shared boundary groups](../../native/src/streaming/seams.rs), [mesh tickets](../../native/src/streaming.rs) and [`Scene::prepare`](../../native/src/scene.rs). Lighting uses all eight neighbors. Test a tall network patch, overlapping corners with an unrelated edit and another edit while meshes are pending. All sides of a shared boundary must publish together when they fit the eight-upload budget. Move the camera so only completed columns remain in view. Those columns must publish on the next frame even if no new mesh arrives.
- **A face flips, changes color or wraps in height.** Trace [`ColumnVertex`](../../native/src/terrain.rs) through [quad packing](../../native/src/terrain/quad.rs), [pipeline layouts](../../native/src/renderer/pipeline.rs) and [shader decoding](../../native/src/voxel.wgsl). Check the high height bit, corner shading and translucent draw order.
- **The world looks soft or the HUD shifts.** [World resolution](../../native/src/resolution.rs) can reduce the world texture to 50% or 75%. Check the [Auto controller](../../native/src/resolution/auto.rs) when the player opts into adaptation. Pause uses a temporary one-third surface. Text and controls still draw at framebuffer resolution. Check GUI scale separately.

## Choose a focused check

Use the pinned Rust toolchain and Node.js 24. Pick a test below and confirm that the filter ran a test.

```sh
cargo test --locked --profile desktop -p rustcraft-native hotbar_change_uses_the_new_item
cargo test --locked --profile desktop -p rustcraft-native a_corner_edit_replaces_the_visible_seam
cargo test --locked --profile desktop -p rustcraft-native packed_faces_keep_both_height_orders
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native item_art::
node --test scripts/gameqa/client.test.mjs
```

For a missing or discolored inventory face, compare the same pose in Classic and a custom pack. Follow the [projected parts](../../native/src/item_art.rs) to the [shared material palette](../../native/src/item_art/atlas.rs). Each face uses its source tile, tint and fallback color. A change to any of these can require a distinct slot. Keep all parts drawn in one mesh on the same page. An atlas address is local to the renderer and can change when the catalog grows.

The Node fixtures exercise the [pixel checks](../../scripts/gameqa/client.mjs) without a GPU. For an intentional layout change, update the region checks and add negative fixtures for missing, stale or duplicate indicators.

For an opt-in browser reproduction, complete [integration setup](../../scripts/gameqa/README.md#prepare-the-checkout) and coordinate with active testers. The runner queues itself. Factory testers append `--queue RUN CARD OWNER` with assigned IDs.

```sh
node scripts/gameqa/gpu.mjs status
python3 scripts/gameqa/integration.py --only client
```

This exercises seed 64 at 1280×720 and 1× density. Expect the selected slot to move from 1 to 5, survive inventory open and close and reload, then move to 6 by wheel and save again. A correct `data-screen` alone cannot establish visible output.

For missing coverage, add a focused [browser scenario](../../site/tests/game.spec.js). Use [Studio](studio.md) to isolate a pose. Before gameplay handoff, run `python3 scripts/gameqa/integration.py` once on the combined revision. Report the verdict and any gaps. Keep existing checks and reserve manual review for uncovered behavior.
