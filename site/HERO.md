# Before Nightfall

The [RustCraft homepage](https://rustcraft.baileymiller.workers.dev/) uses a 24-second silent loop. Two explorers start on a ridge, gather timber, build a lakeside home and cross a gorge to a torchlit gate. The homepage supplies its own copy, controls and contrast gradient.

The site ships the encoded files in [public/hero](public/hero/) and the link images in [public/share](public/share/). A normal website build needs Node 24 and the locked dependencies. It can use these files without Rust, Python, FFmpeg or the source master.

## Direct and capture

The source shoot used the RustCraft renderer at `38edd13`. The production worktree on `feat/hero-films` contains the recorder and timeline at `923b80d9dc9363cc6bb5700fc7f725ed77af7768` on top of the 1.2.1 release. The two revisions have the same renderer. This website-only branch keeps the recorder separate so a media update can use the existing game release.

The recorder is a native, ignored GPU test in `native/src/renderer/cinema`. It renders the game to an offscreen target without the HUD. The director stages the paths of two player peers in the Lantern Keeper and Shore Scout skins, their gestures, the creatures, the camera, block edits and the time of day. The terrain, player and creature meshes, shaders, lighting and particles come from the game. The sequence is staged in disposable worlds and does not show uninterrupted Survival play.

| Production order | Frames at 30 fps | Direction |
| --- | ---: | --- |
| Dawn | 108 | Seed 21333. Follow both players through the flowers toward the sunrise. |
| Timber | 75 | Seed 16427. Move close enough to see the wood chips. |
| Rise | 180 | Orbit the site as the floor, walls, roof, chimney, lights and garden appear. |
| Porch | 87 | Hold on the finished house. Have the players turn together. |
| Crossing | 114 | Seed 37338. Lift the camera over the bridge. |
| Charge | 156 | Return to seed 16427. Reveal the crowd, then pass behind the timber post. |

`direction.rs` moves the export boundary 15 frames into the dawn shot. The last and first frames are consecutive moments on the same camera path. Keep the join inside a moving shot when retiming it. Keep key action on the right so the desktop headline stays clear. Review both the narrow and ultrawide crops before mastering.

To regenerate the selected master, use the production worktree with the repository Rust toolchain, Python 3.10+, a wgpu graphics adapter, FFmpeg with libx264 and ffprobe. Allow about 12 GB of scratch space for a full shoot. From that worktree's root run

```sh
python scripts/hero-films.py capture --film a
python scripts/hero-films.py master --film a
```

The capture first checks the paths and actor positions. It draws three exposures per frame at 3840 × 2160, resolves each exposure to 1920 × 1080, then writes PNGs to `target/cinema`. The master step checks the sequence, averages the exposures, applies the grade and writes a fast-start H.264 master to `dist/hero-films/before-nightfall.mp4`. Check the first and last frames, the roof scaffolds, the bridge and the gate after any change. The approved master has SHA-256 `2ea86de827b0fd33b1841a7b39d74dff86fb41204f3dd44102a67049dfe69af3`.

## Encode and publish the website assets

From the website worktree's repository root, point the encoder at the approved master. The example assumes a sibling production checkout called `hero-films`. FFmpeg needs libvpx-vp9, libx264, libwebp and the MJPEG encoder.

```sh
node site/scripts/render-hero.mjs ../hero-films/dist/hero-films/before-nightfall.mp4
node site/scripts/render-share.mjs
```

The [encoder](scripts/render-hero.mjs) produces two-pass VP9 and a fast-start H.264 fallback. It checks for one video stream, the expected resolution and codec, 30 fps, 720 frames, 24 seconds and 4:2:0 color. It stages the results before copying them into the site. Regenerate the share cards separately whenever you change the footage.

| Initial viewport | WebM | WebM bytes | WebP bytes |
| --- | --- | ---: | ---: |
| Below 740 px | 960 × 540 | 2,831,964 | 53,040 |
| 740–1439 px | 1280 × 720 | 4,908,568 | 78,896 |
| 1440 px and up | 1920 × 1080 | 8,981,124 | 138,074 |

Each WebP comes from **frame zero of its encoded WebM**. The encoder converts the BT.709 video color matrix to BT.601 for lossy WebP. The original review thumbnail was taken later in the shot. Always use the site posters with the hero. The full-range 1280 × 720 MP4 fallback uses the same master and start time and is 5,498,942 bytes. The encoder compares each poster with the first decoded frame of both video formats at 320 × 180. A mean absolute RGB difference of four or more on the 0–255 scale stops the export.

## Playback

1. The [homepage](src/index.html) has a high-priority responsive picture and a muted, inline, looping video without a source. Both elements share an identical crop. The image works with JavaScript off.
2. [hero.js](public/hero.js) lets the image paint and selects a single video using the chosen poster and the browser's decoding capabilities. A browser that can decode H.264 but cannot confirm VP9 file decoding uses the MP4. Resizing does not restart the movie.
3. The video only starts in view with the tab visible. Reduced motion, data saving, unsupported codecs and media errors leave the still visible. A blocked autoplay attempt offers a play button.
4. The image remains below the video until playback begins and a frame is ready. The MP4 fades in over 140 ms because some native players present a later frame first. The pause button freezes the film independently of the soundtrack and gallery. A user pause survives scrolling away and returning.

## Sharing and search

The [build](scripts/build.mjs) writes [metadata](scripts/metadata.mjs) into the original HTML. The homepage and browser player have separate titles, descriptions, canonical URLs, Open Graph and X large-image cards, and Schema.org data for the site, page and game. The sitemap contains only built pages. `robots.txt` links to it. The custom error page is marked `noindex`.

The production origin defaults to `https://rustcraft.baileymiller.workers.dev`. If the public host changes, set `RUSTCRAFT_SITE_URL` to the HTTPS origin at build time and check that it agrees with the deployment. Keep preview assets on public, directly accessible URLs.

[render-share.mjs](scripts/render-share.mjs) extracts two 1200 × 630 JPEGs from the committed 1080p WebM. The [home card](public/share/rustcraft-sunrise.jpg) uses frame 43. The [play card](public/share/rustcraft-cabin.jpg) uses frame 395. Both players fit in the central square for compact thumbnails. Put titles in HTML so they stay readable. When replacing a card, change the filename and update its alt text in the metadata. Social clients can keep their own cached copy.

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
