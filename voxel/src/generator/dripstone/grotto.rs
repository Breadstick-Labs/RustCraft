//! Decorate exposed cave floors and ceilings after landmark reservations.
//! Keep ore and existing water intact. Seal new pools under brittle ice.
mod basin;
mod crevasse;
use crate::climate::{Habitat, cave_patch, hash, watershed};
use crate::{Block, Block::*, Column, WIDTH};

pub(super) fn place(seed: u64, col: &mut Column, [x0, z0]: [i64; 2], reserve: i64) {
    let mut sites = Vec::new();
    let mut sulfur = basin::Shelf::default();
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            if wx.abs().max(wz.abs()) <= reserve {
                continue;
            }
            let region = watershed(seed, wx, wz);
            let mut layers = region.cave_layers();
            for range in &mut layers {
                range.start = range.start.max(-53);
            }
            if layers.iter().all(|band| band.is_empty()) {
                continue;
            }
            let patch = cave_patch(seed, wx, wz);
            let mut key = |y| region.at(y);
            for y in layers.into_iter().flatten() {
                let cell = col.get_signed(x, y, z);
                if !matches!(cell, Air | Water) {
                    continue;
                }
                let above = col.get_signed(x, y + 1, z);
                let below = col.get_signed(x, y - 1, z);
                let draw = hash(seed ^ 0x53fe, wx, y.into(), wz);
                if (matches!(below, Sulfur | Cinnabar) || matches!(above, Sulfur | Cinnabar))
                    && key(y) == Habitat::SulfurCaves
                {
                    sulfur.sample([x, z], y, draw, cell, [below, above], patch);
                    continue;
                }
                if cell == Water {
                    // Leave the water clear above the clay for axolotls.
                    if patch > -280
                        && matches!(below, Deepslate | Stone | MossBlock)
                        && matches!(above, Water | Air)
                        && key(y) == Habitat::LushCaves
                        && key(y - 1) == Habitat::LushCaves
                    {
                        col.set_signed(x, y - 1, z, Clay);
                    } else if let Some(step) = submerged(below, above)
                        && let Some(length) = limestone(patch, y, draw)
                        && key(y) == Habitat::DripstoneCaves
                        && key(y - step) == Habitat::DripstoneCaves
                    {
                        mineral(
                            col,
                            [x, z],
                            y,
                            step,
                            Habitat::DripstoneCaves,
                            (WetPointedDripstone, length),
                            &mut key,
                        );
                    }
                    continue;
                }
                if y > -40
                    && matches!(below, PackedIce | Calcite)
                    && key(y - 1) == Habitat::IceCaves
                {
                    crevasse::Shelf::sample(&mut sites, seed, [wx, wz], y - 1);
                }
                if above == MossBlock
                    && patch > -190
                    && draw.is_multiple_of(4)
                    && key(y) == Habitat::LushCaves
                {
                    hanging(col, [x, z], y, draw, &mut key);
                } else if below == Sculk
                    && draw.is_multiple_of(36)
                    && col.get_signed(x, y + 1, z) == Air
                    && key(y) == Habitat::DeepDark
                {
                    let growth = match (draw >> 12) % 12 {
                        0 => SculkShrieker,
                        1..=3 => SculkCatalyst,
                        _ => SculkSensor,
                    };
                    col.set_signed(x, y, z, growth);
                } else if matches!(below, Stone | Deepslate)
                    && patch > 280
                    && draw.is_multiple_of(8)
                    && key(y) == Habitat::DeepDark
                {
                    col.set_signed(x, y, z, SculkVein);
                } else if (below == DripstoneBlock || above == DripstoneBlock)
                    && let Some(length) = limestone(patch, y, draw)
                    && key(y) == Habitat::DripstoneCaves
                {
                    let step = if above == DripstoneBlock { -1 } else { 1 };
                    mineral(
                        col,
                        [x, z],
                        y,
                        step,
                        Habitat::DripstoneCaves,
                        (PointedDripstone, length),
                        &mut key,
                    );
                } else if below == PackedIce
                    && patch > 70
                    && draw.is_multiple_of(3)
                    && key(y) == Habitat::IceCaves
                {
                    let h = Habitat::IceCaves;
                    mineral(col, [x, z], y, 1, h, mineral_draw(h, 1, draw), &mut key);
                } else if above == PackedIce
                    && patch >= 120
                    && draw.is_multiple_of(3)
                    && key(y) == Habitat::IceCaves
                {
                    let h = Habitat::IceCaves;
                    mineral(col, [x, z], y, -1, h, mineral_draw(h, -1, draw), &mut key);
                }
            }
        }
    }
    sulfur.place(col, seed, [x0, z0], reserve);
    crevasse::Shelf::place(&mut sites, col, seed, [x0, z0], reserve);
}

