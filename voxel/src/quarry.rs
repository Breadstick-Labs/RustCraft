//! Additional geology for newly selected worlds. All features use integer
//! world coordinates. A column replays only the nearby seeds that can touch it.
use crate::{
    Block::*,
    ChunkPos, Column, Generator, HEIGHT, WIDTH,
    climate::{Biome, SEA_LEVEL, Surface, field, hash},
};

pub(crate) mod ores;
#[cfg(test)]
mod tests;

const EDGE: i64 = WIDTH as i64;

// Same origin ordering in neighboring columns, including west of zero.
// A feature radius never exceeds seven cells in the horizontal plane.
fn sources(pos: ChunkPos, mut draw: impl FnMut(i64, i64, i64, i64)) {
    for dz in -1..=1 {
        for dx in -1..=1 {
            draw(
                i64::from(pos.x) + dx,
                i64::from(pos.z) + dz,
                dx * EDGE,
                dz * EDGE,
            );
        }
    }
}

fn lens(
    [cx, cy, cz]: [i64; 3],
    [rx, ry, rz]: [i64; 3],
    mut paint: impl FnMut(usize, usize, usize, i64),
) {
    let product = rx * ry * rz;
    for z in (cz - rz).max(0)..=(cz + rz).min(EDGE - 1) {
        let dz = (z - cz) * rx * ry;
        for x in (cx - rx).max(0)..=(cx + rx).min(EDGE - 1) {
            let dx = (x - cx) * ry * rz;
            let room = product * product - dx * dx - dz * dz;
            if room < 0 {
                continue;
            }
            for y in (cy - ry).max(1)..=(cy + ry).min(HEIGHT as i64 - 2) {
                let dy = (y - cy) * rx * rz;
                if dy * dy <= room {
                    paint(
                        x as usize,
                        y as usize,
                        z as usize,
                        100 * (room - dy * dy) / (product * product),
                    );
                }
            }
        }
    }
}

fn origin(dx: i64, dz: i64, bits: u64, y: i64) -> [i64; 3] {
    [dx + (bits & 15) as i64, y, dz + ((bits >> 4) & 15) as i64]
}

pub(crate) fn overworld(
    generator: Generator,
    seed: u64,
    pos: ChunkPos,
    c: &mut Column,
    surfaces: &[[Surface; WIDTH]; WIDTH],
) {
    let x0 = i64::from(pos.x) * EDGE;
    let z0 = i64::from(pos.z) * EDGE;
    if !generator.has_watersheds() {
        let mut paint = c.rock_painter();
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                let wx = x0 + x as i64;
                let wz = z0 + z as i64;
                // Preserve the existing Y1–15 transition above the lower
                // galleries, including the original Y0 bedrock in older worlds.
                for y in 1..16 {
                    if y <= 8 || hash(seed ^ 0x524f, wx, y as i64, wz) % 8 < (16 - y) as u64 {
                        paint(x, y, z, Deepslate);
                    }
                }
            }
        }
    }
    for (z, row) in surfaces.iter().enumerate() {
        for (x, surface) in row.iter().enumerate() {
            let wx = x0 + x as i64;
            let wz = z0 + z as i64;
            if wx.abs().max(wz.abs()) <= 16
                || (generator.has_millwater() && crate::millwater::reshapes(wx, wz))
            {
                continue;
            }
            let top = surface.height as usize;
            if generator.has_watersheds() {
                // Regional palettes already distinguish dune sand from
                // badlands. Cement just the exposed base of a loose lip.
                if matches!(surface.biome, Biome::Desert | Biome::SandstoneBluffs)
                    || surface.height <= SEA_LEVEL + 1
                {
                    for y in top.saturating_sub(3).max(1)..=top {
                        let rock = match c.get(x, y, z) {
                            Sand => Sandstone,
                            RedSand => RedSandstone,
                            _ => continue,
                        };
                        if !c.get(x, y - 1, z).is_solid() {
                            c.set(x, y, z, rock);
                        }
                    }
                }
            } else if matches!(surface.biome, Biome::SandstoneBluffs | Biome::Desert)
                && surface.height > SEA_LEVEL
                && c.get(x, top, z) == Sand
                && field(seed ^ 0xd035, wx, wz, 79) > -100
            {
                // One windblown layer. Exposed lips harden where they
                // would otherwise leave unsupported loose sand.
                let below = c.get(x, top - 1, z);
                c.set(
                    x,
                    top,
                    z,
                    if below.is_solid() {
                        RedSand
                    } else {
                        RedSandstone
                    },
                );
                if below == Sand {
                    c.set(x, top - 1, z, Terracotta);
                }
            }
            if surface.biome == Biome::HighPeaks && field(seed ^ 0x9cb1, wx, wz, 27).abs() < 92 {
                for y in top.saturating_sub(6)..=top {
                    if c.get(x, y, z) == Stone {
                        c.set(x, y, z, Calcite);
                    }
                }
            }
        }
    }
    let mut paint = c.rock_painter();
    sources(pos, |ox, oz, dx, dz| {
        for (index, rock) in [Granite, Diorite, Andesite, Tuff].into_iter().enumerate() {
            for attempt in 0..3 {
                let bits = hash(seed ^ 0x7419, ox, 3 * index as i64 + attempt, oz);
                let column_y = (bits >> 12) as i64;
                let y = if attempt == 2 {
                    if rock == Tuff || !(bits >> 44).is_multiple_of(6) {
                        continue;
                    }
                    64 + column_y % 65
                } else if rock == Tuff {
                    1 + column_y % 8
                } else {
                    column_y % 61
                };
                let radius = |shift: u32| 3 + ((bits >> shift) % 4) as i64;
                lens(
                    origin(dx, dz, bits, y),
                    [radius(17), radius(32) - 2, radius(39)],
                    |x, y, z, _| paint(x, y, z, rock),
                );
            }
        }
        // Natural paired bands in exposed geode walls. Leave the interior
        // and every existing ore, fluid and cave opening untouched.
        let bits = hash(seed ^ 0xc71c, ox, 0, oz);
        if bits.is_multiple_of(17) {
            let radius = 4 + ((bits >> 22) % 3) as i64;
            lens(
                origin(dx, dz, bits, 12 + ((bits >> 15) % 38) as i64),
                [radius; 3],
                |x, y, z, inside| {
                    if inside < 65 {
                        paint(x, y, z, if inside < 33 { SmoothBasalt } else { Calcite });
                    }
                },
            );
        }
    });
}

