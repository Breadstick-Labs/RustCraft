# Faultglass

Double-click **Faultglass.html** to open the geology lab in Edge, Chrome, or Firefox. The file contains the compiled Rust simulation, renderer, and controls and works offline.

## Try a breach

Drag the **Excavate** brush from the bottom of the blue pool down through its stone floor. The falling water forms steam and basalt where it hits lava. Hold **R** to travel back, release to pause, and dig a second route. Press **Space** to resume. The timeline keeps ten seconds of simulation time.

| Control | Action |
| --- | --- |
| Draw / Pan | Drag to paint / move the camera |
| − / +, Fit island, Basin | Zoom, see the whole world, or return to the first pool |
| Selected brush on phones | Open the material palette |
| 1–9 | Select Excavate, Stone, Water, Sand, Lava, Gravel, Clay, Ice, or Glass |
| Wheel or radius slider | Resize the brush |
| Space / period | Pause or resume / advance one tick |
| Hold R / drag timeline | Rewind / seek |
| Arrow keys / Enter with island focused | Position / apply the brush |
| Reset island | Restore the original basin and clear history |

Pan east past the clay reservoir and gravel slope to reach the ice shelf. Gravel sinks through water and builds steep banks. Moving water erodes clay into sand. Float ice in water, load one end with gravel, or warm it beside lava to melt it, or pour sand against lava to form glass. The camera stays in place while you rewind.

## Day and night

A day lasts 3,600 simulation ticks, or two minutes at normal speed. The island starts at dawn. Watch the high eastern ice shelf around midafternoon, then the surface of the central pool before the next sunrise. The phase beside the playback status follows pause, single-step, reset, and rewind.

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
