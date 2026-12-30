# Local game QA

While developing, use the smallest deterministic check that exercises the change. Add or update an automated scenario for any uncovered behavior. Before handoff, run the [local integration suite](#run-game-integration-before-handoff) once per combined gameplay change or branch. Keep all [required validation](../../CONTRIBUTING.md#submit-a-pull-request) and CI checks.

Run commands from the repository root. Keep evidence local under `target/gameqa/` and choose fresh output names for every run.

## Check gameplay without a client

Use Python 3.10 or newer, Git and the [pinned Rust toolchain and platform dependencies](../../README.md#development). Cargo builds the survival tests on first use. These checks run on the CPU.

| Affected behavior | Command |
| --- | --- |
| Item IDs, stacking, crafting, smelting, fuel, saved state IDs, shapes and lighting | `python3 scripts/gameqa/qa.py check catalog` |
| Hunger, saturation, meal effects, timing, cancellation and starvation | `python3 scripts/gameqa/qa.py check food` |
| Species health, sight, loot, replay, breeding and husbandry | `python3 scripts/gameqa/qa.py check mobs` |

The catalog check matches the live registry to checked-in content and verifies the released 1.5.2 state ID order. Food and mob checks cover bounded scenarios. For broad simulation changes, explicitly run the heavier survival validation suite with `python3 scripts/gameqa/qa.py check full`.

### Compare behavior across revisions

Run the first command on a known good revision and the second after the change. Keep the checkout stable during each run. The source record includes the commit and a dirty flag. Use clean revisions for reproducible evidence.

```sh
python3 scripts/gameqa/qa.py check food --save target/gameqa/food-base.json
python3 scripts/gameqa/qa.py check food --baseline target/gameqa/food-base.json --report target/gameqa/food-diff.json
```

`--save NEW_JSON` writes a checksummed snapshot of all cases after a successful check. `--baseline FILE` verifies that snapshot and reruns the same profile against the current code. These options are mutually exclusive. Both `check` and `studio` accept `--report NEW_JSON` for a detailed verdict. Only a saved snapshot can serve as a gameplay baseline. Comparisons list game versions separately so a version bump alone passes.

## Run game integration before handoff

This deliberately expensive local suite validates the catalog, runs Rust gameplay journeys and builds a fresh WebAssembly client for automated WebGPU tests. Skip per-edit runs and keep the suite out of CI. The separate `qa.py check full` runs the survival simulation suite only.

### Prepare the checkout

Use Python 3.10+, Git, the pinned Rust toolchain, Node.js 24 and a local WebGPU environment with loopback access. Install the Wasm target, site dependencies and Playwright Chromium. On macOS the tests use the `chromium` channel and require full Chromium. A headless shell alone is insufficient.

The runner looks for `wasm-bindgen` in `${CARGO_TARGET_DIR:-target}/tools/bin` first, then on `PATH`. Skip the CLI install if the first binary it finds is version 0.2.130.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --root "${CARGO_TARGET_DIR:-target}/tools" --version '=0.2.130' wasm-bindgen-cli
npm ci --prefix site
(cd site && npx --no-install playwright install chromium)
```

Check with active testers about runs outside the [shared GPU queue](../../CONTRIBUTING.md#check-game-changes) and wait for release. From a stable checkout, run the suite directly.

```sh
node scripts/gameqa/gpu.mjs status
python3 scripts/gameqa/integration.py
```

Factory testers append `--queue RUN CARD OWNER` with their assigned IDs. The runner builds on the CPU, serves the new client on loopback and queues only the GPU phases. It reuses an existing outer reservation. Avoid wrapping it in another queue command.

### Read the verdict and reproduce failures

Exit 0 with `ok: true` means every selected check passed. On failure, use the error and the reported `target/gameqa/integration-*/report.json` path. The same directory holds local command output and logs. Fix setup errors before retrying. For a failed assertion, rerun the case or group with `python3 scripts/gameqa/integration.py --only NAME`.

| `--only` name | Automated checks |
| --- | --- |
| `catalog` | Live item, recipe, fuel and state registry |
| `world` | Seeded Rust journeys with checkpoints. Farm potatoes, breed cattle, cure poison, regrow wild berries, craft pies, eat the last cake slice and drink honey with a full pack, test stew against golden apple effects, automate cooking, recapture a fish, sprint during recovery, swap worn rods and reject malformed ones, reel in salmon, grow gourds with a copper hoe and reload a completed trial before its meal drops. Sell rotten flesh after the cleric runs out of redstone. Check Fortune III harvests, bamboo and berry planting surfaces, and the fuel cost of smoking a potato with bowls or a wooden hoe. |
| `client` | Seed 64 in Chromium. Check terrain, hotbar and inventory pixels. Open the journal with L and from Pause. Check the pack and log icons, turn on Paths, then hide the completed pack and check that the log moves to the root. Verify the selected slot through save, reload, wheel input and a second save. At 320×240 finish a bottle and check that the first drink stays quiet. Open the pack and verify its banner, both omen timers, absorption hearts, the next Drink hint and exactly one saved use. |
| `achievements` | Mute achievement chat, grant a challenge and restore chat. Move a diamond between slots to earn its revoked goal. Check the single announcement and saved XP. |
| `craft`, `hopper`, `retry` | Drag crafting, hopper transfer or recovery after a failed save |
| `meal`, `cancel`, `farm`, `flock` | Eating during starvation, interrupted eating, crop growth or breeding chickens |
| `recipes`, `furnace` | Search twice at the same caret or start a cooking batch |
| `touch`, `dispenser`, `trigger` | Cancel a touch, eat beside a dispenser or release a controller trigger |
| `handoff`, `compost`, `sneak` | Switch from Use to Eat within a frame or touch Use and Sneak in either order over a composter |
| `berries`, `honey`, `milk` | Repeated servings, cancelled drink and container returns |
| `ledge`, `wall` | Refusing an unsupported bed or placing a crafted wall across restarts |

For example, `python3 scripts/gameqa/integration.py --only farm` runs one browser case. Use `--only world` for the Rust tests. A focused pass covers only the selected work. Rerun the suite on the corrected combined revision before handoff.

To check achievement timing, `--only world` includes [both routes from an empty pack to a diamond](journal/opening.rs). One player collects the first log before opening the pack. The other opens the pack first. Both runs check the journal on every tick, including saves just before pickups, during smelting and with recipe results on the cursor. The other [journal journeys](journal.rs) cover simultaneous pickups, habitat visits, falls, levitation, hunting and breeding.

### Extend coverage

These checks sample specific Survival paths and rendered desktop and compact touch layouts. They do not establish multiplayer, other display layouts or artistic intent. A green run needs no manual playthrough or image review. Reserve human input for intentional design choices.

- In [journeys.rs](journeys.rs), drive real commands through `Game` ticks. Assert exact outcomes before and after a checkpoint and register the test name in `JOURNEYS` in [integration.py](integration.py).
- For browser input or rendering, extend `exercise` and `checkFrame` in [client.mjs](client.mjs). Assert visible results and saved state where relevant. Update `check_client` for new observations and add a failing fixture in [client.test.mjs](client.test.mjs) or [test_integration.py](test_integration.py). To include an existing [Playwright scenario](../../site/tests/game.spec.js), map a short key to its exact title in `BROWSER`.

## Compare Studio renders

For existing captures, skip straight to the comparison commands below. Both comparisons run offline. The GPU queue and frame tool need Node.js 24. For frames, install Sharp with `npm ci --prefix site`. The catalog comparison uses Python's standard library.

For new captures, build [Studio](../../docs/item-studio.md) in both trusted checkouts with separate target directories.

```sh
cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
```

Use the same machine, GPU, driver, backend and look for both sides. Record both revisions and the render environment. Frame manifests record the platform, architecture and backend override only.

Check with active testers about work outside the [shared GPU queue](../../CONTRIBUTING.md#check-game-changes) and wait for release. Queue each capture or export once. The examples use a sibling baseline checkout and standalone IDs. Factory workers use the assigned run, card and owner IDs.

```sh
before=../rustcraft-base/target/desktop/rustcraft-studio
after=target/desktop/rustcraft-studio
gpu=scripts/gameqa/gpu.mjs
node "$gpu" status
```

### Fixed item, block and actor poses

```sh
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$before" --out target/gameqa/frames-base
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$after" --out target/gameqa/frames-new
node scripts/gameqa/frames.mjs compare --baseline target/gameqa/frames-base --candidate target/gameqa/frames-new --out target/gameqa/frame-diff
```

By default the frame tool captures three poses in Classic. The `item`, `block` and `actor` presets show an apple meal, a block underside and a walking young sheep. Narrow both captures with matching options such as `--case actor` or `--case 'mob:Wolf iso'`. Repeat `--case` for up to 32 distinct poses.

Each successful capture saves `frames.json` and PNGs. Comparison requires exact decoded RGBA equality. For changed frames, `report.json` gives the changed pixel count, maximum channel delta and zero-based bounds. White pixels in `diff-*.png` mark the changes.

### Catalog exports

For wider item and block changes, compare two separate Studio export folders.

```sh
node "$gpu" run standalone studio my-agent -- "$before" --look classic export target/gameqa/studio-base
node "$gpu" run standalone studio my-agent -- "$after" --look classic export target/gameqa/studio-new
python3 scripts/gameqa/qa.py studio target/gameqa/studio-base target/gameqa/studio-new
```

The comparison checks compatible coverage, look, adapter and backend. It reports atlas and pane fingerprint changes by key and flags empty hands and grips.

## Read gameplay probe and Studio results

Read the JSON summary and exit status. **0** means success, **1** means differences or blank renders and **2** means invalid inputs, incompatible evidence or a failed check. Follow the reported path for details. Python writes a report automatically for differences or a large summary.

On failure, keep the original baseline and record the command and failing key. Inspect the reported field, pane or mask. Rerun the same profile with a fresh report path, or recapture just the failing pose on both revisions with matching `--case` options and new output folders. Verify intentional differences before saving a new baseline.
