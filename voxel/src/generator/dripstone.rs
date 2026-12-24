//! Small dry clusters in inland galleries, after reservations and lichen.
use crate::{
    Block::{self, *},
    ChunkPos, Column, Generator, WIDTH,
    climate::{field, hash},
};

const SIDE: i64 = WIDTH as i64;
mod grotto;

pub(super) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let (x0, z0) = (cx * SIDE, cz * SIDE);
    if g.has_watersheds() {
        grotto::place(seed, col, [x0, z0], g.spawn_reserve());
    }
    // Replay the same sparse centers on both sides of a seam. Only the
    // recipient's untouched rock and open space decide each vertical pair.
    for az in cz - 1..=cz + 1 {
        for ax in cx - 1..=cx + 1 {
            let bits = hash(seed ^ 0xd71b, ax, 0, az);
            if !bits.is_multiple_of(4) {
                continue;
            }
            let mx = ax * SIDE + ((bits >> 16) % 16) as i64;
            let mz = az * SIDE + ((bits >> 32) % 16) as i64;
            if !(-3..SIDE + 3).contains(&(mx - x0)) || !(-3..SIDE + 3).contains(&(mz - z0)) {
                continue;
            }
            // Approximate a dry inland cave region with the existing land
            // and rainfall fields. Probe the gallery level, never carve one.
            let rain = field(seed ^ 535, mx, mz, 181);
            if !g.has_watersheds() && field(seed ^ 271, mx, mz, 240) < 180 + rain.max(0) / 3 {
                continue;
            }
            let y = -28 + field(seed ^ 0xb210, mx, mz, 76) / 39;
            for wz in z0.max(mz - 3)..=(z0 + SIDE - 1).min(mz + 3) {
                for wx in x0.max(mx - 3)..=(x0 + SIDE - 1).min(mx + 3) {
                    let r2 = (wx - mx).pow(2) + (wz - mz).pow(2);
                    let draw = hash(seed ^ 0xd71c, wx, y.into(), wz);
                    if r2 > 9
                        || draw % 12 < r2 as u64
                        || wx.abs().max(wz.abs()) <= g.spawn_reserve()
                        || !g.has_watersheds() && crate::millwater::reshapes(wx, wz)
                        || if g.has_watersheds() {
                            crate::climate::watershed(seed, wx, wz).at(y)
                                != crate::climate::Habitat::DripstoneCaves
                        } else {
                            crate::launch_terrain::sulfur_cave(seed, wx, wz)
                        }
                    {
                        continue;
                    }
                    let x = (wx - x0) as usize;
                    let z = (wz - z0) as usize;
                    pair(col, x, y, z, 4 - r2 as i32 / 3, draw, g.has_watersheds());
                }
            }
        }
    }
}

fn pair(col: &mut Column, x: usize, y: i32, z: usize, limit: i32, draw: u64, regional: bool) {
    if col.get_signed(x, y, z) != Air {
        return;
    }
    // Stop at the first obstruction on each side. Reject the whole pair at
    // an ore face, liquid, plant, open shaft or the molten gallery floor.
    let rock = |step: i32| {
        let level = (1..=12)
            .map(|i| y + i * step)
            .find(|&i| col.get_signed(x, i, z) != Air)?;
        let base = col.get_signed(x, level, z);
        (matches!(base, Stone | Deepslate | Tuff) || regional && base == DripstoneBlock)
            .then_some(level)
    };
    let (Some(floor), Some(ceiling)) = (rock(-1), rock(1)) else {
        return;
    };
    // Leave at least one clear cell between tips, including in tight caves.
    let max_len = limit.min((ceiling - floor - 2) / 2);
    if floor <= -53 || max_len < 1 {
        return;
    }
    let rising = 1 + i32::from((draw >> 8) as u8) % max_len;
    let hanging = (rising + ((draw >> 32) % 3) as i32 - 1).clamp(1, max_len);
    for (root, step, len) in [(floor, 1, rising), (ceiling, -1, hanging)] {
        col.set_signed(x, root, z, DripstoneBlock);
        spike(col, [x, z], root, step, len, PointedDripstone);
    }
}

