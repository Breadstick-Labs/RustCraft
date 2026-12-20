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

/// Portable item ID, variant and yield, in the order shown in the menu.
/// The same lookup drives the preview, the text client and the host.
pub fn choices(input: Stack) -> impl Iterator<Item = Stack> {
    let rows: &[(u16, u64, u8)] = match (input.id, input.meta) {
        _ if !input.valid() => &[],
        (1, 0) => &[
            (140, 0, 1),
            (44, 0, 2), // stone
            (98, 0, 1),
            (109, 0, 1),
            (44, 5, 2),
            (128, 0, 1), // stone bricks
            (4, 0, 1),
            (67, 0, 1),
            (44, 3, 2), // cobblestone
            (150, 8, 1),
            (150, 1, 1),
        ],
        (4, 0) => &[(67, 0, 1), (44, 3, 2), (150, 1, 1)],
        (48, 0) => &[(140, 1, 1), (137, 0, 2), (150, 3, 1)],
        (129, 0) => &[(137, 6, 2)],
        (98, 0) => &[(109, 0, 1), (44, 5, 2), (128, 0, 1), (150, 8, 1)],
        (98, 1) => &[(140, 2, 1), (137, 1, 2), (150, 4, 1)],
        (45, 0) => &[(108, 0, 1), (44, 4, 2), (150, 0, 1)],
        (24, 0) => &[
            (140, 3, 1),
            (44, 1, 2),
            (132, 0, 1),
            (130, 0, 1),
            (137, 7, 2),
            (150, 7, 1),
        ],
        (131, 0) => &[(140, 4, 1), (137, 2, 2)],
        (130, 0) => &[(137, 7, 2)],
        (112, 0) => &[(114, 0, 1), (137, 4, 2), (136, 0, 1), (150, 5, 1)],
        (134, 0) => &[(140, 6, 1), (137, 5, 2), (150, 6, 1)],
        (121, 0) => &[(133, 0, 1), (140, 5, 1), (137, 3, 2), (150, 2, 1)],
        (133, 0) => &[(140, 5, 1), (137, 3, 2), (150, 2, 1)],
        (251, 0..=15) => &[(146, 0, 1), (145, 0, 2)],
        _ => &[],
    };
    rows.iter().map(move |&(id, meta, count)| Stack {
        id,
        meta: if input.id == 251 { input.meta } else { meta },
        count,
    })
}
