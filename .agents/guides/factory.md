# Coordinate RustCraft with Breadstick Factory

[Handbook](README.md) · [Testing](testing.md) · [Delivery](delivery.md) · [Workflow](../../factory.yaml) · [GitHub checks](../../.factory/github.json)

Use this workflow for a backlog or milestone. Ask Codex for an outcome in ordinary language, for example `$breadstick-factory Fix crop pickup in RustCraft. Verify it on a fresh save and after reload. Keep the run local.` Routine patches can follow the handbook directly.

## Connect once

- **Private runs.** Get a reviewed Breadstick Factory agent kit from your operator. Install `client/run.mjs` and its supporting files outside the checkout. Use Node.js 24.16+ and the matching shared skill. The example uses a kit installed under `~/.local/share/breadstick-factory`. For Codex, save the shared skill as `~/.codex/skills/breadstick-factory/SKILL.md` and open a new session.
- **Optional connection.** In [Factory](https://factory.breadsticklabs.com/) open **Settings → Agent keys → Connect a platform → Codex**. Keep the RustCraft connection separate from other projects. Store the key in the agent's secret store. Ask the agent to call `factory_status` with `{"factoryId":"rustcraft","compact":true}` and verify the workspace and factory. Read `catalog_get` and compare it to [factory.yaml](../../factory.yaml). Only an authorized operator should publish changes.
- Pick one place to coordinate each run. A local run can stay offline or share status. A cloud-coordinated run uses Factory for assignments and keeps private proof in the coordinator checkout. Use MCP to inspect progress. Keep all changes to either kind of private run with its original coordinator. Build and test RustCraft with its own tools. The game, CI and contributor checks work without the kit or an account.

## Prepare a run

Use one coordinator and its original checkout. Read local project instructions, the assigned runbook and [contributor requirements](../../CONTRIBUTING.md). Check the base, open work, worktrees, remote, releases and assigned version. Before GPU work, check the [shared queue](testing.md#verify-the-combined-gameplay-change) and coordinate with testers who may be outside it.

```sh
kit="$HOME/.local/share/breadstick-factory"
node "$kit/client/run.mjs" list
run=crop-pickup
rustcraft_run() { node "$kit/client/run.mjs" "$run" "$@"; }
```

Choose a fresh ID for new work. For an existing ID, skip setup and [resume](#resume-or-switch-a-run). Keep private inputs and evidence under the ignored `.factory/runs/` directory or outside Git. Keep that directory, the original worktrees and proof through delivery.

1. Have the coordinator record the original request privately with `rustcraft_run intake` using the kit's JSON format on stdin. Preserve decisions, pending questions, measurable requirements and exclusions. Resolve the target branch, release (or `none` for tooling), delivery stop and tracker permission before affected work. Ask only for choices that the project or existing instructions cannot resolve.
2. Map every requirement to a reproducible check. Feed the ordered plan to `rustcraft_run init` on stdin. Each card needs an ID, task, acceptance check, covered requirement IDs, exact resource locks and any earlier dependencies. Include verification for existing behavior. Assign release edits to one owner.
3. Use `rustcraft_run status`, then `rustcraft_run show CARD`. Assign only ready work. Dependencies unlock at `pr`, which means locally accepted. A card at this stage may have no pull request yet.

## Hand work between agents

The coordinator writes the run. Give each agent its exact base, allowed paths, relevant [guides](README.md), assigned IDs and acceptance checks. Include the GPU queue rules. Share only the relevant evidence. Each writer uses an isolated worktree. Workers relay progress and findings to the coordinator.

```sh
rustcraft_run claim "$card" "$owner" "$worktree"
rustcraft_run prompt "$card"
rustcraft_run note "$card" "$owner" "$milestone"
rustcraft_run pass "$card" "$owner" "$proof" "$sha"
```

Use the actual agent ID and a full 40-character commit. Repeat the claim and pass with a different read-only reviewer, then a fresh tester on that same revision. Verify the selected tests ran. For an uncovered behavior, add a deterministic scenario. Use `rustcraft_run return "$card" "$owner" "$reproducer"` to send a finding back for repair. Repeat independent review and testing. For an interruption, reconcile the work before `rustcraft_run release "$card" "$owner" "$reason"`.

Assign one tester to run the [local integration suite](../../scripts/gameqa/README.md#run-game-integration-before-handoff) on the combined gameplay revision before handoff. Use `python3 scripts/gameqa/integration.py --queue "$run" "$card" "$owner"` directly. It handles its own GPU phases. Wrap separate GPU commands once with [scripts/gameqa/gpu.mjs](../../scripts/gameqa/gpu.mjs). Card locks cover runs in the same coordinator checkout. Connected runs also share locks in the target factory. Use the GPU queue across worktrees.

## Share progress when authorized

Pick at most one option per run. Consult the reviewed kit's `docs/runs.md`. Pair the original checkout through **Settings → Agent keys → Pair a device** with one RustCraft-scoped reporting key. Use a local connection name selected by the operator. Keep the configuration and alias files private and backed up outside the repository.

### Cloud coordination

For live coordination, settle every claim and pause the run. Before sharing anything, run `rustcraft_run preview-cloud`. Confirm the destination and permission to share item numbers, stages, state, dependency edges, sign-offs and pseudonymous owners, resource locks and revision IDs. Keep task text, real commits, local paths, notes, proofs and QA on the coordinator machine.

Only after approval, run `rustcraft_run connect --connection NAME` and `rustcraft_run verify-cloud`. Check the paused result against the board. Use `runs_list` and `tasks_list` to inspect the same run in Factory. After handoff, resume with the original coordinator. Its normal commands now require service confirmation for changes to assignments. On an interrupted transfer or an uncertain receipt, hold work, keep the private journal and run `rustcraft_run reconcile` followed by `rustcraft_run verify-cloud`. Never resume the old copy in parallel.

### Status sharing only

Use `rustcraft_run preview-report` before `rustcraft_run report`. A named connection uses `rustcraft_run report --connection NAME`. In this mode the local board owns all assignments. Check the target and every field with the operator's sharing instructions. Require a RustCraft-scoped reporting key. Keep the original request, local paths, proofs, worker identities and credentials private. Verify the receipt and read back shared status.

### GitHub connections

Treat CI activity as an optional observation. The shared skill can detect GitHub Actions via `node "$kit/client/sources.mjs" inspect`. Check `sources_list` before offering setup. A repository webhook sends full workflow run payloads and needs separate operator permission. See the kit's `docs/sources.md`. Use `builds_list` for delivered attempts. Verify the exact integration revision and required checks directly before delivery.

A GitHub tracker is separate. Prepare public labels in card order and optional issue numbers in the kit's tracker format. Inspect `rustcraft_run preview` before an authorized `track`. Use `sync` for updates. Reconcile any interrupted creation or human edits with the existing issue before retrying. Do not infer tracker or merge permission from a request to open PRs.

## Resume or switch a run

Before publication, record the exact next action, integration base, worktrees and pending changes with `rustcraft_run checkpoint "$next"`. Use `rustcraft_run pause "$next"` at a planned stop. On restart use the same coordinator checkout, restore the shell variables, inspect `rustcraft_run status`, and reconcile claims, local changes, GitHub heads and existing proof before `rustcraft_run resume`. Recheck any old CI verdict on the actual heads.

For an older board, keep the original checkout intact. Set `run` to the original ID. Inspect before copying.

```sh
legacy=".worktrees/factory/$run"
rustcraft_run inspect-legacy "$legacy"
```

Coordinate with the prior owner. At a natural stop, reconcile every worktree and reservation, finish or release all claims, and pause the old run with its original tools. Ensure no writer or GPU job is still active for this run. Repeat the inspection. Resolve every discrepancy before copying.

```sh
rustcraft_run import-legacy "$legacy"
rustcraft_run status
```

Keep the source frozen. Compare counts, stages, history, revision receipts, pending work, tracker and stack against the private checkpoint. Preserve all external proof. If verification fails, leave the new run paused and return control to the original owner. After a successful handoff, resume in only one place.

## Deliver a native stack

For local-only delivery, stop at the tested queue. For an authorized stack on `main`, use the [GitHub profile](../../.factory/github.json) with the [release checks](delivery.md). The coordinator owns integration and publication.

1. Verify `gh stack --help`, access, remote ownership and the fetched base. In a clean integration worktree, group accepted commits in dependency order. Use `gh stack init --base main BOTTOM_BRANCH` and `gh stack add NEXT_BRANCH`. Inspect the outgoing ranges, version and proof on each integrated revision. Test the combined tree before publishing.
2. Review `gh stack view --json` and checkpoint. Use `gh stack submit --auto --open` for the authorized initial submission. Verify the titles, bases, remote heads and stack order. For high risk, include `[full ci]` on the tip before opening it or before the next push.
3. Record the base SHA, stack number and ordered layers in the kit's manifest format. Include each card exactly once, with its layer's PR, branch, tested head and proof. From the coordinator checkout use `rustcraft_run bind "$integration" origin < "$manifest"` and `rustcraft_run watch 10`. Confirm Gate on every layer. The tip also needs website and gameplay checks or the full Windows matrix.
4. A pending poll needs another check. Reconcile any changed head or missing result. For failure or cancellation, identify the first affected layer and repeat local review and testing. Confirm every remote head still matches the prior manifest before updating owned branches. Use `gh stack rebase --upstack` after correcting a layer or `gh stack rebase` after a base change. Test the resulting revisions before `gh stack push --remote origin`. Inspect warnings and verify refs even after a successful exit. Rebind the full stack with fresh proof and check it again.
5. Recheck conflicts, required approvals, comments and protections. Stop with the green stack open unless merging was authorized. Verify merged commits against fetched main before reporting delivery. Include the run ID, test coverage, links, latest verdict and any remaining work.
