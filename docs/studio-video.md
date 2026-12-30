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

## Reproduce the redstone films

Open **Scripts → Examples** and choose **Breakwater** or **Lantern Loom**. **Check all** tests the timing before you record. Both films start with the circuit at rest. A fresh replay rebuilds it. The examples use 30 frames per second and the circuit runs at 20 game ticks per second. All times below are local to the shot, starting at zero.

To record the same takes from the project root with Studio and FFmpeg on your path, choose unused output names and run

```sh
rustcraft-studio check examples/shots/breakwater.shot
rustcraft-studio movie examples/shots/breakwater.shot breakwater.mp4
rustcraft-studio check examples/shots/lantern-loom.shot
rustcraft-studio movie examples/shots/lantern-loom.shot lantern-loom.mp4
```

For a closer look, pause at frame 54 of Breakwater to see the piston heads and at frame 216 of Lantern Loom to see both diamonds. See [Film a live circuit](shot-scripting.md#film-a-live-circuit) to edit the timing.

### Breakwater

One switch sends a pulse through 16 banks of 18 upward-facing sticky pistons. A second switch locks the entry repeater from the side. Watch the drive lever stay on while the first bank waits for the lock to release.

- Place the drive at `(-26,0,0)`, pointing into an eastward repeater at `(-25,0,0)`. The lock lever at `(-25,0,-2)` feeds a southward repeater at `(-25,0,-1)`. Both repeaters use setting 1. Put dust at `(-24,0,0)`.
- Number the banks from 0 through 15. For each bank set `x = 3 × bank − 22`. Place an eastward repeater at `(x−1,0,0)` on setting 1 in the first bank and setting 2 thereafter. Put dust at `(x,0,0)` and `(x+1,0,0)` to carry the signal to the next bank.
- Run a row of stone from `(x,0,−9)` through `(x,0,9)`, leaving the center dust in place. Lay dust on top of the stone and put a sticky piston one block east of each stone. The dust powers the stone underneath it, which drives the adjacent piston. Put a movable cap on each piston. The first bank takes four game ticks to lift or return. Each further bank adds four. Wire strength falls from 14 beside the center to 6 at the ends.

| Input | First bank | Last bank |
| --- | --- | --- |
| Drive high at tick 10, low at 34 | Up at 14, down at 38 | Up at 74, down at 98 |
| Lock high at 80, drive high at 90 | Stays down | Stays down |
| Unlock at 108, drive low at 190 | Up at 114, down at 194 | Up at 174, down at 254 |

### Lantern Loom

Eight parallel lanes carry one byte at a time. Each row of lights is a bit, with bit 0 at the north edge. At `z = 3 × bit − 10`, set a lever at `(-24,0,z)`. For each of 16 columns use `x = 3 × column − 22`. Place an eastward repeater on setting 4 at `(x−1,0,z)` and dust at X positions `x` and `x+1` on the same row. The two dust taps reach strengths 15 and 14. On each side of each tap, place a repeater on setting 1. Face the north repeater north and the south repeater south so each reads the dust. These four repeaters light two ticks after the tap.

Start at zero. Beginning at tick 8, flip only the levers whose bits changed, every eight game ticks. These hexadecimal values form a hollow diamond followed by a solid one.

```text
18 24 42 81 42 24 18 00  18 3C 7E FF 7E 3C 18 00
```

Column 0 repeats the input eight game ticks later. Column 15 trails the input by 128 ticks. The first two bits reach the dust at tick 16 in column 0 and at 136 in column 15. The display repeaters light at ticks 18 and 138. Returning the inputs to zero at tick 128 clears the last dust at 256 and the display at 258.

### Check every output

The [stage plans](../native/src/renderer/studio/cinema/circuits.rs) place the components. The [timing tests](../native/src/renderer/studio/cinema/circuits/tests.rs) compare their actual states against delayed input histories on every frame. A separate test fills all 288 pistons and all 512 display repeaters, then drains each circuit three times. To see the output masks, run

```sh
cargo test --locked --profile desktop -p rustcraft-native --features item-studio --bin rustcraft-native -- renderer::studio::cinema::circuits:: --nocapture --test-threads=1
```

## Before sharing

- **Artwork and footage.** The [RustCraft Noncommercial License](../LICENSE) covers the project’s original assets. When sharing covered work or adaptations, credit [RustCraft by Breadstick Labs](https://github.com/Breadstick-Labs/RustCraft) and follow the license’s redistribution terms. Commercial use of covered work requires separate written permission. Check permissions before monetizing a video and clear any music, skins or textures you add.
- **Encoder software.** Running a GPL encoder alone does not put your ordinary video under the GPL. The contents of the output matter. See [GPLv2 §0](https://opensource.org/license/gpl-2.0) and [GPLv3 §2](https://opensource.org/license/gpl-3.0). Redistributing FFmpeg can require license notices and access to matching source code. Check the [specific build](https://ffmpeg.org/legal.html). Enabling [libx264](https://ffmpeg.org/general.html#x264) makes FFmpeg a GPL build, even if you only export WebM.
- **Codec patents.** WebM and MP4 are file containers. [Google’s royalty-free patent grant](https://www.webmproject.org/license/additional/) covers specified WebM implementations and only certain Google-licensable claims. [Access Advance](https://accessadvance.com/vdp-pool-license-scope/) also lists VP9 for streaming services. [Via LA](https://www.via-la.com/licensing-programs/avc-h-264/) describes separate H.264 terms for encoder products and streaming. Those programs alone cannot determine whether your use requires a license.

This guide is informational. [Patent rights vary by country](https://www.wipo.int/en/web/patents/law). For commercial distribution, bundled encoders or a streaming service, seek advice for the countries where you operate.
