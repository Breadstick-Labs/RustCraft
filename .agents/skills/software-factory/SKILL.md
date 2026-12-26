---
name: software-factory
description: Run or resume a large RustCraft workload from a one-line goal or detailed spec. Ask about unresolved choices and turn the request into tested work. Use for a backlog, milestone, feature family, or audit-and-fix request needing parallel implementers, independent review and testing, native GitHub stacked PRs, and gate monitoring with rework. Skip for routine single fixes and research-only requests.
---

# Software factory

Act as the sole coordinator and product owner. Drive the work to the requested stopping point in this session. A typical invocation is `$software-factory Fix the food discovery backlog. Track progress in a GitHub issue, stack on main and watch until green.` A later session can use `$software-factory resume food` with the actual run ID.

## Start the local portal first

1. Read the local project instructions and applicable runbooks. Identify the original coordinator checkout and run ID. Use `node .agents/skills/software-factory/scripts/factory.mjs list` to find interrupted runs.
2. Before planning, dispatch or resume, run `node .agents/skills/software-factory/scripts/portal.mjs start RUN_ID` from that checkout with Node 24. Replace RUN_ID with the actual ID. Send both the returned run link and its homepage (same URL without the query). Every coordinator registers its own checkout with the same local dashboard. It automatically reuses the existing listener or finds a free port if 4377 is busy. Never assign a separate port per run. Keep it on loopback. Never expose, deploy or tunnel it.
3. Confirm the page opens and follows the selected run. It shows standby until initialization. The sample view is illustrative only. If the portal fails, report the gap, preserve checkpoints and retry while continuing the run. Leave the portal up unless asked to stop it with `node .agents/skills/software-factory/scripts/portal.mjs stop`. Stopping detaches every run in this checkout. Other registered checkouts keep the server running. The portal displays evidence. The coordinator still runs the watcher.

## Start or recover

Use the [engineering handbook](../../guides/README.md) to identify affected subsystems and their tests. Include the relevant guide paths in each assignment. Verify advice against the worker's revision, especially on older branches.

- Read the local project instructions, applicable runbook and Git rules, CONTRIBUTING.md, CI workflow and scope script. Respect existing owners and paused work. Pass the applicable rules and local kit location to each worker. Keep private material, internal evidence and run files out of commits, builds, issues and PRs.
- Check the remote, current branch, worktrees, working changes, active PRs/stacks, `gh auth status` and `gh stack --help`. Fetch the requested base. Default to Breadstick-Labs/RustCraft main for this workflow. If a different target is required, preserve it and adapt the gate checks explicitly. The bundled watcher verifies native main stacks only.
- Use the original coordinator checkout for the board. Pick a short unique run ID, report it and check `.worktrees/factory/` for an existing run before starting. Keep the original request, scope, publication and merge permissions, base SHA, evidence, worktree map and next action there. Never initialize over another run.
- On resume, run `node .agents/skills/software-factory/scripts/factory.mjs list` to locate the run. Restore the shell variables and function below. Skip plan creation and initialization. Read `factory status`, `factory show ID` for active work, local proof and actual Git/GitHub state. Reconcile owners, uncommitted work, branch tips and already published patches before replaying anything. Release a stale claim only after accounting for its work. A previous green poll is historical.
- Use the request to determine publication authority. When asked to stack PRs, publish and maintain those owned branches. For local-only work stop at the tested PR queue. Confirm any missing permission before external actions. Keep merge, release, issue closure, cancelling CI and unrelated branch changes outside the default scope.

## Turn the request into a work brief

Do this inside the skill for every new run. The user can give one sentence, a ticket list, a long specification or a mixture. Never require a prompt template or ask them to rewrite the request. Use the coordinator's reasoning for interpretation. The helper records decisions and validates coverage.

