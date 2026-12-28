use super::*;
use rustcraft_voxel::{Block::*, ChunkPos, Column, Generator};

// Seed 7 samples the origin of this row on tick 29369.
const SITE: Cell = [0, 120, 0];
const TICK: u64 = 29_369;
const NEAR: [Point; 1] = [[0.5, 121., 0.5]];

fn scene(generator: Generator, target: Block) -> World {
    let mut w = World::with_generator(7, generator);
    w.install(ChunkPos::at(0, 0), Column::empty());
    w.set(0, 119, 0, Stone);
    w.set(0, 120, 0, target);
    w
}

#[test]
fn copper_torch_melts_on_the_sampled_tick_in_all_five_poses() {
    for torch in [
        CopperTorch,
        CopperWallTorchNorth,
        CopperWallTorchEast,
        CopperWallTorchSouth,
        CopperWallTorchWest,
    ] {
        let [dx, dy, dz] = torch.support().unwrap();
        for (block, radius, melted) in [(SnowLayer, 2, Air), (Ice, 3, Water)] {
            for d in 1..=4 {
                let mut w = scene(Generator::CURRENT, block);
                let (x, z) = if dx == 0 { (d, 0) } else { (0, d) };
                w.set(x + dx, 120 + dy, z + dz, Stone);
                w.set(x, 120, z, torch);
                let mut env = Environment::default();
                env.tick(&mut w, TICK - 1, &NEAR);
                assert_eq!(get(&mut w, SITE), block);
                env.tick(&mut w, TICK, &NEAR);
                let expected = if d <= radius { melted } else { block };
                assert_eq!(get(&mut w, SITE), expected, "{torch:?} {block:?} d={d}");
                assert_eq!(env.take_changes().contains(&SITE), d <= radius);
                assert!(env.detached.is_empty());
                assert_eq!(w.get(x, 120, z), torch);
            }
        }
    }
}

#[test]
fn every_emitter_obeys_the_same_block_light_thresholds() {
    for (block, minimum, melted) in [(SnowLayer, 12, Air), (Ice, 11, Water)] {
        let mut w = scene(Generator::CURRENT, block);
        let mut env = Environment::default();
        for &source in Block::ALL.iter().filter(|b| b.emission() != 0) {
            for d in 1..=5 {
                w.set(d, 120, 0, source);
                env.plant_tick(&mut w, TICK, 6000, SITE);
                let expected = if source.emission() >= minimum + d as u8 {
                    melted
                } else {
                    block
                };
                assert_eq!(get(&mut w, SITE), expected, "{source:?} {block:?} d={d}");
                w.set(d, 120, 0, Air);
                w.set(0, 120, 0, block);
            }
        }
    }
}

#[test]
fn light_takes_open_face_steps_and_never_loads_cold_columns() {
    let mut env = Environment::default();
    let mut w = scene(Generator::CURRENT, Ice);
    w.set(1, 121, 2, CopperTorch);
    env.plant_tick(&mut w, TICK, 6000, SITE);
    assert_eq!(get(&mut w, SITE), Ice);
    w.set(1, 121, 2, Air);
    w.set(1, 121, 1, CopperTorch);
    env.plant_tick(&mut w, TICK, 6000, SITE);
    assert_eq!(get(&mut w, SITE), Water);
    assert_eq!(w.loaded_count(), 1);

    let west = ChunkPos::at(-1, 0);
    w.install(west, Column::empty());
    w.set(-2, 120, 0, CopperTorch);
    w.set(1, 121, 1, Air);
    for (barrier, expected) in [
        (Stone, Ice),
        (Glass, Water),
        (TintedGlass, Ice),
        (Water, Water),
        (Ice, Water),
    ] {
        w.set(-1, 120, 0, barrier);
        w.set(0, 120, 0, Ice);
        env.plant_tick(&mut w, TICK, 6000, SITE);
        assert_eq!(get(&mut w, SITE), expected, "{barrier:?}");
    }
    w.unload(west);
    w.set(0, 120, 0, Ice);
    env.tick(&mut w, TICK, &NEAR);
    assert_eq!(get(&mut w, SITE), Ice);
    assert_eq!(w.loaded_count(), 1);
    w.install(west, Column::empty());
    env.tick(&mut w, TICK, &NEAR);
    assert_eq!(get(&mut w, SITE), Water);
}

