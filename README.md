# RustCraft

RustCraft is a native, side-view survival game built in Rust. Mine a passage under a lake, cut a rock arch, or load a raft with gravel and watch the island respond. Each text seed generates a reproducible 640 × 256 island with highlands, caverns, aquifers, and lava chambers. A two-minute day drives surface thaw and overnight freezing.

## RustCraft v1 target

The [Minecraft 1.0 launch study and RustCraft parity roadmap](docs/v1/README.md) document the November 2011 reference, measured recipe and content tables, and playable milestones beyond the current side-view preview.

## Play

Extract the package for your platform. Open **RustCraft.exe** on Windows, **RustCraft.app** on macOS, or run **./rustcraft** on Linux. Each package contains the client, a dedicated game server, and the discovery service. The Windows and Linux builds target x86-64. Choose the Intel or Apple Silicon build on macOS. The Mac bundle uses a local ad-hoc signature. The native client uses OpenGL. Linux audio uses ALSA, provided by `libasound2t64` on Ubuntu 24.04. [RustCraft downloads](https://github.com/Breadstick-Labs/RustCraft/releases)

Choose **Single Player → Create a world**, enter a seed, and select **Generate world**. Leave the seed empty for a random island. Start by mining a stone beside the surveyor and placing it to build a step. A strike collects eligible cells from a three-by-three area within ten cells of your body. A placed block can collapse when unsupported. Cargo can fracture ice. Heat from lava melts ice and can turn sand into glass.

| Control | Action |
| --- | --- |
| A/D or left/right arrows | Walk |
| Space, W, or up arrow | Jump or swim up |
| S or down arrow | Dive |
| Left mouse button | Mine the targeted material |
| Right mouse button | Place one cell of the selected material |
| Hold a mouse button | Continue mining or placing |
| 1–7 or click a belt slot | Select a material |
| M | Toggle game audio during play |
| Escape or Menu in single player | Pause and resume |

The aiming outline changes color outside your reach. Watch your air underwater and your health near lava. Breathing fresh air away from hazards restores health. After a fatal injury you respawn with your pack.

### Worlds and older saves

**Single Player → Load a world** lists your slots. Saves run every five seconds, on pause, and when closing the window. **Copy world file path** in the pause menu locates the portable file. Each new expedition has its own slot. Opening the same active slot from two game windows forks the second session.

Drop a `.rustcraft` or `.faultglass` file on the load screen, or paste its path, to import it into a new slot. A v2 file carries the original explorer, inventory, and terrain. A v1 file preserves the geology and clock and starts an explorer on safe footing. To export browser saves, open the original page in the browser and location that hold your worlds, then select **Game menu → Export Save**. [Archived browser edition](https://github.com/Breadstick-Labs/RustCraft/releases/tag/legacy-web-v2)

On first launch, RustCraft moves an existing native Faultglass profile to its per-user RustCraft data directory, including network keys and hosted worlds. If the old directory is locked, it can still be used in place. When both profiles exist, the load screen offers older worlds for import into fresh slots. The active character key stays with its own profile. Set `RUSTCRAFT_DATA_DIR` for a portable installation or separate local player. Back up the entire profile to preserve multiplayer identity.

## Multiplayer

Choose **Host Game**, name your world, and select **Start hosting**. The hosting player joins the same authoritative server as everyone else. Keep the host window open while friends play. On the same IPv4 network, use **Join Game → Find LAN games**. LAN discovery uses UDP 45211. **Direct connect** accepts a game host's IP and UDP port.

For public internet hosting, forward the game UDP port to the hosting computer. In **Server settings**, enable **Register with directory**, enter the directory URL and your reachable game endpoint. Friends use that URL under **Join Game → Browse directory**. A private game requires a join code of 8–64 visible ASCII characters without spaces and stays off public and LAN lists. Share the code with invited players. Internet play requires the host to accept incoming UDP.

The Rust gRPC directory brokers discovery and short-lived admission. Clients connect directly to the native game host over QUIC. The host owns the 30 Hz simulation, validates edits, and persists each player's inventory and position. Connected players can keep playing during a directory outage. Direct IP connections remember their first host certificate. Directory joins pin the certificate from the handshake. Packaged operator instructions are in `Directory.md`. [Self-host the directory](discovery/README.md)

### Dedicated server

From an extracted package, run the server in a terminal. On Windows use `.\rustcraft-server.exe`.

```sh
./rustcraft-server --world ./quarry --seed "Winter quarry" --name "Quarry" --bind 0.0.0.0:45210 --capacity 8
```

To list the game, add `--directory https://directory.example.com --advertise 203.0.113.10:45210` with your actual directory and reachable address. For private games, set `RUSTCRAFT_JOIN_CODE` in the server environment. Run `--help` for available flags.

Type `stop` or press Ctrl+C for a final save. Restart with the same world directory to restore the island, player records and host certificate. Import a portable solo world into a fresh host folder with `--import path/to/world.rustcraft`. A listen host reserves the original explorer for its local profile. On a dedicated import, the first authenticated player receives the original explorer. A private code lets the operator invite that player first.

## Build from source

### Install Rust on Windows with WinGet

Run these commands in PowerShell. If Visual Studio already has **Desktop development with C++** and a Windows SDK, Rustup is the only required installation.

```powershell
winget --version
winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --source winget --override "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --exact --id Rustlang.Rustup --source winget
```

Accept Rustup's Windows MSVC toolchain and open a fresh PowerShell window. Run `rustc --version` and `cargo --version` inside the checkout to select the pinned toolchain. If the linker cannot find the Windows SDK or MSVC libraries, use the Developer PowerShell for the Visual Studio installation with the C++ workload.

On macOS install Rustup and the Xcode Command Line Tools. On Debian or Ubuntu install Rustup and `build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libgl1-mesa-dev libasound2-dev`.

```sh
cargo run --locked --profile desktop -p rustcraft-native
cargo build --locked --profile desktop --workspace
cargo test --locked --profile desktop --workspace
cargo fmt --all --check
cargo clippy --locked --profile desktop --workspace --all-targets -- -D warnings
```

The workspace includes the deterministic Rust engine, a Bevy-scheduled native client, the shared multiplayer host, and a Tonic gRPC directory. CI runs solver and save compatibility tests, two-player LAN and outage/restart tests, the container health check, and packaged service checks on all four desktop targets. Linux also opens the packaged game against a software OpenGL display.
