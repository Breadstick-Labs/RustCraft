//! Surface springs over Trials' sulfur-bearing caves. Decide the entire
//! feature from world coordinates before clipping roots, apron or pond.
use super::{
    Block, ChunkPos, Column, Generator, SEA_LEVEL, WIDTH, field, galleries, hash, lower_tunnel,
    sulfur_cave,
};
use crate::{structures, templates};
use Block::*;

const SIDE: i64 = WIDTH as i64;
const REACH: i64 = 10;
const PIECES: [&[&str]; 4] = [
    &[
        "spring/sulfur_spring_small_1",
        "spring/sulfur_spring_small_2",
        "spring/sulfur_spring_small_3",
        "spring/sulfur_spring_small_4",
    ],
    &[
        "spring/sulfur_spring_medium_1",
        "spring/sulfur_spring_medium_2",
        "spring/sulfur_spring_medium_3",
    ],
    &[
        "spring/sulfur_spring_large_1",
        "spring/sulfur_spring_large_2",
    ],
    &["spring/sulfur_spring_extra_large_1"],
];

#[derive(Clone, Copy)]
struct Spring {
    x: i64,
    z: i64,
    ceiling: i32,
    bits: u64,
}

fn root_host(b: Block) -> bool {
    matches!(
        b,
        Stone
            | Granite
            | Diorite
            | Andesite
            | Deepslate
            | Tuff
            | Dirt
            | CoarseDirt
            | RootedDirt
            | Grass
            | Mycelium
            | Podzol
            | MossBlock
            | PaleMossBlock
            | Mud
            | MuddyMangroveRoots
            | MuddyMangroveRootsX
            | MuddyMangroveRootsZ
            | Terracotta
            | Clay
            | Gravel
            | PowderSnow
            | RedSand
            | Sand
            | Snow
    ) || b.launch_id() == WhiteTerracotta.launch_id()
}

// Difference of two uniform draws gives the zero-plateau trapezoid.
fn spread(bits: u64, radius: i64) -> i64 {
    i64::from(bits as u8) % (radius + 1) - i64::from((bits >> 8) as u8) % (radius + 1)
}

fn draws(g: Generator, seed: u64, cx: i64, cz: i64) -> impl Iterator<Item = Spring> {
    let stream = hash(seed ^ 0x706f_6e64, cx, 0, cz);
    (0..=(stream & 1)).filter_map(move |i| {
        let bits = hash(stream, cx, i as i64, cz);
        let y = g.min_y() + ((bits >> 8) % 321) as i32;
        // Neither deep galleries nor lower tunnels open outside this band.
        if !(-53..=42).contains(&y) {
            return None;
        }
        let x = cx * SIDE + (bits & 15) as i64;
        let z = cz * SIDE + ((bits >> 4) & 15) as i64;
        let region = g
            .has_watersheds()
            .then(|| crate::climate::watershed(seed, x, z));
        let sulfur = if let Some(r) = &region {
            r.at(y) == crate::climate::Habitat::SulfurCaves
        } else {
            sulfur_cave(seed, x, z)
        };
        if !sulfur {
            return None;
        }
        let cave = field(seed ^ 110, x, z, 39).abs();
        let tunnel = 19 + field(seed ^ 113, x, z, 71) / 49;
        let deep = galleries(seed, x, z, cave, tunnel);
        let caverns = region
            .as_ref()
            .map(|r| super::Caverns::sample(seed, x, z, r));
        let air = |h| match &caverns {
            Some(c) => c.fill(h) == Some(Air),
            None => deep(h) || h > 4 && lower_tunnel(cave, tunnel, h),
        };
        if !air(y) {
            return None;
        }
        let ceiling = (y + 1..=y + 12).find(|&h| !air(h))?;
        Some(Spring {
            x,
            z,
            ceiling,
            bits: hash(bits, x, y.into(), z),
        })
    })
}