fn spike(col: &mut Column, [x, z]: [usize; 2], root: i32, step: i32, len: i32, material: Block) {
    for i in 1..=len {
        let thickness = match len - i {
            0 => 0,           // tip
            1 => 2,           // frustum
            _ if i == 1 => 4, // base
            _ => 3,           // middle
        };
        col.set_signed(
            x,
            root + i * step,
            z,
            material.spike_pose(step < 0, thickness, false),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    #[test]
    fn dry_runs_taper_from_both_anchors_and_stop_before_meeting() {
        for gap in [3, 5, 7, 9] {
            let mut col = Column::empty_for(Generator::Trials);
            let floor = -30;
            let ceiling = floor + gap + 1;
            col.set_signed(0, floor, 0, Deepslate);
            col.set_signed(0, ceiling, 0, Tuff);
            let len = (gap - 1) / 2;
            pair(
                &mut col,
                0,
                floor + len + 1,
                0,
                4,
                (1 << 32) | (((len - 1) as u64) << 8),
                false,
            );
            for (root, step) in [(floor, 1), (ceiling, -1)] {
                assert_eq!(col.get_signed(0, root, 0), DripstoneBlock);
                let expected: &[u8] = match len {
                    1 => &[0],
                    2 => &[2, 0],
                    3 => &[4, 2, 0],
                    _ => &[4, 3, 2, 0],
                };
                for (i, &shape) in expected.iter().enumerate() {
                    assert_eq!(
                        col.get_signed(0, root + (i as i32 + 1) * step, 0),
                        Block::dripstone(step < 0, shape, false)
                    );
                }
            }
            assert_eq!(col.get_signed(0, floor + len + 1, 0), Air);
        }
    }

    #[test]
    fn ore_molten_rock_and_existing_features_veto_both_halves() {
        for (floor, obstacle) in [
            (-53, Deepslate),
            (-30, Lava),
            (-30, Water),
            (-30, DeepslateCopperOre),
            (-30, GlowLichen4),
            (-30, MossBlock),
            (-30, Air),
        ] {
            let mut col = Column::empty_for(Generator::Trials);
            col.set_signed(0, floor, 0, obstacle);
            col.set_signed(0, floor + 10, 0, Deepslate);
            pair(&mut col, 0, floor + 5, 0, 4, 0, false);
            assert_eq!(col.get_signed(0, floor, 0), obstacle);
            assert_eq!(col.get_signed(0, floor + 10, 0), Deepslate);
            assert!((1..10).all(|i| col.get_signed(0, floor + i, 0) == Air));
        }
    }

    #[test]
    fn generated_seam_survives_reverse_load_order_and_mining() {
        // Both sides of a generated cluster, including a step in the cave floor.
        let seed = 64;
        for (x, z, left, right) in [(-256, -1008, -32, -32), (416, -527, -28, -27)] {
            let mut world = World::with_generator(seed, Generator::Trials);
            assert_eq!(world.get(x - 1, left, z), DripstoneBlock);
            assert_eq!(world.get(x, right, z), DripstoneBlock);
            let mut old = World::with_generator(seed, Generator::CopperVeins);
            for (wx, y) in [(x - 1, left), (x, right)] {
                assert!(matches!(old.get(wx, y, z), Deepslate | Tuff));
                assert_eq!(old.get(wx, y + 1, z), Air);
                assert!(matches!(
                    world.get(wx, y + 1, z).pointed_dripstone(),
                    Some((false, _))
                ));
                assert!((y + 2..y + 16).any(|i| world.get(wx, i, z) == HangingPointedDripstone));
            }
            let neighbor = world.get(x - 1, left + 1, z);
            let tip = (right + 1..=right + 4)
                .find(|&y| world.get(x, y, z) == PointedDripstone)
                .unwrap();
            assert!(world.set(x, tip, z, Air));
            let mut bytes = vec![];
            world.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(x, tip, z), Air);
            assert_eq!(restored.get(x, right, z), DripstoneBlock);
            assert_eq!(restored.get(x - 1, left + 1, z), neighbor);
        }
    }
}
