//! Copper forms in small clusters and occasionally in larger granite veins.
//! All draws are addressed by world coordinates. A column can be generated
//! on its own, in any order, on either side of a network connection.
use super::{Block, ChunkPos, Column, HEIGHT, WIDTH, hash};
use crate::climate::Surface;

const SIDE: i64 = WIDTH as i64;
const VEIN_TOP: usize = 50;
const ATTEMPTS: i64 = 16;

struct Rock<'a> {
    seed: u64,
    x0: i64,
    z0: i64,
    surfaces: &'a [[Surface; WIDTH]; WIDTH],
}

impl Rock<'_> {
    // Keep the spawn reserve and top four layers intact. Landmarks
    // carve through any deposits later, after natural host selection.
    fn protected(&self, x: usize, y: i32, z: usize) -> bool {
        let wx = self.x0 + x as i64;
        let wz = self.z0 + z as i64;
        y + 4 > self.surfaces[z][x].height || wx.abs().max(wz.abs()) <= SIDE
    }

    fn cluster(&self, column: &mut Column, vein: Option<&Vein>, sx: i64, sz: i64, attempt: i64) {
        let draw = |lane: u64| hash(self.seed ^ 0x4355_3130_305f_0000 ^ lane, sx, attempt, sz);
        let x = sx * SIDE + (draw(0) % 16) as i64 - self.x0;
        let z = sz * SIDE + (draw(3) % 16) as i64 - self.z0;
        // No lobe can reach farther than two cells. Skip non-intersecting
        // centers before making the shape, especially in diagonal neighbors.
        if !(-2..SIDE + 2).contains(&x) || !(-2..SIDE + 2).contains(&z) {
            return;
        }
        // A triangular height distribution peaking at 48. Clip the finished
        // shape, never clamp its center or retry a miss at the floor.
        let y = (draw(1) % 65 + draw(2) % 65) as i64 - 16;
        let size = 4 + (draw(4) % 13) as usize;
        let axis = (draw(5) % 3) as usize;
        let sign = if draw(6) & 1 == 0 { 1 } else { -1 };
        let start = (draw(7) % 16) as usize;
        let step = (draw(8) % 16) as usize | 1;
        // Four connected spine cells, then distinct side faces selected
        // by an odd stride through the sixteen possibilities.
        for i in 0..size {
            let mut p = [x, y, z];
            if i < 4 {
                p[axis] += sign * (i as i64 - 1);
            } else {
                let side = (start + (i - 4) * step) % 16;
                p[axis] += sign * ((side / 4) as i64 - 1);
                p[(axis + 1 + side % 2) % 3] += if side % 4 < 2 { 1 } else { -1 };
            }
            let [x, y, z] = p;
            if !(0..SIDE).contains(&x)
                || !(0..SIDE).contains(&z)
                || !((i64::from(column.min_y()) + 1).max(-16)..HEIGHT as i64).contains(&y)
            {
                continue;
            }
            let (x, y, z) = (x as usize, y as i32, z as usize);
            if self.protected(x, y, z)
                || y >= 0 && vein.is_some_and(|v| v.contains(x, y as usize, z))
            {
                continue;
            }
            let ore = match column.get_signed(x, y, z) {
                Block::Tuff if y < 0 => Block::DeepslateCopperOre,
                Block::Stone | Block::Andesite | Block::Diorite | Block::Granite | Block::Tuff => {
                    Block::CopperOre
                }
                Block::Deepslate => Block::DeepslateCopperOre,
                _ => continue,
            };
            column.set_signed(x, y, z, ore);
        }
    }
}

// Three fields on the chunk lattice share their corner samples across
// every boundary. Retain 12 fractional bits until the distance comparison.
struct Grid([[[i32; 2]; 2]; 5]);

fn sample(seed: u64, lane: u64, x: i64, y: i64, z: i64) -> u64 {
    hash(
        seed ^ 0x4355_3130_3156_0000 ^ lane.wrapping_mul(0xd134_2543_de82_ef95),
        x,
        y,
        z,
    )
}

