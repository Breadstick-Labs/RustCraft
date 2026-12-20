//! A cutter uses one input and an explicit choice. Keep these recipes out
//! of the crafting grid: one stone has several possible results.
use crate::{Slot, Stack, life::Cell};
use serde::{Deserialize, Serialize};

/// A choice is bound to the station and exact stack the player saw.
/// The server looks up the result again, including its quantity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cut {
    pub station: Cell,
    pub input: Stack,
    pub result: Stack,
    pub target: Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Cursor,
    Slot(Slot),
    /// Shift-click or Quick on touch controls. Stop at the last whole yield.
    Inventory,
}

pub const INPUT: Slot = Slot::Grid(0);

include!(concat!(env!("OUT_DIR"), "/cuts.rs"));

/// Exact yields in menu order, shared by the preview, text client and host.
pub fn choices(input: Stack) -> impl Iterator<Item = Stack> {
    let rows = if input.valid() {
        cuts(input.id, input.meta)
    } else {
        &[]
    };
    rows.iter().copied()
}
