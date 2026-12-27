# Coordinate RustCraft with Breadstick Factory

[Handbook](README.md) · [Testing](testing.md) · [Delivery](delivery.md) · [Workflow](../../factory.yaml) · [GitHub checks](../../.factory/github.json)

For a backlog or milestone, start with the [workflow](../../factory.yaml) and check whether the run already exists. Ordinary patches can follow the handbook without a Factory account.

## Choose who owns assignments

Use **one run for a release or feature**. Keep tasks that compete for the same resources in the same factory. Many agents can work in parallel. One integration owner remains responsible for the branch, combined checks and publication.

| Run | Where to read and change work |
| --- | --- |
| Hosted | Use the Factory task API or MCP. For a transferred private run, use the hosted client for local alias lookup. |
| Paired | The original device writes assignments with Factory confirmation until an authorized transfer completes. |
| Offline or status only | The local coordinator owns assignments. A shared status report is a mirror. |

Read the project instructions and [contributor requirements](../../CONTRIBUTING.md). Reconcile the base, open work, worktrees and release target. Keep private requests, proof, keys and QA outside Git. Do not send commit IDs to Factory for protected work. Check the [shared GPU queue](testing.md#verify-the-combined-gameplay-change) independently of Factory locks.

## Connect once

Open a new session at the repository root. Use the [bundled skill](../skills/breadstick-factory/SKILL.md) by name. No additional skill installation is needed. For a first check, ask “$breadstick-factory Read the RustCraft workflow and [site guide](site.md). Plan a download page improvement and stop before editing or reporting.” The skill supplies instructions. It contains no credentials.

For live work, select the RustCraft project and **Game development** factory in [Factory](https://factory.breadsticklabs.com/). Open **Settings → Agent keys → Connect a platform**. Choose read access for inspection. Use a separate, single-factory reporting key for each authorized worker that needs to change assignments.

- **Codex on your computer** — Choose **Codex** and configure the RustCraft MCP connection. In a fresh session, ask “$breadstick-factory Verify the RustCraft connection. Show current assignments without changing them.” Check `factory_status` with `{"factoryId":"rustcraft","compact":true}` and compare `catalog_get` with [factory.yaml](../../factory.yaml).
- **Codex Cloud** — Choose **Codex Cloud**. The Mac connection stays on the Mac. For a connected task, configure the generated HTTP secret in the cloud environment for the exact Factory hostname. Run the generated read-only check in a fresh task before reporting. Never put a key in the prompt, repository or setup script. For an unconnected preview, keep all work in the cloud checkout and skip hosted assignments.

Stop hosted work if the account, project or factory does not match. Only an authorized operator should publish a workflow. Start a new run for a new goal after checking for overlapping work. Resume an existing assignment by its run ID and owner.

For private aliases or offline coordination, install the reviewed agent kit outside the checkout. The examples use Node.js 24.16+ and Factory 0.15.0. To refresh the skill, verify the release archive checksum, then replace only `SKILL.md` and `agents/openai.yaml` from its `.agents/skills/breadstick-factory/` directory together. Keep RustCraft rules in this handbook and [factory.yaml](../../factory.yaml).

## Run hosted work

1. Find the existing run ID. For a transferred run, `runs_list` shows a historical checkpoint with phase `hosted`. Use `tasks_list` and `work_status` with the full run ID for current work. Follow pagination. Check `task_guidance`, supervision, version, prerequisites, resources and actual ownership before any change. For `work.managed` use the paired writer. For `work.hosted` the paired writer is permanently retired.
2. For an authorized new hosted run, use a common run ID and `coordination` on `task_create`. Register dependencies first. Declare shared locks in `resources`. Review every shared field with the operator. Keep protected work anonymous. Never duplicate an existing board.
3. Resume an existing claim with the same owner. Use `task_claim` for an untimed assignment. For authorized, interruptible work, request a lease using `work_next` with both `taskId` and `expectedVersion`. An untargeted poll can recover other expired assignments, so reserve it for runs authorized for automatic recovery. Check in with `work_heartbeat` at the start of actual work and by each `nextHeartbeatAt`. Use the kit's supervisor for interruptible long commands as described in the [skill](../skills/breadstick-factory/SKILL.md#run-hosted-work). Stop before expiry or if renewal is uncertain. Verify the old worker has stopped before manual recovery. An idle progress clock alone never permits takeover.
4. Use separate worktrees. Record the revision and evidence privately. A different reviewer and an independent tester must verify the implementation revision. Use the declared transitions from implementation to review to test. Return defects to implementation. The final `pr` stage means local acceptance. Check actual publication, CI and delivery separately.

On an authorized device with the private map, set `connection`, `remote` and `card` to the selected profile, full hosted run ID and local card ID. These commands read current state.

```sh
kit="$HOME/.local/share/breadstick-factory"
node "$kit/client/hosted.mjs" --connection "$connection" "$remote" status
node "$kit/client/hosted.mjs" --connection "$connection" "$remote" show "$card"
```

For transferred private work, register each new alias once with `register OWNER`. Use the hosted client's `claim`, `heartbeat`, `pass`, `return` and `release` commands with the current task version. Supply a revision privately via stdin with `-` when needed. The client generates anonymous aliases. Keep output private. On an uncertain response, stop the affected work and read back the task. Check the hosted queue for pending task reports. Leases and heartbeats bypass that queue. Confirm ownership and expiry with `work_status` before proceeding. See the kit's `docs/operations.md` and `docs/runs.md`.

Assign one tester to verify the combined gameplay revision with the [integration suite](../../scripts/gameqa/README.md#run-game-integration-before-handoff). Follow [testing.md](testing.md) for GPU reservations. Preserve the evidence and verify the exact integration head and required checks before delivery. Only share delivery details after separate approval.

## Offline and paired runs

The following local commands apply only while the original coordinator owns the run. For a transferred run, use [hosted work](#run-hosted-work) above.

### Prepare a local run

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

### Hand local work between agents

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

### Pair a local run

For live coordination, settle every claim and pause the run. Before sharing anything, run `rustcraft_run preview-cloud`. Confirm the destination and permission to share item numbers, stages, state, dependency edges, sign-offs and pseudonymous owners, resource locks and revision IDs. Keep task text, real commits, local paths, notes, proofs and QA on the coordinator machine.

Only after approval, run `rustcraft_run connect --connection NAME` and `rustcraft_run verify-cloud`. Check the paused result against the board. Use `runs_list` and `tasks_list` to inspect the same run in Factory. While still paired, resume with the original coordinator. Its normal commands now require service confirmation for changes to assignments. On an interrupted transfer or an uncertain receipt, hold work, keep the private journal and run `rustcraft_run reconcile` followed by `rustcraft_run verify-cloud`. Never resume the old copy in parallel.

### Transfer a paired run

Get explicit operator approval for the specific run and any live claims. Freeze writes, preserve a verified backup and pause the run. Verify the cloud checkpoint and export the private map before promotion. Follow the complete procedure in the kit's `docs/runs.md`. Promotion is permanent. Verify each task, owner, lock and approval against the checkpoint. Use [hosted work](#run-hosted-work) from then on. Never restart the paired writer.

### Status sharing only

Use `rustcraft_run preview-report` before `rustcraft_run report`. A named connection uses `rustcraft_run report --connection NAME`. In this mode the local board owns all assignments. Check the target and every field with the operator's sharing instructions. Require a RustCraft-scoped reporting key. Keep the original request, local paths, proofs, worker identities and credentials private. Verify the receipt and read back shared status.

### GitHub connections

Treat CI activity as an optional observation. The shared skill can detect GitHub Actions via `node "$kit/client/sources.mjs" inspect`. Check `sources_list` before offering setup. A repository webhook sends full workflow run payloads and needs separate operator permission. See the kit's `docs/sources.md`. Use `builds_list` for delivered attempts. Verify the exact integration revision and required checks directly before delivery.

A GitHub tracker is separate. Prepare public labels in card order and optional issue numbers in the kit's tracker format. Inspect `rustcraft_run preview` before an authorized `track`. Use `sync` for updates. Reconcile any interrupted creation or human edits with the existing issue before retrying. Do not infer tracker or merge permission from a request to open PRs.

## Resume or switch a run

For hosted work, return to [live assignments](#run-hosted-work). The rest of this section applies only to a local or still-paired writer.

Before publication, record the exact next action, integration base, worktrees and pending changes with `rustcraft_run checkpoint "$next"`. Use `rustcraft_run pause "$next"` at a planned stop. On restart use the same coordinator checkout, restore the shell variables, inspect `rustcraft_run status`, and reconcile claims, local changes, GitHub heads and existing proof before `rustcraft_run resume`. Recheck any old CI verdict on the actual heads.

For a one-time migration from an older board, use the reviewed kit's `docs/runs.md`. Freeze the source, reconcile claims and compare the imported state and evidence before resuming a single writer. A transferred run already has a live owner in Factory. Never reimport its historical snapshot.

## Start a versioned feature stack

For any requested patch, minor or major target, use one native GitHub stack rooted at a version-only PR. If the target is missing for new release work, ask before choosing a version. Ordinary documentation and tooling changes can go directly to main.

1. **Find the stack first.** Use `$breadstick-factory` and [verify the connection](#connect-once). Check the RustCraft **Game development** run, claims, open PRs, fetched main and stable tags. Resume the matching run and stack at their verified tip. If ownership conflicts, the version has shipped or the connection cannot be verified, pause coordinated work and report the blocker. Never start a second bump for the same target.
2. **Plan the layers.** The coordinator records the target, main SHA and owner in the run's permitted records. Create the bump task first, then one task per feature layer in the same run. Use the [active writer](#choose-who-owns-assignments) and record prerequisites in order (hosted `after` dependencies). Keep private mappings local. Give each worker its exact parent branch and SHA.
3. **Open the bottom first.** From clean, current main, initialize the [native stack](#deliver-a-native-stack) with the bump branch. Set only the root `[workspace.package].version` and refresh the corresponding workspace entries in Cargo.lock. Inspect the diff for unrelated dependency changes. Run `cargo metadata --locked --no-deps --format-version 1` and the [release checks](delivery.md). After independent review and testing, the authorized coordinator submits the bump alone and verifies its PR targets main.
4. **Extend the same stack.** Use `gh stack add NEXT_BRANCH` from the current tip for each subsequent layer. Include feature code, tests and relevant changelog entries there. Keep the inherited version. Before submission, check that each parent-to-head diff contains only that layer's work. Submit through the existing stack and verify GitHub shows the intended chain.

For example, with an illustrative target of 2.1.0, read each row as a PR from head into base.

| PR title | Head | Base |
| --- | --- | --- |
| Bump version to 2.1.0 | `version/2.1.0` | `main` |
| Feature work 1 | `feature/one` | `version/2.1.0` |
| Feature work 2 | `feature/two` | `feature/one` |

At each handoff, verify Factory reflects the task owner, stage, blockers and tested revision or private alias. Track each PR, base, head and CI result using the [monitoring steps below](#deliver-a-native-stack). Recheck the combined tip after every addition or restack. Keep the bump open with the stack. Landing it alone can trigger a release before the features arrive. Merge only with explicit authorization for the assembled stack.

## Deliver a native stack

For local-only delivery, stop at the tested queue. For an authorized stack on `main`, use the [GitHub profile](../../.factory/github.json) with the [release checks](delivery.md). The coordinator owns integration and publication.

1. Verify `gh stack --help`, access, remote ownership and the fetched base. In a clean integration worktree, group accepted commits in dependency order. Use `gh stack init --base main BOTTOM_BRANCH` and `gh stack add NEXT_BRANCH`. Inspect the outgoing ranges, version and proof on each integrated revision. Test the combined tree before publishing.
2. Review `gh stack view --json` and checkpoint. Use `gh stack submit --auto --open` for the authorized initial submission. Verify the titles, bases, remote heads and stack order. For high risk, include `[full ci]` on the tip before opening it or before the next push.
3. Record the base SHA, stack number and ordered layers in the kit's manifest format. Include each card exactly once, with its layer's PR, branch, tested head and proof. For an existing local delivery manifest only, use `rustcraft_run bind "$integration" origin < "$manifest"` and `rustcraft_run watch 10`. For hosted work verify each remote revision and check directly in GitHub. Confirm Gate on every layer. The tip also needs website and gameplay checks or the full Windows matrix.
4. A pending poll needs another check. Reconcile any changed head or missing result. For failure or cancellation, identify the first affected layer and repeat local review and testing. Confirm every remote head still matches the prior manifest before updating owned branches. Use `gh stack rebase --upstack` after correcting a layer or `gh stack rebase` after a base change. Test the resulting revisions before `gh stack push --remote origin`. Inspect warnings and verify refs even after a successful exit. For a local manifest, rebind the full stack with fresh proof. Check every remote head again.
5. Recheck conflicts, required approvals, comments and protections. Stop with the green stack open unless merging was authorized. Verify merged commits against fetched main before reporting delivery. Include the run ID, test coverage, links, latest verdict and any remaining work.
