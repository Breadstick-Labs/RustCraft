//! A lake is a single curved bowl under a vaulted roof. Decide its shape,
//! seal and entire clearing before clipping either side of a chunk seam.
use super::{
    Block, Caverns, Column, Generator, Habitat, SEA_LEVEL, apiary, forest, hash, watershed,
};
use Block::*;

const SIDE: usize = 16;
const EDGE: i64 = SIDE as i64 / 2;

#[derive(Clone, Copy)]
struct Lake {
    x: i64,
    z: i64,
    y: i32,
    shape: u64,
}

fn starts(seed: u64, cx: i64, cz: i64) -> impl Iterator<Item = Lake> {
    [(0x6c61_7661, 9, false), (0x6675_6d65, 200, true)]
        .into_iter()
        .filter_map(move |(salt, rate, surface)| {
            let roll = hash(seed ^ salt, cx, 0, cz);
            if !roll.is_multiple_of(rate) {
                return None;
            }
            let bits = roll / rate;
            let x = cx * 16 + (bits & 15) as i64;
            let z = cz * 16 + ((bits >> 4) & 15) as i64;
            let start = ((bits >> 8) % 320) as i32;
            let r = watershed(seed, x, z);
            if !surface && start > r.surface.height + 32 {
                return None;
            }
            let c = Caverns::sample(seed, x, z, &r);
            let mut bed = r.surface.height;
            while c.fill(bed).is_some() {
                bed -= 1;
            }
            let top = bed.max(SEA_LEVEL);
            let y = if surface {
                top + 1
            } else {
                let mut level = start.min(top);
                while c.fill(level) == Some(Air) {
                    level -= 1;
                }
                if level < start - 32 || level > bed - 4 {
                    return None;
                }
                level
            };
            if r.at(y) == Habitat::DeepDark {
                return None;
            }
            Some(Lake {
                x,
                z,
                y,
                shape: hash(seed ^ salt, x, i64::from(y), z),
            })
        })
}

#[derive(Clone, Copy, Default)]
struct Pocket {
    depth: i32,
    head: i32,
}

struct Cut {
    x: i64,
    z: i64,
    pocket: Pocket,
    floor: i32,
    crown: i32,
}

fn nearby(seed: u64, x: i64, z: i64) -> impl Iterator<Item = Lake> {
    let cx = x.div_euclid(16);
    let cz = z.div_euclid(16);
    (cx - 1..=cx + 1).flat_map(move |u| (cz - 1..=cz + 1).flat_map(move |v| starts(seed, u, v)))
}

// Both owners of a spring at a chunk edge must make this decision on
// the same pre-decoration relief, even if one owner cannot see the pool.
pub(super) fn reserved(
    g: Generator,
    seed: u64,
    [x, z]: [i64; 2],
    span: std::ops::RangeInclusive<i32>,
) -> bool {
    nearby(seed, x, z).any(|lake| {
        if *span.end() < lake.y - 4
            || *span.start() > lake.y + 3
            || (lake.x - x).abs().max((lake.z - z).abs()) > EDGE + 1
        {
            return false;
        }
        let cuts = lake.cuts();
        cuts.iter().any(|cut| {
            (cut.x - x).abs() + (cut.z - z).abs() <= 1
                && lake.y - cut.floor <= *span.end()
                && lake.y + cut.crown > *span.start()
        }) && lake.fits(g, seed, &cuts)
    })
}

impl Lake {
    fn cuts(self) -> Vec<Cut> {
        let mut grid = [[Pocket::default(); SIDE]; SIDE];
        let (width, length) =
            [(6, 15), (7, 14), (8, 12), (9, 11)][((self.shape >> 2) & 3) as usize];
        let shift = |n: u32| ((self.shape >> n) % 3) as i64 - ((self.shape >> (n + 8)) % 3) as i64;
        let (dx, dz) = (shift(24), shift(40));
        let radius = 40 + ((self.shape >> 10) % 15) as i64;
        // Grow outward from the center. A noisy edge may reach a new
        // cell only through a face on the same liquid or air layer.
        let outward = |offset| {
            let mid = (EDGE + offset) as usize;
            (mid..SIDE - 1).chain((1..mid).rev())
        };
        for j in outward(dz) {
            for i in outward(dx) {
                let (x, z) = (i as i64 - EDGE - dx, j as i64 - EDGE - dz);
                let (u, v) = if self.shape & 1 == 0 { (x, z) } else { (z, x) };
                let bend = (u * u - 7) / 2 * if self.shape & 2 == 0 { 1 } else { -1 };
                let noise = (hash(self.shape, x, 0, z) % 385) as i64 - 192;
                let slope = radius.pow(2) + noise - (u * width).pow(2) - (v * length + bend).pow(2);
                let thickness =
                    |bands: [i64; 3]| bands.into_iter().filter(|t| slope > *t).count() as i32;
                let mut depth = thickness([0, 1520, 2420]);
                let mut head = thickness([-500, 90, 1390]);
                if (x, z) != (0, 0) {
                    let a = grid[j][(i as i64 - x.signum()) as usize];
                    let b = grid[(j as i64 - z.signum()) as usize][i];
                    depth = depth.min(a.depth.max(b.depth));
                    head = head.min(a.head.max(b.head));
                }
                grid[j][i] = Pocket { depth, head };
            }
        }
        let mut cuts = Vec::new();
        for (j, row) in grid.iter().enumerate() {
            for (i, &pocket) in row.iter().enumerate() {
                let mut floor = pocket.depth + i32::from(pocket.depth > 0);
                let mut crown = pocket.head + i32::from(pocket.head > 0);
                for (a, b) in [
                    (i + 1, j),
                    (i.saturating_sub(1), j),
                    (i, j + 1),
                    (i, j.saturating_sub(1)),
                ] {
                    if a < SIDE && b < SIDE {
                        floor = floor.max(grid[b][a].depth);
                        crown = crown.max(grid[b][a].head);
                    }
                }
                if floor + crown > 0 {
                    cuts.push(Cut {
                        x: self.x + i as i64 - EDGE,
                        z: self.z + j as i64 - EDGE,
                        pocket,
                        floor,
                        crown,
                    });
                }
            }
        }
        cuts
    }

