# Studio in the browser

## Desktop capability audit

| Desktop capability | Classification | Browser scope and reason |
| --- | --- | --- |
| Shot parsing and validation | Reusable | Compile the Rust shot language and scene evaluator to WebAssembly so camera moves, expressions, actors and timing use desktop semantics. |
| Editing | Needs browser-specific work | Use a text editor with Apply and diagnostics. Native window controls and dialogs require a replacement. |
| Example scenes | Reusable | Embed the same starter and example scripts with the built-in looks. No file discovery is necessary. |
| Preview, playback and scrubbing | Needs browser-specific work | Share scene stepping and drawing. WebGPU readback must be asynchronous, playback must yield to the browser and prepared frames need a bounded cache. |
| Standalone item and actor inspectors | Desktop-only | These are separate desktop workspaces. Scripted items and actors remain part of a shot. |
| Script imports and saves | Needs browser-specific work | Open a chosen UTF-8 .shot file and download editor text, including unfinished edits. No automatic overwrite. |
| World imports, local texture packs and directory access | Desktop-only | The browser has no access to desktop asset paths. Use bundled assets and report unsupported bindings. |
| PNG capture | Needs browser-specific work | Download the current preview canvas at its rendered size. |
| Video export | Needs browser-specific work | Encode silent frames at script cadence with a supported browser encoder and package them for download. |
| FFmpeg and full-resolution renders | Desktop-only | The native executable and large render targets are outside the preview resource budget. |
| Local agent tools | Desktop-only | These depend on local processes and filesystem integration. |

The browser workspace is a separate entry point at `/studio/`. It should never be required to load the website or play the game.

## Try a camera move

1. Choose **Open Studio in browser** in the website’s Studio section. Bench starts with a log in a meadow. Drag the timeline to frame 48.
2. Change `smooth 2,2,4` to `smooth 4,2,4` in the script. Press **Apply** or Ctrl/⌘ + Enter. Compare the view at the same frame. **Reset** restores the example or the file you opened.
3. Press **Play** to loop. The frame buttons wrap at both ends. Select a shot to jump to its first frame. A film with `start` can begin partway through a shot, so its first shot may have a later output number.
4. Use **Download .shot** to save the editor text before leaving. **Open .shot** reads one UTF-8 script. Files stay on your device. The editor asks before replacing unsaved changes and has no draft recovery.

## Playback and exports

The editor uses the desktop parser, expressions, world generation, camera, cast, effects and look transitions. Use `current` (Classic), `classic` or `storybook` for textures. A missing named pack produces a diagnostic. The browser cannot bind an external atlas. See the [shot language](shot-scripting.md) for commands.

Preview requires WebGPU in a module worker on HTTPS or localhost. **Retry** restarts the renderer without clearing the editor. Complex scenes can take several seconds to start or seek through. On-demand playback slows down to show each frame. Backward seeks rebuild the shot history. Desktop validation and resource limits still apply, and available browser memory or GPU limits can be lower.

**Prepare playback** stores compressed PNGs in a temporary IndexedDB database per run, up to 128 MiB including a per-frame allowance. Browser quota may be lower. Editing discards the cache. Cancel stops after the current operation. Other tabs keep their own caches. Web Locks protect active runs during cleanup on a subsequent visit. If storage or locking is unavailable, keep playing on demand. Game saves are separate.

**Save PNG** captures the selected frame. **Save WebM** encodes the whole applied film without sound using WebCodecs and VP9 or VP8 where supported. Each output frame gets a timestamp from its index and the script frame rate. Rendering speed does not set the exported duration. Encoded packets are limited to 128 MiB. Both downloads use preview dimensions, capped at 640 pixels on the longer side without enlarging smaller frames. The downloaded script retains its original size. Use [desktop Studio](item-studio.md) for higher resolution, FFmpeg and the inspectors.

## Verification

Run the [web build and browser tests](delivery.md) or select `npm run test:browser -- studio.spec.js` in `site/` after building. The Studio module lives in `target/web/studio/` and is included in the development preview. The release workflow currently archives only the player. Site builds omit the workspace and launch link when that module is absent. The site copies the [Mediabunny muxer](https://www.npmjs.com/package/mediabunny/v/1.66.8) and its MPL 2.0 license locally. Only WebM export loads the muxer.

All eight desktop examples parsed and produced preview pixels in Chromium. These checks sample the renderer and do not establish identical output on every GPU.

| Script | Browser rendering check |
| --- | --- |
| Bench starter | Change the camera, compare frame 48, reset and recover the original image. |
| Workshop, Homecoming, First Flight, Breakwater, Lantern Loom | Render frame 48 of each. |
| Before Nightfall | Render output zero, visit all six scenes, then loop from 719 to zero. |
| Gallery | Seek 73 → 74 → 73 on demand and after preparing the film. Check that the first image returns. Verify the 219-frame VP9 export at 640 × 360 runs for 7.3 seconds at 30 fps. |
| Pack changes | Render frames 0, 20 and 52 across the built-in looks and a wipe. |
| Desktop video fixture | Compare six 320 × 180 frames against native preview in rotated order, decode WebM and compare against PNGs at 24 fps. |
