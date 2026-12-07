# Faultglass

Download the package for your machine from the **Native** workflow on the pull request. Open `Faultglass.exe` on Windows, `Faultglass.app` on macOS, or `./faultglass` on Linux after extracting the archive. The packages use your platform’s OpenGL driver and have no web or JavaScript runtime. The macOS bundle is ad-hoc signed for local execution and has no Apple notarization.

Choose **New game**, enter a world seed, then **Generate world**. Walk with A/D or the arrows. Jump with Space. Swim with W/S. Left-click to mine and right-click to place the material selected with 1–7 or the inventory bar. Hold a mouse button to keep working. Escape pauses and resumes the expedition.

**Load world** lists your saved islands. The game saves every five seconds, on pause, and when you quit. Each slot is a portable `.faultglass` file in the operating system’s per-user application data directory. Choose **Copy world file path** from the pause menu to locate and share a save. To import a browser export, choose **Load world**, then drop the file into the window or paste its path. Imports create new slots. Opening the same active slot in a second window creates a separate copy.

## Play together

Choose **Host game**, name your island, and select **Start hosting**. The host window joins the same authoritative Rust server as its guests. Keep that window open while friends play. **Find LAN games** discovers public IPv4 hosts on the local broadcast network. **Direct connect** accepts an IP and UDP port. Game traffic goes directly to that endpoint over QUIC. For internet hosting, forward the selected UDP port to the hosting computer and allow it through its firewall. Networks that block incoming UDP need a reachable dedicated host.

In **Server settings**, enable **Register with directory**, enter a directory URL and the reachable game IP and UDP port. Players enter that URL under **Join game → Browse directory**. To keep a game private, set a join code of 8 to 64 visible ASCII characters without spaces and share it with your friends. They can use **Join by code** or enter the code before a direct connection. Private games stay out of the public and LAN lists. A directory can run on another computer. Established games keep playing through an outage. [Self-host the discovery service](discovery/README.md)

The server owns the 30 Hz terrain and player simulation. Each signed-in player receives a starting snapshot followed by ordered changes to terrain, heat, vitals, inventory and connected player positions. Your local character key restores your inventory and position when you reconnect to the same host. Set `RUSTCRAFT_DATA_DIR` to use a separate profile for a second local player or portable installation. Back up its network folder along with your saves. Direct connections trust and remember the first certificate presented by each address. Directory admissions pin the certificate supplied by the directory.

### Run a dedicated server

Extract the native package and run the included game server in a terminal. On Windows add `.exe` to the executable name. This example hosts an island from a persistent directory.

```sh
./faultglass-server --world ./quarry --seed "Winter quarry" --name "Quarry" --bind 0.0.0.0:45210 --capacity 8
```

To list it with a directory, add `--directory https://directory.example.com --advertise 203.0.113.10:45210` using your reachable address. For a private game, set `FAULTGLASS_JOIN_CODE` in the server environment. Run `--help` for the full list of options. From source, run `cargo run --locked --profile desktop -p faultglass-net --bin faultglass-server -- --help`.

The server saves the island and player records together every five seconds. Type `stop` or press Ctrl+C for a final save. Restart with the same world directory to resume the checkpoint and reuse the host certificate. A new directory can import a portable solo world using `--import path/to/world.faultglass`. On a dedicated import, the first authenticated player receives its explorer and pack. A private code lets the operator invite that player first. A listen host reserves the imported explorer for its local profile. Every other player starts with a fresh pack.

## Run the native client from source

Install Rust and the C/C++ platform linker. The Windows WinGet commands are below. On macOS install the Xcode Command Line Tools. On Debian or Ubuntu install `build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libgl1-mesa-dev`. Run the following in the workspace.

```sh
cargo run --locked --profile desktop -p faultglass-native
```

The shared Rust engine advances both players and geology on a 30 Hz clock. The desktop client runs those ticks in a Bevy App and draws the camera and controls in egui. Run `cargo test --locked --profile desktop -p faultglass-native` to check native import compatibility and slot handling. Pass `-- --smoke-test` to the run command for a headless save/mining check or `-- --window-smoke` to open a temporary test world, render it, and close the window automatically.

## Legacy browser edition

The original standalone browser build is available for existing worlds. Open it in the browser that holds your save, choose **Game menu → Export Save**, and import the file in the desktop client. The sections below describe the original edition and its controls. [Download the legacy browser build](https://github.com/Breadstick-Labs/faultglass/releases/tag/legacy-web-v2)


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

The build script compiles the Rust 2024 crate and embeds its WebAssembly output in the standalone HTML. The browser engine has no third-party Rust dependencies. The browser draws the Rust cell buffer at 640 × 256 cells. Both the terrain and player advance on a fixed 30 Hz clock.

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
