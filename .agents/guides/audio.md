# Audio and action feedback

[Handbook](README.md) · [Gameplay](gameplay.md) · [Multiplayer](multiplayer.md) · [Asset provenance](../../site/ARTWORK.md)

## Trace a cue before changing the mix

1. Find the confirmed transition. [Living updates](../../native/src/game_app/living.rs) route mining, edits and field actions. [View updates](../../native/src/game_app/view.rs) handle listener direction, nearby wildlife and riding. Check both local and connected play.
2. Follow the call into [Audio](../../native/src/audio.rs). Identify the `Cue`, gain and trigger condition. [Material impacts](../../native/src/audio/materials.rs) and [footsteps](../../native/src/audio/footsteps.rs) have their own selection logic. Keep presentation effects out of simulation decisions.
3. Check the target-specific `play` implementation. Desktop queues tones with `try_send` and opens the output device on a worker. It can drop a cue on a full channel. Missing hardware must leave gameplay usable. The WebAssembly path renders samples and calls the browser bridge.
4. For clipping or imbalance, compare [desktop mixing](../../native/src/audio/output.rs) and the [browser platform](../../native/src/web/platform.js). Both limit the combined signal. Browser unlock, the audio context and the title track have separate lifecycles. Check effects and music levels independently.

## Diagnose a double sound

A held input can span many frames. A remote snapshot can repeat the same action. Track the transition or original tick through the caller before adding a timer. Check an action once, its repeated observation and the next distinct action. Also test a muted action, first observation after joining and a scene change. A volume change should never replay history.

Use CPU assertions about emitted cues and sequence counts. The existing tests in [audio.rs](../../native/src/audio.rs) cover sparse updates, mute and late responses. Run the focused tests from the repository root.

```sh
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native audio::sparse_link
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native audio::field_feedback
```

Confirm the filters select tests. These verify event behavior. A browser unlocking problem also needs an automated browser case that exercises the gesture and verifies playback state. Follow [testing](testing.md) for GPU coordination. Keep generated captures and recordings local.
