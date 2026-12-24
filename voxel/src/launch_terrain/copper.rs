//! Copper forms in small clusters and in larger granite veins. The same
//! three intersecting fields draw iron through tuff in deeper layers.
//! All draws are addressed by world coordinates. A column can be generated
//! on its own, in any order, on either side of a network connection.
use super::{Block, ChunkPos, Column, HEIGHT, WIDTH, hash};
use crate::climate::{Habitat, Surface, watershed};

const SIDE: i64 = WIDTH as i64;
const VEIN_TOP: usize = 50;
const ATTEMPTS: i64 = 16;

struct Rock<'a> {
    seed: u64,
    x0: i64,
    z0: i64,
    surfaces: &'a [[Surface; WIDTH]; WIDTH],
    layered: bool,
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
        // Reject neighbors outside the longest possible radius before
        // looking up the host climate. Draw in source space on both sides.
        let reach = if self.layered { 3 } else { 2 };
        if !(-reach..SIDE + reach).contains(&x) || !(-reach..SIDE + reach).contains(&z) {
            return;
        }
        // A triangular height distribution peaking at 48. Clip the finished
        // shape, never clamp its center or retry a miss at the floor.
        let y = (draw(1) % 65 + draw(2) % 65) as i64 - 16;
        if self.layered {
            let at = watershed(self.seed, self.x0 + x, self.z0 + z).at(y as i32);
            let large = at == Habitat::DripstoneCaves;
            nodule([x, y, z], large, draw, |p| self.deposit(column, vein, p));
            return;
        }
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
            self.deposit(column, vein, p);
        }
    }

    fn deposit(&self, column: &mut Column, vein: Option<&Vein>, [x, y, z]: [i64; 3]) {
        if !(0..SIDE).contains(&x)
            || !(0..SIDE).contains(&z)
            || !((i64::from(column.min_y()) + 1).max(-16)..HEIGHT as i64).contains(&y)
        {
            return;
        }
        let (x, y, z) = (x as usize, y as i32, z as usize);
        if self.protected(x, y, z) || y >= 0 && vein.is_some_and(|v| v.contains(x, y as usize, z)) {
            return;
        }
        // The tuff band changes copper variant at Y4 in layered caves.
        // Older saves retain their original break at Y0.
        let tuff_boundary = if self.layered { 4 } else { 0 };
        let ore = match column.get_signed(x, y, z) {
            Block::Tuff if y < tuff_boundary => Block::DeepslateCopperOre,
            Block::Stone | Block::Andesite | Block::Diorite | Block::Granite | Block::Tuff => {
                Block::CopperOre
            }
            Block::Deepslate => Block::DeepslateCopperOre,
            _ => return,
        };
        column.set_signed(x, y, z, ore);
    }
}

// The horizontal spine can extend three blocks on either side of its
// origin. Each tapering disk has a vertical reach of two. Quarter-cell
// offsets change the rim without shifting the entire deposit.
fn nodule(
    center: [i64; 3],
    large: bool,
    draw: impl Fn(u64) -> u64,
    mut place: impl FnMut([i64; 3]),
) {
    let axis = if draw(5) & 1 == 0 { 0 } else { 2 };
    let length = if large {
        5 + (draw(4) % 3) as i64
    } else {
        3 + (draw(4) % 2) as i64
    };
    let radius2 = if large {
        34 + (draw(6) % 13) as i64
    } else {
        16 + (draw(6) % 9) as i64
    };
    let base_y = (draw(7) % 5) as i64 - 2;
    let base_side = (draw(8) % 5) as i64 - 2;
    for i in 0..length {
        let end = length - 1 - 2 * i;
        let r2 = radius2 - end * end * if large { 1 } else { 2 };
        let wobble = draw(9 + i as u64);
        let cy = base_y + (wobble % 3) as i64 - 1;
        let side = base_side + ((wobble >> 16) % 3) as i64 - 1;
        let mut p = center;
        p[axis] += i - length / 2;
        for h in -2..=2 {
            let dy = 4 * h - cy;
            if dy * dy > r2 {
                continue;
            }
            p[1] = center[1] + h;
            for k in -2..=2 {
                let d = 4 * k - side;
                if d * d + dy * dy <= r2 {
                    p[2 - axis] = center[2 - axis] + k;
                    place(p);
                }
            }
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

#[derive(Clone, Copy)]
enum Metal {
    Copper,
    Iron,
}

impl Vein {
    fn contains(&self, x: usize, y: usize, z: usize) -> bool {
        let i = (y * WIDTH + z) * WIDTH + x;
        y <= VEIN_TOP && self.0[i / 64] & (1_u64 << (i % 64)) != 0
    }

    fn form(rock: &Rock<'_>, column: &mut Column, cx: i64, cz: i64, metal: Metal) -> Option<Self> {
        // Compute both veins on a positive depth axis. Their grids and
        // selection are independent, including near the signed origin.
        let (seed, limit, center, width, host, raw, ore) = match metal {
            Metal::Copper => (
                rock.seed,
                VEIN_TOP,
                25,
                5,
                Block::Granite,
                Block::RawCopperBlock,
                Block::CopperOre,
            ),
            Metal::Iron => (
                rock.seed ^ 0x6972_6f6e,
                53,
                27,
                6,
                Block::Tuff,
                Block::RawIronBlock,
                Block::DeepslateIronOre,
            ),
        };
        let rarity = if rock.layered { 8 } else { 16 };
        let region = |v: i64| (v + 32).div_euclid(64);
        if !sample(seed, 0, region(rock.x0), 0, region(rock.z0)).is_multiple_of(rarity) {
            return None;
        }
        let mut vein = Self([0; (VEIN_TOP + 1) * WIDTH * WIDTH / 64]);
        let [a, b, c] = [1, 2, 3].map(|lane| Grid::new(seed, lane, cx, cz));
        for y in 1..=limit {
            let altitude = match metal {
                Metal::Copper => y as i32,
                Metal::Iron => -7 - y as i32,
            };
            let radius = (36 - ((y as i32 - center).abs() - width).max(0)) * 4096;
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    if a.distance(x, y, z) > radius
                        || b.distance(x, y, z) > radius && c.distance(x, y, z) > radius
                        || rock.protected(x, altitude, z)
                    {
                        continue;
                    }
                    let old = column.get_signed(x, altitude, z);
                    let eligible = match metal {
                        Metal::Copper => matches!(
                            old,
                            Block::Stone | Block::Granite | Block::Andesite | Block::Diorite
                        ),
                        Metal::Iron => matches!(old, Block::Deepslate | Block::Tuff),
                    };
                    if !eligible {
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
                    if let Metal::Copper = metal {
                        let i = (y * WIDTH + z) * WIDTH + x;
                        vein.0[i / 64] |= 1_u64 << (i % 64);
                    }
                    if draw(5, 1) % 10 < 7 {
                        continue;
                    }
                    let new = if draw(7, 1) % 100 >= 10 + draw(6, 8) % 21 {
                        host
                    } else if draw(8, 1).is_multiple_of(50) {
                        raw
                    } else {
                        ore
                    };
                    if old != new {
                        column.set_signed(x, altitude, z, new);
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
    layered: bool,
) {
    // Widen before multiplying and before stepping one source past i32.
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let rock = Rock {
        seed,
        x0: cx * SIDE,
        z0: cz * SIDE,
        surfaces,
        layered,
    };
    if layered {
        Vein::form(&rock, column, cx, cz, Metal::Iron);
    }
    let vein = Vein::form(&rock, column, cx, cz, Metal::Copper);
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
