// Grow from both sides of a sealed air column. Search the whole
// footprint in world space so either side of a seam can run first.
use super::{Block, Block::*, Column, hash};

pub(super) const EDGE: i32 = -36;

pub(super) fn place(
    seed: u64,
    col: &mut Column,
    [x, z]: [usize; 2],
    origin: [i64; 2],
    band: std::ops::Range<i32>,
    patch: i32,
    material: Block,
) {
    // An ice pillar can build from the underlying calcite or rock
    // of an ice cave. A dripstone pair needs a coated surface at both ends.
    let anchor = |b: Block| {
        b == material || material == PackedIce && matches!(b, Calcite | Stone | Deepslate)
    };
    let mut y = band.start.max(-53);
    while y + 9 < band.end {
        if !anchor(col.get_signed(x, y, z)) || col.get_signed(x, y + 1, z) != Air {
            y += 1;
            continue;
        }
        let floor = y;
        y += 1;
        while y < band.end && col.get_signed(x, y, z) == Air {
            y += 1;
        }
        let gap = y - floor - 1;
        if gap < 9 || y >= band.end || !anchor(col.get_signed(x, y, z)) {
            continue;
        }
        let [lower, upper] = paired(seed, origin, gap, patch);
        for h in 1..=lower {
            col.set_signed(x, floor + h, z, material);
        }
        for h in 1..=upper {
            col.set_signed(x, y - h, z, material);
        }
    }
}

fn paired(seed: u64, [x, z]: [i64; 2], gap: i32, patch: i32) -> [i32; 2] {
    // Jitter the centers within a coarse grid, with the hanging point
    // displaced by at most one block from the rising one.
    const PITCH: i64 = 12;
    let mut down = 0;
    let mut up = 0;
    let radius = (gap / 3).min(12);
    let reach = i64::from(radius + 1);
    for gz in (z - reach).div_euclid(PITCH)..=(z + reach).div_euclid(PITCH) {
        for gx in (x - reach).div_euclid(PITCH)..=(x + reach).div_euclid(PITCH) {
            let bits = hash(seed ^ 0xa91c, gx, 0, gz);
            let dx = x - (gx * PITCH + (bits % PITCH as u64) as i64);
            let dz = z - (gz * PITCH + ((bits >> 16) % PITCH as u64) as i64);
            let r = radius.min(5 + ((bits >> 32) % 8) as i32);
            // Use quarter-cell distances. A broad shallow skirt tapers
            // to a steeper point towards the center of the deposit.
            let length = |dx: i64, dz: i64, a: u64| {
                let distance = ((dx * dx + dz * dz) * 16).isqrt() as i32;
                let depth = (4 * r - distance).max(0);
                (depth * depth * (8 + (a % 47) as i32) + 128 * r - 1) / (128 * r)
            };
            let drift = |a: u64| (a % 3) as i64 - 1;
            up = up.max(length(dx, dz, bits >> 36));
            down = down.max(length(
                dx + drift(bits >> 42),
                dz + drift(bits >> 47),
                bits >> 50,
            ));
        }
    }
    // Thin out at the edge of a damp patch. Retain a walkable gap
    // even when several cones coincide. Pointed growth runs later.
    let limit = 1 + (patch - EDGE) / 18;
    up = up.min(limit);
    down = down.min(limit);
    let budget = gap - 4;
    if up + down > budget {
        up = up * budget / (up + down);
        down = budget - up;
    }
    [up, down]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Generator, World};

    #[test]
    fn every_pair_has_room_for_passage_and_growth() {
        let mut tall = false;
        for gap in [9, 10, 16, 31, 56, 128] {
            for x in -37..37 {
                for z in -16..16 {
                    let [up, down] = paired(64, [x, z], gap, 900);
                    assert!(up >= 0 && down >= 0 && gap - up - down >= 4);
                    tall |= up.max(down) >= 20;
                    let rim = paired(64, [x, z], gap, EDGE);
                    assert!(rim.iter().all(|&n| n <= 1));
                }
            }
        }
        assert!(tall);
    }

    #[test]
    fn requires_two_natural_anchors_and_an_uninterrupted_cave() {
        let origin = (-16..=16)
            .map(|x| [x, 1])
            .find(|&p| paired(64, p, 24, 900).into_iter().min().unwrap() >= 4)
            .unwrap();
        for (roof, obstacle, cap) in [
            (25, Water, 28),
            (25, GoldOre, 28),
            (25, Air, 25),
            (9, Air, 28),
        ] {
            let mut c = Column::empty_for(Generator::Watersheds);
            c.set_signed(0, 0, 0, DripstoneBlock);
            c.set_signed(0, roof, 0, DripstoneBlock);
            c.set_signed(0, 5, 0, obstacle);
            place(64, &mut c, [0, 0], origin, 0..cap, 900, DripstoneBlock);
            for y in 1..roof {
                assert_eq!(c.get_signed(0, y, 0), if y == 5 { obstacle } else { Air });
            }
        }
        let mut c = Column::empty_for(Generator::Watersheds);
        c.set_signed(0, 0, 0, DripstoneBlock);
        c.set_signed(0, 25, 0, DripstoneBlock);
        place(64, &mut c, [0, 0], origin, 0..26, 900, DripstoneBlock);
        for y in [1, 4, 21, 24] {
            assert_eq!(c.get_signed(0, y, 0), DripstoneBlock);
        }
    }

    #[test]
    fn wide_deep_formation_crosses_a_seam_with_air_above_the_tip() {
        let (x, z) = (-6672, -7986);
        for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
            let mut w = World::with_generator(64, g);
            for a in [x, x - 1, x] {
                for y in -38..=-24 {
                    assert_eq!(w.get(a, y, z), DripstoneBlock);
                    assert_eq!(w.habitat(a, y, z), crate::climate::Habitat::DripstoneCaves);
                }
            }
            assert_eq!(w.get(x, -21, z), PointedDripstone);
            assert_eq!(w.get(x, -20, z), Air);
            assert_eq!(w.get(x, -19, z), Air);
            assert!(w.set(x, -28, z, Air));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(x - 1, -28, z), DripstoneBlock);
            assert_eq!(restored.get(x, -28, z), Air);
        }
    }
}
