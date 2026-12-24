//! World-addressed deposits for the copper generation family. Replay each
//! nearby origin, clipping individual cells, never moving a missed deposit.
use super::{EDGE, Surface, delta, hash, origin, sources};
use crate::{Block::*, ChunkPos, Column, Generator, WIDTH, launch_terrain, realms, structures};

#[derive(Clone, Copy)]
enum Band {
    Uniform(i64, i64),
    Triangle(i64, i64),
    Bottom(i64, i64),
}

impl Band {
    fn height(self, bits: u64) -> i64 {
        let a = (bits >> 8) as u16 as i64;
        let b = (bits >> 24) as u16 as i64;
        match self {
            Self::Uniform(lo, hi) => lo + a % (hi - lo + 1),
            Self::Triangle(lo, hi) => {
                let width = (hi - lo) / 2 + 1;
                lo + a % width + b % width
            }
            Self::Bottom(lo, hi) => {
                let width = hi - lo + 1;
                lo + (a % width).min(b % width)
            }
        }
    }
}

// Connected prefixes with a random orientation. Later cells can be lost
// to host or air checks without affecting the other draws in a batch.
const BLOB: [[i64; 3]; 37] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
    [-1, 0, 0],
    [0, -1, 0],
    [0, 0, -1],
    [1, 1, 0],
    [1, 0, 1],
    [0, 1, 1],
    [-1, 1, 0],
    [-1, 0, 1],
    [0, -1, 1],
    [1, -1, 0],
    [1, 0, -1],
    [0, 1, -1],
    [-1, -1, 0],
    [-1, 0, -1],
    [0, -1, -1],
    [1, 1, 1],
    [-1, 1, 1],
    [1, -1, 1],
    [1, 1, -1],
    [-1, -1, 1],
    [-1, 1, -1],
    [1, -1, -1],
    [-1, -1, -1],
    [2, 0, 0],
    [-2, 0, 0],
    [0, 2, 0],
    [0, -2, 0],
    [0, 0, 2],
    [0, 0, -2],
    [2, 1, 0],
    [-2, 1, 0],
    [2, -1, 0],
    [-2, -1, 0],
];

fn blob(center: [i64; 3], bits: u64, size: usize, mut visit: impl FnMut(usize, i64, usize)) {
    // Two cells is the maximum reach even for the largest coal blob.
    if !(-2..EDGE + 2).contains(&center[0]) || !(-2..EDGE + 2).contains(&center[2]) {
        return;
    }
    let axis = ((bits >> 48) % 3) as usize;
    for offset in &BLOB[..size] {
        let mut p = center;
        for i in 0..3 {
            let step = offset[(i + axis) % 3];
            p[i] += if bits & (1 << (45 + i)) == 0 {
                step
            } else {
                -step
            };
        }
        let [x, y, z] = p;
        if (0..EDGE).contains(&x) && (0..EDGE).contains(&z) {
            visit(x as usize, y, z as usize);
        }
    }
}