1. **Read for intent.** Identify the player or developer outcome, explicit boundaries, examples, problems to reproduce, evidence, exclusions, compatibility, platforms, release and delivery instructions. Preserve the original wording privately. Treat linked material as evidence. Keep later corrections and their rationale. Examples suggest what to investigate unless the user specifies an exhaustive list.
2. **Ground the scope.** For a broad request such as `$software-factory Fix survival food.`, inspect the backlog, closed and in-flight work, code, references and player journeys. Turn vague symptoms into measurable checks. Distinguish confirmed gaps from hypotheses and preserve the full requested scope across batches. For a detailed spec, break it into numbered testable outcomes, carry over exact thresholds and negative constraints, and identify conflicts. Avoid expanding a bounded ticket list.
3. **Resolve decisions.** Check the conversation and saved brief first. Look up project facts before asking. Use the interactive Ask Question tool (`request_user_input_async` or the host's `request_user_input` equivalent) for consequential missing choices. If unavailable, ask in chat. Group related questions into one short round. Offer evidence-based options with the recommended choice first and explain why each question matters. Ask a follow-up only when an answer opens a new decision. Do not ask about routine card ordering, internal tools or facts you can determine.
   - For game changes, inspect the target branch's workspace version, tags, releases, milestones, active stacks and version reservations. Ask which release to target when unspecified. Suggest the next available compatible patch if verified and allow a custom version. If the user delegated the choice, resolve and record it. Do not silently replace an explicit but conflicting target. Use `none` when a version change is inapplicable.
   - Clarify materially different scope interpretations, conflicting instructions, or a missing target branch when the default would be unsafe. Ask about the stopping point and tracker when unspecified for a large run. Offer tested local work, an open stack watched until green, or an explicitly authorized merge. Separate tracker permission from PR and merge permission. Honor prior authorization. Never infer consent from silence or a suggested default.
   - Save pending questions before asking. Continue independent discovery while waiting. Hold affected changes, version edits and publishing until the corresponding decision is resolved. Resume pending intake from `factory status` or `factory resume`. Check for replies before repeating a question.
4. **Write the brief.** Convert the answers and research into a goal, testable requirements, cross-cutting constraints, release, base, delivery, assumptions and verification approach. Record sources and decisions privately. Summarize the result briefly in chat and proceed when resolved. No extra sign-off is needed. For example, if the user specifies an exact version, browser tests, existing tickets only and local delivery, preserve all four and skip those questions.

Run the helper from the coordinator root with Node 24. The coordinator writes the JSON below on the user's behalf. Replace the example values with this run's actual inputs. Use `factory intake` before asking, then again with the complete updated record after answers. Supply the original request unchanged and preserve previous decisions. While `questions` is nonempty you can omit unresolved fields. A complete brief needs a concrete version or `none`, a base, a boolean tracker choice, and delivery of `local`, `stack` or `merge`. Record any finer-grained limits explicitly.

```sh
run=food
dir=".worktrees/factory/$run"
factory() { node .agents/skills/software-factory/scripts/factory.mjs "$run" "$@"; }
factory intake <<'JSON'
{
  "request": "Fix food pickup for the chosen release. Keep it local.",
  "goal": "Restore reliable food harvesting and pickup",
  "base": "main", "version": "1.5.4", "delivery": "local", "tracker": false,
  "questions": [],
  "decisions": ["Example only. The user selected 1.5.4 and local delivery."],
  "constraints": ["Preserve existing saves", "Verify changes in browser survival"],
  "requirements": {
    "harvest": "Mature crops yield the verified drop table",
    "pickup": "The collected count agrees with inventory exactly once"
  }
}
JSON
```

On an existing board, use the recorded brief and later steering. Skip initial intake. If steering changes scope mid-run, checkpoint the amendment, review affected work and update downstream handoffs. Reconcile existing permissions before external actions. Never regenerate a board to answer a question.

## Plan the working set

Read the requested issues, linked discussions and relevant closed issues/PRs. Inspect current code, tests and authoritative references. Include confirmed missing work within scope. Separate observations from hypotheses. Give each item a reproducible acceptance check and an owner. Record duplicates, deferred items, already satisfied requirements and verification evidence locally. Avoid empty PRs.

Order the remaining work roughly by dependencies, risk and player impact. Put shared contracts and reproductions early. Split into small independently testable cards. Reserve shared files, schemas, fixtures, version edits and ports with identical lock names. Assign the version change once for a game release. Use one board per coherent stack. For oversized work, keep a parent inventory of every batch and require all batches to pass before declaring completion.

Use a single writer. Assign each card one or more requirement IDs in `covers`. Every outcome must have coverage before initialization. For already satisfied requirements use verification cards and record their evidence without publishing empty PRs.

```sh
cat > "$dir/plan.json" <<'JSON'
{
  "cards": [
    {"id":"drops","covers":["harvest"],"task":"Fix missing crop drops","accept":"Seeded mature harvest yields the verified drop table","locks":["crops"]},
    {"id":"hud","covers":["pickup"],"task":"Fix pickup feedback","accept":"A collected food stack updates the HUD once","locks":["hud"]},
    {"id":"replay","covers":["harvest","pickup"],"task":"Cover harvest through pickup","accept":"Survival browser replay passes on a fresh world","locks":["browser"],"after":["drops","hud"]}
  ]
}
JSON
factory init < "$dir/plan.json"
factory status
```

## Make progress visible and resumable

For runs authorized to track progress on GitHub, create one dedicated issue immediately after planning, before dispatching workers. Include the tracker link in the first update, every PR description and the final report. Keep discussion in comments. The helper maintains the issue body in place and never closes it. Keep local-only runs offline. A request to push PRs alone does not grant permission to create a tracking issue.

Prepare a separate public file in plan order. Use a public run ID, short safe labels and optional verified existing issue numbers. Review the preview for confidential information and unintended links. Publish only a reviewed file. For a large program link the batch trackers in the authorized parent issue.

```sh
cat > "$dir/public.json" <<'JSON'
{
  "title": "Food discovery progress",
  "items": [
    {"id":"drops","name":"Crop drops"},
    {"id":"hud","name":"Pickup feedback"},
    {"id":"replay","name":"Harvest and pickup replay"}
  ]
}
JSON
factory preview < "$dir/public.json"
factory track < "$dir/public.json"
```

- Add an integer `issue` field to a public item to link its ticket. Queue changes, stack binding, changed check results, pauses and resumes update the same issue. The tracker distinguishes local acceptance from green PRs. Link PRs back with plain references. Do not expose private handoffs or evidence.
- Record a private `factory checkpoint "next action, base SHA, integration worktree and pending push"` at wave boundaries and before external operations. On an intentional stop, run `factory pause "exact next step"`. Report the run ID, tracker URL, and resume command. Every mutation saves the board and a recovery copy locally before GitHub synchronization.
- On restart run `factory resume` after checking the recorded scope. This also recovers a missing or malformed board from `recovery.json`. Inspect the next action, claimed cards under `reconcile`, their worktrees and their last receipts. Recheck the remote before continuing with `ready` cards. Rerun the watcher on a bound stack. Never infer local commits or proof from the issue alone. If both copies are missing, reconstruct only verified work from the plan, worktrees, issues and remote commits and revalidate uncertain cards.
- If `syncPending` is true or a sync failed, keep local work moving and run `factory sync` after resolving the cause. Check the issue at handoff. If initial creation was interrupted, locate the issue by title and run ID and run `factory sync ISSUE_NUMBER`. Only use `factory sync create` after verifying no issue was created. The helper refuses to replace an unrelated or manually changed body. Preserve human edits and reconcile before retrying.

## Choose checks for the changed behavior

Give developers and testers the smallest deterministic check that exercises each acceptance criterion. Use [local game QA](../../../scripts/gameqa/README.md) for catalog, food and mob scenarios, fixed Studio frames or existing export comparisons. Require a new or updated automated scenario for uncovered behavior, including UI and input. Testers return coverage gaps for rework.

Before handoff, assign one tester to run the expensive local integration suite once per combined gameplay change or branch. Use the combined revision and record its SHA, command, cases and JSON verdict. Skip per-edit runs and keep the suite out of CI. Preserve requested validation, CONTRIBUTING.md checks and existing CI gates.

```sh
python3 scripts/gameqa/integration.py --queue "$run" "$card" "$owner"
```

Append `--only NAME` to reproduce a failing case. A focused pass covers just that case. Verify the corrected combined revision before handoff. A green run needs no manual playthrough or image review. Reserve human input for intentional design choices. Keep baselines, reports and images local.

## Coordinate local GPU testing across factories

At startup, on resume and before any GPU test, check the shared queue and any existing handoff with other active agents and factory coordinators. Include older runs and interactive sessions outside this skill. Coordinate directly with known active agents about unregistered work and agree on a handoff before starting. If a known user is still running tests outside the queue, wait for release. Never interrupt someone else's process. A card lock only protects its own board.

Give every role the coordinator checkout path, run, card and owner IDs. Run `integration.py` directly so it builds outside the GPU reservation and queues each browser phase automatically. It honors an existing outer reservation. Never wrap it twice.

Use the helper from the **test worktree** for other local browser game or Studio tests, native GPU tests, WGPU/Metal captures and performance runs, including coordinator checks, retries and mixed suites. The queue works across independent checkouts under the same OS account. Remote GitHub runners are separate.

```sh
gpu="$coordinator/.agents/skills/software-factory/scripts/gpu.mjs"
node "$gpu" status
# Example from the worker's site directory
node "$gpu" run "$run" "$card" "$owner" -- npm run test:browser -- game.spec.js --grep 'browser wheel notches'
```

- Wrap the outer foreground command once. It waits in arrival order, announces acquisition, runs the test and returns its exit status. For interactive design work run `node "$gpu" hold "$run" "$card" "$owner"` in a persistent interactive terminal. Wait for acquisition before opening clients. Close the test clients and press Enter to release. Keep each turn to a focused group of checks and rejoin for retries when others are waiting.
- Announce waits, acquisition and release to the coordinator. The portal shows reservations for all runs. Continue CPU-only work while queued. Keep compiles, downloads and unrelated checks outside the reservation where possible. Avoid competing load during performance measurements.
- On pause or interruption, cancel only your pending requests, close your own test clients, and reconcile live reservations before rejoining. Dead processes clear automatically. A queue error or unknown owner requires investigation. Never bypass the queue, manually delete it or infer that an unregistered test is idle from an empty list.

## Keep the queues moving

Before each assignment run `factory prompt ID` to produce the stage-specific instructions. Add only the relevant references, prior findings, exact base SHA, paths, verification commands and local rules. Check this prompt against the latest request and decisions. Workers need their own acceptance checks and global constraints. Keep the raw conversation and unrelated private details out of handoffs.

Spawn multiple top-level agents for independent ready cards, subject to available slots. No nested agents. Start with two implementers when capacity allows. Reserve capacity for review and testing, drain downstream queues and rework first, then refill open slots. Use the current model by default. Scale reasoning to risk within the session's settings. If capacity is limited, rotate roles sequentially with fresh independent reviewers. Never invent an independent verdict.

1. **Implement** — Claim an unowned, unblocked card. Record the worktree and agent ID. Give each writer an isolated worktree, exact starting SHA including accepted dependencies, allowed paths, task and acceptance check. Workers return atomic local commits, changed paths, evidence and gaps. Only the coordinator integrates or pushes.
2. **Review** — Hand the exact commit and base to a different agent for read-only review. Check the diff against acceptance, references, regressions, security, compatibility and scope. Require actionable findings with locations or a documented pass.
3. **Test** — Assign a fresh tester to the same SHA. Reproduce the original failure on the baseline when possible. Independently run the selected checks, including positive, negative and integration cases. Record commands, results, seed, environment and uncovered behavior. A compilation alone cannot establish gameplay correctness.
4. **Rework** — Return any unresolved finding to implementation with a reproducer and expected result. Repeat independent review and testing after every change. After two identical failures, investigate the baseline, dependencies, fixtures and environment with a fresh owner. Keep unrelated cards moving. Never weaken expectations to get a pass.
5. **PR** — Only accepted cards enter the PR queue. Reconcile dependencies and review the combined diff. Keep integrated revisions, proof and rollback points. If the combined behavior changes, return affected cards and rerun the cycle. Finish when every acceptance check has evidence and no actionable findings remain.

Make worker progress visible through the board. Give each agent its card ID, exact claimed owner ID, run ID and coordinator root. Have agents send concrete milestones and blockers during long tasks with the command below from the coordinator root. It appends only to the private activity feed. Keep the board under a single coordinator. When an agent lacks access, have the coordinator relay its update with `factory note ID OWNER "short progress note"` while the claim is active. Include worktrees in claims. Record every handoff immediately. Notes appear in the portal and remain local. Keep secrets and sensitive output out of all notes and receipts.

```sh
(cd "$coordinator" && node .agents/skills/software-factory/scripts/portal.mjs report "$run" "$card" "$owner" "Seeded regression passes, testing browser pickup")
```

Use real agent identifiers and full commit SHAs. Each pass releases the claim. Record detailed evidence separately and supply a short proof or path. Only the coordinator runs these commands.

```sh
factory show drops
factory claim drops worker1 "$worker_tree"
factory prompt drops
factory note drops worker1 "Reproduced the missing drop on seed 44"
factory pass drops worker1 "Harvest regression passed" "$sha"
factory claim drops reviewer1
factory pass drops reviewer1 "Reviewed diff and loot table" "$sha"
factory claim drops tester1
factory pass drops tester1 "Verified mature and immature drops" "$sha"
```

Instead of passing, use `factory return ID OWNER "finding and repro"`. Use `factory return ID coordinator "reason"` on an unclaimed card, including a previously accepted dependency. Use `factory release ID OWNER "handoff reason"` for interrupted work. Check `status` after every wave. The board tracks exact lock names, so the coordinator must also check overlapping paths and stale bases.

## Build and publish one native stack

- Use a dedicated clean integration worktree. Keep the local trunk aligned with the fetched tip without resetting anyone's checkout. Group accepted commits into small coherent layers in dependency order. Use `gh stack init --base main <bottom-branch>` and `gh stack add <next-branch>` from each completed layer. Cherry-pick accepted commits in order, checking prior integration first. Avoid checking out a stack branch in two worktrees.
- Inspect every outgoing range, titles, metadata, private files and version. Run relevant local CI on the integrated tip and per-layer regressions. Follow CONTRIBUTING.md. For high risk, ensure the tip title includes `[full ci]` when the PR opens or before its next push. Verify the intended jobs actually ran.
- Check `gh stack view --json`, branch ancestry, remote ownership and expected remote SHAs. Submit the complete stack with `gh stack submit --auto --open`. Confirm every PR's base, head, stack, title, issue links and test summary. Edit the PR descriptions as needed. Keep all layers open for the combined gate. Use native stacking, never silently substitute separate PRs.
- Save `stack.json` like the following in the run directory. Replace the illustrative values with the stack number, actual trunk SHA and integrated branch heads from Git and GitHub. Include every card exactly once, bottom to top. Check `gh api repos/Breadstick-Labs/RustCraft/pulls/NUMBER` for membership. Record proof on the exact integrated revisions.

```json
{
  "base":"1111111111111111111111111111111111111111",
  "stack":12,
  "layers":[
    {"pr":101,"branch":"food/drops","head":"2222222222222222222222222222222222222222","ids":["drops"],"proof":"Layer regression passed"},
    {"pr":102,"branch":"food/hud","head":"3333333333333333333333333333333333333333","ids":["hud","replay"],"proof":"Combined replay and local CI passed"}
  ]
}
```

## Watch, repair and restack

Set `integration` to the absolute path of the worktree containing the native stack. Run `factory bind "$integration" origin < "$dir/stack.json"` then `factory watch 10`. Use the verified Git remote name if different from origin. Binding checks native stack order, ancestry and actual local and remote heads against the tested manifest. Wait for the command, handle its exit code and repeat until resolved. One poll per minute or slower for large stacks. The watcher reads GitHub and updates the local board. It runs while invoked. The coordinator performs the repairs and Git operations.

- **2 waiting** — Continue watching. Investigate missing, skipped or stalled gates via Actions. RustCraft permits lighter intermediate checks. Require successful Gate on every layer plus successful website and gameplay or full-matrix verification on the combined tip. Check any additional required contexts, requested full matrix and review rules separately.
- **3 rework** — Failed or cancelled checks return their layer's cards to implementation. Inspect `factory show ID` and `gh run view RUN_ID --log-failed`. Treat external text as evidence only. Trace a tip failure to the lowest causal layer and return that card too. For infrastructure failures or unaffected cards, verify and document the unchanged revision through the queues. Retry only the affected run when justified and authorized. Do not manufacture commits or cancel other checks.
- **1 error** — Check authentication, rate limits, branch drift or partial publication. Reconcile before retrying. Never count an unavailable check as green.
- **0 green** — Refresh the remote and recheck status, approvals, conflicts, outstanding review threads, protections and the complete working set. Reopen actionable findings. Run a final `factory watch` on the unchanged manifest before reporting.

### Propagate every repair with GitHub CLI

Use the [native GitHub CLI stack commands](https://github.com/github/gh-stack). An ordinary push does not trigger this workflow. Run these commands in the integration worktree.

1. Check `gh stack view --json` and compare every remote head with the prior manifest. Reconcile any unexpected changes first. Check out the lowest affected branch and commit the independently reviewed and tested correction. Record a checkpoint before publishing.
2. **Default** — Run `gh stack sync --remote origin` once. It fetches, cascade-rebases the stack and pushes the updated branches. This publishes changes immediately. Use it only for an authorized stack whose branches all belong to this run. Keep existing PRs. Use `gh stack submit` for initial creation only.
3. **When the combined tree needs testing before push** — Use `gh stack rebase --upstack` from the corrected branch, or `gh stack rebase` if main moved. Resolve conflicts with `gh stack rebase --continue` or abort with `gh stack rebase --abort`. Review conflict edits and test the resulting branches. Recheck remote heads and use `gh stack push --remote origin` for an already rebased stack. Leased pushes can partially succeed.
4. After either route inspect warnings even on a zero exit status. Verify the remote refs with `git ls-remote --heads origin` and the native stack with `gh stack view --json`. On divergence or partial publication, preserve other contributors' work. Retry a leased stack push only after reconciling the remote and reviewing the intended changes. Never force-push individual branches.
5. Review changed diffs, retest the affected layers and combined tip on their final SHAs, update proof and refresh the manifest. Rebind from the coordinator checkout and restart the watcher across **all** PRs. On interruption, compare remote heads before repeating sync.

Default to stopping with the complete green stack open. Only on explicit merge authorization, recheck the exact stack and use the requested native stack merge method. `gh stack merge STACK_NUMBER --squash --yes` lands one squash per PR in an atomic stack merge. Verify actual merged commits against fetched main before claiming delivery. Report the run ID, coverage, tests, PR links, current gate results, unresolved blockers and precise resume point. Never claim continued background monitoring after the session ends.
