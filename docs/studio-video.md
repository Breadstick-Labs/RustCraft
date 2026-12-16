# Video export and licensing in RustCraft Studio

**You can script, play and export PNG frames with Studio alone.** For a movie, install [FFmpeg](https://ffmpeg.org/download.html) separately or import the frames into your editor. Studio runs FFmpeg as a separate program only when you choose video export. The download includes no FFmpeg binaries or libraries.

## Save one video

Click **Export…**, choose a location and filename, then click **Save**. Studio shows progress and saves a single WebM file. For MP4, choose **MP4 video…** from the arrow beside **Export…**. You can save beside other files. **Cancel** leaves existing videos alone. Studio cleans up unfinished work after an interruption.

See [Export Gallery at 1440p](shot-scripting.md#export-gallery-at-1440p) for a walkthrough.

## Choose an export

| Goal | Format | Encoder to look for |
| --- | --- | --- |
| Edit or compare exact frames | Numbered PNGs | Built into Studio |
| Share a video on the web | WebM with VP9 | `libvpx-vp9` |
| Deliver to a player or editor that requires H.264 | MP4 with H.264/AVC | `libx264` |

Run `ffmpeg -hide_banner -encoders` to check your installation. See [Make a video](shot-scripting.md#make-a-video) for export steps.

## Before sharing

- **Artwork and footage.** The [RustCraft Noncommercial License](../LICENSE) covers the project’s original assets. When sharing covered work or adaptations, credit [RustCraft by Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft) and follow the license’s redistribution terms. Commercial use of covered work requires separate written permission. Check permissions before monetizing a video and clear any music, skins or textures you add.
- **Encoder software.** Running a GPL encoder alone does not put your ordinary video under the GPL. The contents of the output matter. See [GPLv2 §0](https://opensource.org/license/gpl-2.0) and [GPLv3 §2](https://opensource.org/license/gpl-3.0). Redistributing FFmpeg can require license notices and access to matching source code. Check the [specific build](https://ffmpeg.org/legal.html). Enabling [libx264](https://ffmpeg.org/general.html#x264) makes FFmpeg a GPL build, even if you only export WebM.
- **Codec patents.** WebM and MP4 are file containers. [Google’s royalty-free patent grant](https://www.webmproject.org/license/additional/) covers specified WebM implementations and only certain Google-licensable claims. [Access Advance](https://accessadvance.com/vdp-pool-license-scope/) also lists VP9 for streaming services. [Via LA](https://www.via-la.com/licensing-programs/avc-h-264/) describes separate H.264 terms for encoder products and streaming. Those programs alone cannot determine whether your use requires a license.

This guide is informational. [Patent rights vary by country](https://www.wipo.int/en/web/patents/law). For commercial distribution, bundled encoders or a streaming service, seek advice for the countries where you operate.
