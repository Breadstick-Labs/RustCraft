# RustCraft engineering handbook

For new feature work targeting a version, [start or resume the version stack](factory.md#start-a-versioned-feature-stack) before branching. Start with the row that matches the requested change. Read the linked code on your branch and choose a check that can fail for the reported reason. This handbook is for coding agents. For controlling a running game, see [playing through MCP](../../docs/agents.md).

## Find the owner of a change

| When the task involves… | Start here | Follow through to… |
| --- | --- | --- |
| Ticks, simulation ownership, crate boundaries | [Engine](engine.md) | The caller that actually advances the affected mode |
| Recipes, items, food, mobs, equipment | [Gameplay](gameplay.md) | Identity, action, inventory delta and persisted outcome |
| Chunks, structures, generation, upgrades | [World and saves](world.md) | Coordinate boundaries and a reopen of an existing world |
| Terrain, meshes, camera, HUD, controls | [Rendering and input](rendering.md) | The visible frame and the action it represents |
| Sound effects, volume, browser playback | [Audio](audio.md) | The triggering transition and duplicate suppression |
| Frame spikes, streaming, throughput | [Performance](performance.md) | Comparable stages on the same hardware |
| Previews, assets, camera shots, exports | [Studio](studio.md) | The exported result under a fixed look |
| Client and server state, reconnects, protocol | [Multiplayer](multiplayer.md) | Authoritative state and a second observer |
| Untrusted inputs, keys, reports, release trust | [Security](security.md) | Rejection behavior and [private disclosure](../../SECURITY.md) |
| Browser packaging, Worker, downloads | [Website](site.md) | The actual files staged in the built site |
| Regressions, local automation, visual checks | [Testing](testing.md) | One reproducible case and its machine verdict |
| A coordinated backlog, review queue or interrupted run | [Breadstick Factory](factory.md) | Current claims, exact revisions and the agreed delivery point |
| PRs, branches, CI routing, releases | [Delivery](delivery.md) | The exact revision and checks that ran |

## Start a session

1. Read the project instructions and assignment for this checkout. Confirm the target branch, allowed files, current owner and whether delivery is local or published. Preserve existing work.
2. Run the following from the repository root. Cargo defaults to the root package here. Use the affected package explicitly for focused tests and `--workspace` for the full workspace.

   ```sh
   git status --short --branch
   git worktree list
   git rev-parse HEAD
   cargo metadata --locked --no-deps --format-version 1
   ```

3. Check [platform setup](../../README.md#development) and [contributor requirements](../../CONTRIBUTING.md). Keep saves, captures, run logs and private research outside the patch. Use synthetic inputs and a scratch world for destructive scenarios.
4. State the expected outcome before editing. For a missing meal, for example, follow the item identity into the survival action, assert the stack and hunger changes, then check that reloading preserves them. Start at the first point where behavior diverges.

## Leave evidence another session can use

Record the base and tested commit, changed behavior, command, seed or fixture, observed result and remaining gaps. Include an exact rerun for a failure. Keep bulky evidence local and sanitize anything posted publicly. Flag changes to existing saves, network peers or release assets.

When you move an entry point, change a command or discover a new invariant, update the affected guide with the patch. Prefer a link to the source and a small failure case over copying a table or a release number. Check links and command selectors on the target revision. If guidance and behavior disagree, verify the contract in tests and call out the discrepancy.
