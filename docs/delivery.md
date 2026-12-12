# Deliver RustCraft from main

The [RustCraft workflow](../.github/workflows/ci.yml) publishes a numbered GitHub prerelease, a multi-platform server image in GitHub Container Registry (GHCR) and a download site on Cloudflare Workers. Players download archives directly from GitHub. The site never receives a GitHub credential.

## First deployment

1. Make sure the repository can run GitHub Actions and its policy permits the publishing job to write contents and packages. The workflow requests those permissions only for the publication job. It uses the built-in `GITHUB_TOKEN`. No separate release token is needed.
2. In Cloudflare, confirm the [workers.dev subdomain](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/). Use the existing `rustcraft` Worker only if it belongs to this project. For a new account, run `npm ci && npm run build` in `site`, then choose **Workers & Pages → Create application → Upload your static files**. Upload only `site/dist` and name the Worker `rustcraft`. Use a different name in [wrangler.jsonc](../site/wrangler.jsonc) if needed.
3. In **Settings → Access management → Account API tokens**, create a custom policy. Select **Specified Workers → rustcraft** and grant only **Individual Workers → Editor**. A [per-Worker token](https://developers.cloudflare.com/workers/authorization/workers/) can deploy updates to that existing Worker. No DNS permissions are needed.
4. In the GitHub repository, create the `rustcraft-site` environment. Under **Deployment branches and tags**, select **Selected branches and tags** and add just the `main` branch. Add the two environment secrets below and set the environment variable `RUSTCRAFT_SITE_URL` to the public Worker origin. The commands prompt for secret values. Never commit them.
5. Push to `main` or choose **Actions → RustCraft → Run workflow → main**. The site is public. Its download links respect GitHub access controls.

```sh
gh secret set CLOUDFLARE_ACCOUNT_ID --env rustcraft-site
gh secret set CLOUDFLARE_API_TOKEN --env rustcraft-site
gh variable set RUSTCRAFT_SITE_URL --env rustcraft-site --body 'https://rustcraft.<account-subdomain>.workers.dev'
```

With both secrets absent, GitHub publication still runs. The site is built and checked, and the job summary records the skipped deployment. With only one secret, the deployment job reports which is missing. GitHub releases remain available if a later Cloudflare step fails. For a failed deployment, fix the settings and rerun the failed job on the current main commit. A new workflow dispatch will create a new build.

## Website-only changes

Keep the entire change under `site/` to skip Rust, native packaging, Docker and release publication. The [change detector](../scripts/ci-scope.mjs) compares the whole pull request from its merge base or the entire push to `main`. Moving a file into or out of `site/` counts as a mixed change.

On a pull request, **Gate** requires the site checks to pass. It accepts skipped desktop and server jobs only for website-only changes. Other pull requests also require the Windows desktop checks and AMD64 server test. Pull requests never publish.

On `main`, the fast path builds the site once with the latest verified native tag and repository visibility. It runs the Node tests, Wrangler dry run and headless Chromium suite before the usual Cloudflare deployment and live check. Downloads and the server image stay on the same build.

The detector checks the release assets and the original run's publication and deployment jobs. If it cannot confirm promotion, or if any changes outside `site/` still need a release, it runs full CI. This covers a site push that supersedes an unfinished game build. **Run workflow** always runs the full matrix and publishes only on `main`.

## What a full push to main produces

| Stage | Evidence required |
| --- | --- |
| Desktop | Build the locked release workspace on Windows x64, Linux x64, Apple silicon and Intel Mac. Extract each archive and run the player’s offline survival test, directory health check, private agent connection and server checkpoint test. Verify Mac architectures and ad hoc signatures. On Windows also run format, Clippy, workspace tests and two graphical peers. |
| Server | Build on Linux AMD64 and ARM64. On each platform use the actual image to test a denied invite, two clients, chat, permissions, shutdown and recovery. The publish job loads the same saved images and checks each image’s source revision and platform before the first upload. |
| Site | Build local fonts and Tailwind CSS, run release integrity tests and a Wrangler dry run, then exercise the Worker with Chromium. |
| GitHub | Combine both server architectures and check the registry manifest. Write its digest into a standalone `compose.yaml`, pull it from GHCR and wait for a healthy server with a private invite. Publish the four native archives, Compose file and `SHA256SUMS.txt` together. Compare the uploaded sizes and SHA-256 digests against the staged files before advancing the image’s `main` tag. |
| Cloudflare | Rebuild against the verified release tag and repository visibility. With both secrets configured, deploy the static assets. With `RUSTCRAFT_SITE_URL` set, compare the live HTML to the built page and check response headers. A superseded commit skips publication. If main advances during upload, the finished prerelease stays available and the newer run takes over the `main` image tag and site. |

Tags use `main-<12-character commit>-<run ID>-<attempt>`. A fresh run does not overwrite a previous release. The player archives carry `Revision.txt`. Match clients and servers by release. The website pins the exact tag because GitHub’s default latest release can point to the legacy web edition. Mac archives have ad hoc signatures only. Developer ID signing, notarization and Windows publisher signing require separate credentials.

The workflow uses [standard hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) and is subject to the account’s Actions billing settings.

## Check a release locally

Git, the pinned Rust toolchain, PowerShell 7, Node.js 24 and Docker with Compose are required for the complete set of checks. Use the [development instructions](../README.md#development) to install the platform dependencies. From the repository root, substitute the native platform for `macos-arm64` below. Other values are `macos-x64`, `linux-x64` and `windows-x64`.

```sh
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets -- -D warnings
cargo test --locked --profile desktop --workspace
cargo build --locked --release --workspace
pwsh -File native/package.ps1 -Profile release -Platform macos-arm64
pwsh -File native/check-package.ps1 -Platform macos-arm64 -Graphical
./scripts/check-server-container.sh
```

Omit `-Graphical` on headless machines. The container script uses a disposable Compose project and a loopback port. It removes its own test saves. The [server guide](server.md) describes normal hosting and backups.

```sh
cd site
npm ci
npm run check
npx --no-install playwright install chromium
npm run test:browser
npm run dev
```

The local site defaults to the archived native preview and distinguishes its older protocol from the source build. To exercise production links without publishing, set `RUSTCRAFT_TAG` to a tag in the format above and `RUSTCRAFT_PRIVATE` to `true` or `false` before building. These inputs are public metadata. See [artwork and audio](../site/ARTWORK.md) for asset sources.

## Verify and recover

- Open the release from the job summary and compare all four platform links on the Worker to its tag. Confirm the checksums download and that an extracted player starts. A private release requires a signed-in browser with repo access.
- Save `compose.yaml` in an empty folder and follow [Start with Docker](server.md#start-with-docker). Verify two profiles can join and a restart preserves the world. Back up saves before upgrading.
- To revert the site, use the previous Worker version in Cloudflare’s deployment history. Players can always choose an earlier release manually. Download its matching Compose file, stop the running server and restore a compatible backup if needed. Changing the site never migrates saves.
- If any build or verification fails, investigate that job before retrying. The main publication step depends on the entire test matrix. A failed registry upload may leave a build-specific image, and a failed GitHub upload may leave a draft. Verify the job ID and release tag before cleaning up.

## When the project becomes public

The next deployment reads GitHub’s repository visibility and removes the sign-in notice automatically. No release mirror or proxy is necessary. GHCR [package visibility is separate](https://docs.github.com/en/packages/learn-github-packages/configuring-a-packages-access-control-and-visibility). Confirm the organization’s package policy and explicitly make `rustcraft-server` public if anonymous pulls are intended. Check a download and Docker pull signed out. Review the project license and third-party notices before changing visibility. Locally hosted fonts include their license files under `/fonts/`.
