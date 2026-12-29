# Studio in the browser

## Desktop capability audit

| Desktop capability | Classification | Browser scope and reason |
| --- | --- | --- |
| Shot parsing and validation | Reusable | Compile the Rust shot language and scene evaluator to WebAssembly so camera moves, expressions, actors and timing use desktop semantics. |
| Editing | Needs browser-specific work | Use a text editor with Apply and diagnostics. Native window controls and dialogs require a replacement. |
| Example scenes | Reusable | Embed the same starter and example scripts with Classic artwork. No file discovery is necessary. |
| Preview, playback and scrubbing | Needs browser-specific work | Share scene stepping and drawing. WebGPU readback must be asynchronous, playback must yield to the browser and prepared frames need a bounded cache. |
| Item, actor and structure catalogs | Reusable | Share desktop item, placed-state, mob, projectile and structure registries, filters, poses and rendering. |
| Inspector controls | Needs browser-specific work | Use responsive lists, form controls, pointer orbit and PNG downloads. Desktop review sheets and the inventory player panel remain in the app. |
| Script imports and saves | Needs browser-specific work | Open a chosen UTF-8 .shot file and download editor text, including unfinished edits. No automatic overwrite. |
| World imports, local texture packs and directory access | Desktop-only | The browser has no access to desktop asset paths. Use bundled assets and report unsupported bindings. |
| PNG capture | Needs browser-specific work | Download the current preview canvas at its rendered size. |
| Video export | Needs browser-specific work | Encode silent frames at script cadence with a supported browser encoder and package them for download. |
| FFmpeg and full-resolution renders | Desktop-only | The native executable and large render targets are outside the preview resource budget. |
| Local agent tools | Desktop-only | These depend on local processes and filesystem integration. |

The browser workspace is a separate entry point at `/studio/`. It should never be required to load the website or play the game.

## Browse the catalogs

Switch between **Items**, **Actors**, **Structures** and **Scripts** at the top of the page. Switching pauses playback and keeps your script, including unapplied edits. Browsing does not insert anything into the script.

