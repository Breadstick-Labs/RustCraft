# Testing RustCraft changes

[Handbook](README.md) · [Contributor checks](../../CONTRIBUTING.md#submit-a-pull-request) · [Game QA setup and commands](../../scripts/gameqa/README.md)

Start at the lowest layer that can observe the bug. Run commands from the repository root with the pinned Rust toolchain, Python 3.10+ and Node 24 as needed. Use a clean, stable commit for comparisons. Verify a filtered test actually ran.

## Pick one check while editing

| Risk | First check | What a pass establishes |
| --- | --- | --- |
| [Existing worlds and recovery](../../docs/world-upgrades.md) | `cargo test --locked -p rustcraft-net --lib realm::checkpoint::tests::` | The old checkpoint fixtures reopen with the expected clocks, actors and inventories. Unsafe upgrades stop before publication. |
| Registry identity, state IDs, recipes, fuel | `python3 scripts/gameqa/qa.py check catalog` | Live keys, coverage and checked expectations agree |
| Eating time, hunger or interruption | `python3 scripts/gameqa/qa.py check food` | The selected simulation cases pass |
| Breeding, loot or species behavior | `python3 scripts/gameqa/qa.py check mobs` | The selected mob cases pass |
| Interactions across ticks and save boundaries | `python3 scripts/gameqa/integration.py --only world` | Every registered Rust journey runs once and passes |
| Local browser launcher | `python3 -B scripts/test-lan-browser.py` | The launcher serves the required game files on loopback. After building the game and site, run the [packaged launcher test](../../site/tests/game.spec.js) with the browser suite to check the actual imports. |
| Hotbar, inventory, terrain or saved browser selection | `python3 scripts/gameqa/integration.py --only client` | The fixed WebGPU scene, input and persisted state agree |
| Drag crafting, failed save or crop growth | Use `--only craft`, `--only retry` or `--only farm` on the integration runner | The selected browser journey completes |
| Item art, actor poses, held items | [Studio comparisons](../../scripts/gameqa/README.md#compare-studio-renders) | Matching captures have identical decoded pixels, or exports agree under the chosen comparison |
| A structure template or assembled sample | [Structure QA](../../docs/structure-qa.md) | The selected mapping and geometry match the supplied reference |

For wider simulation coverage, use `python3 scripts/gameqa/qa.py check full`. For a searchable report with observations by key, see [behavior checks](../../docs/validation.md). These serve different purposes from client integration. Add separate checks for multiplayer, touch, platform-specific behavior and alternate layouts when affected.

The [quick CI suite](../../.github/workflows/ci.yml) checks the historical fixtures, migration order, registry meanings and stack components. It also checks creature records across dimensions, deferred effects, difficulty changes, travel and riding, a populated simulation recording, trial membership, age and Slime sizes, cage previews across unloaded boundaries, small network updates, a Use press followed by a slot change or a step in the same frame, jumping between two clicks, turning after a short step on a bridge, placement receipts after input batching, a stride during late mesh updates, camera motion after a confirmed stop, saving the full benchmark herd on both legs and shared terrain edges. When you add a test for a critical path, make sure its name appears in the test output. A filter that matches nothing can still exit successfully.

## Verify the combined gameplay change

Follow [integration setup](../../scripts/gameqa/README.md#prepare-the-checkout) first. Check with active testers about GPU work outside the shared queue. Run the expensive local suite **once on the combined gameplay revision before handoff**. Keep it out of CI and routine edit loops. Documentation-only changes can use link, command and tooling checks.

```sh
node scripts/gameqa/gpu.mjs status
python3 scripts/gameqa/integration.py
```

Factory testers append `--queue RUN CARD OWNER` with their assigned IDs. Run the integration script directly, including focused runs. It queues the GPU phases itself. Wrap other browser gameplay, Studio captures, native GPU tests and benchmarks once with the [queue helper](../../CONTRIBUTING.md#check-game-changes). Offline comparisons can run during another reservation.

## Diagnose the first failure

For a regression across commits, [save a snapshot](../../scripts/gameqa/README.md#compare-behavior-across-revisions) with `--save` on a known good revision. Run the same profile with `--baseline` on the candidate. A difference report cannot serve as a snapshot.

1. Check the exit status, JSON verdict and case names. Use the reported local directory under `target/gameqa/` for the detailed report and phase logs. Fix missing tools, failed builds and incompatible evidence before interpreting differences.
2. Reproduce one case with `python3 scripts/gameqa/integration.py --only NAME`. For a Rust journey use `world`. Compare the first wrong tick, inventory delta, field, pixel bounds or saved value with the intended outcome. Keep the original baseline and write each retry to fresh output.
3. Add a failing regression for a missed bug. For example, assert the serving is still present one tick before completion, consumed once at completion and still absent after reload. Exercise cancellation as a negative case. Mutate one expected value locally to confirm that the assertion can fail.
4. Run the corrected case and then the combined suite on the final gameplay revision. Report uncovered behavior explicitly. Passing automation needs no agent playthrough or screenshot review. Escalate questions of artistic intent to the designer.

## Extend the checks

- For simulation use [journeys.rs](../../scripts/gameqa/journeys.rs) and register exact names in [integration.py](../../scripts/gameqa/integration.py). For an existing browser journey map its exact [Playwright title](../../site/tests/game.spec.js) in `BROWSER`.
- For a visible change, pair an action and a state assertion with an observable frame check in [client.mjs](../../scripts/gameqa/client.mjs). Update the runner's expected observations. Add a fixture that makes the wrong frame fail.
- Exercise the harness itself with `python3 -m unittest discover -s scripts/gameqa` and `node --test scripts/gameqa/*.test.mjs` after installing site dependencies. Keep these local. Preserve required Rust and site checks.
