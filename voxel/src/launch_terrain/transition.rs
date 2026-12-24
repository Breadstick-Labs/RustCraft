//! Rock hosts in the current Overworld. Historical worlds retain the
//! sharp seam at zero and the original higher transition.

use crate::climate::hash;
use crate::{Block, Block::*};

// Decide the substrate before attempting a deposit. Only the first
// four rows above the foundation mix bedrock and replaceable host.
pub(super) fn floor(seed: u64, x: i64, row: i32, z: i64) -> bool {
    row == 0 || row < 5 && hash(seed ^ 0xb3d0, x, i64::from(row), z) % 5 < (5 - row) as u64
}

pub(super) fn host(seed: u64, x: i64, y: usize, z: i64) -> bool {
    y < 8 && hash(seed ^ 0x3da1, x, y as i64, z) & 7 < (8 - y) as u64
}

pub(super) fn grade(material: Block, deep: bool) -> Block {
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
        InfestedStone | InfestedDeepslate => [InfestedStone, InfestedDeepslate],
        other => return other,
    };
    pair[usize::from(deep)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_host_per_cell_for_rock_and_all_ore_families() {
        for [stone, deep] in [
            [Stone, Deepslate],
            [InfestedStone, InfestedDeepslate],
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
