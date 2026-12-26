# Website and browser delivery

Use Node.js 24 and run commands from the repository root. Edit source files under `site/`. The [builder](../../site/scripts/build.mjs) recreates `site/dist/` on each build.

## Trace a change

| Change | Source and checks |
| --- | --- |
| Landing page or layout | Edit [HTML](../../site/src/index.html) and [Tailwind input](../../site/src/theme.css). Add each new `{{field}}` to the builder's `fields` map or the build will fail. Files under [public](../../site/public/) copy directly into the site. |
| Download links | Use the names and `workspaceTag()` from [release.mjs](../../scripts/release.mjs). An explicit `RUSTCRAFT_TAG` must match the workspace. Keep native downloads usable with JavaScript disabled. |
| Search and sharing | [Metadata](../../site/scripts/metadata.mjs) generates canonical URLs, social cards, robots and sitemap entries. `RUSTCRAFT_SITE_URL` accepts an HTTPS origin without a path or query. Check both values of `playable`. |
| Media | [Hero](../../site/public/hero.js) and [gallery and music](../../site/public/play.js) handle the landing page. Preserve still images on playback failure and respect reduced motion. |
| Player startup | [Launch](../../site/public/play/launch.js) checks secure context and WebGPU before importing the player module and calling [`start(canvas)`](../../native/src/web.rs). Check canvas density and focus before changing [game input](rendering.md). |

[Wrangler](../../site/wrangler.jsonc) routes `/` and `/play/` to the [traffic Worker](../../site/traffic.mjs) first. It returns the asset response and uses `waitUntil` to count eligible GETs with status 200 or 304. Keep bot and prefetch exclusions. [D1](../../site/traffic.sql) groups counts by day, page and source. Keep raw referrers out of storage.

For a blocked asset or socket, check [response headers](../../site/public/_headers), the browser console and the request origin. Keep scripts local and preserve the CSP restrictions on Wasm and connections.

## Select a check

Run the focused Node tests for metadata or counting changes. For the full [site check](../../site/package.json), install locked dependencies first. It builds the site, runs the Node tests and performs a Wrangler dry run.

```sh
node --test site/tests/metadata.test.mjs site/tests/traffic.test.mjs
npm ci --prefix site
npm --prefix site run check
```

## Stage the player and Studio when needed

A site-only build can omit both apps. The builder drops `/play/` without `rustcraft_bg.wasm` and `/studio/` without both Studio JS and Wasm. Confirm the bundles before counting [game](../../site/tests/game.spec.js) or [Studio](../../site/tests/studio.spec.js) browser checks as coverage. Missing bundles can skip entire groups.

Opt in to the two Wasm builds after [toolchain setup](../../scripts/gameqa/README.md#prepare-the-checkout). [build-web.sh](../../scripts/build-web.sh) honors `CARGO_TARGET_DIR` while the site reads only `target/web`. Put the matching `wasm-bindgen` CLI on `PATH` or in `target/tools/bin` and use the default output location here.

```sh
CARGO_TARGET_DIR=target bash scripts/build-web.sh
npm --prefix site run build
test -s site/dist/play/engine/rustcraft_bg.wasm && test -s site/dist/studio/engine/studio_bg.wasm
```

Keep the two engines separate. A player visit should make no requests to `/studio/`. Rebuild after Rust changes to avoid testing stale snippets.

## Run a local browser case on demand

Build the site before testing. Install full Chromium for macOS WebGPU. [Playwright](../../site/playwright.config.js) starts local Wrangler on port 8793 with a test D1 database when `RUSTCRAFT_TEST_URL` is unset. Keep one worker for clipboard tests.

Check for GPU work outside the queue and wait for it to finish. For factory work, use the coordinator's GPU helper and assigned run, card and owner IDs in place of the standalone example.

```sh
unset RUSTCRAFT_TEST_URL
(cd site && npx --no-install playwright install chromium)
gpu=.agents/skills/software-factory/scripts/gpu.mjs
node "$gpu" status
node "$gpu" run standalone site my-agent -- npm --prefix site run test:browser -- website.spec.js --grep 'all downloads are from one native release'
```

Use [`website.spec.js`](../../site/tests/website.spec.js) with `--grep 'Worker serves the site'` for headers and 404 handling. Choose [`startup.spec.js`](../../site/tests/startup.spec.js) without a grep filter for the plain HTTP fallback. Report the exact filter and any skips. For gameplay changes, follow the [combined integration handoff](../../scripts/gameqa/README.md#run-game-integration-before-handoff).
