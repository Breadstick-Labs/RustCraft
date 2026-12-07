use crate::climate::{Biome, SEA_LEVEL, field, hash, surface};
use crate::sites;
use crate::{Block, ChunkPos, Column, HEIGHT, WIDTH};

fn ground(seed: u64, column: &mut Column, x: i64, z: i64, lx: usize, lz: usize) {
    use Block::*;
    let s = surface(seed, x, z);
    let dry = matches!(s.biome, Biome::Desert | Biome::MushroomShore);
    let mushroom = matches!(s.biome, Biome::MushroomIsland);
    let cold = matches!(s.biome, Biome::IcePlains | Biome::FrozenRiver);
    let roof = s.height;
    let cave = field(seed ^ 110, x, z, 39).abs();
    let tunnel_y = 19 + field(seed ^ 113, x, z, 71) / 49;
    let cave_y = 43 + field(seed ^ 114, x, z, 52) / 73;
    let ravine = field(seed ^ 160, x, z, 94).abs();
    let ravine_region = field(seed ^ 171, x, z, 180) > 428;
    let shore = roof < SEA_LEVEL + 1 && !mushroom;
    let protected = x.abs().max(z.abs()) <= 3;
    let patch = hash(seed ^ 69, x, 0, z);
    for y in 0..=roof.max(SEA_LEVEL) {
        let block = if y == 0 || (y < 4 && (patch >> (y * 2)) & 3 == 0) {
            Bedrock
        } else if y > roof {
            if cold && y == SEA_LEVEL { Ice } else { Water }
        } else if ((!protected || y < roof - 4)
            && ((cave < 145 && (y - tunnel_y).abs() < 4)
                || (cave > 665 && (y - cave_y).abs() < 4)
                || (ravine_region && ravine < 65 && y > 24 + ravine / 4 && !shore)))
            && y > 4
        {
            if y < 10 { Lava } else { Air }
        } else if y == roof {
            if mushroom {
                Mycelium
            } else if dry || shore {
                Sand
            } else {
                Grass
            }
        } else if y >= roof - 3 {
            if dry || shore { Sand } else { Dirt }
        } else if dry && y >= roof - 6 {
            Sandstone
        } else {
            let vein = hash(
                seed ^ 112,
                x.div_euclid(3),
                i64::from(y.div_euclid(2)),
                z.div_euclid(3),
            );
            match vein % 220 {
                0..=1 if y < 16 => DiamondOre,
                2..=5 if y < 17 => RedstoneOre,
                6..=7 if y < 32 => LapisOre,
                8..=9 if y < 32 => GoldOre,
                10..=15 if y < 64 => IronOre,
                16..=25 => CoalOre,
                26..=29 => Gravel,
                30..=34 => Dirt,
                _ => Stone,
            }
        };
        if block != Air {
            column.set(lx, y as usize, lz, block);
        }
    }
    let top = roof as usize;
    if top + 1 >= HEIGHT || column.get(lx, top + 1, lz) != Air {
        return;
    }
    let vegetation = match column.get(lx, top, lz) {
        Grass if cold => SnowLayer,
        Grass if patch.is_multiple_of(121) => Rose,
        Grass if patch.is_multiple_of(97) => Flower,
        Grass if patch.is_multiple_of(13) => TallGrass,
        Mycelium if patch.is_multiple_of(8) => {
            if patch & 256 != 0 {
                RedMushroom
            } else {
                BrownMushroom
            }
        }
        Sand if dry && patch.is_multiple_of(101) => Cactus,
        Sand if dry && patch.is_multiple_of(83) => DeadBush,
        _ => return,
    };
    if !protected {
        column.set(lx, top + 1, lz, vegetation);
    }
}

fn forest(seed: u64, column: &mut Column, x0: i64, z0: i64) {
    use Block::*;
    for gz in (z0 - 3).div_euclid(7)..=(z0 + 18).div_euclid(7) {
        for gx in (x0 - 3).div_euclid(7)..=(x0 + 18).div_euclid(7) {
            let h = hash(seed ^ 27, gx, 0, gz);
            let ax = gx * 7 + (h % 7) as i64;
            let az = gz * 7 + ((h >> 16) % 7) as i64;
            let s = surface(seed, ax, az);
            let chance = match s.biome {
                Biome::Forest | Biome::Taiga => 2,
                Biome::Swamp => 4,
                Biome::ExtremeHills => 9,
                Biome::Plains | Biome::IcePlains => 31,
                Biome::MushroomIsland => 8,
                _ => continue,
            };
            if !(h >> 24).is_multiple_of(chance)
                || s.height < SEA_LEVEL
                || ax.abs().max(az.abs()) < 5
            {
                continue;
            }
            // Ravines are open at the surface; skip anchors over their entrances.
            if field(seed ^ 171, ax, az, 180) > 428 && field(seed ^ 160, ax, az, 94).abs() < 65 {
                continue;
            }
            let mushroom = s.biome == Biome::MushroomIsland;
            let spruce = s.biome == Biome::Taiga;
            let cap = if mushroom {
                if h & 1 == 0 {
                    RedMushroomBlock
                } else {
                    BrownMushroomBlock
                }
            } else {
                Leaves
            };
            let top = s.height + 4 + ((h >> 41) % 3) as i32 + if spruce { 2 } else { 0 };
            for wz in (az - 3).max(z0)..=(az + 3).min(z0 + 15) {
                for wx in (ax - 3).max(x0)..=(ax + 3).min(x0 + 15) {
                    let dx = (wx - ax).abs();
                    let dz = (wz - az).abs();
                    let (lx, lz) = ((wx - x0) as usize, (wz - z0) as usize);
                    for y in s.height + 1..=top + 1 {
                        let b = if dx == 0 && dz == 0 && y <= top {
                            if mushroom { BrownMushroomBlock } else { Log }
                        } else {
                            let r = if mushroom {
                                if y == top { 3 } else { 0 }
                            } else if spruce {
                                if y >= top {
                                    1
                                } else if y >= top - 4 {
                                    2 - (top - y) % 2
                                } else {
                                    0
                                }
                            } else if y >= top {
                                1
                            } else if y >= top - 2 {
                                2
                            } else {
                                0
                            };
                            if r == 0
                                || dx.max(dz) > r as i64
                                || (dx == r as i64 && dz == r as i64 && h & 4 == 0)
                            {
                                continue;
                            }
                            if column.get(lx, y as usize, lz) != Air {
                                continue;
                            }
                            cap
                        };
                        column.set(lx, y as usize, lz, b);
                    }
                }
            }
        }
    }
}

pub fn launch_column(seed: u64, pos: ChunkPos) -> Column {
    column(seed, pos, true)
}
pub(crate) fn column(seed: u64, pos: ChunkPos, structures: bool) -> Column {
    let (x0, z0) = (i64::from(pos.x) * 16, i64::from(pos.z) * 16);
    let mut column = Column::empty();
    for lz in 0..WIDTH {
        for lx in 0..WIDTH {
            ground(seed, &mut column, x0 + lx as i64, z0 + lz as i64, lx, lz);
        }
    }
    forest(seed, &mut column, x0, z0);
    if structures {
        sites::place(seed, pos, &mut column);
    }
    column.compact();
    column
}
