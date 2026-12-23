//! Legacy save terrain only. Millwater Reach. The trail, braided inlet and sea cave share one water
//! level. Everything is sampled in world coordinates, without neighbor reads.
use crate::{
    Block::{self, *},
    ChunkPos, Column, HEIGHT, WIDTH,
    climate::{self, Biome, Surface, field, hash},
};

/// Height of the wharf floor. Leave headroom even at a highland spawn.
pub fn deck(seed: u64) -> i32 {
    climate::surface(seed, 0, 0).height.min(104)
}

pub const COUNTER: [i32; 2] = [26, -2];
pub const REEDS: std::ops::RangeInclusive<i32> = 21..=29;
pub const FIELD: i32 = -8;
pub const LANDING: [i32; 2] = [48, 0];
pub const HALL: [i32; 2] = [72, 0];
pub const TIDE: [i32; 2] = [72, -2];
pub const SUN: [i32; 2] = [72, 2];
pub const COFFER: [i32; 2] = [74, 0];

struct Reach {
    seed: u64,
    start: i32,
    h: i32,
}

impl Reach {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            start: climate::surface(seed, 0, 0).height,
            h: deck(seed),
        }
    }

    // Scalloped high banks and a fork around a small island upstream.
    fn channel(&self, x: i32, z: i32) -> bool {
        if z.abs() > 25 {
            return false;
        }
        let bend = field(self.seed ^ 0x718, 0, z.into(), 9) * (z.abs() - 5).clamp(0, 7) / 1600;
        let dx = (x - 36 - bend).abs();
        let width = match z.abs() {
            0..=4 => 3,
            5..=10 => 2,
            11..=18 => 5,
            19..=22 => 3,
            _ => 1,
        };
        dx <= width && !(z < -12 && z > -18 && dx <= 1)
    }

    fn terrain(&self, x: i32, z: i32, old: Surface) -> Surface {
        // Blend back to the original hills over a collar around the reach.
        if (1..=4).contains(&x) && z.abs() <= 1 {
            return Surface {
                height: self.start,
                biome: Biome::Plains,
            };
        }
        let margin = (x - 4).min(96 - x).min(34 - z.abs());
        if margin <= 0 {
            return old;
        }
        let edge = margin.min(12);
        let meadow = self.h + field(self.seed ^ 649, x.into(), z.into(), 9) / 460;
        let bank = if (40..=85).contains(&x) && z.abs() <= 16 {
            let ridge = (x - 39).min(86 - x).min(17 - z.abs()).min(12);
            self.h + ridge + field(self.seed ^ 584, x.into(), z.into(), 7) / 410
        } else {
            meadow
        };
        let mut top = (old.height * (12 - edge) + bank * edge) / 12;
        let mut biome = if edge >= 6 { Biome::Plains } else { old.biome };
        if x <= 32 && z.abs() <= 2 {
            top = self.start - (self.start - self.h) * (x - 4).min(14) / 14;
            biome = Biome::Plains;
        }
        if (18..=32).contains(&x) && z.abs() <= 11 {
            top = self.h;
        }
        if (24..=45).contains(&x) && z.abs() <= 26 && (x < 40 || z.abs() >= 8) {
            top = top.max(self.h);
            if self.channel(x, z) {
                top = self.h - 2;
                biome = Biome::River;
            }
        }
        // A continuous stone shell seals the breathing chamber from the inlet.
        if (40..=80).contains(&x) && z.abs() <= 7 {
            let rise = if x < 45 {
                5
            } else if x < 65 {
                8
            } else {
                11
            };
            top = top.max(self.h + rise);
        }
        Surface { height: top, biome }
    }
}

/// Footprint of the surface replacement, including the first four
/// trail steps. A tree rooted here would lose its trunk but could leave
/// its canopy in a different column.
pub(crate) fn reshapes(x: i64, z: i64) -> bool {
    (1..96).contains(&x) && z.abs() < 34 && (x >= 5 || z.abs() <= 1)
}

pub(crate) fn surface(seed: u64, x: i32, z: i32, old: Surface) -> Surface {
    if reshapes(x.into(), z.into()) {
        Reach::new(seed).terrain(x, z, old)
    } else {
        old
    }
}