#[test]
fn light_can_turn_around_an_obstacle_but_cannot_cross_closed_faces() {
    let mut env = Environment::default();
    let mut w = scene(Generator::CURRENT, Ice);
    w.set(1, 120, 0, Stone);
    // The second shortest route is four steps long, via the positive Z side.
    w.set(2, 120, 0, Glowstone);
    env.plant_tick(&mut w, TICK, 6000, SITE);
    assert_eq!(get(&mut w, SITE), Water);
    w.set(3, 120, 0, CopperTorch);
    for (first, second, expected) in [
        (BrickSlab, UpperBrickSlab, Ice),
        (BrickSlab, MudBrickSlab, Water),
        (MudBrickStairsEast, Air, Ice),
        (MudBrickStairsNorth, BrickStairsNorth, Water),
    ] {
        w.set(0, 120, 0, Ice);
        w.set(1, 120, 0, first);
        w.set(2, 120, 0, second);
        env.plant_tick(&mut w, TICK, 6000, SITE);
        assert_eq!(get(&mut w, SITE), expected, "{first:?} {second:?}");
    }
}

#[test]
fn barriers_stay_clear_of_snow_in_weather_and_manual_placement() {
    for base in [Stone, Barrier, WetBarrier, PowderSnow] {
        let mut w = scene(Generator::CURRENT, base);
        let mut env = Environment {
            weather: Weather::Rain,
            ..Environment::default()
        };
        let above = [0, 121, 0];
        let placed = crate::placement::prepare(
            &mut w,
            SnowLayer,
            (SITE, above),
            [0., -1., 0.],
            [0.5, 1., 0.5],
        );
        assert_eq!(
            placed,
            (base == Stone).then_some((SnowLayer, [0, -1, 0])),
            "{base:?}"
        );
        env.surface_weather(&mut w, 18_000, 18_000, SITE, Biome::FrozenRiver);
        assert_eq!(
            get(&mut w, above),
            if base == Stone { SnowLayer } else { Air },
            "{base:?}"
        );
        assert_eq!(get(&mut w, SITE), base);
    }
}

#[test]
fn sunlight_never_melts_current_ice_and_bright_sites_do_not_refreeze() {
    for generator in [
        Generator::CopperVeins,
        Generator::CopperVeinsWilderness,
        Generator::Trials,
    ] {
        let mut w = scene(generator, Ice);
        let mut env = Environment::default();
        env.surface_weather(&mut w, 30_000, 6000, SITE, Biome::FrozenRiver);
        env.tick_phase(&mut w, TICK, 6000, &NEAR);
        assert_eq!(get(&mut w, SITE), Ice);
        w.set(0, 120, 0, SnowLayer);
        env.tick_phase(&mut w, TICK, 6000, &NEAR);
        assert_eq!(get(&mut w, SITE), SnowLayer);
        env.weather = Weather::Rain;
        for (base, y, winter) in [(Water, 120, Ice), (Stone, 121, SnowLayer)] {
            for d in [5, 6] {
                w.set(0, 120, 0, base);
                w.set(0, 121, 0, Air);
                w.set(d, y, 0, Glowstone);
                let before = w.get(0, y, 0);
                env.surface_weather(&mut w, 18_000, 18_000, SITE, Biome::FrozenRiver);
                assert_eq!(w.get(0, y, 0), if d == 5 { before } else { winter });
                w.set(d, y, 0, Air);
            }
        }
    }
}

#[test]
fn full_snow_does_not_melt_and_unsupported_ice_leaves_water_outside_the_nether() {
    for generator in [
        Generator::CURRENT,
        Generator::Landmarks,
        Generator::Nether,
        Generator::End,
    ] {
        let mut w = scene(generator, Snow);
        w.set(1, 120, 0, Glowstone);
        let mut env = Environment::default();
        env.tick(&mut w, TICK, &NEAR);
        assert_eq!(get(&mut w, SITE), Snow);
        w.set(0, 119, 0, Air);
        w.set(0, 120, 0, Ice);
        env.tick(&mut w, TICK, &[[200., 120., 0.]]);
        assert_eq!(get(&mut w, SITE), Ice);
        env.tick(&mut w, TICK, &NEAR);
        assert_eq!(
            get(&mut w, SITE),
            if generator.is_nether() { Air } else { Water }
        );
    }
}

#[test]
fn reload_preserves_sampling_and_the_five_tick_flow_delay_after_melting() {
    fn reload(w: &World) -> World {
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        w.install(ChunkPos::at(0, 0), Column::empty());
        w
    }
    let mut w = scene(Generator::CURRENT, Ice);
    w.set(0, 119, 0, Air);
    w.set(2, 120, 0, Glowstone);
    let mut w = reload(&w);
    let mut env = Environment::default();
    env.tick(&mut w, TICK, &NEAR);
    assert_eq!(get(&mut w, SITE), Water);
    let mut w = reload(&w);
    let mut env: Environment = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
    for t in TICK + 1..TICK + 5 {
        env.tick(&mut w, t, &NEAR);
        assert_eq!(w.get(0, 119, 0), Air);
    }
    env.tick(&mut w, TICK + 5, &NEAR);
    assert_eq!(get(&mut w, SITE), Water);
    assert_eq!(w.get(0, 119, 0), FallingWater);
}

