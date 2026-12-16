//! Exercise the live simulation. Assertions run under ordinary cargo test.
//! The optional report consumes one record per completed case.
mod bench;
mod blocks;
mod circuits;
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
