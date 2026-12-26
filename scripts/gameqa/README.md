# Local game QA

Start with the smallest deterministic check that exercises the change. Run commands from the repository root. Keep evidence local under `target/gameqa/` and choose fresh output names for every run.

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

## Compare Studio renders

For existing captures, skip straight to the comparison commands below. Both comparisons run offline. The GPU queue and frame tool need Node.js 24. For frames, install Sharp with `npm ci --prefix site`. The catalog comparison uses Python's standard library.

For new captures, build [Studio](../../docs/item-studio.md) in both trusted checkouts with separate target directories.

```sh
cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
```

Use the same machine, GPU, driver, backend and look for both sides. Record both revisions and the render environment. Frame manifests record the platform, architecture and backend override only.

Check with active testers about work outside the [shared GPU queue](../../CONTRIBUTING.md#check-game-changes) and wait for release. Queue each capture or export once. The examples use a sibling baseline checkout and standalone IDs. Factory workers use the coordinator's queue script and assigned run, card and owner IDs.

```sh
before=../rustcraft-base/target/desktop/rustcraft-studio
after=target/desktop/rustcraft-studio
gpu=.agents/skills/software-factory/scripts/gpu.mjs
node "$gpu" status
```

### Fixed item, block and actor poses

```sh
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$before" --out target/gameqa/frames-base
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$after" --out target/gameqa/frames-new
node scripts/gameqa/frames.mjs compare --baseline target/gameqa/frames-base --candidate target/gameqa/frames-new --out target/gameqa/frame-diff
```

By default the frame tool captures three poses in Classic. The `item`, `block` and `actor` presets show an apple meal, a block underside and a walking young sheep. Narrow both captures with matching options such as `--case actor` or `--case 'mob:Wolf iso' --look storybook`. Repeat `--case` for up to 32 distinct poses.

Each successful capture saves `frames.json` and PNGs. Comparison requires exact decoded RGBA equality. For changed frames, `report.json` gives the changed pixel count, maximum channel delta and zero-based bounds. White pixels in `diff-*.png` mark the changes.

### Catalog exports

For wider item and block changes, compare two separate Studio export folders.

```sh
node "$gpu" run standalone studio my-agent -- "$before" --look classic export target/gameqa/studio-base
node "$gpu" run standalone studio my-agent -- "$after" --look classic export target/gameqa/studio-new
python3 scripts/gameqa/qa.py studio target/gameqa/studio-base target/gameqa/studio-new
```

The comparison checks compatible coverage, look, adapter and backend. It reports atlas and pane fingerprint changes by key and flags empty hands and grips.

## Act on the verdict

Read the JSON summary and exit status. **0** means success, **1** means differences or blank renders and **2** means invalid inputs, incompatible evidence or a failed check. Follow the reported path for details. Python writes a report automatically for differences or a large summary.

On failure, keep the original baseline and record the command and failing key. Inspect the reported field, pane or mask. Rerun the same profile with a fresh report path, or recapture just the failing pose on both revisions with matching `--case` options and new output folders. Verify intentional differences before saving a new baseline.

Skip manual playthroughs and screenshot sweeps for behavior that passed. Simulations cannot verify client input, and matching pixels cannot establish visual quality. Use [focused client automation](../../CONTRIBUTING.md#check-game-changes) for uncovered UI or input and targeted human review for remaining gaps. Keep all [required validation](../../CONTRIBUTING.md#submit-a-pull-request) and CI checks.
