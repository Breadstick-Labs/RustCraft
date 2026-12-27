# Contributing to RustCraft

You can help by reproducing a bug, answering a player's question, improving setup instructions or submitting a fix.

Working with a coding agent? Start with the [RustCraft engineering handbook](.agents/guides/README.md). Pick the relevant subsystem to find its entry points, compatibility constraints and focused checks.

## Report a problem or suggest a change

[Search existing issues](https://github.com/Breadstick-Labs/RustCraft/issues?q=is%3Aissue) first, including closed reports. If you find a match, add any new details there. Otherwise [choose a bug report, feature request or support question](https://github.com/Breadstick-Labs/RustCraft/issues/new/choose). Keep each thread focused on one topic.

For world-specific bugs, back up your save before testing. Mention whether a fresh world with the same seed behaves differently. Remove tokens, private addresses and player information from logs and screenshots. [Report vulnerabilities privately](SECURITY.md).

## Submit a pull request

1. For larger changes, discuss the approach in an issue first. Check [help wanted](https://github.com/Breadstick-Labs/RustCraft/labels/help%20wanted) for ideas.
2. Fork the repository and branch from the latest `main` for standalone work. For a versioned feature, [find or start its Factory run and stack](.agents/guides/factory.md#start-a-versioned-feature-stack) before branching. Follow the [README](README.md) for platform setup.
3. Keep the patch focused. Add a regression test for a fix where practical. Leave local saves, logs and generated builds out of commits.
4. Start with the [focused checks](#check-game-changes) for the affected area. For Rust changes, also run these checks with the pinned toolchain from the repository root.

```sh
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets -- -D warnings
cargo test --locked --profile desktop --workspace
```

For the website, run `npm ci` and `npm run check` inside `site/` with Node 24. For community forms and guides, preview the Markdown and verify links and form fields.

CI requires a higher workspace version for game changes. Coordinate the version with maintainers and keep Cargo.toml and Cargo.lock in sync. Community forms and guides can ship independently.

Target `main` for standalone PRs and the version-only bottom PR. Each feature PR targets the preceding branch in its stack. Link the issue, describe what you tested and flag any checks you couldn't run. For changes to saves or multiplayer, explain how you checked existing worlds or client and server compatibility.

## Check game changes

While developing, contributors and standalone agents should use the smallest deterministic check that exercises the change. Run `python3 scripts/gameqa/qa.py check PROFILE` with `catalog`, `food` or `mobs`. For rendering, compare fixed [RustCraft Studio](docs/item-studio.md) previews or existing catalog exports against a local baseline. Add or update an automated scenario for any changed behavior that lacks coverage, including UI and input.

Before handoff, run `python3 scripts/gameqa/integration.py` **once per combined gameplay change or branch**. This expensive local suite builds the game and checks simulation, browser input, rendered output and saved state automatically. Skip per-edit runs and keep the suite out of CI. Preserve the required project checks above. See the [local game QA guide](scripts/gameqa/README.md) for setup and coverage.

Use the JSON verdict. On failure, rerun the named case with `python3 scripts/gameqa/integration.py --only NAME`. A passing run needs no manual playthrough or image review. Reserve human input for intentional design choices.

Local browser gameplay, native rendering, Studio captures and benchmarks share a GPU queue across worktrees and factories under one OS account. Check with active testers about unregistered runs and wait for release. Run `integration.py` directly so it can build on the CPU and queue only its GPU work. For separate GPU checks use the queue helper, as in this hotbar test after [browser setup](docs/delivery.md#check-a-release-locally).

```sh
gpu=scripts/gameqa/gpu.mjs
node "$gpu" status
node "$gpu" run standalone browser my-agent -- npm --prefix site run test:browser -- game.spec.js --grep 'browser wheel notches'
```

For interactive design work run `node "$gpu" hold standalone browser my-agent` in a terminal, wait for acquisition, then close the clients and press Enter. Run `node "$gpu" status` to see active reservations and waiting agents. Tests launched outside the helper are invisible to the queue.

## Run a large workload with Codex

For a backlog or milestone, use [Breadstick Factory](https://factory.breadsticklabs.com/) with the [RustCraft workflow](factory.yaml). You can work on ordinary patches without a Factory account.

1. Start a fresh session in this checkout. The [Breadstick Factory skill](.agents/skills/breadstick-factory/SKILL.md) ships with the repo. Try “$breadstick-factory Plan a RustCraft website change. Read the site guide and propose checks. Keep the plan here.”
2. To inspect or coordinate live work, [connect the agent](.agents/guides/factory.md#connect-once). Try “$breadstick-factory Verify the RustCraft connection and show outstanding decisions. Make no changes.”
3. Give each new feature or release its own run. For existing work, keep the run and current owner. Use independent review and testing for the same revision. Check delivery separately.

Use a RustCraft-scoped connection to share approved status summaries. Keep briefs, worktree details, test evidence and keys private. GitHub issue tracking, publishing PRs and merging each need their own authorization.

## Pull request checks

Game PRs compile workspace tests on Linux, run focused gameplay and networking regressions, check the WebAssembly build with Clippy, and test the website. Site-only changes use website checks. Lower layers of a native GitHub stack run formatting, metadata and tooling checks. The tip covers the combined changes.

For a higher-risk change, include `[full ci]` in the PR title before opening it or pushing the next commit. Use the tip for a stack. This adds Windows validation, the gameplay registry, package and server checks, and all browser gameplay replays. A game release on `main` always requires the full release matrix before publishing. CodeQL scans Actions, JavaScript/TypeScript, Python and Rust on pushes to `main` only. Keep GitHub default setup off while the advanced workflow is active.

## Credit and licensing

RustCraft by [Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft) is source-available for noncommercial use. Read the [RustCraft Noncommercial License](LICENSE) before submitting a patch. By submitting a contribution, you agree to license it under those terms and confirm you have permission to do so.

Use original work. Leave third-party game files, wiki extracts, research catalogs and private reference material out of commits. Identify any third-party work and its license in your pull request.