impl Grid {
    fn new(seed: u64, lane: u64, cx: i64, cz: i64) -> Self {
        use std::array::from_fn;
        Self(from_fn(|y| {
            from_fn(|z| {
                from_fn(|x| {
                    (sample(seed, lane, cx + x as i64, y as i64, cz + z as i64) % 512) as i32 - 256
                })
            })
        }))
    }

    fn distance(&self, x: usize, y: usize, z: usize) -> i32 {
        let blend = |a: i32, b: i32, t: usize| a * 16 + (b - a) * t as i32;
        let plane = |i: usize| {
            let [[a, b], [c, d]] = self.0[i];
            blend(blend(a, b, x), blend(c, d, x), z)
        };
        blend(plane(y / 16), plane(y / 16 + 1), y % 16).abs()
    }
}

// Ordinary deposits cannot overwrite the rock left between copper and
// granite in a vein. A bit per candidate cell avoids a second noise pass.
struct Vein([u64; (VEIN_TOP + 1) * WIDTH * WIDTH / 64]);

impl Vein {
    fn contains(&self, x: usize, y: usize, z: usize) -> bool {
        let i = (y * WIDTH + z) * WIDTH + x;
        y <= VEIN_TOP && self.0[i / 64] & (1_u64 << (i % 64)) != 0
    }

    fn form(rock: &Rock<'_>, column: &mut Column, cx: i64, cz: i64) -> Option<Self> {
        let seed = rock.seed;
        // Only one 64 by 64 region in sixteen is selected. The region
        // edges align with columns, so the common case costs one hash.
        let region = |v: i64| (v + 32).div_euclid(64);
        if !sample(seed, 0, region(rock.x0), 0, region(rock.z0)).is_multiple_of(16) {
            return None;
        }
        let mut vein = Self([0; (VEIN_TOP + 1) * WIDTH * WIDTH / 64]);
        let [a, b, c] = [1, 2, 3].map(|lane| Grid::new(seed, lane, cx, cz));
        for y in 1..=VEIN_TOP {
            // Two branches share one plane and taper away from Y 20..30.
            let radius = (36 - ((y as i32 - 25).abs() - 5).max(0)) * 4096;
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    if a.distance(x, y, z) > radius
                        || b.distance(x, y, z) > radius && c.distance(x, y, z) > radius
                        || rock.protected(x, y as i32, z)
                    {
                        continue;
                    }
                    let old = column.get(x, y, z);
                    if !matches!(
                        old,
                        Block::Stone | Block::Granite | Block::Andesite | Block::Diorite
                    ) {
                        continue;
                    }
                    let draw = |lane, scale| {
                        sample(
                            seed,
                            lane,
                            (rock.x0 + x as i64).div_euclid(scale),
                            (y as i64).div_euclid(scale),
                            (rock.z0 + z as i64).div_euclid(scale),
                        )
                    };
                    if draw(4, 4).is_multiple_of(8) {
                        continue;
                    }
                    let i = (y * WIDTH + z) * WIDTH + x;
                    vein.0[i / 64] |= 1_u64 << (i % 64);
                    if draw(5, 1) % 10 < 7 {
                        continue;
                    }
                    let new = if draw(7, 1) % 100 >= 10 + draw(6, 8) % 21 {
                        Block::Granite
                    } else if draw(8, 1).is_multiple_of(50) {
                        Block::RawCopperBlock
                    } else {
                        Block::CopperOre
                    };
                    if old != new {
                        column.set(x, y, z, new);
                    }
                }
            }
        }
        Some(vein)
    }
}

pub(super) fn place(
    seed: u64,
    column: &mut Column,
    pos: ChunkPos,
    surfaces: &[[Surface; WIDTH]; WIDTH],
) {
    // Widen before multiplying and before stepping one source past i32.
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let rock = Rock {
        seed,
        x0: cx * SIDE,
        z0: cz * SIDE,
        surfaces,
    };
    let vein = Vein::form(&rock, column, cx, cz);
    for sz in cz - 1..=cz + 1 {
        for sx in cx - 1..=cx + 1 {
            for attempt in 0..ATTEMPTS {
                rock.cluster(column, vein.as_ref(), sx, sz, attempt);
            }
        }
    }
}

#[cfg(test)]
mod tests;
