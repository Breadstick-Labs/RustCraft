//! Cut a winding crack along an exposed shelf. Validate a connected cap
//! and a sealed basin in the finished terrain before removing any rock.
use crate::{
    Block::*,
    Column, WIDTH,
    climate::{Habitat, hash, watershed},
};

#[derive(Clone, Copy)]
pub(super) struct Shelf {
    bits: u64,
    x: i32,
    y: i32,
    z: i32,
}

impl Shelf {
    // Sample exposed surfaces directly. Prefer a larger shelf by giving
    // each exposed cell an independent draw.
    pub(super) fn sample(sites: &mut Vec<Self>, seed: u64, [wx, wz]: [i64; 2], y: i32) {
        let bits = hash(seed ^ 0x2a9c, wx, i64::from(y), wz);
        if bits > u64::MAX / 20 {
            return;
        }
        let [x, z] = [wx, wz].map(|n| n.rem_euclid(WIDTH as i64) as i32);
        if [x, z]
            .into_iter()
            .all(|c| (2..WIDTH as i32 - 2).contains(&c))
        {
            sites.push(Self { bits, x, y, z });
        }
    }

    pub(super) fn place(
        sites: &mut [Self],
        col: &mut Column,
        seed: u64,
        origin: [i64; 2],
        reserve: i64,
    ) {
        sites.sort_unstable_by_key(|s| s.bits);
        for &site in sites.iter().take(16) {
            if site.carve(col, seed, origin, reserve) {
                break;
            }
        }
    }

    fn carve(self, col: &mut Column, seed: u64, origin: [i64; 2], reserve: i64) -> bool {
        let water = self.y - 4 - (self.bits % 3) as i32;
        let basin = Basin {
            shelf: self,
            col,
            seed,
            origin,
            reserve,
            water,
            bottom: self.y - 6 - ((self.bits >> 5) % 5) as i32,
        };
        let cuts = basin.trace();
        if cuts.len() < 10 {
            return false;
        }
        for Cut { x, z, lower, top } in cuts {
            for h in lower..top {
                col.set_signed(x, h, z, if h <= water { Water } else { Air });
            }
            col.set_signed(x, top, z, BrittleIce);
        }
        true
    }
}

struct Basin<'a> {
    shelf: Shelf,
    col: &'a Column,
    seed: u64,
    origin: [i64; 2],
    reserve: i64,
    water: i32,
    bottom: i32,
}

struct Cut {
    x: usize,
    z: usize,
    top: i32,
    lower: i32,
}

