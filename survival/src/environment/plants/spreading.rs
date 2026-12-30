//! Grass and mycelium share random section draws with other plants.
//! Only resident dirt can be colonized, including across a loaded seam.
use super::*;
use Block::*;

fn exposed(cover: Block) -> bool {
    if let Some(depth) = cover.snow_layers() {
        return depth == 1;
    }
    rustcraft_voxel::lighting::lights_soil(cover)
}

// Four independent choices with replacement in the 3 × 5 × 3 neighborhood.
fn destinations(p: Cell, mut bits: u64) -> [Cell; 4] {
    std::array::from_fn(|_| {
        let n = (bits % 45) as i32;
        bits /= 45;
        add(p, [n % 3 - 1, n / 9 - 3, n / 3 % 3 - 1])
    })
}

impl Environment {
    pub(super) fn spread_soil(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        surface: Block,
        bits: u64,
    ) {
        let above = add(p, UP);
        let cover = get(w, above);
        if cover.water_material().is_fluid() {
            return;
        }
        if !exposed(cover) {
            self.replace_with_wakes(w, t, p, surface, Dirt, true);
            return;
        }
        // Most surface ticks find no exposed dirt. Query light only when
        // the result would change a block, once before the first edit.
        let mut lit = false;
        for q in destinations(p, bits) {
            if w.loaded_block(q) != Some(Dirt) {
                continue;
            }
            let Some(roof) = w.loaded_block(add(q, UP)) else {
                continue;
            };
            if roof.water_material().is_fluid() || !exposed(roof) {
                continue;
            }
            if !lit {
                let sky = (self.weather.daylight(hour) * 15.).round() as u8;
                if w.loaded_light_at(above, sky).is_none_or(|level| level < 9) {
                    return;
                }
                lit = true;
            }
            self.replace_with_wakes(w, t, q, Dirt, surface, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    const P: Cell = [15, 260, 5];
    const EAST: Cell = [16, 260, 5];

    #[test]
    fn spreading_soil_survival_distinguishes_snow_depth_and_solid_bottom_faces() {
        let mut w = World::new(25);
        let mut env = Environment::default();
        for b in [Grass, Mycelium] {
            for (roof, alive) in (1..=8)
                .map(|n| (Block::snow_layer(n).unwrap(), n == 1))
                .chain([
                    (Snow, false),
                    (Stone, false),
                    (Slab, false),
                    (UpperSlab, true),
                    (Farmland, false),
                    (Stonecutter, false),
                    (EndPortalFrame, false),
                    (PistonHeadDown, false),
                    (PistonHeadUp, true),
                    (DragonEgg, true),
                    (Glass, true),
                    (Leaves, true),
                    (MossCarpet, true),
                    (Air, true),
                ])
            {
                w.set(15, 260, 5, b);
                w.set(15, 261, 5, roof);
                env.plant_tick(&mut w, 1, 18000, P);
                assert_eq!(
                    get(&mut w, P),
                    if alive { b } else { Dirt },
                    "{b:?} {roof:?}"
                );
                assert_eq!(get(&mut w, add(P, UP)), roof);
            }
        }
        assert!(!Podzol.ticks_as_plant());
    }

    #[test]
    fn spreading_soil_checks_loaded_dirt_source_light_and_destination_cover() {
        let mut w = World::new(25);
        let mut env = Environment::default();
        // First eastward draw for seed 25 on the x=15 seam.
        let t = 27;
        assert_eq!(destinations(P, roll(w.seed(), t, P))[0], EAST);
        w.set(15, 260, 5, Grass);
        let count = w.loaded_count();
        assert_eq!(w.loaded_block(EAST), None);
        env.plant_tick(&mut w, t, 6000, P);
        assert_eq!(w.loaded_count(), count);
        assert_eq!(w.loaded_block(EAST), None);
        for surface in [Grass, Mycelium] {
            w.set(15, 260, 5, surface);
            w.set(16, 260, 5, Dirt);
            w.set(16, 261, 5, SnowLayer);
            for (distance, level) in [(6, 8), (5, 9)] {
                w.set(15 - distance, 261, 5, Torch);
                assert_eq!(w.loaded_light_at(add(P, UP), 2), Some(level));
                env.plant_tick(&mut w, t, 18000, P);
                assert_eq!(get(&mut w, EAST), if level == 9 { surface } else { Dirt });
                w.set(15 - distance, 261, 5, Air);
            }
            for (soil, cover, expected) in [
                (Dirt, Stone, Dirt),
                (Dirt, SnowLayer2, Dirt),
                (Podzol, Air, Podzol),
                (CoarseDirt, Air, CoarseDirt),
                (Dirt, Air, surface),
            ] {
                w.set(16, 260, 5, soil);
                w.set(16, 261, 5, cover);
                env.plant_tick(&mut w, t, 6000, P);
                assert_eq!(get(&mut w, EAST), expected, "{surface:?} {cover:?}");
                assert_eq!(w.get(16, 261, 5), cover);
            }
        }
    }

    #[test]
    fn spreading_soil_still_wakes_the_plant_above_new_turf() {
        for (plant, expected) in [(Wheat0, Air), (GrassTuft, GrassTuft)] {
            let mut w = World::new(25);
            let mut env = Environment::default();
            w.set(15, 260, 5, Mycelium);
            w.set(16, 260, 5, Dirt);
            w.set(16, 261, 5, plant);
            env.plant_tick(&mut w, 27, 6000, P);
            assert_eq!(w.loaded_block(EAST), Some(Mycelium));
            assert!(env.lost_supports.is_empty());
            // Unsupported wheat must still uproot on the next update.
            env.tick_phase(&mut w, 28, 6000, &[[16.5, 260., 5.5]]);
            assert_eq!(w.loaded_block(add(EAST, UP)), Some(expected));
        }
    }

    #[test]
    fn spreading_soil_uses_the_saved_section_draw_and_preserves_older_terrain() {
        // At tick 403 the seed-25 section containing y=116 samples (3,116,9).
        for generator in [
            Generator::Fields,
            Generator::FieldsWilderness,
            Generator::Watersheds,
        ] {
            let mut w = World::with_generator(25, generator);
            w.set(3, 116, 9, Mycelium);
            w.set(3, 117, 9, Stone);
            let mut data = Vec::new();
            w.snapshot().write_to(&mut data).unwrap();
            let mut restored = World::from_bytes(&data).unwrap();
            assert_eq!(restored.get(3, 116, 9), Mycelium);
            for world in [&mut w, &mut restored] {
                let mut env = Environment::default();
                env.tick_plants(world, 403, 6000, &[[3.5, 116., 8.5]]);
                assert_eq!(
                    world.get(3, 116, 9),
                    if generator.has_fields() {
                        Dirt
                    } else {
                        Mycelium
                    }
                );
            }
        }
    }
}
