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
        (161, 0) => &[
            // Granite
            (161, 3, 1), // Polished Granite
            (164, 2, 2), // Granite Slab
            (164, 5, 2), // Polished Granite Slab
            (165, 2, 1), // Granite Stairs
            (165, 5, 1), // Polished Granite Stairs
            (166, 2, 1), // Granite Wall
        ],
        (161, 1) => &[
            // Diorite
            (161, 4, 1), // Polished Diorite
            (164, 1, 2), // Diorite Slab
            (164, 4, 2), // Polished Diorite Slab
            (165, 1, 1), // Diorite Stairs
            (165, 4, 1), // Polished Diorite Stairs
            (166, 1, 1), // Diorite Wall
        ],
        (161, 2) => &[
            // Andesite
            (161, 5, 1), // Polished Andesite
            (164, 0, 2), // Andesite Slab
            (164, 3, 2), // Polished Andesite Slab
            (165, 0, 1), // Andesite Stairs
            (165, 3, 1), // Polished Andesite Stairs
            (166, 0, 1), // Andesite Wall
        ],
        (161, 3) => &[
            // Polished Granite
            (164, 5, 2), // Polished Granite Slab
            (165, 5, 1), // Polished Granite Stairs
        ],
        (161, 4) => &[
            // Polished Diorite
            (164, 4, 2), // Polished Diorite Slab
            (165, 4, 1), // Polished Diorite Stairs
        ],
        (161, 5) => &[
            // Polished Andesite
            (164, 3, 2), // Polished Andesite Slab
            (165, 3, 1), // Polished Andesite Stairs
        ],
        (162, 0) => &[
            // Block of Quartz
            (162, 1, 1), // Chiseled Quartz Block
            (162, 2, 1), // Quartz Pillar
            (162, 3, 1), // Quartz Bricks
            (164, 6, 2), // Quartz Slab
            (165, 6, 1), // Quartz Stairs
        ],
        (162, 4) => &[
            // Smooth Quartz Block
            (164, 7, 2), // Smooth Quartz Slab
            (165, 7, 1), // Smooth Quartz Stairs
        ],
        (163, 1) => &[
            // Red Sandstone
            (163, 2, 1), // Chiseled Red Sandstone
            (163, 3, 1), // Cut Red Sandstone
            (164, 8, 2), // Cut Red Sandstone Slab
            (164, 9, 2), // Red Sandstone Slab
            (165, 8, 1), // Red Sandstone Stairs
            (166, 3, 1), // Red Sandstone Wall
        ],
        (163, 3) => &[
            // Cut Red Sandstone
            (164, 8, 2), // Cut Red Sandstone Slab
        ],
        (163, 4) => &[
            // Smooth Red Sandstone
            (164, 10, 2), // Smooth Red Sandstone Slab
            (165, 9, 1),  // Smooth Red Sandstone Stairs
        ],
        (167, 0) => &[
            // Deepslate
            (167, 1, 1), // Cobbled Deepslate
            (167, 2, 1), // Polished Deepslate
            (167, 3, 1), // Deepslate Bricks
            (167, 4, 1), // Deepslate Tiles
            (167, 7, 1), // Chiseled Deepslate
            (169, 0, 2), // Cobbled Deepslate Slab
            (169, 1, 2), // Deepslate Brick Slab
            (169, 2, 2), // Deepslate Tile Slab
            (169, 3, 2), // Polished Deepslate Slab
            (170, 0, 1), // Cobbled Deepslate Stairs
            (170, 1, 1), // Deepslate Brick Stairs
            (170, 2, 1), // Deepslate Tile Stairs
            (170, 3, 1), // Polished Deepslate Stairs
            (173, 0, 1), // Cobbled Deepslate Wall
            (173, 1, 1), // Deepslate Brick Wall
            (173, 2, 1), // Deepslate Tile Wall
            (173, 3, 1), // Polished Deepslate Wall
        ],
        (167, 1) => &[
            // Cobbled Deepslate
            (167, 2, 1), // Polished Deepslate
            (167, 3, 1), // Deepslate Bricks
            (167, 4, 1), // Deepslate Tiles
            (167, 7, 1), // Chiseled Deepslate
            (169, 0, 2), // Cobbled Deepslate Slab
            (169, 1, 2), // Deepslate Brick Slab
            (169, 2, 2), // Deepslate Tile Slab
            (169, 3, 2), // Polished Deepslate Slab
            (170, 0, 1), // Cobbled Deepslate Stairs
            (170, 1, 1), // Deepslate Brick Stairs
            (170, 2, 1), // Deepslate Tile Stairs
            (170, 3, 1), // Polished Deepslate Stairs
            (173, 0, 1), // Cobbled Deepslate Wall
            (173, 1, 1), // Deepslate Brick Wall
            (173, 2, 1), // Deepslate Tile Wall
            (173, 3, 1), // Polished Deepslate Wall
        ],
        (167, 2) => &[
            // Polished Deepslate
            (167, 3, 1), // Deepslate Bricks
            (167, 4, 1), // Deepslate Tiles
            (169, 1, 2), // Deepslate Brick Slab
            (169, 2, 2), // Deepslate Tile Slab
            (169, 3, 2), // Polished Deepslate Slab
            (170, 1, 1), // Deepslate Brick Stairs
            (170, 2, 1), // Deepslate Tile Stairs
            (170, 3, 1), // Polished Deepslate Stairs
            (173, 1, 1), // Deepslate Brick Wall
            (173, 2, 1), // Deepslate Tile Wall
            (173, 3, 1), // Polished Deepslate Wall
        ],
        (167, 3) => &[
            // Deepslate Bricks
            (167, 4, 1), // Deepslate Tiles
            (169, 1, 2), // Deepslate Brick Slab
            (169, 2, 2), // Deepslate Tile Slab
            (170, 1, 1), // Deepslate Brick Stairs
            (170, 2, 1), // Deepslate Tile Stairs
            (173, 1, 1), // Deepslate Brick Wall
            (173, 2, 1), // Deepslate Tile Wall
        ],
        (167, 4) => &[
            // Deepslate Tiles
            (169, 2, 2), // Deepslate Tile Slab
            (170, 2, 1), // Deepslate Tile Stairs
            (173, 2, 1), // Deepslate Tile Wall
        ],
        (168, 0) => &[
            // Tuff
            (168, 1, 1), // Polished Tuff
            (168, 2, 1), // Tuff Bricks
            (168, 3, 1), // Chiseled Tuff
            (168, 4, 1), // Chiseled Tuff Bricks
            (169, 4, 2), // Polished Tuff Slab
            (169, 5, 2), // Tuff Brick Slab
            (169, 6, 2), // Tuff Slab
            (170, 4, 1), // Polished Tuff Stairs
            (170, 5, 1), // Tuff Brick Stairs
            (170, 6, 1), // Tuff Stairs
            (173, 4, 1), // Polished Tuff Wall
            (173, 5, 1), // Tuff Brick Wall
            (173, 6, 1), // Tuff Wall
        ],
        (168, 1) => &[
            // Polished Tuff
            (168, 2, 1), // Tuff Bricks
            (168, 4, 1), // Chiseled Tuff Bricks
            (169, 4, 2), // Polished Tuff Slab
            (169, 5, 2), // Tuff Brick Slab
            (170, 4, 1), // Polished Tuff Stairs
            (170, 5, 1), // Tuff Brick Stairs
            (173, 4, 1), // Polished Tuff Wall
            (173, 5, 1), // Tuff Brick Wall
        ],
        (168, 2) => &[
            // Tuff Bricks
            (168, 4, 1), // Chiseled Tuff Bricks
            (169, 5, 2), // Tuff Brick Slab
            (170, 5, 1), // Tuff Brick Stairs
            (173, 5, 1), // Tuff Brick Wall
        ],
        (168, 5) => &[
            // Calcite
            (168, 6, 1), // Calcite Pillar
            (168, 7, 1), // Polished Calcite
            (168, 8, 1), // Polished Calcite Bricks
            (169, 7, 2), // Calcite Slab
            (169, 8, 2), // Polished Calcite Brick Slab
            (169, 9, 2), // Polished Calcite Slab
            (170, 7, 1), // Calcite Stairs
            (170, 8, 1), // Polished Calcite Brick Stairs
            (170, 9, 1), // Polished Calcite Stairs
            (173, 7, 1), // Calcite Wall
            (173, 8, 1), // Polished Calcite Brick Wall
            (173, 9, 1), // Polished Calcite Wall
        ],
        (168, 7) => &[
            // Polished Calcite
            (168, 8, 1), // Polished Calcite Bricks
            (169, 8, 2), // Polished Calcite Brick Slab
            (169, 9, 2), // Polished Calcite Slab
            (170, 8, 1), // Polished Calcite Brick Stairs
            (170, 9, 1), // Polished Calcite Stairs
            (173, 8, 1), // Polished Calcite Brick Wall
            (173, 9, 1), // Polished Calcite Wall
        ],
        (168, 8) => &[
            // Polished Calcite Bricks
            (169, 8, 2), // Polished Calcite Brick Slab
            (170, 8, 1), // Polished Calcite Brick Stairs
            (173, 8, 1), // Polished Calcite Brick Wall
        ],
        (174, 0) => &[
            // Basalt
            (174, 1, 1), // Polished Basalt
        ],
        (174, 3) => &[
            // Blackstone
            (174, 5, 1), // Polished Blackstone
            (174, 6, 1), // Polished Blackstone Bricks
            (174, 8, 1), // Chiseled Polished Blackstone
            (175, 0, 2), // Blackstone Slab
            (175, 1, 2), // Polished Blackstone Brick Slab
            (175, 2, 2), // Polished Blackstone Slab
            (176, 0, 1), // Blackstone Stairs
            (176, 1, 1), // Polished Blackstone Brick Stairs
            (176, 2, 1), // Polished Blackstone Stairs
            (177, 0, 1), // Blackstone Wall
            (177, 1, 1), // Polished Blackstone Brick Wall
            (177, 2, 1), // Polished Blackstone Wall
        ],
        (174, 5) => &[
            // Polished Blackstone
            (174, 6, 1), // Polished Blackstone Bricks
            (174, 8, 1), // Chiseled Polished Blackstone
            (175, 1, 2), // Polished Blackstone Brick Slab
            (175, 2, 2), // Polished Blackstone Slab
            (176, 1, 1), // Polished Blackstone Brick Stairs
            (176, 2, 1), // Polished Blackstone Stairs
            (177, 1, 1), // Polished Blackstone Brick Wall
            (177, 2, 1), // Polished Blackstone Wall
        ],
        (174, 6) => &[
            // Polished Blackstone Bricks
            (175, 1, 2), // Polished Blackstone Brick Slab
            (176, 1, 1), // Polished Blackstone Brick Stairs
            (177, 1, 1), // Polished Blackstone Brick Wall
        ],
        _ => &[],
    };
    rows.iter().map(move |&(id, meta, count)| Stack {
        id,
        meta: if input.id == 251 { input.meta } else { meta },
        count,
    })
}