- **Items** includes stacks outside Creative. Search by name, ID, exact stack (`35:9`), source tile (`sprite:151`) or placed state (`#301`). Use **Placed states** for directions, growth stages and fill levels. Choose a stack to inspect its model, a ground pickup, the first-person view or the explorer. Use the controls below the frame to inspect connections, underside, grips, meals and matching armor where available. Pin a block to keep it in the background while changing hand items.
- **Actors** includes **Mobs** and **Projectiles**. Search for `mob:Sheep`, choose wool and age, then play a walk from the side. Try **Shorn** on an adult and change **Wool** to see its colored stubble. The browser includes the Classic artwork. Use [desktop Studio](mob-art.md) for local PNG repaints. Try [replaying an encounter](item-studio.md#replay-an-encounter) in **Motion**, then compare a bee’s hover, a tropical fish pattern or a villager’s region and job. Use **Field** to see terrain or **Isolated** for a plain stage.
- Choose **Sit** for a wolf, cat or parrot. Change **Collar** for a seated or bonded wolf or cat. Try **Young** and turn the camera to see the paws and tail.
- Pick a parrot and try **Flight** from frames 8 to 61. Switch to **Dance** for a sidestep and head bob from 10 to 64. In **Mimic**, watch the beak during the skeleton call at 12–19 and the creeper call at 46–53. The preview is silent.
- Select **Rear** on an adult polar bear. Step from frame 18 to 23 for the rise, then to 28 for the first swipe and 48 for the second. Cubs can watch the encounter.
- Choose an iron golem and select **Lift**. Compare frames 28, 33 and 38 from the side to see both arms rise and settle. Switch to **Offer** for a poppy in the right hand. Try all four crack levels.
- For a cat or ocelot, choose **Pounce**. Watch the low stalk at frame 4, the sprint at 18 and the strikes at 28 and 48. Cats can also **Nap** or **Hiss**. Try **Shake**, **Beg** and **Bite** on a wolf.
- **Structures** shows generated samples with their seed, origin and block count. Search by name or filter by realm. Choose **Pieces** to inspect a template or palette by path, such as `end_city/ship`. Choose **All realms** to return to the assembled samples. Use **Global** to compare the full layout and **Outside** to see the facade. Try **Inside** for a room cutaway or **Special** to focus on the named landmark. Set **Layers above** to reveal or hide the roof. See the [desktop guide](item-studio.md#inspect-structures) for batch captures.
- Drag to orbit and use **Zoom** to change the distance. Toggle **Night**, scrub frames 0–79 and use **Save PNG** to capture the selected view. Controls and the item list are excluded from the image.

## Preview a ride

In **Items**, search for `333:0` (oak boat), `641:0` (raft) or `328:0` (minecart). Choose the placed model and turn off **Grip model**. Set **Seat 0** to a player with a tool. In an ordinary boat or raft, set **Seat 1** to a chicken or piglet. Use **Swap seats** to change the order or choose **Empty** to remove a rider. Chest variants have one seat. A utility cart has none. If you change to a smaller vehicle, clear the unavailable seats or go back to a larger vehicle.

In a rideable minecart, try **Creeper** or **Glow squid** in **Seat 0**. A boat has a narrower passenger list. Switching to an incompatible vehicle keeps the selection and shows a warning until you choose a valid rider or **Empty**. Chest, furnace, TNT and hopper carts have no passenger seats.

Drag to orbit and zoom to inspect the pose. Select **Moving ride** and advance the preview to inspect paddling. **Open ride in Scripts** creates an editable path with the selected vehicle, riders and held items. Save any current script first or cancel the replacement prompt to keep editing it. Try **Passengers** in Scripts for a [seated camera cut and a cart exit](shot-scripting.md#seats-and-passenger-cameras).

## Try a camera move

1. Choose **Open Studio in browser** in the website’s Studio section and select **Scripts**. Bench starts with a log in a meadow. Drag the timeline to frame 48.
2. Change `smooth 2,2,4` to `smooth 4,2,4` in the script. Press **Apply** or Ctrl/⌘ + Enter. Compare the view at the same frame. **Reset** restores the example or the file you opened.
3. Press **Play** to loop. The frame buttons wrap at both ends. Select a shot to jump to its first frame. A film with `start` can begin partway through a shot, so its first shot may have a later output number.
4. Use **Download .shot** to save the editor text before leaving. **Open .shot** reads one UTF-8 script. Files stay on your device. The editor asks before replacing unsaved changes and has no draft recovery.

## Playback and exports

The editor uses the desktop parser, expressions, world generation, camera, cast, effects and look transitions. Both `current` and `classic` select Classic in the browser. A missing named pack produces a diagnostic. The browser cannot bind an external atlas. See the [shot language](shot-scripting.md) for commands.

Preview requires WebGPU in a module worker on HTTPS or localhost. **Retry** restarts the renderer without clearing the editor. Complex scenes can take several seconds to start or seek through. On-demand playback slows down to show each frame. Backward seeks rebuild the shot history. Desktop validation and resource limits still apply, and available browser memory or GPU limits can be lower.

**Prepare playback** stores compressed PNGs in a temporary IndexedDB database per run, up to 128 MiB including a per-frame allowance. Browser quota may be lower. Editing discards the cache. Cancel stops after the current operation. Other tabs keep their own caches. Web Locks protect active runs during cleanup on a subsequent visit. If storage or locking is unavailable, keep playing on demand. Game saves are separate.

In **Items → Placed / model**, choose a chest and drag **Lid** to set an angle from 0° to 90°. **Open** and **Close** animate the lid silently. **Large chest** pairs compatible blocks. Ender chests and cargo vehicles keep a single lid. For films, use [scripted chest cues](shot-scripting.md#stage-and-blocks).

**Save PNG** captures the selected frame. **Save WebM** or **Save MP4** encodes the whole applied film without sound. Studio tries available WebCodecs encoders in order (VP9, VP8, then H.264 in MP4). If those fail, browsers that can write lossy WebP can still export WebM using one VP8 keyframe per image. That fallback usually produces larger files. The downloaded extension reflects the format that succeeded. Each output frame gets a timestamp from its index and the script frame rate. Rendering speed does not set the exported duration. Encoded packets are limited to 128 MiB. Both downloads use preview dimensions, capped at 640 pixels on the longer side without enlarging smaller frames. The downloaded script retains its original size. Use [desktop Studio](item-studio.md) for higher resolution, FFmpeg, bulk review sheets and external texture packs.

On touch devices, wait for the file to finish, then tap **Download**. If the browser download manager rejects the file, use **Share file** where available to send it to a file manager. The link stays available until you dismiss it, create another file or leave the page. Keep Studio in the foreground during export.

## Verification

Run the [web build and browser tests](delivery.md) or select `npm run test:browser -- studio.spec.js` in `site/` after building. The Studio module lives in `target/web/studio/` and ships in the web archive. Site builds omit the workspace and launch link when that module is absent. The site copies the [Mediabunny muxer](https://www.npmjs.com/package/mediabunny/v/1.66.8) and its MPL 2.0 license locally. Only video export loads the muxer.

All eight desktop examples parsed and produced preview pixels in Chromium. These checks sample the renderer and do not establish identical output on every GPU.

| Script | Browser rendering check |
| --- | --- |
| Bench starter | Change the camera, compare frame 48, reset and recover the original image. |
| Workshop, Homecoming, First Flight, Breakwater, Lantern Loom | Render frame 48 of each. |
| Before Nightfall | Render output zero, visit all six scenes, then loop from 719 to zero. |
| Gallery | Seek 73 → 74 → 73 on demand and after preparing the film. Check that the first image returns. Verify the 219-frame VP9 export at 640 × 360 runs for 7.3 seconds at 30 fps. |
| Pack changes | Render frames 0, 20 and 52. Check that both `classic` and `current` use Classic in the browser, including during the wipe. |
| Desktop video fixture | Compare six 320 × 180 frames against native preview in rotated order, decode WebM and compare against PNGs at 24 fps. |