// Delta deposits are spheres. At each Y and Z their intersection with this
// column is a contiguous X range. Earlier deposits take priority, and a failed
// Netherrack replacement cannot become eligible later in the same pass.
fn sphere(
    [cx, cy, cz]: [i64; 3],
    radius: i64,
    open: &mut [[u16; WIDTH]],
    mut paint: impl FnMut(usize, usize, usize),
) {
    const { assert!(WIDTH == u16::BITS as usize) };
    if cx + radius < 0 || cx - radius >= EDGE {
        return;
    }
    for z in (cz - radius).max(0)..=(cz + radius).min(EDGE - 1) {
        let dz = z - cz;
        let area = radius * radius - dz * dz;
        let dy = area.isqrt();
        for y in (cy - dy).max(1)..=(cy + dy).min(HEIGHT as i64 - 2) {
            let dx = (area - (y - cy) * (y - cy)).isqrt();
            let left = (cx - dx).max(0);
            let right = (cx + dx).min(EDGE - 1);
            if right < left {
                continue;
            }
            let span = (u16::MAX << left) & (u16::MAX >> (EDGE - 1 - right));
            let row = &mut open[y as usize][z as usize];
            let mut mask = *row & span;
            *row &= !span;
            while mask != 0 {
                let x = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                paint(x, y as usize, z as usize);
            }
        }
    }
}

pub(crate) fn delta(seed: u64, ox: i64, oz: i64) -> bool {
    field(seed ^ 0xb454, ox * EDGE + 8, oz * EDGE + 8, 80) > 305
}

