# Copper Lake

The site uses the game icon from `native/assets/icon.png`. The audio is the second 128-step loop of `native/src/score.rs` at gain 0.66, encoded as 24 kHz stereo MP3. In-game images come from the native player's `--window-smoke` scenes. See [capture instructions](../docs/v1/lantern.md#repeating-the-checks).

The cover is original promotional artwork, separate from the gameplay screenshots. The built-in imagegen tool generated it with this prompt. The site serves it as [WebP](public/copper-lake.webp).

> Wide cinematic 2.4:1 landscape game key art for Copper Lake, a handmade voxel survival world. No text or interface. Breathtaking sunset in a block-built alpine wilderness with a feeling of scale and adventure. Professional high-end stylized 3D voxel render with crisp geometric edges, coherent cube scale, detailed pixel textures, rim light, moody atmospheric depth and glowing windows. Compose for a wide site banner with all landmarks on the RIGHT. Near 73% across the frame stands a cozy, beautifully detailed, angular timber-and-slate cabin with a steep stepped gable, copper accents, lantern-lit porch and a thin chimney trailing a few small floating cubes of smoke. It sits on a terraced grassy rocky shore above a mirrored blue lake, with a short wooden jetty. Tall dark blocky conifers frame the right edge. A path through chunky grass, copper-orange wildflowers, rocks and a glowing hanging lantern in the right foreground leads to the cabin. Beyond it, layered indigo block mountains, pine forests and a bright square pale gold sun (60% across) sinking low into a peach and coral sky streaked with chunky cuboid clouds, reflecting on the water. The left 42 percent is deliberately quiet shaded atmospheric navy forest, dim lake and distant ridges, low contrast behind future typography. Full bleed landscape, rich inky shadows and warm orange evening light, lush but restrained color, inviting and serene, high production values. All forms made of voxels, no humans or characters, no letters, no logos, no watermark, no border, no smooth photographic elements.

## Mining clip

The first gallery tile plays eight seconds of RustCraft gameplay. The player turns, mines stone and diamond ore with an iron pickaxe, and looks back over the hills. The simulation runs at 20 ticks per second and the native renderer captures 240 frames at 30 fps. The still image is the first frame encoded as WebP. The muted clip shares the page’s music control. Reduced motion keeps the still.

From the repository root on a machine with a graphical session and FFmpeg built with libvpx, run the following commands.

```sh
cargo build --locked --profile desktop -p rustcraft-native
RUSTCRAFT_PREVIEW_SCENE=demo RUSTCRAFT_PREVIEW_DIR=target/frames \
  target/desktop/rustcraft-native --window-smoke
ffmpeg -framerate 30 -i target/frames/game-%04d.png -vf scale=1280:720:flags=lanczos \
  -pix_fmt yuv420p -c:v libvpx-vp9 -b:v 0 -crf 31 -threads 6 -row-mt 1 \
  -deadline good -cpu-used 3 -an site/public/overworld.webm
```
