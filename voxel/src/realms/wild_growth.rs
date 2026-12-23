//! Relative feature plans, independent of the terrain version. A caller
//! chooses the substrate, verifies clearance and translates each cell.
use super::{Block, hash};
use Block::*;
use std::collections::BTreeMap;

type Cell = [i32; 3];

pub fn huge_mushroom(small: Block, bits: u64) -> Option<Vec<(Cell, Block)>> {
    let cap = match small {
        BrownMushroom => BrownMushroomBlock,
        RedMushroom => RedMushroomBlock,
        _ => return None,
    };
    let mut y = 4 + (bits % 3) as i32;
    if (bits / 3).is_multiple_of(12) {
        y *= 2;
    }
    let mut cells = Vec::with_capacity(45 + y as usize);
    for i in 0..y {
        cells.push(([0, i, 0], Block::mushroom_stem(if i == 0 { 8 } else { 12 })));
    }
    for x in -3i32..=3 {
        for z in -3i32..=3 {
            let radius = x.abs().max(z.abs());
            if small == BrownMushroom {
                if x.abs() + z.abs() < 6 {
                    cells.push(([x, y, z], cap));
                }
            } else if radius <= 1 {
                cells.push(([x, y, z], cap));
            } else if radius == 2 && x.abs() + z.abs() < 4 {
                for j in y - 3..y {
                    cells.push(([x, j, z], cap));
                }
            }
        }
    }
    Some(cells)
}

const SIDES: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

/// Branches have a single horizontal link and an upright stem. The empty
/// border prevents neighboring forks from invalidating one another.
pub fn chorus_tree(seed: u64) -> Vec<(Cell, Block)> {
    let mut cells = BTreeMap::new();
    let mut forks = vec![([0, 0, 0], 0)];
    while let Some(([x, y, z], depth)) = forks.pop() {
        let mut bits = hash(seed, x.into(), y.into(), z.into());
        let rise = if depth == 0 {
            4 + (bits % 2) as i32
        } else {
            1 + (bits % 4) as i32
        };
        let mut top = y;
        for j in y + 1..=(y + rise).min(21) {
            if cells.contains_key(&[x, j, z])
                || SIDES
                    .iter()
                    .any(|[dx, dz]| cells.contains_key(&[x + dx, j, z + dz]))
            {
                break;
            }
            top = j;
        }
        for j in y..top {
            cells.insert([x, j, z], ChorusPlant);
        }
        let mut tip = Block::chorus_flower(5);
        if depth < 4 && top > y && top < 21 {
            for _ in 0..((bits >> 8) % 4 + u64::from(depth == 0)) {
                bits = bits.rotate_right(2);
                let [dx, dz] = SIDES[bits as usize % 4];
                let (i, k) = (x + dx, z + dz);
                if cells.contains_key(&[i, top, k])
                    || cells.contains_key(&[i, top - 1, k])
                    || SIDES
                        .iter()
                        .any(|[a, b]| cells.contains_key(&[i + a, top, k + b]))
                {
                    continue;
                }
                tip = ChorusPlant;
                cells.insert([i, top, k], ChorusPlant);
                forks.push(([i, top, k], depth + 1));
            }
        }
        cells.insert([x, top, z], tip);
    }
    cells.into_iter().collect()
}