#[test]
fn frost_profiles_stay_intact_beside_light_that_melts_ordinary_ice() {
    let mut w = scene(Generator::CURRENT, Ice);
    let mut env = Environment::default();
    w.set(1, 120, 0, Glowstone);
    env.plant_tick(&mut w, TICK, 6000, SITE);
    assert_eq!(get(&mut w, SITE), Water);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4154..=4162 | 4171 | 4172))
    {
        w.set(0, 120, 0, b);
        env.plant_tick(&mut w, TICK, 6000, SITE);
        assert_eq!(get(&mut w, SITE), b);
    }
}

fn surface_draw(w: &World, suitable: impl Fn(Biome) -> bool) -> (Point, i32, i32) {
    (1..1024)
        .find_map(|i| {
            let px = -128 * i;
            let random = mix(40 ^ w.seed() ^ px as u64);
            let x = px + (random % 25) as i32 - 12;
            let z = ((random >> 16) % 25) as i32 - 12;
            suitable(w.surface(x, z).biome).then_some(([px as f32, 100., 0.], x, z))
        })
        .expect("qualifying weather sample on tick 40")
}

#[test]
fn only_the_dark_snowy_bank_freezes_during_the_overnight_window() {
    for (biome, lamp, hour, expected) in [
        (Biome::IcePlains, Air, 16_999, Water),
        (Biome::IcePlains, Air, 18_000, Ice),
        (Biome::IcePlains, Glowstone, 18_000, Water),
        (Biome::Desert, Air, 18_000, Water),
    ] {
        let mut w = World::new(9472);
        let (player, x, z) = surface_draw(&w, |b| b == biome);
        let y = w.max_y() - 4;
        w.set(x, y - 1, z, Stone);
        w.set(x - 1, y, z, Stone);
        w.set(x + 1, y, z, lamp);
        w.set(x, y, z, Water);
        assert_eq!(weather_surface(&mut w, x, z), Some(y));
        let mut env = Environment {
            until: 1000,
            ..Default::default()
        };
        env.tick_phase(&mut w, 40, hour, &[player]);
        assert_eq!(w.get(x, y, z), expected, "{biome:?} {lamp:?} {hour}");
    }
}

#[test]
fn a_horizontal_wave_freezes_against_blue_ice_but_not_a_sealed_diagonal() {
    for diagonal in [false, true] {
        let mut w = World::new(9472);
        let (_, x, z) = surface_draw(&w, |b| b == Biome::Desert);
        let y = w.max_y() - 4;
        for dx in -1..=0 {
            w.set(x + dx, y - 1, z, Stone);
            for dz in [-1, 1] {
                w.set(x + dx, y, z + dz, Stone);
            }
        }
        w.set(x - 2, y, z, Stone);
        w.set(x + 1, y, z, Stone);
        w.set(x + 1, y, z + i32::from(diagonal), BlueIce);
        let mut env = Environment::default();
        assert!(env.set(&mut w, 0, [x - 1, y, z], Water));
        for tick in 1..=6 {
            env.tick(&mut w, tick, &[[x as f32, y as f32 + 3., z as f32]]);
            let expected = match tick {
                1..=4 => Air,
                6 if !diagonal => BrittleIce,
                _ => FlowingWater,
            };
            assert_eq!(w.get(x, y, z), expected, "diagonal={diagonal} tick={tick}");
        }
    }
}

#[test]
fn repeated_surface_draws_see_the_first_freeze_under_cold_load() {
    let w = World::new(9472);
    // Find a cold draw away from spawn. The same player twice must first
    // freeze exposed water, then see the ice and put snow on top.
    let (player, x, z) = surface_draw(&w, |b| {
        matches!(
            b,
            Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga | Biome::HighPeaks
        )
    });
    let y = w.max_y() - 4;
    let pos = ChunkPos::at(x, z);
    let mut players = (1..=10)
        .map(|i| [(i * 128) as f32, 100., 0.])
        .collect::<Vec<_>>();
    players.extend([player, player]);
    for roof in [true, false] {
        let mut w = World::new(w.seed());
        w.set(x, y, z, Water);
        w.set(x, y + 2, z, if roof { Stone } else { Air });
        w.unload(pos);
        let mut env = Environment {
            until: 1000,
            weather: Weather::Rain,
            ..Default::default()
        };
        env.tick_phase(&mut w, 40, 18_000, &players);
        assert_eq!(
            w.loaded_block([x, y, z]),
            Some(if roof { Water } else { Ice })
        );
        assert_eq!(w.get(x, y + 1, z), if roof { Air } else { SnowLayer });
    }
}
