//! Trials surface patches. Sample each stem in world space, so clipping at
//! a reservation or column edge cannot change the draws on the other side.
use crate::{
    Block::{self, *},
    ChunkPos, Column, Generator, WIDTH,
    climate::{Biome, field, hash},
};
mod thickets;

fn candidate(g: Generator, seed: u64, x: i64, z: i64) -> Option<(i32, Block)> {
    // Thin the patch before resampling terrain. Even a dense stand leaves
    // room for other plants, including copies grown with bone meal.
    let draw = hash(seed ^ 0xa41d, x, 0, z);
    if !draw.is_multiple_of(5)
        || x.abs().max(z.abs()) <= g.spawn_reserve()
        || !g.has_watersheds() && crate::millwater::reshapes(x, z)
        || field(seed ^ 0xa41e, x, z, 7) < 450
    {
        return None;
    }
    let surface = g.base_surface(seed, x, z);
    let sunflower = || {
        if g.has_watersheds() {
            crate::climate::watershed(seed, x, z).habitat
                == crate::climate::Habitat::SunflowerPlains
        } else {
            field(seed ^ 0x53f1, x, z, 48) > 380
        }
    };
    let plant = match surface.biome {
        Biome::DappledForest => RedShrub,
        // The dry, sandy bluffs stand in for badlands. Tall dry grass,
        // unlike double tall grass, is a single cell.
        Biome::Desert | Biome::SandstoneBluffs => {
            if (draw >> 16).is_multiple_of(3) {
                TallDryGrass
            } else {
                ShortDryGrass
            }
        }
        // Keep sunflower meadows local to a subset of the open plains.
        Biome::Plains if sunflower() => Sunflower,
        _ => return None,
    };
    Some((surface.height + 1, plant))
}

