//! Deposits in the signed Overworld. Seed each attempt in source space,
//! clip once in the receiving column, and never retry a miss.
use super::{Block, ChunkPos, Column, WIDTH, cave_rock::Openings, hash};
use crate::climate::{Habitat, SEA_LEVEL, Surface, watershed};
use Block::*;

enum Height {
    Uniform(i32, i32),
    Peak(i32, i32),
}

impl Height {
    fn draw(&self, bits: u64) -> i32 {
        let a = (bits >> 8) as u32;
        let b = (bits >> 40) as u32;
        match *self {
            Self::Uniform(lo, hi) => lo + (a % (hi - lo + 1) as u32) as i32,
            Self::Peak(lo, hi) => {
                let span = ((hi - lo) / 2 + 1) as u32;
                lo + ((a % span) + (b % span)) as i32
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Host {
    Ordinary,
    Hills,
    Mesa,
}

impl Host {
    fn accepts(self, h: Habitat) -> bool {
        use Habitat::*;
        match self {
            Self::Hills => matches!(
                h,
                CherryGrove
                    | Meadow
                    | Grove
                    | SnowySlopes
                    | WindsweptHills
                    | WindsweptForest
                    | WindsweptGravellyHills
                    | StonyPeaks
                    | JaggedPeaks
                    | FrozenPeaks
            ),
            Self::Mesa => matches!(h, Badlands | ErodedBadlands | WoodedBadlands),
            Self::Ordinary => true,
        }
    }
}

struct Batch {
    rock: Block,
    attempts: i64,
    height: Height,
    size: u8,
    discard: u64,
    host: Host,
}

impl Batch {
    const fn new(rock: Block, attempts: i64, height: Height, size: u8, discard: u64) -> Self {
        let host = match rock {
            InfestedStone | EmeraldOre => Host::Hills,
            GoldOre if discard == 0 => Host::Mesa,
            _ => Host::Ordinary,
        };
        Self {
            rock,
            attempts,
            height,
            size,
            discard,
            host,
        }
    }

    fn count(&self, roll: u64) -> i64 {
        if self.attempts < 0 {
            i64::from(roll.is_multiple_of(self.attempts.unsigned_abs()))
        } else {
            self.attempts
        }
    }
}

use Height::*;
// Negative counts mean one attempt every N source columns on average.
// Several height distributions intentionally extend beyond the build limits.
const BATCHES: &[Batch] = &[
    Batch::new(CoalOre, 30, Uniform(136, 319), 17, 0),
    Batch::new(CoalOre, 20, Peak(0, 192), 17, 50),
    Batch::new(IronOre, 90, Peak(80, 384), 9, 0),
    Batch::new(IronOre, 10, Peak(-24, 56), 9, 0),
    Batch::new(IronOre, 10, Uniform(-64, 72), 4, 0),
    Batch::new(GoldOre, 4, Peak(-64, 32), 9, 50),
    Batch::new(GoldOre, -2, Uniform(-64, -48), 9, 50),
    Batch::new(RedstoneOre, 4, Uniform(-64, 15), 8, 0),
    Batch::new(RedstoneOre, 8, Peak(-96, -32), 8, 0),
    Batch::new(DiamondOre, 7, Peak(-144, 16), 4, 50),
    Batch::new(DiamondOre, 2, Uniform(-64, -4), 8, 50),
    Batch::new(DiamondOre, -9, Peak(-144, 16), 12, 70),
    Batch::new(DiamondOre, 4, Peak(-144, 16), 8, 100),
    Batch::new(LapisOre, 2, Peak(-32, 32), 7, 0),
    Batch::new(LapisOre, 4, Uniform(-64, 64), 7, 100),
    Batch::new(GoldOre, 50, Uniform(32, 256), 9, 0),
    Batch::new(EmeraldOre, 100, Peak(-16, 480), 3, 0),
    Batch::new(InfestedStone, 14, Uniform(-64, 63), 9, 0),
];

// A flattened ellipsoid measured in sixteenths of a cell. Centers can
// fall between rocks, so a tiny formation need not intersect a cell.
// Longitudinal reach is at most three blocks, even for the ice surround.
fn nodule([x, y, z]: [i32; 3], size: u8, bits: u64, mut draw: impl FnMut(usize, i32, usize)) {
    let (radius, spread) = match size {
        3 => (35, 65),
        4 if bits & 3 == 0 => return,
        4 => (142, 44),
        7 => (216, 46),
        8 => (239, 50),
        9 => (267, 61),
        12 => (383, 70),
        17 => (589, 82),
        20 => (776, 114),
        _ => unreachable!(),
    };
    let limit = radius + ((bits >> 24) % (2 * spread + 1) as u64) as i32 - spread;
    let flip = bits & 4 != 0;
    let (cx, cz) = if flip { (z, x) } else { (x, z) };
    let bias = |shift: u32| ((bits >> shift) & 15) as i32;
    for i in (-3).max(-cx)..=2.min(15 - cx) {
        let u = 16 * i + bias(4);
        let room = limit - 4 * u * u / 9;
        if room < 0 {
            continue;
        }
        for k in (-2).max(-cz)..=1.min(15 - cz) {
            let v = 16 * k + bias(8);
            let r = room - v * v;
            if r < 0 {
                continue;
            }
            let (a, b) = ((cx + i) as usize, (cz + k) as usize);
            let (lx, lz) = if flip { (b, a) } else { (a, b) };
            for h in -2..=1 {
                let w = 16 * h + bias(12);
                if w * w <= r {
                    draw(lx, y - 1 + h, lz);
                }
            }
        }
    }
}

fn deep(rock: Block, y: i32, ice: bool) -> Option<bool> {
    match rock {
        Stone | Granite | Diorite | Andesite => Some(false),
        Deepslate => Some(true),
        Tuff => Some(y < 4),
        Calcite | PackedIce if ice => Some(y < 4),
        _ => None,
    }
}

struct Region<'a> {
    seed: u64,
    x0: i64,
    z0: i64,
    openings: &'a Openings,
    surfaces: &'a [[Surface; WIDTH]; WIDTH],
}

impl Region<'_> {
    fn exposed(&self, x: usize, y: i32, z: usize) -> bool {
        if self.openings.on_wall(x, y, z) {
            return true;
        }
        if y < SEA_LEVEL {
            return false;
        }
        // The dry sky can touch the top of a bare crag, or a vertical
        // face in the adjacent column. Submerged cliffs are not exposed.
        let wx = self.x0 + x as i64;
        let wz = self.z0 + z as i64;
        y >= self.surfaces[z][x].height
            || y > SEA_LEVEL
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .any(|(dx, dz)| watershed(self.seed, wx + dx, wz + dz).surface.height < y)
    }

    fn attempt(&self, col: &mut Column, b: &Batch, p: [i32; 3], bits: u64) {
        let [x, y, z] = p;
        let h = watershed(self.seed, self.x0 + i64::from(x), self.z0 + i64::from(z)).at(y);
        if !b.host.accepts(h) {
            return;
        }
        if h == Habitat::IceCaves {
            let ring = hash(bits ^ 0x1ce, 0, 0, 0);
            nodule(p, 20, ring, |x, y, z| {
                // Restore the buried host in a halo, leaving any ice
                // pillars grown into a previously open chamber intact.
                if !self.openings.cavity(x, y, z)
                    && let Some(dark) = deep(col.get_signed(x, y, z), y, true)
                {
                    col.set_signed(x, y, z, if dark { Deepslate } else { Stone });
                }
            });
        }
        nodule(p, b.size, bits, |x, y, z| {
            let Some(dark) = deep(col.get_signed(x, y, z), y, false) else {
                return;
            };
            if b.discard != 0
                && self.exposed(x, y, z)
                && hash(bits, self.x0 + x as i64, i64::from(y), self.z0 + z as i64) % 100
                    < b.discard
            {
                return;
            }
            col.set_signed(x, y, z, super::transition::grade(b.rock, dark));
        });
    }
}

pub(super) fn place(
    seed: u64,
    pos: ChunkPos,
    col: &mut Column,
    surfaces: &[[Surface; WIDTH]; WIDTH],
    openings: &Openings,
) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let target = Region {
        seed,
        x0: cx * 16,
        z0: cz * 16,
        openings,
        surfaces,
    };
    let top = surfaces.iter().flatten().map(|s| s.height).max().unwrap();
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (sx, sz) = (cx + dx, cz + dz);
            for (i, b) in BATCHES.iter().enumerate() {
                let salt = seed ^ 0x2fc8_135a ^ (i as u64).wrapping_mul(0x4b1d_f7c2);
                let count = b.count(hash(salt, sx, -1, sz));
                for j in 0..count {
                    let roll = hash(salt, sx, j, sz);
                    let x = dx as i32 * 16 + (roll & 15) as i32;
                    let z = dz as i32 * 16 + ((roll >> 4) & 15) as i32;
                    if !(-2..19).contains(&x) || !(-2..19).contains(&z) {
                        continue;
                    }
                    let y = b.height.draw(roll);
                    if y < -63 || y > top + 3 {
                        continue;
                    }
                    target.attempt(col, b, [x, y, z], hash(roll ^ 0x88ff, sx, j, sz));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