impl Spring {
    fn size(self) -> usize {
        match ((self.bits >> 20) as u16) % 315 {
            0..200 => 0,
            200..290 => 1,
            290..310 => 2,
            _ => 3,
        }
    }

    fn piece(self) -> templates::Template {
        let choices = PIECES[self.size()];
        templates::get(choices[(self.bits >> 40) as u16 as usize % choices.len()]).unwrap()
    }

    fn anchor(self, g: Generator, seed: u64) -> Option<i32> {
        let Self {
            x,
            z,
            ceiling,
            bits,
        } = self;
        // Protect the clearing and Millwater, including the widest apron.
        if x.abs().max(z.abs()) > i64::from(i32::MAX) - 2048
            || x.abs().max(z.abs()) <= g.spawn_reserve() + REACH
            || !g.has_watersheds() && ((1 - REACH..96 + REACH).contains(&x) && z.abs() < 34 + REACH)
        {
            return None;
        }
        let surface = |a, b| g.base_surface(seed, a, b).height;
        let y = surface(x, z) + 1;
        if y < SEA_LEVEL || y - ceiling > 184 || y + 10 >= g.max_y() {
            return None;
        }
        for dx in [-8, 0, 8] {
            for dz in [-8, 0, 8] {
                let (a, b) = (x + dx, z + dz);
                let ground = surface(a, b);
                if ground < SEA_LEVEL - 1
                    || (ground + 1 - y).abs() > 2
                    || field(seed ^ 171, a, b, 180) > 428 && field(seed ^ 160, a, b, 94).abs() < 65
                {
                    return None;
                }
            }
        }
        // Reject an entire spring if even one touched column is reserved.
        let pos = ChunkPos::at(x as i32, z as i32);
        if !structures::sites_near(g, seed, pos, WIDTH as i32).is_empty() {
            return None;
        }
        // Overlapping attempts resolve before clipping, without recursion.
        let near = |v: i64| (v - 2 * REACH).div_euclid(SIDE)..=(v + 2 * REACH).div_euclid(SIDE);
        for cx in near(x) {
            for cz in near(z) {
                if draws(g, seed, cx, cz).any(|s| {
                    (s.bits, s.x, s.z) < (bits, x, z)
                        && (s.x - x).abs().max((s.z - z).abs()) <= 2 * REACH
                }) {
                    return None;
                }
            }
        }
        self.clearing(g, seed, y).then_some(y)
    }

    // Replay just the stands over a rare accepted start. Probing a loaded
    // chunk would let a border tree split the decision between two chunks.
    fn clearing(self, g: Generator, seed: u64, y: i32) -> bool {
        let [w, _, d] = self.piece().size();
        let [a, b] = self.rotate(-w / 2, -d / 2);
        let [c, e] = self.rotate((w - 1) / 2, (d - 1) / 2);
        let x0 = self.x + i64::from(a.min(c));
        let z0 = self.z + i64::from(b.min(e));
        let mut trees = Column::empty_for(g);
        let mut colonies = super::apiary::Colonies::new(g, seed, [x0, z0]);
        super::forest(g, seed, &mut trees, x0, z0, &mut colonies);
        for x in 0..=a.abs_diff(c) as usize {
            for z in 0..=b.abs_diff(e) as usize {
                if (y..y + 5).any(|h| trees.get_signed(x, h, z) != Air) {
                    return false;
                }
            }
        }
        true
    }

    fn rotate(self, x: i32, z: i32) -> [i32; 2] {
        match (self.bits >> 60) % 4 {
            0 => [x, z],
            1 => [-z, x],
            2 => [-x, -z],
            _ => [z, -x],
        }
    }

