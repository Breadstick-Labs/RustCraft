//! Warm-ocean colonies are planned in world coordinates. Each corner of a
//! crossing colony is deterministic, with only this column's cells written.
use super::{Biome, Block, Column, Generator, SEA_LEVEL, WIDTH, field, hash};
use crate::climate::Surface;

const SIDES: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];
// Arms reach two cells past the trunk. Wall fans reach one farther.
// A jittered center still leaves both adjoining crowns their full spread.
const REACH: i64 = 3;
const SPACING: i64 = 2 * REACH + 5;
const SALT: u64 = 0x004f_6365_616e;

struct Bed<'a> {
    generator: Generator,
    seed: u64,
    corner: [i64; 2],
    samples: &'a [[Surface; WIDTH]; WIDTH],
}

impl Bed<'_> {
    fn local(&self, x: i64, z: i64) -> Option<[usize; 2]> {
        let u = (x - self.corner[0]) as usize;
        let v = (z - self.corner[1]) as usize;
        (u < WIDTH && v < WIDTH).then_some([u, v])
    }
    fn sample(&self, x: i64, z: i64) -> Surface {
        if let Some([u, v]) = self.local(x, z) {
            self.samples[v][u]
        } else {
            self.generator.base_surface(self.seed, x, z)
        }
    }
    fn colony(&self, column: &mut Column, x: i64, z: i64, bits: u64) {
        let at = self.sample(x, z);
        if at.biome != Biome::WarmOcean
            || at.height > SEA_LEVEL - 6
            || field(self.seed ^ SALT, x, z, 58) < -110
        {
            return;
        }
        // Keep anchors off openings in the seafloor. Even the neighboring
        // column can check this without constructing terrain recursively.
        // Watersheds already keep a continuous cap under the seabed.
        if !self.generator.has_watersheds() {
            let tunnel = field(self.seed ^ 110, x, z, 39).abs();
            if (tunnel < 145
                && (at.height - (19 + field(self.seed ^ 113, x, z, 71) / 49)).abs() < 4)
                || (tunnel > 665
                    && (at.height - (43 + field(self.seed ^ 114, x, z, 52) / 73)).abs() < 4)
            {
                return;
            }
        }
        let height = at.height + 1;
        // Largest shape is a mushroom with three central and twenty rim cells.
        let mut shape = Vec::with_capacity(23);
        plan(bits, |dx, h, dz| {
            shape.push((x + i64::from(dx), height + h, z + i64::from(dz)))
        });
        // Reject a cut-off colony at a coast or a steep step. The plants
        // need a submerged backing face, including at a chunk border.
        for &(wx, y, wz) in &shape {
            let s = self.sample(wx, wz);
            if s.biome != Biome::WarmOcean || s.height >= y {
                return;
            }
        }
        let variant = (bits >> 32) % 5;
        let cube = Block::from_item(216, variant).unwrap();
        let fan = Block::from_item(217, variant).unwrap();
        let plant = Block::from_item(215, variant).unwrap();
        for &(wx, y, wz) in &shape {
            if let Some([u, v]) = self.local(wx, wz)
                && column.get(u, y as usize, v) == Block::Water
            {
                column.set(u, y as usize, v, cube);
            }
        }
        let mut decorate = |x: i64, y: i32, z: i64, b: Block| {
            if let Some([u, v]) = self.local(x, z)
                && self.samples[v][u].biome == Biome::WarmOcean
                && column.get(u, y as usize, v) == Block::Water
            {
                column.set(u, y as usize, v, b.with_waterlogged(true));
            }
        };
        for (wx, y, wz) in shape {
            let choice = hash(self.seed ^ 0x51c3, wx, i64::from(y), wz);
            match choice % 5 {
                0 => decorate(wx, y + 1, wz, plant),
                1 => decorate(wx, y + 1, wz, fan),
                _ => (),
            }
            for (i, [dx, dz]) in SIDES.into_iter().enumerate() {
                if (choice >> (4 + 4 * i)) & 15 < 3 {
                    decorate(
                        wx + i64::from(dx),
                        y,
                        wz + i64::from(dz),
                        fan.attached([-dx, 0, -dz]).unwrap(),
                    );
                }
            }
        }
    }
}

