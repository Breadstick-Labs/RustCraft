//! Only the slab and stair families use directional occlusion here.
//! Keep scalar opacity for water absorption and for non-lighting callers.
use super::{Block, Column, PLANE, PROFILE, SIDE, WIDTH, opacity};
use std::collections::VecDeque;

pub(super) const fn directional(b: Block) -> bool {
    b.is_lower_slab() || b.is_upper_slab() || b.stair().is_some()
}

// Leave real emitters queued, including any with the same level as
// the temporary marker. Keep the shape work out of the row scan.
#[inline(never)]
pub(super) fn resolve(
    sources: &mut VecDeque<usize>,
    columns: &[Option<&Column>; 9],
    levels: &mut [u8],
    attenuation: &mut [u8],
) -> Vec<u8> {
    let mut masks = Vec::new();
    sources.retain(|&i| {
        if levels[i] != PROFILE & 15 {
            return true;
        }
        let (x, y, z) = (i % SIDE, i / PLANE - 1, i / SIDE % SIDE);
        let column =
            columns[z / WIDTH * 3 + x / WIDTH].expect("queued cells belong to loaded columns");
        let block = column.get_signed(x % WIDTH, y as i32 + column.min_y(), z % WIDTH);
        if !directional(block) {
            return true;
        }
        if masks.is_empty() {
            masks = vec![0; levels.len()];
        }
        let mask = octants(block, || {
            [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].map(|(x, z)| {
                columns[z / WIDTH * 3 + x / WIDTH].map_or(Block::Air, |c| {
                    c.get_signed(x % WIDTH, y as i32 + c.min_y(), z % WIDTH)
                })
            })
        });
        masks[i] = mask;
        let water = opacity(block);
        attenuation[i] = water.max(1);
        // The scan visits each shaft top down. A lower profile receives
        // sky from above unless the previous cell was itself a profile.
        let above = if y + 1 == (column.max_y() - column.min_y()) as usize {
            0xf0
        } else {
            levels[i + PLANE] & 0xf0
        };
        levels[i] = if mask & 0xf0 == 0xf0 || masks[i + PLANE] != 0 {
            0
        } else {
            super::sky_below(above, water << 4)
        };
        false
    });
    masks
}

// Resolve turns across column boundaries in either the ring or a local query.
pub(super) fn octants(block: Block, neighbors: impl FnOnce() -> [Block; 4]) -> u8 {
    if let Some(stair) = block.stair() {
        stair.octants(neighbors())
    } else if block.is_lower_slab() {
        0x0f
    } else {
        0xf0
    }
}

// Each nibble holds NW, NE, SW, SE, bottom layer first. Align the two
// touching faces on the negative side of each axis. Their union must
// leave at least one quarter open. Direction indices match STEPS.
#[inline]
pub(super) fn open(a: u8, b: u8, direction: usize) -> bool {
    match direction {
        0 => (a | (b >> 1)) & 0x55 != 0x55,
        1 => ((a >> 1) | b) & 0x55 != 0x55,
        2 => (a | (b >> 2)) & 0x33 != 0x33,
        3 => ((a >> 2) | b) & 0x33 != 0x33,
        4 => (a | (b >> 4)) & 0x0f != 0x0f,
        5 => ((a >> 4) | b) & 0x0f != 0x0f,
        _ => unreachable!(),
    }
}