// The patch follows the rock across chunk boundaries. Leave gaps even
// at the core, taper towards the edges, and soften growth in deep caves
// where several stacked floors otherwise concentrate most of the tips.
fn limestone(patch: i32, y: i32, draw: u64) -> Option<usize> {
    let grade = patch + (y * 3).clamp(-120, 180) + (draw >> 55) as i32 - 256;
    if grade < 400 || draw.is_multiple_of(5) {
        return None;
    }
    let limit = if (draw >> 3).is_multiple_of(3) {
        1
    } else {
        (3 + (grade - 400) / 140).min(6)
    };
    Some(1 + ((draw >> 8) % limit as u64) as usize)
}

// A flooded root can coat stone, but never an ore seam, cave boundary
// or an isolated water source. Grow away from the solid face.
fn submerged(below: Block, above: Block) -> Option<i32> {
    match (below, above) {
        (Stone | Deepslate | DripstoneBlock, Water) => Some(1),
        (Water, Stone | Deepslate | DripstoneBlock) => Some(-1),
        _ => None,
    }
}

fn mineral_draw(habitat: Habitat, step: i32, bits: u64) -> (Block, usize) {
    let ice = habitat == Habitat::IceCaves;
    // Natural icicles only hang. A floor can carry a dry upright
    // crystal or a thin snow layer, both on intact packed ice.
    if ice && step > 0 {
        return (
            if (bits >> 9).is_multiple_of(7) {
                IceCrystal
            } else {
                SnowLayer
            },
            1,
        );
    }
    if ice {
        (Icicle, 1 + ((bits >> 23) % 5) as usize)
    } else {
        // A patch is mostly short points with occasional taller columns.
        let n = (bits >> 23) % 16;
        (
            SulfurSpike,
            match n {
                0..=3 => 1 + n as usize,
                4..=5 => 2,
                _ => 1,
            },
        )
    }
}

fn mineral(
    col: &mut Column,
    [x, z]: [usize; 2],
    y: i32,
    step: i32,
    habitat: Habitat,
    (material, length): (Block, usize),
    key: &mut impl FnMut(i32) -> Habitat,
) {
    // An opposing tip sees the first one. Leave room for a player even if
    // the roof and floor both win a draw in this column.
    let wet = material.is_waterlogged();
    let medium = if wet { Water } else { Air };
    let gap = (0..9)
        .take_while(|i| col.get_signed(x, y + step * i, z) == medium)
        .count();
    let room = gap.saturating_sub(2);
    if room == 0 {
        return;
    }
    if matches!(material, IceCrystal | SnowLayer) {
        col.set_signed(x, y, z, material);
        return;
    }
    let len = (0..room.min(length))
        .take_while(|&i| key(y + step * i as i32) == habitat)
        .count();
    if len > 0 {
        if habitat == Habitat::SulfurCaves {
            col.set_signed(x, y - step, z, Sulfur);
        } else if wet {
            col.set_signed(x, y - step, z, DripstoneBlock);
        }
    }
    super::spike(col, [x, z], y - step, step, len as i32, material);
}

