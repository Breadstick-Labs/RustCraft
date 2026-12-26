# Studio previews, scripts and exports

Run commands from the repository root. [Studio](../../docs/item-studio.md) runs in a temporary world. [Its entry point](../../native/src/studio.rs) includes [shared engine modules](../../native/src/studio_engine.rs) so previews use the game's landscape, actor and hand passes. Keep game startup, save slots, networking and updates out of this path.

## Find the source of a mismatch

- **Wrong model or pose.** Start at [CLI dispatch](../../native/src/renderer/studio.rs). The [catalog](../../native/src/renderer/studio/catalog.rs) separates stacks like `260:0` from placed states like `'#286'`. Quote the latter in a shell. Counts, wear and enchantments are slot overlays. Check [actor options](../../native/src/renderer/studio/actors.rs) for case-sensitive mob and projectile keys. [Structures](../../native/src/renderer/studio/structures.rs) use their own camera presets.
- **Desktop and export differ.** Compare the [interactive controls](../../native/src/renderer/studio/ui.rs) and [batch exporter](../../native/src/renderer/studio/export.rs) with the same look, pack and view. For shifted rows, check [GPU readback](../../native/src/renderer/studio/readback.rs). WGPU pads rows to the copy alignment. RGBA output needs exactly four bytes per pixel.
- **Timing changes after a cut.** Follow [`Script::compile`](../../native/src/renderer/studio/cinema/packs.rs) through [`Scene::advance`](../../native/src/renderer/studio/cinema/direction.rs). The [reader](../../native/src/renderer/studio/cinema/reader.rs) reloads the scene and replays from shot-local zero on a backward seek or shot change. Test a direct seek and sequential playback of the same output frame.
- **A browser preview stalls.** The [editor](../../site/public/studio/studio.js) discards superseded seeks and serializes requests to the [module worker](../../site/public/studio/renderer.js). Only one call can borrow the [Wasm reader](../../native/src/renderer/studio/cinema/browser.rs) at once. Preserve the draft when replacing the worker. Use the [queued site example](site.md#run-a-local-browser-case-on-demand) with both bundles and `studio.spec.js --grep 'change the Bench camera'`.
- **Agent save fails.** The [stdio tools](../../docs/studio-agents.md) work on names within the configured directory. Read the destination again and supply its current digest as `expected_sha256` before replacing a file. An omitted directory permits examples and in-memory drafts.

## Start with CPU checks

The [Cargo manifest](../../native/Cargo.toml) disables the standalone binary's test harness. Enable `item-studio` and run shared tests in `rustcraft-native`. Confirm the filter selects a test.

```sh
cargo test --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-native preview_options_reject_unsupported_cameras_and_actions
cargo test --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-native expressions_tracks_and_cues_share_a_local_clock
```

To reproduce a [script](../../docs/shot-scripting.md) issue, build the optional binary and rehearse [First Flight](../../examples/shots/flight.shot). The [rehearsal](../../native/src/renderer/studio/cinema.rs) reports each shot's frame count and final scene digest. Use `"$studio" --smoke-test` for all bundled examples.

```sh
cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
studio="${CARGO_TARGET_DIR:-target}/desktop/rustcraft-studio"
"$studio" check examples/shots/flight.shot
```

## Compare one pose on demand

For [frame tool](../../scripts/gameqa/frames.mjs) changes, use Node.js 24, `npm ci --prefix site` and `node --test scripts/gameqa/frames.test.mjs`. These fixtures and comparisons of existing captures run offline.

For new captures, build the trusted baseline in a separate checkout with a separate target directory. Record both revisions, GPU, driver and backend. Match the machine, look and pose on both sides. The host fields in `frames.json` cover only platform, architecture and the backend override.

Check for GPU work outside the queue and wait for it to finish. Factory workers use the coordinator's GPU helper and assigned run, card and owner IDs. The standalone example selects a walking young sheep on frame 7. Use new local output paths for every run.

```sh
before=../rustcraft-base/target/desktop/rustcraft-studio
gpu=.agents/skills/software-factory/scripts/gpu.mjs
node "$gpu" status
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$before" --case actor --out target/gameqa/actor-base
node "$gpu" run standalone frames my-agent -- node scripts/gameqa/frames.mjs capture --studio "$studio" --case actor --out target/gameqa/actor-new
node scripts/gameqa/frames.mjs compare --baseline target/gameqa/actor-base --candidate target/gameqa/actor-new --out target/gameqa/actor-diff
```

Replace `actor` on both commands with `item`, `block` or a quoted pose such as `'mob:Wolf iso'`. Comparison checks decoded RGBA exactly. Exit 1 flags blank or changed frames. For changes, use the pixel count, maximum channel delta and zero-based bounds in `report.json`. Exit 2 points to invalid inputs, incompatible evidence or a failed command.

Keep the original baseline. Record the failing key and verify intentional differences before saving a new one. Add a case for uncovered poses. For whole catalog exports, use [`qa.py studio`](../../scripts/gameqa/README.md#catalog-exports). For film takes, use `rustcraft-studio compare BASE TAKE`.
