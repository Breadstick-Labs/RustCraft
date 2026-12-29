# RustCraft website media

## Before Nightfall

The [hero production guide](HERO.md) covers the in-engine shoot, the three WebM encodes, frame-zero WebP posters, the H.264 fallback and link previews. The home page uses the sunrise shot for sharing. The browser player uses the cabin.

## App icons

The game uses the transparent crystal cube from the original Studio window. RustCraft Studio adds a mint code editor to the front of the cube. The window, website and Windows marks keep their transparent backgrounds. The Mac bundles use a dark navy Finder tile (`#102235`) because Finder put a gray tile behind both transparent icons on macOS 27.

| App | Window and website | Windows | macOS |
| --- | --- | --- | --- |
| RustCraft | [icon.png](../native/assets/icon.png) | [icon.ico](../native/assets/icon.ico) | [icon.icns](../native/assets/icon.icns) |
| RustCraft Studio | [studio.png](../native/assets/studio.png) | [studio.ico](../native/assets/studio.ico) | [studio.icns](../native/assets/studio.icns) |

The built-in imagegen tool edited `native/assets/icon.png` with this prompt for Studio. The desktop and site PNGs are 192 × 192. The Windows icons include seven sizes from 16 to 256 pixels. For the Mac icons, use Apple’s Icon Composer with the solid navy fill, a single unglazed layer scaled to 88.5% and no shadow. Package the 824-pixel rendition centered on a transparent 1024-pixel canvas. Keep the small sizes from the Mac asset compiler and use `iconutil` to include regular and double-resolution images through 1024 pixels.

> Use case: precise-object-edit. Create a single square transparent PNG app icon for RustCraft Studio, the code editor and filmmaking companion to RustCraft. The reference is our 192x192 transparent pixel art game mark. Preserve its identity: the same three angular glowing copper-orange crystals, original dark navy and slate teal cube, dark one-pixel outline, same isometric perspective, flat limited palette and chunky clean pixel grid. Add a strong, compact IDE cue on the lower front of the cube: a dark ink rectangular mini code editor with a thin mint-teal border, a simple top title strip with two little amber square controls, and a large clearly legible mint pixel-code glyph </> in its center. It replaces most of the cube front detail, attached to the cube with the three crystal tops still unobscured and identifiable. Readable as an IDE icon even at small sizes. Keep the cohesive centered silhouette and nearly fill the canvas with a small transparent margin. Bold handcrafted retro pixel art. Strictly square hard stair-stepped edges, flat solid colors. No words, no initials, no extra glyphs, no drop shadow, no gradients, no gloss, no rounded app background, no full-canvas box. Real transparent alpha outside the art, never gray or checkerboard.

## In the game

The eight 1.5.0 cards give short instructions directly on the page. Four open silent clips in the viewer. Selecting a clip loads just that recording. Reduced motion or data saving leaves the poster and manual controls. Browsers without VP9 or JavaScript can still open the images.

| Scene | Source | Poster frame | Clip frames, inclusive |
| --- | --- | ---: | ---: |
| A growing family | Gallery | 51 | 0–119 |
| Somewhere to call home | Hero | 344 | 168–347 |
| Something glitters below | Native demo | 121 | 42–191 |
| Dinner by the fire | Gallery | 165 | 120–215 |
| A quiet night | Gallery | 216 | |
| Into the unknown | Gallery | 217 | |
| Fields of gold | Gallery | 218 | |
| The long way across | Hero | 485 | |