    fn fits(self, g: Generator, seed: u64, cuts: &[Cut]) -> bool {
        if self.x.abs().max(self.z.abs()) <= g.spawn_reserve() + EDGE {
            return false;
        }
        let mut exposed = false;
        for &Cut {
            x,
            z,
            pocket,
            floor,
            crown,
        } in cuts
        {
            let r = watershed(seed, x, z);
            let h = r.surface.height;
            let caves = Caverns::sample(seed, x, z, &r);
            // Never dam a through tunnel with the floor of a lake. Rock
            // must already support the bottom and every wetted side.
            for y in self.y - floor..self.y - pocket.depth {
                if y > h || caves.fill(y).is_some() {
                    return false;
                }
            }
            for y in self.y - pocket.depth..self.y + crown {
                if y > h && y <= SEA_LEVEL || matches!(caves.fill(y), Some(Water | Lava)) {
                    return false;
                }
            }
            if self.y + crown >= h {
                if matches!(
                    r.habitat,
                    Habitat::IceSpikes | Habitat::FrozenOcean | Habitat::DeepFrozenOcean
                ) {
                    return false;
                }
                exposed = true;
            }
        }
        // Decide overlapping footprints in world space. Safety checks
        // below may still veto the preferred start.
        if nearby(seed, self.x, self.z).any(|o| {
            (o.shape, o.x, o.z) < (self.shape, self.x, self.z)
                && o.y.abs_diff(self.y) <= 8
                && (o.x - self.x).abs().max((o.z - self.z).abs()) <= 2 * EDGE
        }) {
            return false;
        }
        if super::built(
            g,
            seed,
            [self.x, self.z],
            EDGE as i32,
            self.y - 4..=self.y + 3,
        ) {
            return false;
        }
        if super::spring::overlaps(g, seed, [self.x, self.z], EDGE, self.y - 4..=self.y + 3) {
            return false;
        }
        if exposed {
            let [x, z] = [self.x - EDGE, self.z - EDGE];
            let mut trees = Column::empty_for(g);
            let mut colonies = apiary::Colonies::new(g, seed, [x, z]);
            forest(g, seed, &mut trees, x, z, &mut colonies);
            for cut in cuts {
                if (self.y - 2..=self.y + 6)
                    .any(|y| trees.get_signed((cut.x - x) as usize, y, (cut.z - z) as usize) != Air)
                {
                    return false;
                }
            }
        }
        true
    }

    fn draw(self, seed: u64, col: &mut Column, [x0, z0]: [i64; 2], cuts: &[Cut]) {
        for &Cut {
            x,
            z,
            pocket,
            floor,
            crown,
        } in cuts
        {
            let (a, b) = (x - x0, z - z0);
            if !(0..16).contains(&a) || !(0..16).contains(&b) {
                continue;
            }
            let (a, b) = (a as usize, b as usize);
            for y in self.y - floor..self.y - pocket.depth {
                col.set_signed(a, y, b, Stone);
            }
            for y in self.y - pocket.depth..self.y {
                col.set_signed(a, y, b, Lava);
            }
            for y in self.y..self.y + pocket.head {
                col.set_signed(a, y, b, Air);
            }
            let h = watershed(seed, x, z).surface.height;
            for y in self.y + pocket.head..(self.y + crown).min(h + 1) {
                if col.get_signed(a, y, b).is_solid()
                    && hash(self.shape, x, i64::from(y), z) & 1 == 0
                {
                    col.set_signed(a, y, b, Stone);
                }
            }
            if h >= self.y - floor && h < self.y + crown {
                // A painted bank or newly exposed opening cannot hold the
                // original flowers, snow layers or cacti.
                for y in (h + 1).max(self.y + pocket.head)..=h + 4 {
                    col.set_signed(a, y, b, Air);
                }
            }
        }
    }
}

pub(super) fn place(g: Generator, seed: u64, origin: [i64; 2], col: &mut Column) {
    for lake in nearby(seed, origin[0], origin[1]) {
        if lake.x + EDGE < origin[0]
            || lake.x - EDGE > origin[0] + 15
            || lake.z + EDGE < origin[1]
            || lake.z - EDGE > origin[1] + 15
        {
            continue;
        }
        let cuts = lake.cuts();
        if lake.fits(g, seed, &cuts) {
            lake.draw(seed, col, origin, &cuts);
        }
    }
}

#[cfg(test)]
mod tests;
