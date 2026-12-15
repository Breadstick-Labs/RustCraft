# RustCraft website media

## Before Nightfall

The [hero production guide](HERO.md) covers the in-engine shoot, the three WebM encodes, frame-zero WebP posters, the H.264 fallback and link previews. The home page uses the sunrise shot for sharing. The browser player uses the cabin.

The site uses the game icon from `native/assets/icon.png`.

## In the game

Seven of the eight gallery screenshots and the mining clip come from the [1.2.1 release](https://github.com/Breadstick-Labs/RustCraft/releases/tag/v1.2.1), revision `b9b5fec`. Verify the Mac ARM64 and web archives against the release checksums. The browser player’s WebAssembly bytes matched the released web archive. Keep the 16:9 frame intact and encode the stills in `public/gallery/` as 1280 × 720 WebP at quality 84.

| Still | Capture |
| --- | --- |
| diamond | Frame 120 of the native `demo` sequence, while the ore cracks |
| cabin | Native `cabin` scene, exterior |
| fishing | Native `fieldcraft` scene, with the float in the water |
| harvest | Native `irrigation` scene in the 1.3.0 release build. Capture this scene with the matching executable before shipping the field guide. |
| craft | Native `inventory` scene, with a log in the crafting grid |
| trail, trade | `01-path.jpg` and `04-counter.jpg` from the [seed 64 Survival replay](scripts/trace-millwater.mjs). The replay hides the mouse capture hint for the stills and keeps the original PNGs. |
| flight | Released browser game, Chromium with touch emulation at 896 × 504 and device scale 2. In Creative on seed 64, select stone bricks, double-tap Jump and hold the second tap until just above the trees. Look down the path toward the wharf. |

Run the following in the extracted Mac archive. Each scene uses a disposable world. The native stills are named `explore.png`. The mining sequence has 240 frames. The music control drives muted playback and reduced motion keeps the still.

```sh
for scene in cabin fieldcraft inventory demo; do
  RUSTCRAFT_PREVIEW_SCENE="$scene" RUSTCRAFT_PREVIEW_DIR="$PWD/$scene" \
    ./RustCraft.app/Contents/MacOS/RustCraft --window-smoke
done
ffmpeg -framerate 30 -i demo/game-%04d.png -vf scale=1280:720:flags=lanczos \
  -pix_fmt yuv420p -c:v libvpx-vp9 -b:v 0 -crf 39 -threads 6 -row-mt 1 \
  -deadline good -cpu-used 3 -an overworld.webm
```

Run `npm run test:browser -- tests/website.spec.js` in `site/` to check the gallery at phone, tablet and desktop widths. The offline Millwater guide keeps its own `docs/millwater.jpg`.

## Soundtrack

The [turntable](public/turntable.svg) layers a wooden cabinet, vinyl, two illustrated labels and a pivoting arm. Both sides play audio rendered by RustCraft.

- **Side A · Copper Lake** uses the second 128-step loop of `native/src/score.rs` at gain 0.66, encoded as 24 kHz stereo MP3.
- **Side B · Gameplay Theme** uses the 12-second `Cue::Music` from `native/src/audio.rs` at gain 1.0, variant 0, encoded as 24 kHz mono MP3. The game varies the opening note and schedules the cue during exploration. The site loops a single take.

To reproduce Side B from the repository root with PowerShell, Rust and FFmpeg, compile the game's cue types and renderer with a small export entry point. The intermediate files go in the ignored Playwright output directory.

```powershell
$source = Get-Content -Raw native/src/audio.rs
$cue = $source.Substring($source.IndexOf('#[derive(Clone, Copy)]'), $source.IndexOf('#[test]') - $source.IndexOf('#[derive(Clone, Copy)]'))
$export = @'
use std::f32::consts::TAU;
fn main() {
    let samples = render(Tone { cue: Cue::Music, gain: 1.0, variant: 0 });
    let bytes: Vec<_> = samples.into_iter().flat_map(f32::to_le_bytes).collect();
    std::fs::write("site/test-results/gameplay.f32", bytes).unwrap();
}
'@
New-Item -ItemType Directory -Force site/test-results | Out-Null
$cue + $export | rustc --edition=2024 -A dead_code -o site/test-results/export.exe -
if ($LASTEXITCODE -ne 0) { throw 'Could not compile the audio exporter' }
./site/test-results/export.exe
if ($LASTEXITCODE -ne 0) { throw 'Could not render the cue' }
ffmpeg -y -v error -f f32le -ar 24000 -ac 1 -i site/test-results/gameplay.f32 -c:a libmp3lame -b:a 96k site/public/gameplay.mp3
```

## Previous cover art

The former [Copper Lake cover](public/copper-lake.webp) is original promotional artwork. The built-in imagegen tool generated it with this prompt. The homepage no longer requests it.

> Wide cinematic 2.4:1 landscape game key art for Copper Lake, a handmade voxel survival world. No text or interface. Breathtaking sunset in a block-built alpine wilderness with a feeling of scale and adventure. Professional high-end stylized 3D voxel render with crisp geometric edges, coherent cube scale, detailed pixel textures, rim light, moody atmospheric depth and glowing windows. Compose for a wide site banner with all landmarks on the RIGHT. Near 73% across the frame stands a cozy, beautifully detailed, angular timber-and-slate cabin with a steep stepped gable, copper accents, lantern-lit porch and a thin chimney trailing a few small floating cubes of smoke. It sits on a terraced grassy rocky shore above a mirrored blue lake, with a short wooden jetty. Tall dark blocky conifers frame the right edge. A path through chunky grass, copper-orange wildflowers, rocks and a glowing hanging lantern in the right foreground leads to the cabin. Beyond it, layered indigo block mountains, pine forests and a bright square pale gold sun (60% across) sinking low into a peach and coral sky streaked with chunky cuboid clouds, reflecting on the water. The left 42 percent is deliberately quiet shaded atmospheric navy forest, dim lake and distant ridges, low contrast behind future typography. Full bleed landscape, rich inky shadows and warm orange evening light, lush but restrained color, inviting and serene, high production values. All forms made of voxels, no humans or characters, no letters, no logos, no watermark, no border, no smooth photographic elements.
