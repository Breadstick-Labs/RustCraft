//! Deterministic deposits in the mountain belts of new Overworld maps.
use super::{Biome, Block, ChunkPos, Column, Generator, HEIGHT, WIDTH, hash};

pub(super) fn place(generator: Generator, seed: u64, column: &mut Column, pos: ChunkPos) {
    let cx = i64::from(pos.x);
    let cz = i64::from(pos.z);
    // Each of the 100 starts can also reach two of the three positive
    // face neighbors. Replay starts in the two adjacent columns that can
    // reach us, without loading them or depending on their generation order.
    let width = WIDTH as i64;
    for (dx, dz) in [(0, 0), (-1, 0), (0, -1)] {
        for attempt in 0..100 {
            let bits = hash(seed ^ 0xe3e1, cx + dx, attempt, cz + dz);
            let x = dx * width + (bits & 15) as i64;
            let z = dz * width + ((bits >> 4) & 15) as i64;
            if x < -1 || z < -1 {
                continue;
            }
            // Two uniform draws give a triangular distribution centered at
            // Y232. Reject heights outside this world's build range. Clamping
            // would pack the missing upper tail into a single layer.
            let y = ((bits >> 8) as u32 % 249 + (bits >> 40) as u32 % 249) as i64 - 16;
            if !(1..HEIGHT as i64).contains(&y) {
                continue;
            }
            let shape = hash(seed ^ 0x65e7, cx + dx, attempt, cz + dz);
            let mut offset = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]];
            offset[1..].rotate_left(((shape >> 2) % 3) as usize);
            for [u, v, w] in offset.into_iter().take((shape & 3) as usize) {
                let [lx, ly, lz] = [x + u, y + v, z + w];
                if !(0..width).contains(&lx)
                    || !(0..width).contains(&lz)
                    || column.get(lx as usize, ly as usize, lz as usize) != Block::Stone
                {
                    continue;
                }
                let wx = cx * width + lx;
                let wz = cz * width + lz;
                if wx.abs().max(wz.abs()) <= 16
                    || generator.has_millwater() && crate::millwater::reshapes(wx, wz)
                    || !matches!(
                        generator.base_surface(seed, wx, wz).biome,
                        Biome::ExtremeHills | Biome::HighPeaks
                    )
                {
                    continue;
                }
                // There is no separate deepslate host layer in these worlds.
                // Grade the host of an ore only, more often near bedrock.
                let deep = ly <= 8 && hash(seed ^ 0x2576, wx, ly, wz) % 9 >= ly as u64;
                let ore = if deep {
                    Block::DeepslateEmeraldOre
                } else {
                    Block::EmeraldOre
                };
                column.set(lx as usize, ly as usize, lz as usize, ore);
            }
        }
    }
}