Keep the frames from the [hero shoot](HERO.md#direct-and-capture). [Gallery](../examples/shots/gallery.shot) uses the same in-engine recorder for the flock, meal, bed, portal and field. Its five shots total 219 frames. In [RustCraft Studio](../docs/shot-scripting.md), select **Scripts → Examples → Gallery** for a preview. The mining sequence comes from the native player’s first-person demo, including its HUD.

If your FFmpeg build lacks libwebp, run `npm ci` in `site/` to install Sharp. Run these commands from the checkout root with an empty gallery output directory. For an extracted release, use the matching [standalone Studio launcher](../docs/item-studio.md#run-commands) for `film` and the player executable for `--window-smoke`.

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

The [encoder](scripts/render-gallery.mjs) writes 1280 × 720 WebP images at quality 87 and silent VP9 videos at 30 fps. It checks each clip’s length. The Sharp fallback uses the same filtered RGB frame. Confirm the chick, the roof, the ore break and the two different meal gestures in the finished clips. Run `npm run test:browser -- tests/website.spec.js` from `site/` for the responsive gallery and opt-in audio checks.

## Mob parade

Run these commands from the repository root with the site dependencies installed.

```sh
cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
(cd site && STUDIO=../target/desktop/rustcraft-studio node scripts/parade.mjs)
```

The [generator](scripts/parade.mjs) reads Studio’s actor catalog, renders side views and packs them into a transparent WebP sheet with a JSON index. It also makes a repeating still for the page before playback. The first run can take a while because each preview starts Studio. It reuses PNGs in `site/test-results/parade` until Playwright clears the directory. Start with a clean cache when changing models or poses. Check new species against the landscape and adjust their size or lane if needed.

## Soundtrack

Open the music note on the parade to choose a track. Both sides play audio rendered by RustCraft. Only Play starts the soundtrack. Changing sides during playback keeps the music going. The gallery and hero operate independently.

- **Side A · Copper Lake** uses the second 128-step loop of `native/src/score.rs` at gain 0.66, encoded as 24 kHz stereo MP3.
- **Side B · Gameplay Theme** uses the 12-second `Cue::Music` from `native/src/audio.rs` at gain 1.0, variant 0, encoded as 24 kHz mono MP3. The game varies the opening note and schedules the cue during exploration. The site loops a single take.

To reproduce Side B from the repository root with Git, PowerShell, Rust and FFmpeg, compile the renderer from the commit that added the recording. This keeps the export independent of later audio modules. The intermediate files go in the ignored Playwright output directory.

```powershell
$revision = 'f13a3d800f828fcc40eae39bd6e81c6bd7b7eb84'
$source = git show "${revision}:native/src/audio.rs" | Out-String
if ($LASTEXITCODE -ne 0) { throw "Use a checkout containing the soundtrack commit $revision" }
$start = $source.IndexOf('#[derive(Clone, Copy)]')
$end = $source.IndexOf('#[test]')
if ($start -lt 0 -or $end -le $start) { throw 'Could not locate the cue renderer' }
$cue = $source.Substring($start, $end - $start)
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
if ($LASTEXITCODE -ne 0) { throw 'Could not encode Side B' }
```

## Previous cover art

The former [Copper Lake cover](public/copper-lake.webp) is original promotional artwork. The built-in imagegen tool generated it with this prompt. The homepage no longer requests it.

> Wide cinematic 2.4:1 landscape game key art for Copper Lake, a handmade voxel survival world. No text or interface. Breathtaking sunset in a block-built alpine wilderness with a feeling of scale and adventure. Professional high-end stylized 3D voxel render with crisp geometric edges, coherent cube scale, detailed pixel textures, rim light, moody atmospheric depth and glowing windows. Compose for a wide site banner with all landmarks on the RIGHT. Near 73% across the frame stands a cozy, beautifully detailed, angular timber-and-slate cabin with a steep stepped gable, copper accents, lantern-lit porch and a thin chimney trailing a few small floating cubes of smoke. It sits on a terraced grassy rocky shore above a mirrored blue lake, with a short wooden jetty. Tall dark blocky conifers frame the right edge. A path through chunky grass, copper-orange wildflowers, rocks and a glowing hanging lantern in the right foreground leads to the cabin. Beyond it, layered indigo block mountains, pine forests and a bright square pale gold sun (60% across) sinking low into a peach and coral sky streaked with chunky cuboid clouds, reflecting on the water. The left 42 percent is deliberately quiet shaded atmospheric navy forest, dim lake and distant ridges, low contrast behind future typography. Full bleed landscape, rich inky shadows and warm orange evening light, lush but restrained color, inviting and serene, high production values. All forms made of voxels, no humans or characters, no letters, no logos, no watermark, no border, no smooth photographic elements.