    fn roots(self, col: &mut Column, [x0, z0]: [i64; 2], y: i32) {
        let local = |bits: u64, r| {
            let x = (self.x - x0 + spread(bits, r)) as usize;
            let z = (self.z - z0 + spread(bits >> 16, r)) as usize;
            (x < WIDTH && z < WIDTH).then_some((x, z))
        };
        for h in self.ceiling..y {
            for i in 0..20 {
                let bits = hash(self.bits, i, h.into(), 0);
                if let Some((x, z)) = local(bits, 3)
                    && root_host(col.get_signed(x, h, z))
                {
                    col.set_signed(x, h, z, Sulfur);
                }
            }
        }
        let bits = hash(self.bits, 0, 0, 1);
        let h = self.ceiling - 1 + spread(bits >> 32, 1) as i32;
        if let Some((x, z)) = local(bits, 1)
            && col.get_signed(x, h, z) == Air
            && col.get_signed(x, h + 1, z).is_solid()
        {
            col.set_signed(x, h, z, Sulfur);
        }
        // The tuff fringe is scattered before the template and can reach
        // two cells beyond the widest piece. Never turn a canopy into rock.
        let size = self.size();
        for i in 0..[64, 80, 96, 128][size] {
            let bits = hash(self.bits, i, 0, 2);
            if let Some((x, z)) = local(bits, 7 + size as i64) {
                let top = y + spread(bits >> 32, 3) as i32;
                for h in (top - 4..=top).rev() {
                    let b = col.get_signed(x, h, z);
                    if b.is_solid() {
                        if root_host(b) || matches!(b, Sandstone | RedSandstone | Sulfur) {
                            col.set_signed(x, h, z, Tuff);
                        }
                        break;
                    }
                }
            }
        }
    }

    fn stamp(self, col: &mut Column, [x0, z0]: [i64; 2], y: i32) {
        let piece = self.piece();
        let [w, h, d] = piece.size();
        let turn = (self.bits >> 60) % 4;
        piece.visit(0, turn, |[x, dy, z], block| {
            let [dx, dz] = self.rotate(x - w / 2, z - d / 2);
            let x = (self.x - x0 + i64::from(dx)) as usize;
            let z = (self.z - z0 + i64::from(dz)) as usize;
            if x < WIDTH && z < WIDTH {
                col.set_signed(x, y - 7 + dy, z, block);
                // The supplied explicit air reaches the template ceiling.
                // A canopy above it must not cap a two-source geyser.
                if block == DormantPotentSulfur {
                    for i in y - 7 + h..=y + 9 {
                        col.set_signed(x, i, z, Air);
                    }
                }
            }
        });
    }
}

// A buried chamber can break a sulfur spring's support even without
// breaching the surface. Resolve the stamp before clipping either piece.
pub(super) fn overlaps(
    g: Generator,
    seed: u64,
    [x, z]: [i64; 2],
    radius: i64,
    span: std::ops::RangeInclusive<i32>,
) -> bool {
    if *span.end() < SEA_LEVEL - 7 {
        return false;
    }
    let r = REACH + radius;
    let near = |v: i64| (v - r).div_euclid(SIDE)..=(v + r).div_euclid(SIDE);
    near(x).any(|cx| {
        near(z).any(|cz| {
            draws(g, seed, cx, cz).any(|s| {
                (s.x - x).abs().max((s.z - z).abs()) <= r
                    && s.anchor(g, seed)
                        .is_some_and(|y| y - 7 <= *span.end() && y + 9 >= *span.start())
            })
        })
    })
}

pub(crate) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let (x0, z0) = (cx * SIDE, cz * SIDE);
    for ax in cx - 1..=cx + 1 {
        for az in cz - 1..=cz + 1 {
            for spring in draws(g, seed, ax, az) {
                if !(-REACH..SIDE + REACH).contains(&(spring.x - x0))
                    || !(-REACH..SIDE + REACH).contains(&(spring.z - z0))
                {
                    continue;
                }
                if let Some(y) = spring.anchor(g, seed) {
                    spring.roots(col, [x0, z0], y);
                    spring.stamp(col, [x0, z0], y);
                    col.prune_generated_nests();
                    col.compact();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
