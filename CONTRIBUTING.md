# Contributing to RustCraft

You can help by reproducing a bug, answering a player's question, improving setup instructions or submitting a fix.

## Report a problem or suggest a change

[Search existing issues](https://github.com/Breadstick-Labs/RustCraft/issues?q=is%3Aissue) first, including closed reports. If you find a match, add any new details there. Otherwise [choose a bug report, feature request or support question](https://github.com/Breadstick-Labs/RustCraft/issues/new/choose). Keep each thread focused on one topic.

For world-specific bugs, back up your save before testing. Mention whether a fresh world with the same seed behaves differently. Remove tokens, private addresses and player information from logs and screenshots. [Report vulnerabilities privately](SECURITY.md).

## Submit a pull request

1. For larger changes, discuss the approach in an issue first. Check [help wanted](https://github.com/Breadstick-Labs/RustCraft/labels/help%20wanted) for ideas.
2. Fork the repository and create a branch from the latest `main`. Follow the [README](README.md) for platform setup.
3. Keep the patch focused. Add a regression test for a fix where practical. Leave local saves, logs and generated builds out of commits.
4. Run checks for the affected area. For Rust changes, use the pinned toolchain from the repository root.

```sh
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets -- -D warnings
cargo test --locked --profile desktop --workspace
```

For the website, run `npm ci` and `npm run check` inside `site/` with Node 24. For community forms and guides, preview the Markdown and verify links and form fields.

CI requires a higher workspace version for game changes. Coordinate the version with maintainers and keep Cargo.toml and Cargo.lock in sync. Community forms and guides can ship independently.

Open a pull request against `main`. Link the issue, describe what you tested and flag any checks you couldn't run. For changes to saves or multiplayer, explain how you checked existing worlds or client and server compatibility.

For item art and rendering changes, use [RustCraft Studio](docs/item-studio.md) to inspect the live models, export contact sheets and compare against a local baseline.

## Run a large workload with Codex

From a trusted checkout, give the [software factory](.agents/skills/software-factory/SKILL.md) a short goal like `$software-factory Fix survival food.` or paste a full specification. Codex checks existing work, asks about missing decisions such as the target release, and saves a private brief. It maps each requirement to work cards and prepares separate instructions for implementation, review and testing.

Include any decisions you already know. For example, `$software-factory Fix the food discovery backlog for the next available 1.5.x release. Track progress in a GitHub issue, stack PRs on main and watch until green.`

The coordinator assigns independent work, queues review and testing, and sends failed checks back for fixes. When requested, a single GitHub issue shows each item's stage, linked PR and gate progress. The stack stays open unless you request a merge.

All coordinators under one OS account share a single local dashboard. Run `node .agents/skills/software-factory/scripts/portal.mjs start` with Node 24 in each coordinator checkout to register or reconnect it. The first start prefers port 4377 and automatically finds a free port if needed. Later starts return the same homepage. Append a run ID to get a direct board link. The homepage shows progress across checkouts and lets you hide paused runs. Open a factory to inspect cards, reviews and test evidence.

The dashboard listens only on loopback and can display private local details. Keep it off shared networks. Run `node .agents/skills/software-factory/scripts/portal.mjs stop` to disconnect this checkout and all its runs. The last checkout to disconnect shuts down the dashboard. Saved work stays in each coordinator checkout.

Local GPU tests share a queue across worktrees and factories under one OS account. Standalone agents should check with other testers too. Run `node .agents/skills/software-factory/scripts/gpu.mjs status` to see reservations. From the repo root, for example, run `node .agents/skills/software-factory/scripts/gpu.mjs run standalone browser my-agent -- npm --prefix site run test:browser`. For manual play use `hold standalone browser my-agent` in a terminal, wait for acquisition, then close the clients and press Enter. The portal shows the active reservation and waiting agents. Tests launched outside the helper are invisible to the queue.

To continue an interrupted run in the same checkout, use `$software-factory resume <run-id>`. Find the run ID in the tracker or run `node .agents/skills/software-factory/scripts/factory.mjs list`. Keep `.worktrees/factory/` and the worker checkouts until delivery. Private evidence and recovery files stay local.

## Pull request checks

Game PRs compile workspace tests on Linux, run focused gameplay and networking regressions, check the WebAssembly build with Clippy, and test the website. Site-only changes use website checks. Lower layers of a native GitHub stack run formatting, metadata and tooling checks. The tip covers the combined changes.

For a higher-risk change, include `[full ci]` in the PR title before opening it or pushing the next commit. Use the tip for a stack. This adds Windows validation, the gameplay registry, package and server checks, and all browser gameplay replays. A game release on `main` always requires the full release matrix before publishing. CodeQL scans Actions, JavaScript/TypeScript, Python and Rust on pushes to `main` only. Keep GitHub default setup off while the advanced workflow is active.

## Credit and licensing

RustCraft by [Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft) is source-available for noncommercial use. Read the [RustCraft Noncommercial License](LICENSE) before submitting a patch. By submitting a contribution, you agree to license it under those terms and confirm you have permission to do so.

Use original work. Leave third-party game files, wiki extracts, research catalogs and private reference material out of commits. Identify any third-party work and its license in your pull request.
