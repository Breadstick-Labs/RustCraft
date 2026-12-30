//! Monument spawn lists apply across the structure, including open water
//! between the piers. Recheck every candidate on a group's horizontal walk.
use super::*;
use rustcraft_voxel::{lighting, shape, structures};

pub(super) fn overrides(w: &World, site: Cell, category: Category) -> bool {
    matches!(
        category,
        Category::Monster | Category::Underground | Category::Axolotl
    ) && structures::in_ocean_monument(w.generator(), w.seed(), site)
}

pub(super) fn water(w: &World, p: Cell, draw: u64) -> bool {
    guardian_water(w, p, draw) && overrides(w, p, Category::Monster)
}

/// Cages use the same water and exposure checks outside monuments.
pub(in crate::life::wildlife) fn guardian_water(w: &World, [x, y, z]: Cell, draw: u64) -> bool {
    let Some(column) = w.loaded(ChunkPos::at(x, z)) else {
        return false;
    };
    let at = |h| column.get_signed(x.rem_euclid(16) as usize, h, z.rem_euclid(16) as usize);
    if !at(y).water_material().is_water()
        || !at(y - 1).water_material().is_water()
        || shape::conducts_redstone(at(y + 1))
    {
        return false;
    }
    // A clear line to the sky through the ocean reduces the chance to
    // one in twenty even at night. Lamps do not affect this check.
    const SEA_LEVEL: i32 = 63;
    let top = column.min_y() + column.occupied_height() as i32;
    draw.is_multiple_of(20)
        || (y + 1..top).any(|h| {
            let b = at(h);
            // Check full skylight at sea level. Below it the scan uses
            // material attenuation and ignores liquid cells.
            match h {
                ..SEA_LEVEL => lighting::opacity(b) > 0 && !b.is_fluid(),
                SEA_LEVEL => !lighting::receives_sky(b),
                _ => !lighting::passes_sky(b),
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Creature::Guardian;
    use rustcraft_voxel::Generator::{Trials, WatershedsWilderness};

    const SEED: u64 = 3_905_553;

    fn flooded() -> (World, Cell) {
        let mut w = World::with_generator(SEED, Trials);
        let [x, y, z] = structures::monument_residents(Trials, SEED, [712, -2360])[2];
        for h in y - 1..=70 {
            w.set(x, h, z, if h <= 62 { Block::Water } else { Block::Air });
        }
        (w, [x, y, z])
    }

    #[test]
    fn monument_guardians_check_two_water_cells_ceiling_and_open_sky() {
        let (mut w, p @ [x, y, z]) = flooded();
        let mut l = Life::default();
        let count = |l: &Life, w: &mut World| {
            (0..20)
                .filter(|&r| l.natural_position(Guardian, w, p, r).is_some())
                .count()
        };
        // First check the open top face exactly at sea level.
        for (surface, n) in [(Block::BrickSlab, 1), (Block::UpperBrickSlab, 20)] {
            w.set(x, 63, z, surface);
            assert_eq!(count(&l, &mut w), n, "{surface:?}");
        }
        w.set(x, 63, z, Block::Air);
        for (roof, n) in [
            (Block::Air, 1),
            (Block::Glass, 1),
            (Block::PistonHeadSouth, 1),
            (Block::PistonHeadDown, 20),
            (Block::Farmland, 20),
            (Block::Leaves, 20),
            (Block::Stone, 20),
        ] {
            w.set(x, 68, z, roof);
            for t in [6000, 18000] {
                l.set_world_time(t);
                assert_eq!(count(&l, &mut w), n, "{roof:?} t={t}");
            }
        }
        for (ceiling, n) in [
            (Block::Stone, 0),
            (Block::Air, 20),
            (Block::Glass, 20),
            (Block::SmoothStoneSlab, 20),
            (Block::SeaLantern, 20),
        ] {
            w.set(x, y + 1, z, ceiling);
            assert_eq!(count(&l, &mut w), n, "ceiling {ceiling:?}");
        }
        for h in [y - 1, y] {
            w.set(x, h, z, Block::Air);
            assert_eq!(count(&l, &mut w), 0);
            w.set(x, h, z, Block::FlowingWater);
            assert_eq!(count(&l, &mut w), 20);
            w.set(x, h, z, Block::Seagrass);
            assert_eq!(count(&l, &mut w), 20);
            w.set(x, h, z, Block::Water);
        }
        l.rules.spawn_monsters = false;
        assert_eq!(count(&l, &mut w), 0);
        l.rules.spawn_monsters = true;
        l.rules.difficulty = Difficulty::Peaceful;
        assert_eq!(count(&l, &mut w), 0);
        assert_eq!(w.loaded_count(), 1);
        let mut cold = World::with_generator(SEED, Trials);
        assert_eq!(count(&Life::default(), &mut cold), 0);
        assert_eq!(cold.loaded_count(), 0);
    }

    #[test]
    fn monument_entries_stop_at_the_boundary_above_the_caves() {
        let (mut w, [x, y, z]) = flooded();
        let inside = [x + 14, y, z];
        let outside = [x + 15, y, z];
        let below = [x, y - 13, z];
        let here = |p| Pack::choose(&w, p, Category::Monster, 0).map(|s| s.group.kind);
        for category in [Category::Monster, Category::Underground, Category::Axolotl] {
            assert!(overrides(&w, inside, category));
            assert!(!overrides(&w, outside, category));
            assert!(!overrides(&w, below, category));
        }
        for category in [
            Category::Animal,
            Category::Squid,
            Category::Fish,
            Category::Ambient,
        ] {
            assert!(!overrides(&w, inside, category));
        }
        assert_eq!(here(inside), Some(Guardian));
        assert_ne!(here(outside), Some(Guardian));
        assert_ne!(here(below), Some(Guardian));
        assert!(underground_count(&w, inside, 0).is_none());
        assert!(underground_count(&w, outside, 0).is_some());
        assert!(underground_count(&w, below, 0).is_some());
        assert!(Pack::choose(&w, inside, Category::Axolotl, 0).is_none());
        for p @ [a, b, c] in [inside, outside, below] {
            for h in b - 1..=b + 1 {
                w.set(a, h, c, Block::Water);
            }
            assert_eq!(water(&w, p, 0), p == inside);
        }
        let other = World::with_generator(SEED, WatershedsWilderness);
        assert!(!overrides(&other, inside, Category::Monster));
    }

    #[test]
    fn monument_guardian_group_respects_each_site_and_the_monster_quota() {
        let (mut w, [x, y, z]) = flooded();
        let p = [x + 14, y, z];
        for a in x + 13..=x + 15 {
            for h in y - 1..=y + 1 {
                w.set(a, h, z, Block::Water);
            }
            w.set(a, y + 2, z, Block::Stone);
        }
        let players = [[x as f32 + 54.5, y as f32, z as f32 + 0.5]];
        let area = Area::new(&w, &players);
        let place = |l: &mut Life, w: &mut World, roll| {
            let pack = Pack::choose(w, p, Category::Monster, roll).unwrap();
            assert_eq!(pack.group.count(mix(roll)), 2);
            pack.place(l, w, &area)
        };
        let before = w.loaded_count();
        assert!(!place(&mut Life::default(), &mut w, 0));
        assert_eq!(w.loaded_count(), before);
        for dx in -1..=1 {
            for dz in -1..=1 {
                w.column(ChunkPos::at(p[0] + dx * 16, z + dz * 16));
            }
        }
        let before = w.loaded_count();
        // The second attempt steps inward on 0, out of the box on 32.
        for (roll, xs) in [(0, vec![14, 13]), (32, vec![14])] {
            let mut l = Life::default();
            assert!(place(&mut l, &mut w, roll));
            assert_eq!(
                l.entities
                    .iter()
                    .map(|e| {
                        assert!(matches!(e.body, Body::Creature(Guardian)));
                        assert!(!l.sentries.residents.contains(&e.id));
                        cell(e.at)[0] - x
                    })
                    .collect::<Vec<_>>(),
                xs
            );
        }
        let mut l = Life::default();
        for _ in 0..70 {
            l.entity(
                [x as f32 + 10.5, y as f32, z as f32 + 0.5],
                Body::Creature(Guardian),
                30,
            );
        }
        assert!(!place(&mut l, &mut w, 32));
        l.entities.pop();
        assert!(place(&mut l, &mut w, 32));
        assert_eq!(l.entities.len(), 70);
        assert_eq!(w.loaded_count(), before);
    }

    #[test]
    fn monument_overrides_the_lush_cave_only_inside_its_box() {
        use rustcraft_voxel::climate::Habitat::LushCaves;

        let mut w = World::with_generator(SEED, Trials);
        // An existing cave straddles the east edge of the lowest layer.
        let x = -29481;
        let z = 6234;
        for dx in -1..=1 {
            for dz in -1..=1 {
                w.column(ChunkPos::at(x + dx * 16, z + dz * 16));
            }
        }
        let before = w.loaded_count();
        for (y, count) in [(44, 1), (43, 2)] {
            for a in [x - 1, x] {
                assert_eq!(w.habitat(a, y, z), LushCaves);
                w.set(a, y - 1, z, Block::Clay);
                w.set(a, y, z, Block::Water);
                w.set(a, y + 1, z, Block::Air);
            }
            let outside = [x, y, z];
            let inside = [x - 1, y, z];
            assert!(underground_count(&w, outside, 0).is_some());
            assert_eq!(underground_count(&w, inside, 0).is_some(), y == 43);
            assert_eq!(
                Pack::choose(&w, inside, Category::Axolotl, 0).is_some(),
                y == 43
            );
            let mut l = Life::default();
            let pack = Pack::choose(&w, outside, Category::Axolotl, 0).unwrap();
            let players = [[x as f32 + 35., y as f32, z as f32]];
            let area = Area::new(&w, &players);
            // Roll 0 steps west onto the second clay block.
            assert!(pack.place(&mut l, &mut w, &area));
            assert_eq!(l.entities.len(), count);
            for (i, e) in l.entities.iter().enumerate() {
                assert!(matches!(e.body, Body::Creature(Creature::Axolotl)));
                assert_eq!(cell(e.at), [x - i as i32, y, z]);
            }
        }
        assert_eq!(w.loaded_count(), before);
    }
}
