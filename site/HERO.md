# Before Nightfall

The [RustCraft homepage](https://rustcraft.breadsticklabs.com/) uses a 24-second silent loop. Two explorers start on a ridge, gather timber, build a lakeside home and cross a gorge to a torchlit gate. The homepage supplies its own copy, controls and contrast gradient.

The site ships the encoded files in [public/hero](public/hero/) and the link images in [public/share](public/share/). A normal website build needs Node 24 and the locked dependencies. It can use these files without Rust, Python, FFmpeg or the source master.

## Direct and capture

The [Before Nightfall script](../examples/shots/before-nightfall.shot) is the shot list, action and camera source for this loop. In [RustCraft Studio](../docs/item-studio.md), choose **Scripts → Examples → Before Nightfall**. Use [the language guide](../docs/shot-scripting.md) to change a keyframe or rehearse a cut. For an artwork refresh, leave the script unchanged and use a separate output directory for each take.

The historical 1.5.0 master uses the script and game renderer at revision `85bc09f`. The current website uses a fresh capture of the same shot list on the validation branch. The [recorder](../native/src/renderer/studio/cinema.rs) draws terrain, sky, avatars, particles and creatures without the HUD in disposable wilderness [sets](../native/src/renderer/studio/cinema/sets.rs). The Shore Scout and Lantern Keeper build a cottage from opposite sides, cross a stone bridge and lead a charge at the fortress. The script compresses construction and time of day.

| Shot | Frames at 30 fps | Output frames, inclusive | Direction |
| --- | ---: | --- | --- |
| Dawn | 108 | 705–719, then 0–92 | Seed 21333. Follow both players through the flowers toward sunrise. |
| Timber | 75 | 93–167 | Seed 16427. Move close enough to see the wood chips. |
| Rise | 180 | 168–347 | Follow the builders around the walls, up the scaffolds, across the roof and back down to light the path. |
| Porch | 87 | 348–434 | Hold on the finished house. Have the players turn together. |
| Crossing | 114 | 435–548 | Seed 37338. Follow the pair along the deck, then drop past the parapet to reveal three spans over the gorge. |
| Charge | 156 | 549–704 | Return to seed 16427. Lift above the two flanks, then dive back to the scouts as both sides converge at the gate. |

`start 15` puts the export boundary 15 frames into Dawn. Output frames 719 and 0 are local frames 14 and 15 on one continuous move. Review that seam, the cut into the tree trunk at 704–705 and both sides of every cut. Sample frames 45, 124, 300, 395, 485 and 641 to check all six shots. Keep the action on the right to clear the desktop headline. Review the scaffold ascent and descent, roof, bridge, gate and wipe at phone and ultrawide widths.

For a construction check, output 156 shows wood chips in Timber. Rise 156 is output 324, when the builders descend. Check the floor torches at 209, the wall torches at 333 and the door and path lights at 337. Inspect their supports from the first lit frame. In Charge, look for two flanking forces, the column leaving the gate and the exchange of volleys. The script stages 152 players, 197 mobs and 30 projectiles.

### Record a local master

From the repository root use the pinned Rust toolchain, a WGPU graphics adapter, Node 24, FFmpeg with libx264 and ffprobe. Choose a fresh output directory. The [recording script](../scripts/record-hero.mjs) renders the frames to `target/cinema/frames` and grades `target/cinema/before-nightfall.mp4`. It leaves published assets untouched.

```sh
node scripts/record-hero.mjs target/cinema --verify
```

`--verify` checks the scene, decoded pixels and graded MP4 against the 1.5.0 master. The reference machine used an Apple M2 Pro with Metal, Rust 1.100.1 in the `desktop` profile and FFmpeg 9.0.1 with libx264. GPU, driver, compiler and encoder differences can affect the hashes. Omit `--verify` to record a local baseline on a different setup.

| Reference | SHA-256 |
| --- | --- |
| Scene | `8bfbd033b6144dcbf5116822a5659b25eba4da8db01c2e71c3f43d6710564506` |
| Decoded RGBA | `aeaf9316403f8f84f377ca54da787ebc1bde35d04d8d888b13f713d6569e09fa` |
| Graded MP4 | `8b36c754cffbabc1222259e7ab5e737fff97dcf27a13481a9111fd6937041f95` |

These are the historical hashes used by `--verify`. For the current website capture, run the recorder without `--verify` in a new directory. Run Studio’s `check` on the same script and match its six shot digests to the last local frame of each shot in `film.json`. Review the cuts and the decoded encodes before publication.

For the first two rows, concatenate the 720 corresponding lowercase hex hashes from `film.json` in output order without separators, then hash that ASCII string. Each PNG combines three camera exposures at 3840 × 2160 into one 1920 × 1080 image. For each local frame `f`, samples `i = 0, 1, 2` use `f + (i + 0.5) * 0.55 / 3`. Actors advance once per frame at sample zero. Studio checks camera clearance at each exposure.

### Rehearse a few frames or change the artwork

Build the standalone tool. `--preview` changes the dimensions and `--step` skips output files. Both keep the timing, actor updates and camera samples. Use the full-resolution range for a strict comparison with the master frames.

```sh
cargo build --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-studio
target/desktop/rustcraft-studio film examples/shots/before-nightfall.shot target/cinema-proof --preview --step 15
target/desktop/rustcraft-studio film examples/shots/before-nightfall.shot target/cinema-timber --range 93 167
target/desktop/rustcraft-studio compare target/cinema/frames target/cinema-timber
```

For a new terrain atlas, `--pack` with `--verify` checks the reference staging only. [Compare the takes](../docs/shot-scripting.md#compare-two-takes) to count changed images and inspect the result before replacing any website files.

```sh
node scripts/record-hero.mjs target/cinema-wood --pack path/to/terrain.png --verify
target/desktop/rustcraft-studio compare target/cinema/frames target/cinema-wood/frames --art
```

### Reproduce the grade manually

The existing ignored capture test also renders the script. Use this as an alternative in a fresh directory. With `RUSTCRAFT_PROOF=1` the test writes sparse preview frames, so leave that variable unset for the encoder.

```sh
RUSTCRAFT_FILM="$PWD/target/cinema/frames" cargo test --locked --profile desktop \
  -p rustcraft-native --features item-studio studio::cinema::capture -- --ignored --nocapture
ffmpeg -framerate 30 -i target/cinema/frames/%04d.png -frames:v 720 \
  -vf "eq=contrast=1.035:saturation=1.045:brightness=0.012,vignette=PI/6,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
  -an -c:v libx264 -crf 14 -preset medium -colorspace bt709 -color_primaries bt709 \
  -color_trc bt709 -movflags +faststart target/cinema/before-nightfall.mp4
```

## Encode and publish the website assets

Use the master above with FFmpeg, libvpx-vp9, libx264 and the MJPEG encoder. If FFmpeg lacks the libwebp encoder, install the site dependencies with `npm ci --prefix site` to use Sharp for the posters.

```sh
node site/scripts/render-hero.mjs target/cinema/before-nightfall.mp4
node site/scripts/render-share.mjs
```

The [encoder](scripts/render-hero.mjs) produces two-pass VP9 and a fast-start H.264 fallback. It checks for one video stream, the expected resolution and codec, 30 fps, 720 frames, 24 seconds and 4:2:0 color. It stages the results before copying them into the site. Regenerate the share cards separately whenever you change the footage.

| Initial viewport | WebM | WebM bytes | WebP bytes |
| --- | --- | ---: | ---: |
| Below 740 px | 960 × 540 | 2,819,514 | 43,840 |
| 740–1439 px | 1280 × 720 | 4,894,144 | 67,050 |
| 1440 px and up | 1920 × 1080 | 8,942,163 | 116,472 |

Each WebP comes from **frame zero of its encoded WebM**. The encoder converts the BT.709 video color matrix to BT.601 for lossy WebP. On systems without libwebp in FFmpeg, including the capture Mac, the script decodes BT.709 to RGB and uses Sharp at quality 90 and effort 6. Both paths go through the same poster checks. Always use the site posters with the hero. The full-range 1280 × 720 MP4 fallback uses the same master and start time and is 5,486,883 bytes. The encoder compares each poster with the first decoded frame of both video formats at 320 × 180. A mean absolute RGB difference of four or more on the 0–255 scale stops the export.

## Playback

1. The [homepage](src/index.html) has a high-priority responsive picture and a muted, inline, looping video without a source. Both elements share an identical crop. The image works with JavaScript off.
2. [hero.js](public/hero.js) lets the image paint and selects a single video using the chosen poster and the browser's decoding capabilities. A browser that can decode H.264 but cannot confirm VP9 file decoding uses the MP4. Resizing does not restart the movie.
3. The video only starts in view with the tab visible. Reduced motion, data saving, unsupported codecs and media errors leave the still visible. A blocked autoplay attempt offers a play button.
4. The image remains below the video until playback begins and a frame is ready. The MP4 fades in over 140 ms because some native players present a later frame first. The pause button freezes the film independently of the soundtrack and gallery. A user pause survives scrolling away and returning.

## Sharing and search

The [build](scripts/build.mjs) writes [metadata](scripts/metadata.mjs) into the original HTML. The homepage and browser player have separate titles, descriptions, canonical URLs, Open Graph and X large-image cards, and Schema.org data for the site, page and game. The sitemap contains only built pages. `robots.txt` links to it. The custom error page is marked `noindex`.

The production origin defaults to `https://rustcraft.breadsticklabs.com`. If the public host changes, set `RUSTCRAFT_SITE_URL` to the HTTPS origin at build time and check that it agrees with the deployment. Keep preview assets on public, directly accessible URLs.

[render-share.mjs](scripts/render-share.mjs) extracts two 1200 × 630 JPEGs from the committed 1080p WebM. The [home card](public/share/rustcraft-ridge-150-v3.jpg) uses frame 43. The [play card](public/share/rustcraft-porch-150-v3.jpg) uses frame 395. Both players fit in the central square for compact thumbnails. Put titles in HTML so they stay readable. When replacing a card, change the filename and update its alt text in the metadata. Social clients can keep their own cached copy.

See the [Open Graph image properties](https://ogp.me/#structured), [Apple Messages guidance](https://developer.apple.com/documentation/technotes/tn3156-create-rich-previews-for-messages), [Teams preview fields](https://learn.microsoft.com/en-us/microsoftteams/platform/concepts/build-and-test/share-to-teams-from-web-apps#craft-your-website-preview) and [VideoGame schema](https://schema.org/VideoGame).

## Verify

From `site/` run

```sh
npm ci
npm run check
npx --no-install playwright install --only-shell chromium
npm run test:browser -- tests/hero.spec.js tests/sharing.spec.js tests/website.spec.js
```

Build with the matching `target/web` engine to check the browser-game page. A site-only build omits that page and its sitemap entry. The [release guide](../docs/delivery.md#website-only-changes) describes the deployment workflow.

For visual review, inspect the initial paint on a slow connection, the first handoff and one complete loop. At phone, tablet and wide desktop widths check the players, the text and both actions. Pause and resume with the keyboard, then try a failed video request and reduced motion. Inspect page source with JavaScript disabled. After deployment check the public URLs, both JPEGs and the sitemap, then preview the links in an unsent compose window. Cached results, user settings and crops vary by client.
