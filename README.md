# Faultglass

Double-click **Faultglass.html** to play a side-view survival game in Edge, Chrome, or Firefox. Everything runs offline. Choose **New Game**, enter a seed, then select **Create World**. Leave the seed blank for a random island. Your explorer starts in an amber helmet on a dry terrace.

## Your first expedition

Walk toward a lake and mine the bank to collect your first stone. A strike removes up to nine solid or granular cells in a three-by-three square. Each cell goes into your inventory. Select Stone and place individual cells to build a step or patch a breach. Work within ten cells of your body. The aiming square turns dashed beyond reach. You can only place into empty space outside your body.

The camera follows you over ridges and into caves. Walk over low steps or jump higher ledges. In water, your body rises toward the surface. Swim up for air or dive to explore. The air gauge appears underwater. After eight seconds without air you begin losing health. Heat within two cells of lava or contact with hot ground also causes damage. Breathe freely away from hazards to recover. If you die, you return to a dry foothold with your pack intact. A collapse can bury you, so leave a way out when cutting a support.

| Control | Action |
| --- | --- |
| A/D or left/right arrows | Walk |
| Space, W or up arrow | Jump or swim up |
| S or down arrow | Dive |
| Left mouse button or tap | Use the selected Mine or Place tool |
| Right mouse button | Place the selected material |
| Hold the pointer and drag | Continue cutting or laying cells |
| 1–7 or an inventory slot | Select stone, clay, sand, gravel, ice, basalt or glass |
| I/J/K/L | Move the aiming square up, left, down or right |
| F / G | Mine / place at the aiming square |
| Escape / Game menu | Pause, resume, export, or save and quit |

On a phone, hold the movement buttons below the pack. Use a second finger to jump or swim while walking. Select Mine or Place and tap the island to work.

## Worlds and saves

Generator v1 builds the same 640 × 256 island from the same text seed on native Rust and WebAssembly. Seeds accept up to 16 KiB of UTF-8. Each new game gets a separate local slot, including games with the same seed.

Faultglass saves to this browser every five seconds during play, when the page is hidden, and through **Game menu → Save & Quit**. Choose a slot in **Load Game** to restore the exact frame, then select **Resume exploration**. Local saves belong to the browser and file location. For a portable copy, select **Game menu → Export Save**. Open it as a new slot with **Load Game → Import Save**. If local storage is full, export and verify the download before choosing **I saved the export · Quit**.

The v2 file starts with `FGLS` and seven little-endian 32-bit fields for format, generator, width, height, tick, RNG and UTF-8 seed length. The seed and run-length-encoded materials, bonds, heat and erosion follow. The explorer record stores fixed-point position and velocity (sixteenths of a cell), facing, health, air, selected slot, deaths, emergency rope state and seven inventory counts. A little-endian FNV-1a checksum covers the preceding bytes. Loading a v1 file preserves its geology, RNG and clock, and finds a dry place for a new explorer with an empty pack. If the entire island lacks safe footing, an emergency rope above the terrace supports the explorer.

## The living island

Ridges and lakes cover chambers of groundwater and deep lava. Some seeds have a shallow volcanic vent. A day lasts 3,600 ticks, or two minutes at normal speed. Sunlight warms exposed ice. Cold predawn air can freeze an open pool, while a cave roof shelters the water beneath it. The island uses its existing water and lava throughout play.

Moving water erodes clay into sand. Gravel sinks through water and piles up on steep banks. Lava turns sand into glass. Water that meets lava forms steam and basalt. Heat travels through rock and can continue melting ice after lava is covered.

Stone, basalt, clay, glass and ice form bonded chunks. The bottom boundary supports terrain. Cut away a pillar and the roof can fracture or fall, pushing fluid out of the way. A dark seam marks a broken joint between touching faces. Displaced water lifts ice. Gravel cargo can force a raft deeper or split an overloaded edge.

## Install Rust on Windows

Open PowerShell. Check WinGet, then install the native toolchain used by the Rust tests. If Visual Studio already has **Desktop development with C++** and a Windows SDK, skip the Build Tools command.

```powershell
winget --version
winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --source winget --override "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --exact --id Rustlang.Rustup --source winget
```

Accept Rustup's default Windows MSVC toolchain. Open a new PowerShell window so Cargo is on PATH.

```powershell
rustup default stable
rustup target add wasm32-unknown-unknown
rustc --version
cargo --version
rustup target list --installed
```

If WinGet reports that Build Tools is already installed and the native linker still fails, open Visual Studio Installer, modify that installation, and select **Desktop development with C++** including the x64 MSVC tools and Windows SDK. When multiple Visual Studio installations exist, run native tests from the **Developer PowerShell** for the installation with those components. [Microsoft's Rust setup guide](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup)

## Rebuild

In this folder, run:

```powershell
cargo test
.\build.ps1
.\Faultglass.html
```

The build script compiles the Rust 2024 crate and embeds its WebAssembly output in the standalone HTML. Cargo needs zero third-party crates. The browser draws the Rust cell buffer at 640 × 256 cells. Both the terrain and player advance on a fixed 30 Hz clock.

## Check changes

Use the Rust toolchain pinned in `rust-toolchain.toml` and Node.js 24 for the browser checks. Run `npm run format` to format the browser source and tests.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets --target wasm32-unknown-unknown -- -D warnings
cargo test --release --locked
npm ci
npm run lint
npm run format:check
.\build.ps1
npx --no-install playwright install chromium
npm run test:browser
```

The offline browser suite opens the rebuilt HTML directly from disk. It covers keyboard exploration, genuine multi-touch controls, v2 continuation, v1 migration, and independent same-seed slots. Rust and Chromium check the original geology fingerprints and the edited v1 save from commit `7acdb2c`. The suite also measures the rendered game against its 30 ticks/s target.