/// Above an underground reservation, replay only the surface fruit draws.
pub(super) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column, roof: Option<i32>) {
    let x0 = i64::from(pos.x) * WIDTH as i64;
    let z0 = i64::from(pos.z) * WIDTH as i64;
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            if g.has_watersheds() {
                let wx = x0 + x as i64;
                let wz = z0 + z as i64;
                if wx.abs().max(wz.abs()) > g.spawn_reserve() {
                    thickets::plant(seed, [wx, wz], col, [x, z], g.spawn_reserve(), roof);
                }
            }
            if roof.is_some() {
                continue;
            }
            let Some((y, plant)) = candidate(g, seed, x0 + x as i64, z0 + z as i64) else {
                continue;
            };
            // Check the actual ground after ravines, trees and springs.
            let soil = col.get_signed(x, y - 1, z);
            let supported = if plant.dry_grass() {
                matches!(soil, Sand | RedSand)
            } else {
                matches!(soil, Grass | Dirt)
            };
            if !supported || col.get_signed(x, y, z) != Air {
                continue;
            }
            if plant == Sunflower {
                if !col.contains_y(y + 1) || col.get_signed(x, y + 1, z) != Air {
                    continue;
                }
                col.set_signed(x, y + 1, z, SunflowerUpper);
            }
            col.set_signed(x, y, z, plant);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{World, structures};

    // Search a real column boundary. Test the completed generator, since a
    // matching climate sample may be occupied by a tree or a landmark.
    fn samples() -> impl Iterator<Item = (u64, i32)> {
        (0..64).flat_map(|seed| (-512..512).map(move |z| (seed, z)))
    }

    #[test]
    fn trials_starters_use_their_own_biomes_and_preserve_existing_growth() {
        for (biome, plant) in [
            (Biome::DappledForest, RedShrub),
            (Biome::Desert, ShortDryGrass),
            (Biome::SandstoneBluffs, TallDryGrass),
            (Biome::Plains, Sunflower),
        ] {
            let (seed, z, y) = samples()
                .find_map(|(seed, z)| {
                    let (y, b) = candidate(Generator::Trials, seed, -64, z.into())?;
                    if b != plant
                        || Generator::Trials.base_surface(seed, -64, z.into()).biome != biome
                    {
                        return None;
                    }
                    let mut w = World::with_generator(seed, Generator::Trials);
                    (w.get(-64, y, z) == plant).then_some((seed, z, y))
                })
                .unwrap_or_else(|| panic!("missing {plant:?} in {biome:?}"));
            let pos = ChunkPos::at(-64, z);
            let local = z.rem_euclid(WIDTH as i32) as usize;
            assert!(structures::sites_in(Generator::Trials, seed, pos).is_empty());
            let mut col = Generator::Trials.column(seed, pos);
            let soil = col.get_signed(0, y - 1, local);
            match biome {
                Biome::Desert | Biome::SandstoneBluffs => assert!(matches!(soil, Sand | RedSand)),
                _ => assert_eq!(soil, Grass),
            }
            let parent = Generator::CopperVeins.column(seed, pos);
            assert_eq!(parent.get_signed(0, y - 1, local), soil);
            assert_eq!(parent.get_signed(0, y, local), Air);
            if plant == Sunflower {
                assert_eq!(col.get_signed(0, y + 1, local), SunflowerUpper);
                assert!(col.flowers(pos).any(|p| p == [-64, y, z]));
                col.set_signed(0, y, local, Air);
                col.set_signed(0, y + 1, local, Leaves);
                place(Generator::Trials, seed, pos, &mut col, None);
                assert_eq!(col.get_signed(0, y, local), Air);
                assert_eq!(col.get_signed(0, y + 1, local), Leaves);
                col.set_signed(0, y + 1, local, Air);
            }
            col.set_signed(0, y, local, TallGrass);
            place(Generator::Trials, seed, pos, &mut col, None);
            assert_eq!(col.get_signed(0, y, local), TallGrass);
            if plant == Sunflower {
                assert_eq!(col.get_signed(0, y + 1, local), Air);
            }
            col.set_signed(0, y, local, Air);
            col.set_signed(0, y - 1, local, Tuff);
            place(Generator::Trials, seed, pos, &mut col, None);
            assert_eq!(col.get_signed(0, y, local), Air);
        }
    }

    #[test]
    fn dry_grass_crosses_a_negative_seam_in_either_order_and_respects_edits() {
        let (seed, z, y) = samples()
            .find_map(|(seed, z)| {
                let (y, ShortDryGrass) = candidate(Generator::Trials, seed, -65, z.into())? else {
                    return None;
                };
                if candidate(Generator::Trials, seed, -64, z.into()) != Some((y, TallDryGrass)) {
                    return None;
                }
                let mut w = World::with_generator(seed, Generator::Trials);
                (w.get(-65, y, z) == ShortDryGrass && w.get(-64, y, z) == TallDryGrass)
                    .then_some((seed, z, y))
            })
            .expect("mixed dry grass patch on level ground");
        let mut w = World::with_generator(seed, Generator::Trials);
        assert_eq!(w.get(-64, y, z), TallDryGrass);
        assert_eq!(w.get(-65, y, z), ShortDryGrass);
        for version in 1..=45 {
            let mut old = World::with_generator(seed, Generator::from_version(version).unwrap());
            for x in [-65, -64] {
                assert!(!old.get(x, y, z).dry_grass(), "generator {version}");
            }
        }
        assert!(w.set(-65, y, z, Air));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.get(-65, y, z), Air);
        assert_eq!(restored.get(-64, y, z), TallDryGrass);
    }

    #[test]
    fn spawn_and_its_outer_edge_skip_suitable_patches() {
        for (seed, x, biome) in [(74, 0, Biome::Plains), (156, -16, Biome::Desert)] {
            assert_eq!(Generator::Trials.base_surface(seed, x, 0).biome, biome);
            assert!(hash(seed ^ 0xa41d, x, 0, 0).is_multiple_of(5));
            assert!(field(seed ^ 0xa41e, x, 0, 7) >= 450);
            assert_eq!(candidate(Generator::Trials, seed, x, 0), None);
        }
    }

    #[test]
    fn reservations_win_even_when_soil_and_clearance_match() {
        for (seed, z) in samples() {
            let Some((y, plant)) = candidate(Generator::Trials, seed, -64, z.into()) else {
                continue;
            };
            let pos = ChunkPos::at(-64, z);
            if structures::sites_in(Generator::Trials, seed, pos).is_empty() {
                continue;
            }
            let mut col = Generator::Trials.column(seed, pos);
            let local = z.rem_euclid(WIDTH as i32) as usize;
            let before = col.get_signed(0, y, local);
            place(Generator::Trials, seed, pos, &mut col, None);
            if col.get_signed(0, y, local) == plant {
                assert_eq!(before, Air);
                return;
            }
        }
        panic!("no viable plant in a reserved column");
    }
}
