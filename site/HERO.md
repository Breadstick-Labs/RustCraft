# Before Nightfall

The [RustCraft homepage](https://rustcraft.breadsticklabs.com/) uses a 24-second silent loop. Two explorers start on a ridge, gather timber, build a lakeside home and cross a gorge to a torchlit gate. The homepage supplies its own copy, controls and contrast gradient.

The site ships the encoded files in [public/hero](public/hero/) and the link images in [public/share](public/share/). A normal website build needs Node 24 and the locked dependencies. It can use these files without Rust, Python, FFmpeg or the source master.

## Direct and capture

The 1.5.0 shoot uses the renderer and assets from gameplay revision `39dea71`. The old recorder revision `923b80d` was unavailable, so this version reconstructs the six shots from the 1.2.1 film, its frame counts and its seeds. Keep the [recorder](../native/src/renderer/studio/cinema.rs), [sets](../native/src/renderer/studio/cinema/sets.rs) and [camera paths](../native/src/renderer/studio/cinema/direction.rs) together. They compile only in native Item Studio tests.

The recorder draws the real terrain, sky, avatars, particles and creatures without the HUD. The two peers wear the Shore Scout and Lantern Keeper outfits. Their movements and the edits are staged in disposable wilderness worlds. The film compresses construction and time of day. The game ships without these sets.

| Production order | Frames at 30 fps | Direction |
| --- | ---: | --- |
| Dawn | 108 | Seed 21333. Follow both players through the flowers toward the sunrise. |
| Timber | 75 | Seed 16427. Move close enough to see the wood chips. |
| Rise | 180 | Orbit the site as the floor, walls, roof, chimney, lights and garden appear. |
| Porch | 87 | Hold on the finished house. Have the players turn together. |
| Crossing | 114 | Seed 37338. Lift the camera over the bridge. |
| Charge | 156 | Return to seed 16427. Reveal the crowd, then pass behind the timber post. |

The recorder places the export boundary 15 frames into Dawn. Frames 719 and 0 are consecutive moments on the same moving camera path. Keep the action on the right to clear the desktop headline. Review the scaffold ascent and descent, roof, bridge, gate and timber wipe at both phone and ultrawide widths.

Use the repository Rust toolchain, a wgpu graphics adapter, FFmpeg and ffprobe. Start with an empty output directory. For a sparse 640 × 360 proof, set `RUSTCRAFT_PROOF=1` and use a separate destination. From the repository root, run the following for the full master.

```sh
RUSTCRAFT_FILM="$PWD/target/cinema/frames" cargo test --locked --profile desktop \
  -p rustcraft-native --features item-studio studio::cinema::capture -- --ignored --nocapture
ffmpeg -framerate 30 -i target/cinema/frames/%04d.png -frames:v 720 \
  -vf "eq=contrast=1.035:saturation=1.045:brightness=0.012,vignette=PI/6,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
  -an -c:v libx264 -crf 14 -preset medium -colorspace bt709 -color_primaries bt709 \
  -color_trc bt709 -movflags +faststart target/cinema/before-nightfall.mp4
```

Each frame combines three camera exposures at 3840 × 2160 into one 1920 × 1080 PNG. Actors advance once per frame. The recorder checks the camera against loaded blocks and uses the game’s clear-weather lighting. The 1.5.0 master used for the site has SHA-256 `5f98707aeec6ebe209bca8bb4b0125babab8715ae78964bd5fe53a97a40f1381`. GPU, encoder and toolchain differences can affect pixels and hashes.

## Encode and publish the website assets

Use the master above. FFmpeg needs libvpx-vp9, libx264, libwebp and the MJPEG encoder.

```sh
node site/scripts/render-hero.mjs target/cinema/before-nightfall.mp4
node site/scripts/render-share.mjs
```

The [encoder](scripts/render-hero.mjs) produces two-pass VP9 and a fast-start H.264 fallback. It checks for one video stream, the expected resolution and codec, 30 fps, 720 frames, 24 seconds and 4:2:0 color. It stages the results before copying them into the site. Regenerate the share cards separately whenever you change the footage.

| Initial viewport | WebM | WebM bytes | WebP bytes |
| --- | --- | ---: | ---: |
| Below 740 px | 960 × 540 | 2,833,084 | 44,858 |
| 740–1439 px | 1280 × 720 | 4,899,333 | 69,246 |
| 1440 px and up | 1920 × 1080 | 8,959,947 | 122,124 |

Each WebP comes from **frame zero of its encoded WebM**. The encoder converts the BT.709 video color matrix to BT.601 for lossy WebP. On the capture Mac, FFmpeg lacked libwebp, so the poster step decoded BT.709 to RGB and used Sharp’s WebP encoder at quality 90 and effort 6. Both paths go through the same poster checks. Always use the site posters with the hero. The full-range 1280 × 720 MP4 fallback uses the same master and start time and is 5,402,110 bytes. The encoder compares each poster with the first decoded frame of both video formats at 320 × 180. A mean absolute RGB difference of four or more on the 0–255 scale stops the export.

## Playback

1. The [homepage](src/index.html) has a high-priority responsive picture and a muted, inline, looping video without a source. Both elements share an identical crop. The image works with JavaScript off.
2. [hero.js](public/hero.js) lets the image paint and selects a single video using the chosen poster and the browser's decoding capabilities. A browser that can decode H.264 but cannot confirm VP9 file decoding uses the MP4. Resizing does not restart the movie.
3. The video only starts in view with the tab visible. Reduced motion, data saving, unsupported codecs and media errors leave the still visible. A blocked autoplay attempt offers a play button.
4. The image remains below the video until playback begins and a frame is ready. The MP4 fades in over 140 ms because some native players present a later frame first. The pause button freezes the film independently of the soundtrack and gallery. A user pause survives scrolling away and returning.

## Sharing and search

The [build](scripts/build.mjs) writes [metadata](scripts/metadata.mjs) into the original HTML. The homepage and browser player have separate titles, descriptions, canonical URLs, Open Graph and X large-image cards, and Schema.org data for the site, page and game. The sitemap contains only built pages. `robots.txt` links to it. The custom error page is marked `noindex`.

The production origin defaults to `https://rustcraft.breadsticklabs.com`. If the public host changes, set `RUSTCRAFT_SITE_URL` to the HTTPS origin at build time and check that it agrees with the deployment. Keep preview assets on public, directly accessible URLs.

[render-share.mjs](scripts/render-share.mjs) extracts two 1200 × 630 JPEGs from the committed 1080p WebM. The [home card](public/share/rustcraft-ridge-150.jpg) uses frame 43. The [play card](public/share/rustcraft-porch-150.jpg) uses frame 395. Both players fit in the central square for compact thumbnails. Put titles in HTML so they stay readable. When replacing a card, change the filename and update its alt text in the metadata. Social clients can keep their own cached copy.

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
