//! Structures are sampled from world-space anchors. Each chunk writes only its
//! own intersection, so exploration order cannot cut a corridor or canopy.
use crate::climate::{Biome, hash};
use crate::{Block, ChunkPos, Column, Generator, HEIGHT};

pub fn strongholds(seed: u64) -> [[i32; 2]; 3] {
    const RING: [(i32, i32); 12] = [
        (1024, 0),
        (887, 512),
        (512, 887),
        (0, 1024),
        (-512, 887),
        (-887, 512),
        (-1024, 0),
        (-887, -512),
        (-512, -887),
        (0, -1024),
        (512, -887),
        (887, -512),
    ];
    let start = (hash(seed, 7, 0, 5) % 12) as usize;
    std::array::from_fn(|i| {
        let (x, z) = RING[(start + i * 4) % 12];
        let radius = 640 + ((hash(seed, i as i64, 11, 17) >> 32) % 480) as i32;
        [x * radius / 1024, z * radius / 1024]
    })
}

struct Brush<'a> {
    column: &'a mut Column,
    generator: Generator,
    x: i64,
    z: i64,
}

impl Brush<'_> {
    fn at(&mut self, x: i64, y: i32, z: i64, b: Block) {
        let (lx, lz) = (x - self.x, z - self.z);
        if (0..16).contains(&lx) && (0..16).contains(&lz) && (0..HEIGHT as i32).contains(&y) {
            self.column.set(lx as usize, y as usize, lz as usize, b);
        }
    }
    fn box_fill(&mut self, a: [i64; 3], b: [i64; 3], material: Block) {
        for z in a[2].max(self.z)..=b[2].min(self.z + 15) {
            for x in a[0].max(self.x)..=b[0].min(self.x + 15) {
                for y in a[1].max(0)..=b[1].min(HEIGHT as i64 - 1) {
                    self.column.set(
                        (x - self.x) as usize,
                        y as usize,
                        (z - self.z) as usize,
                        material,
                    );
                }
            }
        }
    }
    fn room(&mut self, [x, y, z]: [i64; 3], [rx, rz, h]: [i64; 3], b: Block) {
        self.box_fill([x - rx, y, z - rz], [x + rx, y + h, z + rz], b);
        self.box_fill(
            [x - rx + 1, y + 1, z - rz + 1],
            [x + rx - 1, y + h - 1, z + rz - 1],
            Block::Air,
        );
    }
    fn village(&mut self, x: i64, z: i64, seed: u64) {
        use Block::*;
        for dz in -22..=22 {
            for dx in -2..=2 {
                let y = self.generator.base_surface(seed, x + dx, z + dz).height;
                self.at(x + dx, y, z + dz, Gravel);
            }
        }
        for (dx, dz) in [(-7, -12), (8, -3), (-7, 10), (8, 17)] {
            let (hx, hz) = (x + dx, z + dz);
            let y = self.generator.base_surface(seed, hx, hz).height as i64;
            self.box_fill([hx - 3, y - 5, hz - 3], [hx + 3, y, hz + 3], Cobblestone);
            self.room([hx, y, hz], [3, 3, 5], Planks);
            for corner in [-3, 3] {
                for end in [-3, 3] {
                    self.box_fill(
                        [hx + corner, y + 1, hz + end],
                        [hx + corner, y + 4, hz + end],
                        Log,
                    );
                }
            }
            self.at(hx, y as i32 + 2, hz - 3, GlassPane);
            self.at(hx, y as i32 + 2, hz + 3, GlassPane);
            let side = hx - dx.signum() * 3;
            self.box_fill([side, y + 1, hz], [side, y + 2, hz], Air);
            self.box_fill([hx - 4, y + 5, hz - 4], [hx + 4, y + 5, hz + 4], Planks);
            self.box_fill([hx - 2, y + 6, hz - 3], [hx + 2, y + 6, hz + 3], Planks);
            self.at(hx + 1, y as i32 + 1, hz + 1, CraftingTable);
        }
        let fx = x + 8;
        let fz = z - 15;
        let y = self.generator.base_surface(seed, fx, fz).height;
        for dz in -4..=4 {
            for dx in -3..=3 {
                self.at(fx + dx, y, fz + dz, if dx == 0 { Water } else { Farmland });
                self.at(fx + dx, y + 1, fz + dz, if dx == 0 { Air } else { Wheat });
            }
        }
    }
    fn dungeon(&mut self, x: i64, y: i64, z: i64) {
        self.room([x, y, z], [4, 4, 5], Block::Cobblestone);
        self.box_fill(
            [x - 3, y, z - 3],
            [x + 3, y, z + 3],
            Block::MossyCobblestone,
        );
        self.at(x, y as i32 + 1, z, Block::Spawner);
        self.at(x + 3, y as i32 + 1, z, Block::Chest);
        self.box_fill([x - 1, y + 1, z - 4], [x + 1, y + 2, z - 4], Block::Air);
    }
    fn mine(&mut self, x: i64, y: i64, z: i64) {
        use Block::*;
        self.box_fill([x - 32, y, z - 1], [x + 32, y + 3, z + 1], Air);
        self.box_fill([x - 1, y, z - 20], [x + 1, y + 3, z + 20], Air);
        self.box_fill([x - 32, y - 1, z - 1], [x + 32, y - 1, z + 1], Planks);
        for dx in -32..=32 {
            self.at(x + dx, y as i32, z, Rail);
            if dx % 5 == 0 {
                for dz in [-1, 1] {
                    self.box_fill([x + dx, y, z + dz], [x + dx, y + 2, z + dz], Fence);
                }
                self.box_fill([x + dx, y + 3, z - 1], [x + dx, y + 3, z + 1], Planks);
            }
        }
        self.at(x + 17, y as i32, z + 1, Chest);
        self.at(x, y as i32, z + 15, Spawner);
        self.at(x, y as i32 + 1, z + 13, Cobweb);
    }
    fn stronghold(&mut self, x: i64, z: i64) {
        use Block::*;
        let y = 24;
        self.room([x, y, z], [6, 7, 6], StoneBricks);
        self.room([x, y, z + 18], [3, 11, 4], StoneBricks);
        self.room([x + 9, y, z + 18], [6, 5, 6], StoneBricks);
        for dz in [-3, 0, 3] {
            self.box_fill(
                [x + 7, y + 1, z + 18 + dz],
                [x + 13, y + 3, z + 18 + dz],
                Bookshelf,
            );
        }
        self.box_fill([x - 1, y + 1, z + 7], [x + 1, y + 3, z + 8], Air);
        self.box_fill([x + 3, y + 1, z + 17], [x + 4, y + 3, z + 19], Air);
        self.box_fill([x - 1, y, z - 1], [x + 1, y, z + 1], Lava);
        for d in -1..=1 {
            for side in [-2, 2] {
                self.at(x + d, y as i32 + 1, z + side, EndPortalFrame);
                self.at(x + side, y as i32 + 1, z + d, EndPortalFrame);
            }
        }
        self.at(x, y as i32 + 1, z + 5, Spawner);
        self.at(x + 9, y as i32 + 1, z + 19, Chest);
    }
}