pub(crate) fn nether(g: Generator, seed: u64, pos: ChunkPos, c: &mut Column) {
    // Test the existing fortress envelope once per horizontal cell, not
    // once per overlapping vein or per block along the vertical axis.
    let protected: [[bool; WIDTH]; WIDTH] = std::array::from_fn(|z| {
        std::array::from_fn(|x| {
            g.has_fortresses()
                && crate::realms::protected(
                    seed,
                    i64::from(pos.x) * EDGE + x as i64,
                    i64::from(pos.z) * EDGE + z as i64,
                )
        })
    });
    {
        let mut paint = c.rock_painter();
        // Allocate the 4 KiB mask only where delta deposits are possible.
        let mut open = None;
        sources(pos, |ox, oz, dx, dz| {
            let delta = delta(seed, ox, oz);
            let rocks = if delta { 100 } else { 2 };
            for i in 0..rocks {
                let bits = hash(seed ^ 0xde77, ox, i, oz);
                if delta {
                    let open = open.get_or_insert_with(|| {
                        let row = protected.map(|cells| {
                            cells
                                .into_iter()
                                .enumerate()
                                .fold(0u16, |bits, (x, blocked)| bits | (u16::from(!blocked) << x))
                        });
                        vec![row; HEIGHT]
                    });
                    let r = 3 + ((bits >> 20) % 5) as i64;
                    let center = origin(dx, dz, bits, ((bits >> 12) % 128) as i64);
                    let rock = if i < 75 { Basalt } else { Blackstone };
                    sphere(center, r, open, |x, y, z| paint(x, y, z, rock));
                } else {
                    let center = origin(dx, dz, bits, 5 + ((bits >> 12) % 27) as i64);
                    let r = [2 + ((bits >> 21) % 3) as i64, 2, 3];
                    lens(center, r, |x, y, z, _| {
                        if !protected[z][x] {
                            paint(x, y, z, Blackstone);
                        }
                    });
                }
            }
            // At most 24 crystals per attempt. Short branching veins run
            // across chunk seams without reopening or taking cells from ore.
            for i in 0..if delta { 32 } else { 16 } {
                let bits = hash(seed ^ 0x5154, ox, i, oz);
                let [x, y, z] = origin(dx, dz, bits, 10 + ((bits >> 8) % 108) as i64);
                for n in 0..((bits >> 26) % 25) as i64 {
                    let (a, b) = (n / 4 - 2, n % 2);
                    let (u, v) = if bits & (1 << 19) == 0 {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    let x = x + u;
                    let z = z + v;
                    if (0..EDGE).contains(&x) && (0..EDGE).contains(&z) {
                        let y = (y + (n / 2) % 2 + a.div_euclid(2)).clamp(10, 117) as usize;
                        if !protected[z as usize][x as usize] {
                            paint(x as usize, y, z as usize, NetherQuartzOre);
                        }
                    }
                }
            }
        });
    }
    outcrop(seed, pos, c, &protected);
    c.compact();
}

// A remnant of a blackstone arch, standing on the existing shore.
// Never clear land to create one or interfere with an established habitat.
fn outcrop(seed: u64, pos: ChunkPos, c: &mut Column, protected: &[[bool; WIDTH]; WIDTH]) {
    let roll = hash(seed ^ 0x0115, i64::from(pos.x), 0, i64::from(pos.z));
    if !roll.is_multiple_of(11) {
        return;
    }
    let cx = 4 + ((roll >> 9) % 8) as usize;
    let cz = 4 + ((roll >> 15) % 8) as usize;
    let at = |a: usize, b: usize| {
        if roll & 1 == 1 {
            (cx + a - 2, cz + b - 1)
        } else {
            (cx + b - 1, cz + a - 2)
        }
    };
    let mut floor = 0;
    for a in 0..5 {
        for b in 0..3 {
            let (x, z) = at(a, b);
            if protected[z][x] {
                return;
            }
            let Some(y) = (32..59).rev().find(|&y| c.get(x, y, z) != Air) else {
                return;
            };
            if !matches!(c.get(x, y, z), Basalt | Blackstone | Netherrack | SoulSand) {
                return;
            }
            floor = floor.max(y);
        }
    }
    for a in 0..5 {
        for b in 0..3 {
            let (x, z) = at(a, b);
            if (floor + 1..=floor + 6).any(|y| c.get(x, y, z) != Air) {
                return;
            }
        }
    }
    for a in 0..5 {
        for b in 0..3 {
            let (x, z) = at(a, b);
            for y in (32..=floor + 1).rev() {
                if c.get(x, y, z) != Air {
                    break;
                }
                c.set(x, y, z, Blackstone);
            }
        }
        let (x, z) = at(a, 1);
        if matches!(a, 0 | 4) {
            for y in floor + 2..=floor + 4 {
                c.set(x, y, z, PolishedBlackstoneBricks);
            }
        }
        c.set(
            x,
            floor + 5,
            z,
            match a {
                2 => GildedBlackstone,
                0 | 4 => ChiseledPolishedBlackstone,
                _ => CrackedPolishedBlackstoneBricks,
            },
        );
    }
}