pub(crate) fn column(seed: u64, pos: ChunkPos, generator: crate::Generator) -> Column {
    let mut col = crate::launch_terrain::column(seed, pos, generator);
    if !(0..=5).contains(&pos.x) || !(-3..=2).contains(&pos.z) {
        return col;
    }
    let reach = Reach::new(seed);
    let h = reach.h;
    for lz in 0..WIDTH {
        let z = pos.z * 16 + lz as i32;
        if z.abs() >= 34 {
            continue;
        }
        for lx in 0..WIDTH {
            let x = pos.x * 16 + lx as i32;
            if !reshapes(x.into(), z.into()) {
                continue;
            }
            let old = generator.base_surface(seed, x.into(), z.into());
            let terrain = reach.terrain(x, z, old);
            let top = terrain.height;
            let wet =
                terrain.biome == Biome::River && (24..=45).contains(&x) && reach.channel(x, z);
            let grain = hash(seed ^ 518, x.into(), 0, z.into());
            let mut put = |y: i32, b: Block| {
                if (1..HEIGHT as i32).contains(&y) {
                    col.set(lx, y as usize, lz, b);
                }
            };
            // Replace only the surface envelope. Keep deep ores and tunnels.
            let low =
                (old.height.min(top) - 4).min(if x >= 33 && z.abs() <= 7 { h - 6 } else { top });
            for y in low..=top {
                let b = if wet && y == top {
                    if grain.is_multiple_of(3) {
                        Gravel
                    } else {
                        Clay
                    }
                } else if y == top {
                    Grass
                } else if y >= top - 2 {
                    Dirt
                } else {
                    Stone
                };
                put(y, b);
            }
            let waterline = if wet { h } else { climate::SEA_LEVEL };
            for y in top + 1..HEIGHT as i32 {
                put(y, if y <= waterline { Water } else { Air });
            }

            if top >= waterline && !wet && (z.abs() > 11 || x < 17 && z.abs() > 3 || x > 47) {
                match grain % 61 {
                    0 => put(top + 1, Rose),
                    1 | 2 => put(top + 1, Flower),
                    3..=11 => put(top + 1, TallGrass),
                    _ => {}
                }
            }
            // Stone trail and low waymarks from the spawn clearing.
            if (5..=32).contains(&x) && z.abs() <= 1 {
                put(
                    top,
                    if x >= 23 {
                        Planks
                    } else if grain.is_multiple_of(3) {
                        Cobblestone
                    } else {
                        Gravel
                    },
                );
            }
            if matches!(x, 8 | 16 | 24 | 32) && z.abs() == 2 {
                put(top + 1, Log);
                put(top + 2, if z < 0 { Glowstone } else { Slab });
            }
            if (18..=32).contains(&x) && z.abs() <= 11 {
                wharf(x, z, h, &mut put);
            }
            if (33..=80).contains(&x) && z.abs() <= 7 {
                cavern(x, z, h, grain, &mut put);
            }
        }
    }
    // Irregular stands above the banks. Sample the trunk height at its
    // own world coordinate even when only the crown is in this column.
    for (gx, gz) in [
        (11, -9),
        (12, 10),
        (20, -17),
        (27, 17),
        (49, 12),
        (49, -13),
        (55, -4),
        (62, 5),
        (72, -7),
        (81, 11),
        (87, -11),
    ] {
        let s = hash(seed ^ 0x36d, gx, 0, gz);
        let x = gx as i32 + (s % 5) as i32 - 2;
        let z = gz as i32 + (s >> 5 & 3) as i32 - 1;
        if !(-3..=18).contains(&(x - pos.x * 16)) || !(-3..=18).contains(&(z - pos.z * 16)) {
            continue;
        }
        let top = reach
            .terrain(x, z, generator.base_surface(seed, x.into(), z.into()))
            .height;
        if top < climate::SEA_LEVEL || reach.channel(x, z) {
            continue;
        }
        let crown = top + 5 + (s >> 12 & 1) as i32;
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                let (lx, lz) = (
                    (x + dx - pos.x * 16) as usize,
                    (z + dz - pos.z * 16) as usize,
                );
                let r = dx * dx + dz * dz;
                if lx >= WIDTH || lz >= WIDTH || r > 10 {
                    continue;
                }
                let fringe = hash(s, dx.into(), 0, dz.into());
                let base = match r {
                    0 => top + 1,
                    5.. => crown - (fringe % 4) as i32,
                    _ => crown - 1,
                };
                for y in base..=crown + i32::from(r <= 5) {
                    if r == 0 && y <= crown {
                        col.set(lx, y as usize, lz, Log);
                    } else if col.get(lx, y as usize, lz) == Air {
                        col.set(lx, y as usize, lz, Leaves);
                    }
                }
            }
        }
    }
    col.compact();
    col
}

fn wharf(x: i32, z: i32, h: i32, put: &mut impl FnMut(i32, Block)) {
    // Timber arcade. Leave the centre and both approaches walkable.
    if (21..=30).contains(&x) && (-5..=2).contains(&z) {
        put(h, Planks);
        if matches!(x, 22 | 29) && matches!(z, -4 | 2) {
            for y in 1..=4 {
                put(h + y, Log);
            }
        }
        let ridge = (-2..=-1).contains(&z);
        let beam = matches!(x, 21 | 22 | 29 | 30);
        // Continuous rafters tie the ridge and the posts to both eaves.
        put(h + 5, if beam { Log } else { Planks });
        if (-3..=0).contains(&z) {
            put(h + 6, if ridge { Log } else { WoodenSlab });
        }
        if matches!(x, 23 | 28) && z == -1 {
            put(h + 4, Glowstone);
        }
        if matches!(x, 22 | 29) && matches!(z, -3 | 1) {
            put(h + 4, Planks);
        }
    }
    if (30..=32).contains(&x) && z.abs() <= 5 {
        put(h, Planks);
    }
    if [x, z] == COUNTER {
        put(h + 1, MillCounter);
    }
    if REEDS.contains(&x) && z == FIELD {
        put(h, Clay);
        put(h + 1, Sunreed);
    }
    if (21..=30).contains(&x)
        && (5..=11).contains(&z)
        && (matches!(x, 21 | 30) || matches!(z, 5 | 11))
    {
        put(h + 1, if x == 26 && z == 5 { FenceGate } else { Fence });
    }
    if REEDS.contains(&x) && z == FIELD - 1 {
        put(h, Water);
        put(h - 1, Clay);
    }
}