fn hanging(
    col: &mut Column,
    [x, z]: [usize; 2],
    y: i32,
    bits: u64,
    key: &mut impl FnMut(i32) -> Habitat,
) {
    let gap = (0..7)
        .take_while(|i| col.get_signed(x, y - i, z) == Air)
        .count();
    let len = (0..gap.saturating_sub(2).min(1 + ((bits >> 12) % 5) as usize))
        .take_while(|&i| key(y - i as i32) == Habitat::LushCaves)
        .count();
    if len == 0 {
        return;
    }
    if (bits >> 9).is_multiple_of(9) {
        col.set_signed(x, y, z, SporeBlossom);
        return;
    }
    for i in 0..len {
        let age = (i + 1 == len).then_some(((bits >> 31) % 26) as u8);
        let fruit = (bits >> (3 * i + 16)) & 3 == 0;
        col.set_signed(x, y - i as i32, z, Block::cave_vine(age, fruit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_opposing_growths_leave_headroom_and_stop_at_the_overlay() {
        for (habitat, base, spike) in [
            (Habitat::IceCaves, PackedIce, Icicle),
            (Habitat::DripstoneCaves, DripstoneBlock, PointedDripstone),
            (Habitat::SulfurCaves, Cinnabar, SulfurSpike),
        ] {
            let mut c = Column::empty_for(crate::Generator::Watersheds);
            for y in [-21, -13] {
                c.set_signed(15, y, 0, base);
            }
            let mut key = |y| if y == -18 { Habitat::DeepDark } else { habitat };
            let growth = if habitat == Habitat::DripstoneCaves {
                (spike, 4)
            } else {
                mineral_draw(habitat, -1, (3 << 23) | 2)
            };
            assert_eq!(growth, (spike, 4));
            mineral(&mut c, [15, 0], -20, 1, habitat, growth, &mut key);
            mineral(&mut c, [15, 0], -14, -1, habitat, growth, &mut key);
            for (y, shape) in [(-20, 2), (-19, 0), (-16, 0), (-15, 2), (-14, 4)] {
                assert_eq!(
                    c.get_signed(15, y, 0),
                    spike.spike_pose(y > -18, shape, false)
                );
            }
            for y in [-18, -17] {
                assert_eq!(c.get_signed(15, y, 0), Air);
            }
            c.set_signed(15, -17, 0, Water);
            mineral(&mut c, [15, 0], -18, 1, habitat, growth, &mut key);
            assert_eq!(c.get_signed(15, -18, 0), Air);
            assert_eq!(c.get_signed(15, -17, 0), Water);
        }
    }

    #[test]
    fn flooded_growth_respects_source_water_ore_and_clearance() {
        for root in [
            CopperOre,
            DeepslateCopperOre,
            MossBlock,
            Lava,
            FlowingWater,
            Clay,
            Air,
        ] {
            assert_eq!(submerged(root, Water), None);
            assert_eq!(submerged(Water, root), None);
        }
        for step in [-1, 1] {
            let (below, above) = if step == 1 {
                (Stone, Water)
            } else {
                (Water, Stone)
            };
            assert_eq!(submerged(below, above), Some(step));
            let mut c = Column::empty_for(crate::Generator::Watersheds);
            let key = Habitat::DripstoneCaves;
            c.set_signed(3, 0, 9, Stone);
            for depth in 1..=4 {
                c.set_signed(3, depth * step, 9, Water);
            }
            c.set_signed(3, 5 * step, 9, Deepslate);
            mineral(
                &mut c,
                [3, 9],
                step,
                step,
                key,
                (WetPointedDripstone, 6),
                &mut |_| key,
            );
            assert_eq!(c.get_signed(3, 0, 9), DripstoneBlock);
            for (y, thickness) in [(1, 2), (2, 0)] {
                let piece = c.get_signed(3, step * y, 9);
                assert_eq!(piece, Block::dripstone(step < 0, thickness, true));
                assert_eq!(piece.water_material(), Water);
            }
            mineral(
                &mut c,
                [3, 9],
                step * 4,
                -step,
                key,
                (WetPointedDripstone, 6),
                &mut |_| key,
            );
            assert_eq!(c.get_signed(3, 5 * step, 9), Deepslate);
            for y in 3..=4 {
                assert_eq!(c.get_signed(3, y * step, 9), Water);
            }
        }
    }

    #[test]
    fn submerged_tip_at_a_signed_seam_survives_a_neighbor_edit() {
        use crate::{Generator, World};
        let (x, y, z) = (-7846, -1, -8064);
        let mut w = World::with_generator(64, Generator::WatershedsWilderness);
        for (dy, expected) in [
            (-2, DripstoneBlock),
            (-1, WetPointedDripstoneFrustum),
            (0, WetPointedDripstone),
            (1, Water),
            (2, Water),
        ] {
            assert_eq!(w.get(x, y + dy, z), expected);
        }
        assert_eq!(w.habitat(x, y, z), Habitat::DripstoneCaves);
        assert!(w.set(x, y, z - 1, Glass));
        let mut buf = vec![];
        w.snapshot().write_to(&mut buf).unwrap();
        let mut saved = World::from_bytes(&buf).unwrap();
        assert_eq!(saved.get(x, y, z - 1), Glass);
        assert_eq!(saved.get(x, y, z), WetPointedDripstone);
        assert_eq!(saved.get(x, y - 1, z), WetPointedDripstoneFrustum);
    }

    #[test]
    fn hanging_cluster_crosses_a_high_seam_and_survives_an_edit() {
        use crate::{Generator, World};
        let (x, y, z) = (-7984, 44, -8219);
        let mut world = World::with_generator(64, Generator::WatershedsWilderness);
        for wx in [x, x - 1] {
            assert_eq!(world.get(wx, y, z), HangingPointedDripstone);
            for h in [y - 1, y - 2] {
                assert_eq!(world.get(wx, h, z), Air);
            }
            assert_eq!(world.habitat(wx, y, z), Habitat::DripstoneCaves);
        }
        assert_eq!(world.get(x - 1, y + 1, z), Block::dripstone(true, 2, false));
        assert_eq!(world.get(x - 1, y + 2, z), DripstoneBlock);
        assert!(world.set(x, y, z, Air));
        let mut bytes = vec![];
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.get(x - 1, y, z), HangingPointedDripstone);
        assert_eq!(restored.get(x, y, z), Air);
    }
}
