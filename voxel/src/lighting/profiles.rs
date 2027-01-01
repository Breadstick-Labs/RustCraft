//! A partial block can pass light from the side while sealing a face.
//! Keep the scalar attenuation separate from the faces it covers.
use super::{Block, Column, PLANE, PROFILE, SIDE, WIDTH, opacity};
use std::collections::VecDeque;

pub(super) const fn directional(b: Block) -> bool {
    b.is_lower_slab()
        || b.is_upper_slab()
        || b.stair().is_some()
        || b.is_wood_shelf()
        || matches!(
            b.launch_id(),
            34 | 60 | 116 | 120 | 149 | 185 | 4285 | 4290 | 4329 | 4332 | 4333
        )
        || matches!(b.snow_layers(), Some(1..=7))
}

pub(super) const fn side_plate(b: Block) -> bool {
    b.is_wood_shelf()
        || matches!(
            b,
            Block::PistonHeadEast
                | Block::PistonHeadWest
                | Block::PistonHeadSouth
                | Block::PistonHeadNorth
        )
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
        if levels[i] & 15 != PROFILE {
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
        let mask = mask(block, || {
            [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].map(|(x, z)| {
                columns[z / WIDTH * 3 + x / WIDTH].map_or(Block::Air, |c| {
                    c.get_signed(x % WIDTH, y as i32 + c.min_y(), z % WIDTH)
                })
            })
        });
        masks[i] = mask;
        let cost = opacity(block);
        attenuation[i] = cost.max(1);
        // The row scan already propagated sky down through side plates.
        // Resolve all other shafts top down, testing the shared face.
        if side_plate(block) {
            levels[i] &= 0xf0;
            return false;
        }
        let above = if y + 1 == (column.max_y() - column.min_y()) as usize {
            15
        } else {
            levels[i + PLANE] >> 4
        };
        let sky = if open(mask, masks[i + PLANE], 5) {
            above.saturating_sub(cost)
        } else {
            0
        };
        let emission = block.emission();
        levels[i] = (sky << 4) | emission;
        emission > 1
    });
    masks
}

// Stairs and half-height profiles always fill at least four octants.
// Reserve 1..=6 for thinner plates that close just one face, in STEPS order.
// A floor at least 3/4 high can also meet the edge of an upward piston.
const HIGH_FLOOR: u8 = 7;
const TOP_PLATE: u8 = 6;

pub(super) fn mask(block: Block, neighbors: impl FnOnce() -> [Block; 4]) -> u8 {
    if let Some(stair) = block.stair() {
        return stair.octants(neighbors());
    }
    match block {
        Block::PistonHeadWest => 1,
        Block::PistonHeadEast => 2,
        Block::PistonHeadNorth => 3,
        Block::PistonHeadSouth => 4,
        Block::PistonHeadDown => 5,
        Block::PistonHeadUp | Block::PistonHead => TOP_PLATE,
        // A wood shelf is solid at the back, opposite the storage face.
        _ if block.is_wood_shelf() => [4, 1, 3, 2][block.storage_turn() as usize],
        _ if matches!(block.launch_id(), 60 | 116 | 120 | 185)
            || matches!(block.snow_layers(), Some(6..=7)) =>
        {
            HIGH_FLOOR
        }
        _ if matches!(block.launch_id(), 4285 | 4290)
            || matches!(block.snow_layers(), Some(1..=3)) =>
        {
            5
        }
        _ if block.is_upper_slab() => 0xf0,
        _ => 0x0f,
    }
}

#[inline]
fn face(mask: u8, direction: usize) -> u8 {
    if mask == HIGH_FLOOR {
        0x0f
    } else if (1..=6).contains(&mask) {
        if usize::from(mask) == direction + 1 {
            0xff
        } else {
            0
        }
    } else {
        mask
    }
}

// Each nibble holds NW, NE, SW, SE, bottom layer first. Align the two
// touching faces on the negative side of each axis. Their union must
// leave at least one quarter open. Direction indices match STEPS.
#[inline]
pub(super) fn open(a: u8, b: u8, direction: usize) -> bool {
    if a | b == 0 {
        return true;
    }
    if direction < 4 && matches!((a, b), (HIGH_FLOOR, TOP_PLATE) | (TOP_PLATE, HIGH_FLOOR)) {
        return false;
    }
    let a = face(a, direction);
    let b = face(b, direction ^ 1);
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
