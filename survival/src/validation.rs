//! Exercise the live simulation. Assertions run under ordinary cargo test.
//! The optional report consumes one record per completed case.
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
