# RustCraft website media

## Before Nightfall

The [hero production guide](HERO.md) covers the in-engine shoot, the three WebM encodes, frame-zero WebP posters, the H.264 fallback and link previews. The home page uses the sunrise shot for sharing. The browser player uses the cabin.

The site uses the game icon from `native/assets/icon.png`.

## In the game

The eight 1.5.0 cards give short instructions directly on the page. Four open silent clips in the viewer. Selecting a clip loads just that recording. Reduced motion or data saving leaves the poster and manual controls. Browsers without VP9 or JavaScript can still open the images.

| Scene | Source | Poster frame | Clip frames, inclusive |
| --- | --- | ---: | ---: |
| Raise a chick | Gallery | 51 | 0–119 |
| Build a lakeside home | Hero | 344 | 168–347 |
| Find your first diamond | Native demo | 121 | 42–191 |
| Share a meal | Gallery | 165 | 120–215 |
| Settle in for the night | Gallery | 216 | |
| Step into the Nether | Gallery | 217 | |
| Grow a golden field | Gallery | 218 | |
| Bridge the gorge | Hero | 485 | |

Keep the frames from the [hero shoot](HERO.md#direct-and-capture). [Gallery](../examples/shots/gallery.shot) uses the same in-engine recorder for the flock, meal, bed, portal and field. Its five shots total 219 frames. In [QA Studio](../docs/shot-scripting.md), select **Scripts → Examples → Gallery** for a preview. The mining sequence comes from the native player’s first-person demo, including its HUD.

Run these commands from the checkout root with an empty gallery output directory. For an extracted release, use the matching [standalone Studio launcher](../docs/item-studio.md#run-commands) for `film` and the player executable for `--window-smoke`.

```sh
cargo run --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio -- \
  film examples/shots/gallery.shot target/cinema/gallery
cargo build --locked --profile desktop -p rustcraft-native
demo="$PWD/target/cinema/native/demo"
mkdir -p "$demo"
RUSTCRAFT_DATA_DIR="$demo/profile" RUSTCRAFT_PREVIEW_DIR="$demo" RUSTCRAFT_PREVIEW_SCENE=demo \
  target/desktop/rustcraft-native --window-smoke
node site/scripts/render-gallery.mjs target/cinema
```

For the original capture test, replace the `cargo run` step with `RUSTCRAFT_FILM="$PWD/target/cinema/gallery" RUSTCRAFT_GALLERY=1 cargo test --locked --profile desktop -p rustcraft-native --features item-studio studio::cinema::capture -- --ignored --nocapture`. Both paths use the Gallery script.

The [encoder](scripts/render-gallery.mjs) writes 1280 × 720 WebP images at quality 87 and silent VP9 videos at 30 fps. It checks each clip’s length. On a machine without libwebp, the 1.5.0 capture used the same RGB and Sharp fallback as the hero. Confirm the chick, the roof, the ore break and the two different meal gestures in the finished clips. Run `npm run test:browser -- tests/website.spec.js` from `site/` for the responsive gallery and opt-in audio checks.

## Soundtrack

The [turntable](public/turntable.svg) layers a wooden cabinet, vinyl, two illustrated labels and a pivoting arm. Both sides play audio rendered by RustCraft. Only Play starts the soundtrack. Changing sides during playback keeps the music going. The gallery and hero operate independently.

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
