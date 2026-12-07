# RustCraft

RustCraft is a native, first-person voxel game written in Rust. This preview supports seeded 128-block-high worlds, exploration, mining, construction and persistent player positions. Terrain streams in 16×16 columns as you travel. The renderer meshes visible faces and draws them with wgpu.

Start with an empty pack. Hold the primary mouse button on a log until it breaks, then walk over the drop. Open inventory with **E**, place the log in the crafting grid and collect planks. Use a crafting table for larger patterns. Right-click a placed table or furnace to open it, or a bed at night to sleep. Left-click a creature to attack. The Overworld clock runs on a 20-minute cycle, and torches help keep the first-night shelter lit.

Press **F3** in a world for frame and terrain statistics. [Run the native 3D performance benchmark](docs/v1/performance.md).

## Play

Open the native client and choose **New game**. Give the world a name and enter a seed, or leave the seed empty for a random world. Choose Survival, Creative, or single-player Hardcore and set whether the generator places structures. Choose **Generate world** to enter. Existing worlds are available from **Load world**.

| Control | Action |
| --- | --- |
| W, A, S, D | Move |
| Mouse | Look around |
| Space | Jump or swim upward |
| Left click | Remove the targeted block |
| Right click | Place on the targeted face |
| 1–9 | Select a hotbar slot |
| E | Open inventory or the Creative palette |
| Double-tap jump | Toggle Creative flight. Hold jump to ascend or Shift to descend |
| F1, F2, F3, F5 | Hide the HUD, save a screenshot, show diagnostics, or switch camera |

| Esc | Pause, release the mouse, or save and return to the title |

Open **Achievements and statistics** from the pause menu to see a player’s progress. **Settings** includes key bindings, field of view, sound and texture packs. To edit block faces, export the original atlas, save an edited PNG under a new name in the profile’s `texturepacks` directory, and choose **Refresh packs**. Dedicated hosts can start a fresh Creative world with `--creative` and disable structure generation with `--no-structures`.

Hardcore uses Hard difficulty and ends on death. You can review your journal and return to the title. Deleting a fallen world requires confirmation.

New worlds live in the profile’s `voxel-worlds` directory. The client saves edits and player position during play, on pause and on exit. Set `RUSTCRAFT_DATA_DIR` for a portable profile. Two running clients cannot write the same world.

Older side-view saves can still be played with the [archived native island release](https://github.com/Breadstick-Labs/RustCraft/releases/tag/v0.1.0-native-preview.1). The title screen shows the path when it detects an island save directory. Each game uses its own storage format.

## Multiplayer

Choose **Host game** for a listen server. Choose **Join game** to browse the LAN or directory, use a private join code, or enter a reachable UDP address. The native client also accepts `--join IP:PORT`. Use separate profile directories for two players on the same machine.

Start a dedicated world from the extracted package with `rustcraft-server --world shared-world --seed Highlands --bind 0.0.0.0:45210`. Type `stop` to save and shut down. Restart with the same folder to recover the shared terrain and each player's last position. To start a server using terrain edits from a solo slot, pass `--import PATH_TO_TERRAIN_RCV` on first creation.

For directory discovery, run `rustcraft-directory --bind 0.0.0.0:50051` and supply the service URL with `--directory` and the publicly reachable IP and UDP port with `--advertise` on the game server. Directory lookup and admission use gRPC. Gameplay continues over a direct QUIC connection to the game host. For an internet host behind a router, forward the advertised UDP port.

## Development

The [v1 launch study and roadmap](docs/v1/README.md) documents the historical reference, crafting and content tables, and remaining feature milestones.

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
