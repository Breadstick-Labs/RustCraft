//! A flat, empty build space. No shared landmark or vegetation passes.
use crate::{
    Block, ChunkPos, Column, Generator, WIDTH,
    climate::{Biome, Surface},
};
pub(super) const SPAWN: [i32; 3] = [8, -60, 8];
const PAD: i32 = SPAWN[1] - 1;

pub(super) fn surface(x: i64, z: i64) -> Surface {
    let on_pad = (x - i64::from(SPAWN[0]))
        .abs()
        .max((z - i64::from(SPAWN[2])).abs())
        <= 16;
    Surface {
        biome: Biome::Plains,
        height: if on_pad {
            PAD
        } else {
            Generator::Void.min_y() - 1
        },
    }
}

pub(super) fn column(pos: ChunkPos) -> Column {
    let mut column = Column::empty_for(Generator::Void);
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let wx = i64::from(pos.x) * WIDTH as i64 + x as i64;
            let wz = i64::from(pos.z) * WIDTH as i64 + z as i64;
            if surface(wx, wz).height == PAD {
                let center = wx == i64::from(SPAWN[0]) && wz == i64::from(SPAWN[2]);
                column.set_signed(
                    x,
                    PAD,
                    z,
                    if center {
                        Block::Cobblestone
                    } else {
                        Block::Stone
                    },
                );
            }
        }
    }
    column.compact();
    column
}
