//! Jungle understory uses the existing climate samples. One vertical
//! stem fits in a column, even on the last cell before a chunk boundary.
use super::{Biome, Block, Column, Generator, WIDTH, hash};
use crate::climate::Surface;

pub(super) fn place(
    generator: Generator,
    seed: u64,
    column: &mut Column,
    [x0, z0]: [i64; 2],
    surfaces: &[[Surface; WIDTH]; WIDTH],
) {
    for (z, row) in surfaces.iter().enumerate() {
        for (x, s) in row.iter().enumerate() {
            if s.biome != Biome::Jungle {
                continue;
            }
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            let h = hash(seed ^ 0x94b2, wx, 0, wz);
            let spacing = if generator.has_watersheds() {
                match crate::climate::watershed(seed, wx, wz).habitat {
                    crate::climate::Habitat::BambooJungle => 5,
                    crate::climate::Habitat::SparseJungle => continue,
                    _ => 67,
                }
            } else {
                31
            };
            if !h.is_multiple_of(spacing)
                || wx.abs().max(wz.abs()) < generator.spawn_reserve()
                || (generator.has_millwater() && crate::millwater::reshapes(wx, wz))
            {
                continue;
            }
            let y = s.height as usize;
            if y >= column.max_y() as usize || !column.get(x, y, z).bamboo_soil() {
                continue;
            }
            let requested = 6 + ((h >> 16) % 12) as usize;
            let height = (y + 1..column.max_y() as usize)
                .take(requested)
                .take_while(|&b| column.get(x, b, z) == Block::Air)
                .count();
            // A feature cannot replace the crown of a tree or build
            // through an existing structure, plant or fluid.
            if height < 3 {
                continue;
            }
            for remaining in 0..height {
                let leaves = match remaining {
                    0 | 1 => 2,
                    2 => 1,
                    _ => 0,
                };
                column.set(
                    x,
                    y + height - remaining,
                    z,
                    Block::bamboo(true, leaves, remaining == 0),
                );
            }
        }
    }
}