fn cavern(x: i32, z: i32, h: i32, grain: u64, put: &mut impl FnMut(i32, Block)) {
    // Two steps down into the stream. The roof presses down for four
    // flooded cells, then lifts over a sheltered landing with air above it.
    if x < 40 {
        // The visible arch continues below the waterline. The chevron
        // above it points down to the three submerged swimming lanes.
        if x == 39 {
            match z.abs() {
                2 => {
                    for dy in -1..=3 {
                        put(h + dy, if dy == 2 { Glowstone } else { StoneBricks });
                    }
                }
                1 => {
                    put(h + 3, LapisBlock);
                    put(h + 4, StoneBricks);
                }
                0 => {
                    put(h + 2, Glowstone);
                    put(h + 4, StoneBricks);
                }
                _ => {}
            }
        }
        if z.abs() <= 2 && !(x == 39 && z.abs() == 2) {
            put(h - 2, Clay);
            put(h - 1, if x == 33 { StoneBricks } else { Water });
            put(h, Water);
            if z.abs() == 2 && x == 38 {
                put(h, Glowstone);
            }
        }
        return;
    }
    let radius = match x {
        40..=43 => 2,
        44..=50 => 3,
        51..=64 => 4,
        65..=78 => 6,
        _ => 0,
    };
    if radius == 0 || z.abs() > radius {
        return;
    }
    let rib = matches!(x, 40 | 44 | 50 | 55 | 61 | 65 | 76);
    let wall = z.abs() == radius;
    let height = match x {
        40..=43 => 1,
        44..=50 => 5,
        51..=64 => 6,
        _ => 9,
    } - if wall { 1 } else { 0 };
    let floor = match x {
        40..=45 => -2,
        46 => -1,
        55..=61 if z.abs() > 1 => -4,
        _ => 0,
    };
    for dy in -5..=height + 1 {
        let b = if wall || dy <= floor || dy >= height {
            if rib && (wall || dy == height) {
                StoneBricks
            } else if grain.is_multiple_of(5) {
                MossyCobblestone
            } else {
                Stone
            }
        } else if x <= 46 && dy <= 0 || (55..=61).contains(&x) && dy <= -2 {
            Water
        } else {
            Air
        };
        put(h + dy, b);
    }
    if wall {
        if rib || x == 72 {
            put(h + if x < 44 { -1 } else { 2 }, Glowstone);
        }
    } else if x >= 47 {
        if z.abs() <= 1 {
            put(
                h + floor,
                if (54..=61).contains(&x) {
                    Planks
                } else if rib && z == 0 {
                    Glowstone
                } else {
                    StoneBricks
                },
            );
        }
        if (66..=76).contains(&x) && z.abs() <= 5 {
            let d = (x - 71).abs() + z.abs();
            if d == 5 {
                put(
                    h,
                    if z == 0 || x == 71 {
                        Glowstone
                    } else {
                        MossyStoneBricks
                    },
                );
            }
            // An arch backs the tide seal. Short rays surround the sun.
            // The middle counter repeats the sheaf from the trading post.
            match [x, z] {
                TIDE | SUN | COFFER => {
                    let fixture = match [x, z] {
                        TIDE => TideSeal,
                        SUN => SunSeal,
                        _ => HallCoffer,
                    };
                    put(h, StoneBricks);
                    put(h + 1, fixture);
                }
                [73, -3..=-1] => {
                    if z != -2 {
                        for y in 1..=3 {
                            put(h + y, LapisBlock);
                        }
                    }
                    put(h + 4, if z == -2 { Glowstone } else { StoneBricks });
                }
                [73, 1..=3] => {
                    if z == 2 {
                        for y in 1..=5 {
                            put(h + y, if y == 3 { Glowstone } else { Sandstone });
                        }
                    } else {
                        put(h + 3, Sandstone);
                    }
                }
                _ => {}
            }
            if matches!(x, 67 | 75) && z.abs() == 4 {
                for y in 1..=8 {
                    put(
                        h + y,
                        if y == 3 || y == 7 {
                            Glowstone
                        } else if y == 1 || y == 8 {
                            StoneBricks
                        } else {
                            Sandstone
                        },
                    );
                }
            }
        }
    }
}