pub(super) fn place(
    generator: Generator,
    seed: u64,
    column: &mut Column,
    [x0, z0]: [i64; 2],
    samples: &[[Surface; WIDTH]; WIDTH],
) {
    if !samples
        .iter()
        .flatten()
        .any(|s| s.biome == Biome::WarmOcean)
    {
        return;
    }
    let bed = Bed {
        generator,
        seed,
        corner: [x0, z0],
        samples,
    };
    let tiles =
        |start: i64| start.div_euclid(SPACING)..=(start + WIDTH as i64 - 1).div_euclid(SPACING);
    for tz in tiles(z0) {
        for tx in tiles(x0) {
            let bits = hash(seed ^ SALT, tx, 0, tz);
            let x = tx * SPACING + REACH + (bits % 5) as i64;
            let z = tz * SPACING + REACH + ((bits >> 4) % 5) as i64;
            bed.colony(column, x, z, bits);
        }
    }
}

fn plan(bits: u64, mut add: impl FnMut(i32, i32, i32)) {
    let turn = (bits >> 8) as usize % 4;
    let directions = SIDES.into_iter().cycle().skip(turn);
    add(0, 0, 0);
    add(0, 1, 0);
    match (bits >> 12) % 3 {
        // Tree. Two to four forks sweep up, with uneven tips.
        0 => {
            let count = 2 + ((bits >> 16) % 3) as usize;
            for (i, [x, z]) in directions.take(count).enumerate() {
                add(x, 1, z);
                add(x, 2, z);
                if (bits >> (20 + i)) & 1 != 0 {
                    add(x, 3, z);
                }
            }
        }
        // Claw. Two or three branches reach out before curling upward.
        1 => {
            let count = 2 + ((bits >> 16) & 1) as usize;
            for [x, z] in directions.take(count) {
                add(x, 1, z);
                add(2 * x, 1, 2 * z);
                add(2 * x, 2, 2 * z);
            }
        }
        // Mushroom. A broad cap and a lower skirt, open under the rim.
        _ => {
            add(0, 2, 0);
            for [x, z] in SIDES {
                add(x, 2, z);
                add(2 * x, 2, 2 * z);
                add(2 * x, 1, 2 * z);
                add(x - z, 2, x + z);
                add(x - z, 1, x + z);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn reef_plan_fits_its_source_tile_and_has_no_unreachable_branches() {
        for style in 0..3u64 {
            for turn in 0..4 {
                for arms in 0..3 {
                    for ends in 0..16 {
                        let bits = (style << 12) | (turn << 8) | (arms << 16) | (ends << 20);
                        let mut planned = BTreeSet::new();
                        plan(bits, |x, y, z| {
                            assert!(i64::from(x.abs()) < REACH && i64::from(z.abs()) < REACH);
                            assert!((0..=3).contains(&y));
                            assert!(planned.insert((x, y, z)));
                        });
                        let mut reached = BTreeSet::new();
                        let mut pending = vec![(0, 0, 0)];
                        while let Some(p @ (x, y, z)) = pending.pop() {
                            if !planned.contains(&p) || !reached.insert(p) {
                                continue;
                            }
                            let mut exterior = false;
                            for delta in [
                                [1, 0, 0],
                                [-1, 0, 0],
                                [0, 0, 1],
                                [0, 0, -1],
                                [0, 1, 0],
                                [0, -1, 0],
                            ] {
                                let q = (x + delta[0], y + delta[1], z + delta[2]);
                                exterior |= q.1 >= 0 && !planned.contains(&q);
                                pending.push(q);
                            }
                            assert!(exterior, "a buried cell would dry");
                        }
                        assert_eq!(planned, reached);
                    }
                }
            }
        }
    }
}