pub(crate) fn place(seed: u64, pos: ChunkPos, column: &mut Column, generator: Generator) {
    let x = i64::from(pos.x) * 16;
    let z = i64::from(pos.z) * 16;
    let mut w = Brush {
        column,
        x,
        z,
        generator,
    };
    // Iterate candidates within the maximum structure extent of this column.
    for (salt, spacing, reach) in [(13, 176, 24), (41, 96, 5), (56, 224, 34)] {
        for iz in (z - reach).div_euclid(spacing)..=(z + 15 + reach).div_euclid(spacing) {
            for ix in (x - reach).div_euclid(spacing)..=(x + 15 + reach).div_euclid(spacing) {
                let h = hash(seed ^ salt, ix, 0, iz);
                let ax = ix * spacing + (h as u32 as i64).rem_euclid(spacing);
                let az = iz * spacing + ((h >> 32) as i64).rem_euclid(spacing);
                if (ax - x - 7).abs() > reach + 9 || (az - z - 7).abs() > reach + 9 {
                    continue;
                }
                match salt {
                    13 if matches!(
                        generator.base_surface(seed, ax, az).biome,
                        Biome::Plains | Biome::Desert
                    ) && ax.abs().max(az.abs()) > 32 =>
                    {
                        w.village(ax, az, seed)
                    }
                    41 => w.dungeon(ax, 9 + (h % 32) as i64, az),
                    56 => w.mine(ax, 16 + (h % 24) as i64, az),
                    _ => {}
                }
            }
        }
    }
    for [sx, sz] in strongholds(seed) {
        let (sx, sz) = (i64::from(sx), i64::from(sz));
        if (sx - x).abs() < 42 && (sz - z).abs() < 48 {
            w.stronghold(sx, sz);
        }
    }
}