impl Basin<'_> {
    fn check(&self, step: i32, across: i32, edge: i32, level: i32) -> Option<Cut> {
        let shelf = self.shelf;
        let [dx, dz] = if shelf.bits & 128 == 0 {
            [step, across]
        } else {
            [across, step]
        };
        let [x, z] = [shelf.x + dx, shelf.z + dz];
        // Leave an untouched rim. A neighbor's later generation cannot
        // drain this pool, irrespective of the loading order.
        if ![x, z]
            .into_iter()
            .all(|c| (1..WIDTH as i32 - 1).contains(&c))
        {
            return None;
        }
        let [wx, wz] = [self.origin[0] + i64::from(x), self.origin[1] + i64::from(z)];
        if wx.abs().max(wz.abs()) <= self.reserve {
            return None;
        }
        let [x, z] = [x as usize, z as usize];
        let get = |h| self.col.get_signed(x, h, z);
        let top = (level - 1..=level + 1).rev().find(|&h| {
            matches!(get(h), PackedIce | Calcite) && get(h + 1) == Air && get(h + 2) == Air
        })?;
        // A common waterline follows the origin. Ends and flanks get
        // shallower as the crack pinches out, sometimes above the water.
        let lower = self.bottom + (step.abs() + 1) / 2 + 2 * edge;
        if lower >= top
            || top <= self.water
            || lower <= -54
            || watershed(self.seed, wx, wz).at(top) != Habitat::IceCaves
        {
            return None;
        }
        if !(lower..=top).all(|y| matches!(get(y), PackedIce | Calcite | Stone | Deepslate | Tuff))
            || !get(lower - 1).is_solid()
        {
            return None;
        }
        for h in lower..=self.water {
            if ![(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
                .into_iter()
                .all(|(i, k)| self.col.get_signed(i, h, k).is_solid())
            {
                return None;
            }
        }
        Some(Cut { x, z, top, lower })
    }

    fn trace(&self) -> Vec<Cut> {
        let bits = self.shelf.bits;
        let mut cuts = Vec::with_capacity(60);
        let first = if bits & 256 == 0 { 1 } else { -1 };
        for sign in [-1, 1] {
            let mut level = self.shelf.y;
            let mut center = 0;
            for d in (if sign < 0 { 0 } else { 1 })..=7 {
                let step = sign * d;
                let Some(c) = self.check(step, center, 0, level) else {
                    if d == 0 {
                        return cuts;
                    }
                    break;
                };
                level = c.top;
                cuts.push(c);
                let width = 4 - d / 2;
                let turn = match (bits >> (12 + 2 * (7 + step))) & 3 {
                    0 => -1,
                    1 => 1,
                    _ => 0,
                };
                let mut next = center;
                for side in [first, -first] {
                    let reach = if side == first {
                        width / 2
                    } else {
                        (width - 1) / 2
                    };
                    for edge in 1..=reach {
                        let Some(c) = self.check(step, center + side * edge, edge, level) else {
                            break;
                        };
                        cuts.push(c);
                        // Turn only onto an existing adjacent cap. Each
                        // row must share an edge with its predecessor.
                        if d > 0 && turn == side {
                            next = center + side;
                        }
                    }
                }
                center = next;
            }
        }
        cuts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    const BASE: [i64; 2] = [8064, -8044];
    const ORIGIN: Shelf = Shelf {
        bits: 0,
        x: 8,
        y: 31,
        z: 8,
    };

    fn plate(width: usize) -> Column {
        let mut col = Column::empty_for(Generator::Watersheds);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                for y in 19..=31 {
                    let cap = x.abs_diff(8) < width && z.abs_diff(8) < width;
                    col.set_signed(x, y, z, if cap { PackedIce } else { Stone });
                }
            }
        }
        col
    }

    #[test]
    fn no_partial_carving_of_a_small_or_unsealed_basin() {
        let mut small = plate(2); // A 3 by 3 cap cannot support a crevasse.
        ORIGIN.carve(&mut small, 64, BASE, 0);
        assert_eq!(small.get_signed(8, 31, 8), PackedIce);
        for (x, y, b) in [
            (9, 27, Air),
            (8, 24, Air),
            (8, 28, DiamondOre),
            (8, 27, Water),
            (8, 32, SnowLayer),
        ] {
            let mut col = plate(10);
            col.set_signed(x, y, 8, b);
            ORIGIN.carve(&mut col, 64, BASE, 0);
            assert_eq!(col.get_signed(x, y, 8), b);
            assert_eq!(col.get_signed(8, 31, 8), PackedIce);
            assert_eq!(col.get_signed(8, 26, 8), PackedIce);
        }
    }

    #[test]
    fn drops_to_a_level_pool_but_keeps_a_sealed_wall() {
        for bits in [0, 128, 256, 384] {
            let mut col = plate(10);
            Shelf { bits, ..ORIGIN }.carve(&mut col, 64, BASE, 0);
            let mut caps = 0;
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    if col.get_signed(x, 31, z) == BrittleIce {
                        assert!([x, z].into_iter().all(|c| (1..WIDTH - 1).contains(&c)));
                        caps += 1;
                    }
                    for y in 20..31 {
                        if col.get_signed(x, y, z) == Water {
                            for (i, k, h) in [
                                (x - 1, z, y),
                                (x + 1, z, y),
                                (x, z + 1, y),
                                (x, z - 1, y),
                                (x, z, y - 1),
                            ] {
                                assert!(matches!(col.get_signed(i, h, k), PackedIce | Water));
                            }
                        }
                    }
                }
            }
            assert!(caps >= 10);
            assert_eq!(col.get_signed(8, 31, 8), BrittleIce);
            assert_eq!(col.get_signed(8, 30, 8), Air);
            assert_eq!(col.get_signed(8, 25, 8), Water);
        }
    }
}
