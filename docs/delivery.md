# Deliver RustCraft

On `main`, the [RustCraft workflow](../.github/workflows/ci.yml) publishes a stable GitHub release, a multi-platform server image in GitHub Container Registry (GHCR) and a download site on Cloudflare Workers. Players download archives directly from GitHub. The site never receives a GitHub credential.

## Run a nightly

In [Actions → RustCraft → Run workflow](https://github.com/Breadstick-Labs/RustCraft/actions/workflows/ci.yml), select the branch containing this workflow and leave **channel** on **nightly**. The CLI equivalent before this workflow lands on main is

```sh
gh workflow run ci.yml --ref ci/manual-nightly -f channel=nightly
```

After it lands, use `--ref main`. The workflow branch supplies delivery code. The channel selects the source.

- **nightly** follows the highest open `version/MAJOR.MINOR.PATCH` PR targeting main through its native GitHub stack. All layers must be in this repository. A missing or changing layer stops the run. With no open version stack it builds main.
- **nightly-main** builds main even when another version is in progress.
- **stable** on main runs the production release or site retry. Pushes to main retain their automatic behavior.

The first job records one commit. The normal full matrix builds and tests that revision. Only the final nightly job can publish a GitHub prerelease. Each run gets a distinct `nightly-RUN-ATTEMPT` tag and verified checksums. This leaves the stable updater, server image tags, production Worker and traffic database alone. The [nightly site](https://rustcraft-preview.breadsticklabs.com/) includes [Play](https://rustcraft-preview.breadsticklabs.com/play/), [Studio](https://rustcraft-preview.breadsticklabs.com/studio/) and matching player, Studio and server tools for Windows, Linux and both Mac architectures. Back up worlds before testing. Browser saves belong to the nightly origin.

Check **Publish nightly downloads and preview** for the release and verified site links. For a new tip dispatch again. A failed build leaves the previous preview in place. If Pages fails, check the latest deployment against the two files on `nightly-site` and retry that deployment. Before updating Pages, the workflow downloads every public archive and the checksums without signing in and compares them byte for byte with the build. After deployment it checks live HTML, security headers and both Wasm binaries.

If a runner is unavailable, wait for the run to finish and use **Re-run jobs** on that job. This retains the selected revision and successful packages. A retry of the Apple silicon job requests the other standard macOS image. A fresh dispatch selects the latest source again.

Follow the [rustcraft-preview deployment history](https://github.com/Breadstick-Labs/RustCraft/deployments/rustcraft-preview) for the selected commit, run log and preview link. The two status jobs use the GitHub Deployments API so a dispatch from a different branch still records the built SHA. The deployment succeeds only after public verification. These jobs need `deployments: write` and do not use any environment secrets.

### Cloudflare Pages configuration

Add `rustcraft-preview.breadsticklabs.com` as a custom domain on `rustcraft-nightly` and point its proxied CNAME at `rustcraft-nightly.pages.dev`. Verify HTTPS before publishing. Browser saves on the original Pages hostname remain on that origin.

The `rustcraft-nightly` Pages project builds only the `nightly-site` branch of this public repository. Disable preview branches and PR comments, use the repository root and set the output directory to `dist`. No Cloudflare credentials are passed to Actions. The branch stores only a prerelease tag and the SHA-256 of the site archive. Configure this build command in Pages.

```sh
mkdir dist && grep -Ex 'nightly-[0-9]+-[0-9]+' release.txt && curl --retry 5 --retry-all-errors -fsSL "https://github.com/Breadstick-Labs/RustCraft/releases/download/$(cat release.txt)/RustCraft-site.tar.gz" -o site.tar.gz && sha256sum -c site.sha256 && tar -xzf site.tar.gz -C dist && test ! -e dist/_worker.js
```

### Nightly refresh

Pages did not automatically build pushes from GitHub Actions. After the branch update, [the refresh script](../scripts/refresh-nightly.sh) requests a short-lived GitHub OIDC token. A [dedicated Worker](../scripts/nightly-refresh/index.mjs) verifies the signature, issuer, audience, repository ID and manual workflow identity before calling a single Pages deploy hook. The caller cannot supply a branch or an archive. The publishing job then checks the public site against the build.

For a new installation, create a **Nightly Actions** deploy hook in the nightly Pages project for `nightly-site`. Store its URL only as the Worker's `PAGES_DEPLOY_HOOK` secret. Keep subrequest tracing off because the hook URL is a credential. From the repository root, with Wrangler authenticated to the account, run

```sh
npm ci --prefix site
cd scripts/nightly-refresh
npm ci --ignore-scripts
node --test
../../site/node_modules/.bin/wrangler deploy
../../site/node_modules/.bin/wrangler secret put PAGES_DEPLOY_HOOK
```

Keep the audience in the Worker and the origin in the refresh script equal to the Worker's HTTPS origin. If a refresh fails after the manifest push, retry the deployment in Pages using the same manifest.

## First deployment

1. Make sure the repository can run GitHub Actions and its policy permits the publishing job to write contents and packages. The workflow grants package writes only to stable publication and contents writes only to the two publishing jobs. It uses the built-in `GITHUB_TOKEN`. No separate release token is needed.
2. In Cloudflare, confirm that the `rustcraft` Worker belongs to this project and serves the custom domain `rustcraft.breadsticklabs.com`. For a new account, run `npm ci && npm run build` in `site`, then choose **Workers & Pages → Create application → Upload your static files**. Upload only `site/dist`, name the Worker `rustcraft` and connect the custom domain. [wrangler.jsonc](../site/wrangler.jsonc) disables public preview URLs for this production Worker.
3. In **Settings → Access management → Account API tokens**, create a custom policy. Select **Specified Workers → rustcraft** and grant only **Individual Workers → Editor**. A [per-Worker token](https://developers.cloudflare.com/workers/authorization/workers/) can deploy updates to that existing Worker. No DNS permissions are needed.
4. In the GitHub repository, create the `rustcraft-site` environment. Under **Deployment branches and tags**, select **Selected branches and tags** and add just the `main` branch. Add the two environment secrets below and set the environment variable `RUSTCRAFT_SITE_URL` to the public Worker origin. The commands prompt for secret values. Never commit them.
5. Push to `main` or choose **Actions → RustCraft → Run workflow → main → stable**. The site is public. Its download links respect GitHub access controls.

```sh
gh secret set CLOUDFLARE_ACCOUNT_ID --env rustcraft-site
gh secret set CLOUDFLARE_API_TOKEN --env rustcraft-site
gh variable set RUSTCRAFT_SITE_URL --env rustcraft-site --body 'https://rustcraft.breadsticklabs.com'
```

Production deployment requires both secrets and `RUSTCRAFT_SITE_URL`. Missing configuration fails the deployment job. After deployment, the job checks the live release against the downloaded build. GitHub releases remain available if a later Cloudflare step fails. For a failed deployment, fix the settings and rerun the failed job on the current main commit. After publication a new dispatch reuses the release when the game tree is unchanged.

## Release version

Set `version` in the root [Cargo.toml](../Cargo.toml) under `[workspace.package]`. All crates inherit that number. The first stable release after `v1.0.0-preview.1` is `v1.0.0`. Follow [Semantic Versioning](https://semver.org/) for later releases. Increment the patch for a compatible fix, the minor for compatible features or the major for incompatible changes to the supported interfaces. Reset lower components to zero. Check client/server compatibility and save migration needs before choosing the bump.

Every release-producing pull request must advance the version beyond **all** existing stable `vMAJOR.MINOR.PATCH` tags. Run these checks after editing the manifest and commit the updated lockfile. Recheck after another game PR merges.

```sh
cargo check --workspace
git tag --list 'v*' | node scripts/release.mjs check
```

The release job creates the tag at the tested commit. A retry can resume a matching draft for that commit. Published archives are never replaced. A fix to a shipped game goes in a new version. The same number appears in the desktop packages, registry, website and latest GitHub release.

To keep build minutes down, group related features for the same version in one pull request. Run the relevant local checks before opening it. A push to an open pull request runs Gate again, and merging a game change into `main` starts the full platform build and publication workflow.

## Review the changelog

Before merging, read the **Check changed paths and release** job summary on the game pull request. It shows the release body with the proposed changes, merged PRs since the previous stable tag, the workspace version and the current UTC date. To check the same history and local notes before opening a PR, fetch the main branch and tags, authenticate the GitHub CLI and run `node scripts/changelog.mjs --preview`. The local preview omits the pending PR link until it has a number.

The generator follows the first parent of `main` and links the merged PR for each change. It groups bug fixes and compatibility changes by title or label and treats other player-facing changes as features. Use `bug`, `feature` or `compatibility` to clarify a title. Use `skip-changelog` to exclude internal work. Maintenance, dependency and CI labels and common tooling prefixes such as `ci:` and `chore:` are filtered automatically.

For clearer wording or upgrade steps, edit `docs/releases/MAJOR.MINOR.PATCH.md` in the release PR. Use one bullet per line under these headings. An unnumbered bullet refers to the PR supplying the notes. A trailing `(#58)` replaces that merged PR’s automatic title. A line containing `<!-- omit #66 -->` excludes that PR for this version. Use absolute links to files at the release tag.

```md
## Features

- Watch **Before Nightfall** on the homepage. (#58)

## Fixes

- Join a server from the official game site with its default settings.

## Compatibility

- Back up every world before upgrading. Use matching clients and servers.
```

Review the updated preview after editing. The publishing job regenerates the body from the tested main commit. A retry replaces the body of the matching unpublished draft in full and checks the text alongside the uploaded file digests. It never appends a second entry to an existing release.

## Website-only changes

Keep changes entirely under `site/` to skip native builds, server tests and release publication. The [change detector](../scripts/ci-scope.mjs) compares the whole pull request from its merge base or the entire push to `main`. Moving a file into or out of `site/` counts as a mixed change.

On a pull request, **Gate** requires website checks to pass. Game changes also require packaged builds of the game and RustCraft Studio on Windows and Linux, Windows workspace tests, an AMD64 server smoke test and the browser build with a matching test server. Two graphical clients join a local host on each desktop platform under test. Windows runs DirectX 12 and Linux runs Vulkan under Xvfb. Pull requests never publish.

Windows packaging, workspace tests and registry checks run independently. The registry job runs the exhaustive mining test once with report collection enabled. The workspace job excludes that duplicate and uses the test profile with optimization level 1. Game builds share the built site and matching server across four browser runners. Each runner executes one test at a time to isolate clipboard and server state. Gate and publication require every applicable job to pass.

If a site edit merges while a game build is running, the tested game commit can still publish when it is an ancestor of `main` and only site or maintenance files changed. The queued site run then deploys the newer website against that release. Newer game changes or divergent history block both older publications. Maintenance edits alone leave both eligible.

On `main`, site changes, retries and manual runs can reuse GitHub’s latest stable release. The detector checks the release tag, commit, tree outside `site/` and the complete set of uploaded assets with digests. If it cannot establish a match, it runs full CI with the version check. This recovers a canceled or failed game build on the next site push. The deployment job downloads and verifies the browser archive from the chosen release, builds the site and checks it in Chromium before a website-only deployment.

## What a full push to main produces

| Stage | Evidence required |
| --- | --- |
| Desktop | Build the locked release workspace on Windows x64, Linux x64, Apple silicon and Intel Mac. Extract each archive and test offline survival, private agent connection and server recovery. Verify Mac architectures and ad hoc signatures. Check two graphical peers on Windows and Linux. On Windows also check format, Clippy and workspace tests. |
| RustCraft Studio | Verify each extracted app, its actor catalog and the bundled guides. Match the built-in and editable scripts by scene digest and check the bundled Workshop script through MCP. Windows and Linux also compare a short recording to a separate seek across a block break. Linux verifies WebM and MP4 exports. |
| Server | Build on Linux AMD64 and ARM64. On each platform use the actual image to test a denied invite, two clients, chat, permissions, shutdown and recovery. Check both images’ source revisions and platforms before upload. |
| Browser and site | Lint and build the WebAssembly client, package its JS bindings and engine, build the matching server and run the website checks. Test a saved world, a browser joining a private server, media playback and downloads in Chromium. |
| GitHub | Combine both server architectures. Pin the digest in a standalone `compose.yaml`, pull without credentials and wait for a healthy server with a private invite. Stage four player archives, four Studio archives, four standalone tools archives, `RustCraft-web.tar.gz`, Compose and `SHA256SUMS.txt` in a draft. Compare uploaded sizes and SHA-256 digests. Promote the tested image under the version, `main` and `latest`, publish the stable release and check GitHub’s latest release again. |
| Cloudflare | Rebuild against that release, verify the downloaded web engine archive and deploy the static assets with both secrets configured. Compare live home and game HTML, security headers and WebAssembly bytes to the build. Superseded commits skip deployment. |

The packaging script accepts an absolute `-OutputDirectory` or a path relative to the repository root. The default is `dist`. When checking a custom output folder, pass the same absolute path to `check-package.ps1 -Directory`.

[RustCraft Studio](item-studio.md) ships in `RustCraft-studio-<platform>` archives. The [Studio packager](../scripts/package-studio.ps1) includes the creator guides and example scripts in the same relative paths as this repository. It checks the extracted application from a temporary folder without a game installation before copying the tested archive to the output directory. For a pull request, download the `native-studio-<runner>` artifact to try Studio separately. The game updater only installs player archives.

The [Studio checks](../scripts/check-studio.ps1) run the extracted app with `--mcp` over standard input and output. They initialize the read-only server, list its tools and call `check_script` on `example:workshop`. See [Studio and agents](studio-agents.md) for the client setup.

The Linux runner installs FFmpeg after checking the game package. For the same [video export](studio-video.md) check locally, add `-Video` to the Studio packaging command below. It needs a graphics adapter, FFmpeg with `libvpx-vp9` and `libx264`, and ffprobe. The check saves single movies in a folder with existing files, verifies the codecs, dimensions, frame rates and decoded frame counts, and checks the same loop against the movies and PNGs from the `film` command. The archives include no encoder. The default package checks and PNG export work without FFmpeg.

For a local Intel Studio check on Apple silicon, build with `--target x86_64-apple-darwin` and pass `-Platform macos-x64` to the Studio packager. That combination reads the Intel target directory and requires Rosetta to run the extracted app. Both Mac builds undergo architecture and signature checks.

The player archives keep their original filenames for the in-game updater. The matching `RustCraft-tools-<platform>` archives contain the server and agent. All three sets of desktop archives carry `Version.txt` and, in CI, `Revision.txt`. Each desktop and web archive includes the project `LICENSE`. Each macOS app also has a copy under `Contents/Resources`. The package check compares raw archive entries with the expected file list before extracting them. This catches AppleDouble sidecars that macOS may hide. Both container images include it at `/usr/share/doc/rustcraft/LICENSE`. Match clients and servers by release. Mac archives have ad hoc signatures only. Developer ID signing, notarization and Windows publisher signing require separate credentials.

The workflow uses [standard hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) and is subject to the account’s Actions billing settings.

## Desktop updates

The [native updater](../native/src/updates.rs) reads the [latest public GitHub release](https://api.github.com/repos/Breadstick-Labs/RustCraft/releases/latest) over HTTPS. Every stable release must include all four player archives in [the release allowlist](../scripts/release.mjs). The client matches its own OS and CPU architecture, checks for a strictly newer stable version and constructs the same tagged download link as the website. It sends no GitHub credentials, world data or player identifiers. The title screen stays usable if GitHub is offline or rate-limits the request.

Only a player request downloads the archive. The updater checks its exact size and SHA-256 against GitHub’s asset metadata before reading any entries. The release job compares that digest with the archive used to produce `SHA256SUMS.txt`. This checks integrity and relies on the repository and GitHub for trust. It does not authenticate the publisher independently.

**Install and restart** stages only the expected packaged client files beside the running copy. Keep the filenames and Mac bundle layout in [package.ps1](../native/package.ps1) and [the updater](../native/src/updates/package.rs) in sync. Check the archive’s `Version.txt` and the staged executable’s `--version` before replacing anything. Linux and macOS exchange the file or bundle atomically. Windows renames the running executable and lets the restarted client remove it after exit. A failed launch request restores the previous copy. An unsupported layout or read-only installation needs a manual download.

For [publisher signing](https://github.com/Breadstick-Labs/RustCraft/issues/60), sign and verify the final platform payloads before computing archive digests. Require verification in the release job before publication and on the client **before running the staged executable**, including its version probe. Keep the existing archive checks and manual downloads.

## Check a release locally

Git, the pinned Rust toolchain, PowerShell 7.3 or later, Node.js 24 and Docker with Compose are required for the complete set of checks. Use the [development instructions](../README.md#development) to install the platform dependencies. From the repository root, substitute the native platform for `macos-arm64` below. Other values are `macos-x64`, `linux-x64` and `windows-x64`.

```sh
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets --features rustcraft-native/item-studio -- -D warnings
cargo test --locked --profile desktop --workspace --features rustcraft-native/item-studio
cargo build --locked --release --workspace
pwsh -File native/package.ps1 -Profile release -Platform macos-arm64
pwsh -File native/check-package.ps1 -Platform macos-arm64 -Graphical
cargo build --locked --release -p rustcraft-native --features item-studio --bin rustcraft-studio
pwsh -File scripts/package-studio.ps1 -Platform macos-arm64 -Profile release -Graphical
cargo test --locked --profile desktop -p rustcraft-native updates::install::tests::local_package -- --ignored --exact --nocapture
./scripts/check-server-container.sh
```

The update test runs a disposable client from a temporary folder, forces a failed restart, verifies rollback and then installs and smoke-tests the package in `dist/`. Windows CI runs it with every native build. To check all four current public downloads without running them, use `cargo test --locked --profile desktop -p rustcraft-native updates::release::tests::published_clients -- --ignored --exact --nocapture`.

For a headless Linux check, install `mesa-vulkan-drivers`, `xvfb` and `xauth` on Ubuntu. After packaging, run `WGPU_BACKEND=vulkan xvfb-run -a pwsh -NoProfile -File native/check-package.ps1 -Platform linux-x64 -Graphical`. This exercises the compiled terrain shaders during a real session. Omit `-Graphical` and `-Video` when running without a graphics adapter. The player check still exercises offline play and services. The Studio check still runs the example scripts without rendering. The container script uses a disposable Compose project and a loopback port. It removes its own test saves. The [server guide](server.md) describes normal hosting and backups.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --root target/tools --version '=0.2.130' wasm-bindgen-cli
./scripts/build-web.sh
cargo build --locked --profile desktop -p rustcraft-net --bin rustcraft-server
cd site
npm ci
npm run check
npx --no-install playwright install --only-shell chromium
npm run test:browser
npm run dev
```

Keep the CLI version equal to `wasm-bindgen` in [native/Cargo.toml](../native/Cargo.toml). The site uses the workspace version and includes **Play in browser** when `target/web` exists. The separate [Studio workspace](browser-studio.md) is included when the Studio bindings and Wasm are present in `target/web/studio/`. A site-only checkout can build the landing page without either engine. CI checks `RUSTCRAFT_TAG` against the workspace version and sets `RUSTCRAFT_PRIVATE` from the repository visibility. See [artwork and audio](../site/ARTWORK.md) for asset sources.

## Verify and recover

- Open the release from the job summary and compare the four player, four Studio and four tools links on the Worker to its tag. Confirm the checksums download and launch the extracted game and Studio independently. A private release requires a signed-in browser with repo access.
- Save `compose.yaml` in an empty folder and follow [Start with Docker](server.md#start-with-docker). Verify two profiles can join and a restart preserves the world. Back up saves before upgrading.
- To revert the site, use the previous Worker version in Cloudflare’s deployment history. Players can always choose an earlier release manually. Download its matching Compose file, stop the running server and restore a compatible backup if needed. Changing the site never migrates saves.
- If any build or verification fails, investigate that job before retrying. The main publication step depends on the entire test matrix. A failed registry upload may leave a build-specific image, and a failed GitHub upload may leave a draft. Verify the job ID and release tag before cleaning up.

## Public pulls

Repository visibility and [package visibility](https://docs.github.com/en/packages/learn-github-packages/configuring-a-packages-access-control-and-visibility) are separate. The `rustcraft-server` package is public. Verify a release using an empty Docker configuration and the version printed on the site. The published Compose file pins the same image by digest.

```sh
docker --config "$(mktemp -d)" pull ghcr.io/breadstick-labs/rustcraft-server:1.0.0
```
