//! Exercise the live simulation. Assertions run under ordinary cargo test.
//! The optional report consumes one record per completed case.
mod bed_placement;
mod bench;
mod blocks;
mod circuits;
mod climates;
mod crafting;
mod descent;
mod duration;
mod effort;
mod environment;
mod food;
mod goals;
mod growth;
mod shore;
mod vessels;
mod workshop;

use serde::Serialize;
use std::fmt::Display;

pub(crate) fn smelt_key(input: crate::Ingredient) -> String {
    let stack = input.stack;
    if input == crate::Ingredient::smelting(stack.id, -1) {
        stack.id.to_string()
    } else {
        format!("{}:{}", stack.id, stack.meta)
    }
}

pub(crate) fn record(group: &str, case: impl Display, facts: impl Serialize) {
    if std::env::var_os("RUSTCRAFT_REPORT").is_some() {
        let row = serde_json::json!({"group":group,"case":case.to_string(),"facts":facts});
        println!("RC_CASE {row}");
    }
}

/// Probe the same listener path used by Web Audio and the native mixer.
/// Record the first silent block for this event, including early releases.
pub(crate) fn cue_cutoff(gesture: crate::life::Gesture, now: u64) -> u8 {
    let (at, expected) = gesture.sound.unwrap();
    assert_eq!(at, now);
    let cutoff = (0..=64_u8)
        .find(|&distance| gesture.audible(now - 1, now, distance.into()).is_none())
        .expect("gesture is silent beyond the local area");
    assert_eq!(cutoff, 16);
    for block in 0..=32 {
        let expected =
            (block < cutoff).then(|| (expected, f32::from(cutoff - block) / f32::from(cutoff)));
        assert_eq!(gesture.audible(now - 1, now, block.into()), expected);
    }
    cutoff
}

/// Sample at every phase of each period that fits in the sound history.
/// A cancelled action can disappear from the hand before the next reply.
pub(crate) fn sparse_cues(
    start: u64,
    frames: &[crate::life::Gesture],
    expected: &[(u64, crate::life::ActionSound)],
) -> usize {
    let mut replays = 0;
    for interval in 1..=rustcraft_voxel::SOUND_WINDOW as usize {
        for phase in 0..interval {
            let mut previous = start - 1;
            let mut heard = Vec::new();
            for (tick, frame) in frames.iter().enumerate().skip(phase).step_by(interval) {
                let now = start + tick as u64;
                if let Some((sound, _)) = frame.audible(previous, now, 0.) {
                    heard.push((frame.sound.unwrap().0 - start, sound));
                }
                assert!(frame.audible(now, now, 0.).is_none());
                previous = now;
            }
            assert_eq!(heard, expected, "period {interval} phase {phase}");
            replays += 1;
        }
    }
    replays
}

#[test]
fn registry_size() {
    record(
        "registry",
        "live",
        serde_json::json!({
            "version":env!("CARGO_PKG_VERSION"),
            "states":rustcraft_voxel::Block::ALL.len(),
            "items":crate::ITEMS.len(),
            "recipes":crate::RECIPES.len(),
            "smelting":crate::SMELTING.len(),
        }),
    );
}
