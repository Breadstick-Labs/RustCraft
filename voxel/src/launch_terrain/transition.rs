//! Rock hosts in the current Overworld. Historical worlds retain the
//! sharp seam at zero and the original higher transition.

use crate::climate::hash;
use crate::{Block, Block::*, Column, WIDTH};

// For the existing signed gallery pass, keep earlier ore rolls and all
// old floor cells. Rows 1..3 already contain 1/4 bedrock. Their remaining
// quotas are 11/15, 7/15, 3/15. Row 4 needs 3/15 without the old floor.
// Only 207 of 220 roll values are replaceable after ore placement.
pub(super) fn floor(seed: u64, x: i64, row: i32, z: i64) -> bool {
    let quota = match row {
        1 => 11,
        2 => 7,
        3 | 4 => 3,
        _ => return false,
    };
    hash(seed ^ 0xb3d0, x, i64::from(row), z) % (15 * 207) < quota * 220
}

fn host(seed: u64, x: i64, y: usize, z: i64) -> bool {
    y < 8 && hash(seed ^ 0x3da1, x, y as i64, z) & 7 < (8 - y) as u64
}

fn grade(material: Block, deep: bool) -> Block {
    let pair = match material {
        Stone | Deepslate => [Stone, Deepslate],
        CoalOre | DeepslateCoalOre => [CoalOre, DeepslateCoalOre],
        CopperOre | DeepslateCopperOre => [CopperOre, DeepslateCopperOre],
        IronOre | DeepslateIronOre => [IronOre, DeepslateIronOre],
        RedstoneOre | DeepslateRedstoneOre => [RedstoneOre, DeepslateRedstoneOre],
        LapisOre | DeepslateLapisOre => [LapisOre, DeepslateLapisOre],
        GoldOre | DeepslateGoldOre => [GoldOre, DeepslateGoldOre],
        DiamondOre | DeepslateDiamondOre => [DiamondOre, DeepslateDiamondOre],
        EmeraldOre | DeepslateEmeraldOre => [EmeraldOre, DeepslateEmeraldOre],
        other => return other,
    };
    pair[usize::from(deep)]
}

// Let existing draws, placement and exposure tests see their original
// inputs. Change the host before cave surfaces and structures are built.
pub(super) fn finish(column: &mut Column, seed: u64, [x0, z0]: [i64; 2]) {
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            for y in 0..16 {
                let before = column.get(x, y, z);
                let after = grade(before, host(seed, wx, y, wz));
                if before != after {
                    column.set(x, y, z, after);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_host_per_cell_for_rock_and_all_ore_families() {
        for [stone, deep] in [
            [Stone, Deepslate],
            [CoalOre, DeepslateCoalOre],
            [CopperOre, DeepslateCopperOre],
            [RedstoneOre, DeepslateRedstoneOre],
            [IronOre, DeepslateIronOre],
            [LapisOre, DeepslateLapisOre],
            [GoldOre, DeepslateGoldOre],
            [DiamondOre, DeepslateDiamondOre],
            [EmeraldOre, DeepslateEmeraldOre],
        ] {
            for material in [stone, deep] {
                assert_eq!(grade(material, false), stone);
                assert_eq!(grade(material, true), deep);
            }
        }
        for b in [
            Air,
            Water,
            Lava,
            Bedrock,
            Tuff,
            Cinnabar,
            Calcite,
            Granite,
            RawIronBlock,
            RawCopperBlock,
            Sculk,
            Cobblestone,
            Spawner,
        ] {
            assert_eq!(grade(b, false), b);
            assert_eq!(grade(b, true), b);
        }
    }

    #[test]
    fn host_gradient_crosses_the_signed_origin_without_flipping_by_chunk() {
        let mut counts = [0; 16];
        for x in -64..64 {
            for z in -64..64 {
                for (y, n) in counts.iter_mut().enumerate() {
                    *n += i32::from(host(3905553, x, y, z));
                }
            }
        }
        assert_eq!(counts[0], 16384);
        assert_eq!(&counts[8..], &[0; 8]);
        for (y, n) in counts[..8].iter().enumerate() {
            assert!(n.abs_diff((8 - y as i32) * 2048) < 360, "row {y} had {n}");
        }
    }
}
