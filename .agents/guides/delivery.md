# Deliver a change

[Handbook](README.md) · [Contributing](../../CONTRIBUTING.md) · [Release runbook](../../docs/delivery.md) · [Breadstick Factory](factory.md)

For versioned features, follow the [version-first procedure](factory.md#start-a-versioned-feature-stack) before creating a branch. Only the bump PR targets main.

## Protect work in progress

- Check `git status --short --branch`, `git worktree list` and the assigned base SHA. Check the remote and open PRs before publishing. When resuming, reconcile existing claims and local commits first. A concurrent feature may own the same version or generated inputs.
- Use the assigned worktree. Stage explicit paths, inspect `git diff --cached` and run `git diff --cached --check`. Keep machine-specific instructions, scratch worlds, credentials, generated reports and local evidence private.
- In a factory run, only the coordinator integrates and publishes. Implementers provide a commit and proof. A different agent reviews that revision read-only. A fresh tester independently verifies it. Repeat review and testing after repairs. Use the [queue](testing.md) for GPU work.

## Understand what will run

Inspect [scope selection](../../scripts/ci-scope.mjs) alongside the [workflow](../../.github/workflows/ci.yml). Check both the PR base and the whole change from the target branch. A passing intermediate gate alone says little about the assembled game.

| Change | What to verify |
| --- | --- |
| Gameplay or other release input | Confirm the planned version, compatibility and [workspace checks](../../CONTRIBUTING.md#submit-a-pull-request). The normal game PR runs quick checks. A game push to main runs the release matrix. |
| Native stack | Lower layers check formatting, locked metadata and tooling. The tip exercises the combined tree. For high risk use `[full ci]` on the tip before opening it or its next push. |
| Website or license | Exercise the [built site](site.md). Publication depends on an eligible existing release. |
| Factory definitions, QA tools, handbook Markdown or community files | Check the exact path lists. Maintenance PRs run Gate without publishing. Any mixed game changes still require game checks on the combined tree. |

A file extension alone does not determine release scope. For example, adding a guide under `.agents/guides/` and editing a game content table together affects the game. Exercise scope logic from the root with Node 24.

```sh
(cd site && node --test tests/ci-scope.test.mjs tests/changelog.test.mjs tests/release.test.mjs)
node --test scripts/gameqa/gpu.test.mjs
```

For release-producing work, coordinate the version in [Cargo.toml](../../Cargo.toml) under `[workspace.package]`, refresh [Cargo.lock](../../Cargo.lock) and review the [changelog](../../docs/delivery.md#review-the-changelog). Check against current stable tags with `git tag --list 'v*' | node scripts/release.mjs check` after fetching tags. Recheck when main advances. A tooling-only task needs no speculative version bump.

## Handoff and landing

1. Review the full diff and test the integrated revision. Record the exact SHAs, relevant commands, results and known gaps. Reference the ticket and flag migration or compatibility effects. Observe the requested stopping point.
2. For a requested native stack, follow the [stack procedure](factory.md#deliver-a-native-stack). Confirm each remote head, base and position. Check all gates plus combined gameplay and website jobs on the tip. Recheck review threads, conflicts, approvals and protections.
3. After a base change or repair, inspect the new diff, retest affected revisions and verify the new heads. Preserve unrelated work. Merge only with authorization. Verify landed trees against the tested stack and check the resulting main workflow. Keep release and deployment actions within the approved scope.
