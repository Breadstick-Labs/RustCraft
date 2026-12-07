# Faultglass

Double-click **Faultglass.html** to open the geology lab in Edge, Chrome, or Firefox. The file contains the compiled Rust simulation, renderer, and controls and works offline.

## Worlds and saves

Choose **New Game**, enter any text seed (up to 16 KiB of UTF-8), and select **Create World**. Leave the seed blank to generate one. The world and pause screens display the seed you can share. Each new game gets its own local slot, including games that use the same seed. Generator v1 builds the same starting cells and safe dry terrace from the same text on native Rust and in WebAssembly.

Pan across the ridges and lakes. Below the surface, rock pillars support chambers holding groundwater and deep lava. Some seeds have a shallow volcanic vent. Sun and local heat move water between ice, liquid, and steam. The simulation creates no rain or replacement fluid.

Faultglass saves to this browser every five seconds during play, when the page is hidden, and when you choose **Game menu → Save & Quit**. Select a slot in **Load Game** to reopen it paused at the saved tick. The slot list shows the seed, a short slot ID, the save time, and the tick. Local saves belong to the browser and file location. If storage is unavailable or full, the game menu reports the error and **Export Save** still works. After verifying your download, select **I saved the export · Quit** to return to the title.

Choose **Game menu → Export Save** for a portable `.faultglass` file. Use **Load Game → Import Save** to open it as a separate local slot. Both paths store the current simulation frame, including a frame selected on the rewind timeline. A loaded world starts a new ten-second rewind history at that frame.

Save format v1 starts with `FGLS`, followed by seven little-endian unsigned 32-bit fields (format version, generator version, width, height, tick, simulation RNG, UTF-8 seed length), the seed bytes, and four run-length-encoded planes (materials, bonds, heat, erosion). Each plane consists of count/value byte pairs in row-major order. A little-endian FNV-1a checksum covers all preceding bytes. Rust validates the versions, dimensions, field ranges, bond consistency, run lengths, and checksum before replacing a world. Terrain and spawn metadata come from the recorded generator version and exact seed.

## Try a breach

Use the **Excavate** brush to drain a pool or the **Water** brush to pour water onto lava. Contact produces steam and basalt. Hold **R** to rewind, release to pause, and dig another route. Press **Space** to resume.

| Control | Action |
| --- | --- |
| Draw / Pan | Drag to paint / move the camera |
| − / +, Fit island, Spawn | Zoom, see the whole world, or return to your starting terrace |
| Selected brush on phones | Open the material palette |
| 1–9 | Select Excavate, Stone, Water, Sand, Lava, Gravel, Clay, Ice, or Glass |
| Wheel or radius slider | Resize the brush |
| Space / period | Pause or resume / advance one tick |
| Hold R / drag timeline | Rewind / seek |
| Arrow keys / Enter with island focused | Position / apply the brush |
| Reset world | Regenerate the active slot from its seed and clear history |
| Escape / Game menu | Pause, resume, export, or save and quit |

Gravel sinks through water and builds steep banks. Moving water erodes clay into sand. Float ice in water, load one end with gravel, or warm it beside lava to melt it, or pour sand against lava to form glass. The camera stays in place while you rewind.

## Day and night

A day lasts 3,600 simulation ticks, or two minutes at normal speed. The island starts at dawn. Watch exposed ice around midafternoon, then a pool surface before the next sunrise. The phase beside the playback status follows pause, single-step, reset, and rewind.

Sunlight warms exposed surfaces, and the cold predawn air cools them. The roof of a cave shelters the pool below. Heat still travels through rock and water, so nearby lava can keep a pool open. Ice formed overnight takes weight and fractures like painted ice.

## Structural physics

Stone, basalt, clay, glass, and ice form bonded chunks. Vertical contact carries compression. Material strength and the number of intact bonds determine how much load a pillar or ledge can carry. The bottom boundary supports terrain. Cutting a chunk free lets it fall, pushing fluid out of the way. A dark seam marks a broken joint while its faces still touch.

Water displaced by a raft supplies lift. Gravel and other cargo increase its weight, and an uneven load can split the raft. Heat diffuses between cells after the structural step. Lava heats nearby rock, so a warm surface can continue melting ice after the lava is covered. Rewind restores the bonds and heat field along with the materials.

The solver uses a two-dimensional grid with vertical chunk translation and relative material strengths. It models settling, fracture, and buoyancy at the scale of the sandbox.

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

The build script compiles the Rust 2024 crate and embeds its WebAssembly output in the standalone HTML. Cargo needs zero third-party crates. The browser draws the Rust cell buffer at 640 × 256 cells. The simulation advances 30 ticks per second and restores earlier states using snapshots, a deterministic random generator, and recorded edits.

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

The offline browser suite opens the rebuilt HTML directly from disk. Rust and Chromium both check the original seed fingerprints and an edited v1 save from commit `7acdb2c`.
