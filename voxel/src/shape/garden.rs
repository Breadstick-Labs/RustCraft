//! Sixteenth-block selection and collision boxes for ground cover and cave plants.
use super::{Block, Shape};
use crate::Tilt;

/// Only a full face can carry moss. Stair backs depend on nearby corners.
pub fn moss_supports(cell: [i32; 3], mut read: impl FnMut([i32; 3]) -> Block) -> u8 {
    let mut sides = 0;
    for (i, offset) in Block::MOSS_SIDES.into_iter().enumerate() {
        let q = std::array::from_fn(|axis| cell[axis] + offset[axis]);
        let neighbor = read(q);
        if neighbor.is_air() || neighbor.launch_id() == 189 {
            continue;
        }
        let adjacent = if neighbor.stair().is_some() {
            super::horizontal(q, &mut read)
        } else {
            [Block::Air; 4]
        };
        if super::full_face_with(neighbor, offset, adjacent) {
            sides |= 1 << i;
        }
    }
    sides
}

/// Heights for both picking and meshing. Only the edges continuing up
/// onto the next block run to the top of the lower cell.
pub fn moss_edges(
    block: Block,
    cell: [i32; 3],
    mut read: impl FnMut([i32; 3]) -> Block,
) -> [u8; 4] {
    let mut sides = moss_supports(cell, &mut read);
    let mut tall = 0;
    if block == Block::PaleMossCarpet {
        let above = [cell[0], cell[1] + 1, cell[2]];
        tall = read(above).moss_fringe_mask();
        if tall != 0 {
            tall &= moss_supports(above, &mut read);
        }
    } else {
        sides &= block.moss_fringe_mask();
    }
    std::array::from_fn(|i| {
        if sides & (1 << i) == 0 {
            0
        } else if tall & (1 << i) == 0 {
            10
        } else {
            16
        }
    })
}

pub(super) fn carpet(block: Block, edges: [u8; 4]) -> Shape {
    let mut out = Shape::empty();
    if block == Block::PaleMossCarpet {
        out.add([0; 3], [16, 1, 16]);
    }
    for (i, height) in edges.into_iter().enumerate() {
        if height == 0 {
            continue;
        }
        let axis = if i < 2 { 0 } else { 2 };
        let mut min = [0; 3];
        let mut max = [16, height, 16];
        if i % 2 == 0 {
            max[axis] = 1;
        } else {
            min[axis] = 15;
        }
        out.add(min, max);
    }
    out
}

pub(super) fn shape(block: Block, neighbors: [Block; 4], collision: bool) -> Shape {
    let mut out = Shape::empty();
    match block.launch_id() {
        182..=184 | 186 | 187 | 193 | 194 => out.add([0; 3], [16; 3]),
        185 => out.add([0; 3], [16, 15, 16]),
        188 => out.add([0; 3], [16, 1, 16]),
        189 => {
            let edges = if collision {
                [0; 4]
            } else {
                moss_edges(block, [0; 3], |p| {
                    Block::MOSS_SIDES
                        .iter()
                        .position(|&d| d == p)
                        .map_or(Block::Air, |i| neighbors[i])
                })
            };
            out = carpet(block, edges);
            if !collision && out.parts().is_empty() {
                // A portable or isolated pose has no surrounding walls.
                out.add([0; 3], [16, 1, 16]);
            }
        }
        190 | 199 => out.add([1, 0, 1], [15, 16, 15]),
        191 | 192 => {
            out.add([6, 0, 6], [10, 8, 10]);
            out.add([0, 8, 0], [16; 3]);
        }
        195 => out.add([2, 6, 2], [14, 16, 14]),
        196 => out.add([2, 13, 2], [14, 16, 14]),
        197 => out.add([2, 0, 2], [14, 10, 14]),
        198 => out.add([0; 3], [16, 1, 16]),
        200 => out.add([2, 0, 2], [14, 16, 14]),
        201 => {
            let top = match block.tilt().unwrap() {
                Tilt::Flat | Tilt::Unstable => 15,
                Tilt::Partial => 13,
                Tilt::Full | Tilt::Stem => 0,
            };
            if top > 0 {
                out.add([0, 11, 0], [16, top, 16]);
            }
            if !collision {
                let (x, z) =
                    [(5, 9), (1, 5), (5, 1), (9, 5)][usize::from(block.plant_turn().unwrap())];
                let h = if top == 0 { 16 } else { 11 };
                out.add([x, 0, z], [x + 6, h, z + 6]);
            }
        }
        _ => unreachable!(),
    }
    out
}