const FACES: [[i64; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

fn exposed(seed: u64, x: i64, y: i64, z: i64) -> bool {
    FACES
        .iter()
        .any(|[dx, dy, dz]| launch_terrain::transition_air(seed, x + dx, (y + dy) as i32, z + dz))
}

pub(crate) fn deep(
    seed: u64,
    pos: ChunkPos,
    c: &mut Column,
    surfaces: &[[Surface; WIDTH]; WIDTH],
    openings: Option<&[[u128; WIDTH + 2]; WIDTH + 2]>,
) {
    use Band::*;
    // This pass covers the transition into stone. The signed gallery
    // pass supplies the ore-bearing rock below Y0.
    // Ore, attempts, maximum size, center heights, exposed discard percent.
    let batches = |large_diamond| {
        [
            (DeepslateCoalOre, 20, 37, Triangle(0, 192), 50),
            (DeepslateDiamondOre, 7, 5, Bottom(-63, 16), 50),
            (DeepslateDiamondOre, large_diamond, 23, Bottom(-63, 16), 70),
            (DeepslateDiamondOre, 4, 10, Bottom(-63, 16), 100),
            (DeepslateGoldOre, 4, 13, Triangle(-64, 32), 50),
            (DeepslateIronOre, 10, 13, Triangle(-24, 56), 0),
            (DeepslateIronOre, 10, 5, Uniform(-64, 72), 0),
            (DeepslateLapisOre, 2, 10, Triangle(-32, 32), 0),
            (DeepslateLapisOre, 4, 10, Uniform(-64, 64), 100),
            (DeepslateRedstoneOre, 4, 10, Uniform(-64, 15), 0),
        ]
    };
    let x0 = i64::from(pos.x) * EDGE;
    let z0 = i64::from(pos.z) * EDGE;
    sources(pos, |ox, oz, dx, dz| {
        let large_diamond = i64::from(hash(seed ^ 0xd1a9, ox, 0, oz).is_multiple_of(9));
        for (index, (ore, attempts, max, band, discard)) in
            batches(large_diamond).into_iter().enumerate()
        {
            for i in 0..attempts {
                let bits = hash(seed ^ 0xdd00 ^ index as u64, ox, i, oz);
                let y = band.height(bits);
                if !(-1..=17).contains(&y) {
                    continue;
                }
                let center = origin(dx, dz, bits, y);
                let min = usize::from(ore == DeepslateDiamondOre);
                let size = min + ((bits >> 51) as usize) % (max + 1 - min);
                blob(center, bits, size, |x, y, z| {
                    if !(1..=15).contains(&y) || c.get(x, y as usize, z) != Deepslate {
                        return;
                    }
                    let (wx, wz) = (x0 + x as i64, z0 + z as i64);
                    if wx.abs().max(wz.abs()) <= EDGE
                        || y as i32 + 4 > surfaces[z][x].height
                        || discard != 0
                            && hash(seed ^ 0xda17, wx, y, wz) % 100 < discard
                            && match openings {
                                Some(air) => FACES.iter().any(|[dx, dy, dz]| {
                                    let row = &air[(z as i64 + 1 + dz) as usize];
                                    row[(x as i64 + 1 + dx) as usize] & (1u128 << (y + dy + 54))
                                        != 0
                                }),
                                None => exposed(seed, wx, y, wz),
                            }
                    {
                        return;
                    }
                    c.set(x, y as usize, z, ore);
                });
            }
        }
    });
}

// Require rock or lava on all six faces, even outside this column. This
// conservative shell excludes isolated pillars, overhangs and arch trim.
fn buried(seed: u64, x: i64, y: i64, z: i64) -> bool {
    FACES.iter().all(|[dx, dy, dz]| {
        let (x, y, z) = (x + dx, (y + dy) as i32, z + dz);
        y < 32 || y <= realms::nether_floor(seed, x, z) || y >= realms::nether_ceiling(seed, x, z)
    })
}

pub(crate) fn nether(g: Generator, seed: u64, pos: ChunkPos, c: &mut Column) {
    use Band::*;
    let sites = structures::sites_near(g, seed, pos, 1);
    let protected = |x: i64, z: i64| {
        g.has_fortresses() && realms::protected(seed, x, z)
            || sites.iter().any(|s| {
                let [a, _, b] = s.origin;
                (x - i64::from(a)).abs().max((z - i64::from(b)).abs()) <= i64::from(s.radius()) + 1
            })
    };
    let x0 = i64::from(pos.x) * EDGE;
    let z0 = i64::from(pos.z) * EDGE;
    sources(pos, |ox, oz, dx, dz| {
        for i in 0..if delta(seed, ox, oz) { 20 } else { 10 } {
            let bits = hash(seed ^ 0xa017, ox, i, oz);
            let center = origin(dx, dz, bits, Uniform(10, 117).height(bits));
            blob(center, bits, ((bits >> 51) % 17) as usize, |x, y, z| {
                if (10..=117).contains(&y)
                    && c.get(x, y as usize, z) == Netherrack
                    && !protected(x0 + x as i64, z0 + z as i64)
                {
                    c.set(x, y as usize, z, NetherGoldOre);
                }
            });
        }
        // Two independent scatter attempts. Small offsets can overlap.
        for (i, (band, max, top)) in [(Triangle(8, 24), 3, 24), (Uniform(8, 119), 2, 119)]
            .into_iter()
            .enumerate()
        {
            let bits = hash(seed ^ 0xdeb1, ox, i as i64, oz);
            let [cx, cy, cz] = origin(dx, dz, bits, band.height(bits));
            for n in 0..(bits >> 40) % (max + 1) {
                let spread = hash(bits, ox, n as i64, oz);
                let offset = |shift: u32| ((spread >> shift) % 3) as i64 - 1;
                let (x, y, z) = if n == 0 {
                    (cx, cy, cz)
                } else {
                    (cx + offset(0), cy + offset(16), cz + offset(32))
                };
                if !(0..EDGE).contains(&x) || !(0..EDGE).contains(&z) || !(8..=top).contains(&y) {
                    continue;
                }
                let (wx, wz) = (x0 + x, z0 + z);
                let (x, z) = (x as usize, z as usize);
                if matches!(c.get(x, y as usize, z), Netherrack | Basalt | Blackstone)
                    && !protected(wx, wz)
                    && buried(seed, wx, y, wz)
                {
                    c.set(x, y as usize, z, AncientDebris);
                }
            }
        }
    });
}
