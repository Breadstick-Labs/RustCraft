use super::growth::reload;
use super::*;
use Block::*;
use rustcraft_voxel::Generator;

const SOIL: Cell = [15, 109, 0];
const CROP: Cell = [15, 110, 0];

#[test]
fn dry_farmland_respects_the_cover_on_updates_and_random_ticks() {
    let mut w = World::with_generator(31, Generator::End);
    for cover in [
        Wheat0,
        Wheat,
        Carrots7,
        Potatoes,
        Beetroots3,
        PumpkinStem,
        MelonStem,
        PumpkinStem.attached_stem(0),
        MelonStem.attached_stem(2),
        PitcherCrop,
        TorchflowerCrop1,
        Torchflower,
        MovingPiston,
        FenceGate,
        SpruceGateNorth,
        OpenGate,
    ] {
        let mut env = Environment::default();
        w.set(15, 109, 0, Farmland);
        w.set(15, 110, 0, cover);
        env.update(&mut w, 1, SOIL, Default::default());
        assert_eq!(get(&mut w, SOIL), Farmland, "{cover:?} on update");
        env.plant_tick(&mut w, 2, 0, SOIL);
        assert_eq!(get(&mut w, SOIL), Farmland, "{cover:?} on tick");
    }
    for cover in [Air, SweetBerryBush1, Stone] {
        let mut env = Environment::default();
        w.set(15, 109, 0, Farmland);
        w.set(15, 110, 0, cover);
        env.update(&mut w, 1, SOIL, Default::default());
        assert_eq!(
            get(&mut w, SOIL),
            if cover == Stone { Dirt } else { Farmland }
        );
        env.plant_tick(&mut w, 2, 0, SOIL);
        assert_eq!(get(&mut w, SOIL), Dirt, "{cover:?}");
    }
}

#[test]
fn an_enclosed_source_irrigates_a_square_only_when_it_is_water() {
    use rustcraft_voxel::{ChunkPos, Column};
    for source in [Water, Lava] {
        let mut w = World::new(31);
        for x in [12, 16] {
            w.install(ChunkPos::at(x, 8), Column::empty_for(w.generator()));
        }
        let mut env = Environment {
            weather: Weather::Clear,
            ..Default::default()
        };
        for [x, y, z] in ADJ {
            w.set(12 + x, 110 + y, 8 + z, Stone);
        }
        w.set(12, 110, 8, source);
        for (x, z, reachable) in [(16, 8, true), (17, 8, false), (16, 4, true)] {
            let soil = [x, 110, z];
            w.set(x, 110, z, Farmland);
            w.set(x, 111, z, Air);
            env.plant_tick(&mut w, 1, 0, soil);
            if reachable && source == Water {
                assert_eq!(get(&mut w, soil), Farmland);
                assert_eq!(env.growth.get(&soil), Some(&7));
            } else {
                assert_eq!(get(&mut w, soil), Dirt);
                assert!(!env.growth.contains_key(&soil));
            }
        }
    }
}

#[test]
fn a_waterlogged_slab_waters_the_diagonal_plot_across_a_seam() {
    let mut w = World::with_generator(31, Generator::End);
    let mut env = Environment::default();
    w.set(15, 109, 0, Farmland);
    w.set(15, 110, 0, Wheat0);
    w.set(19, 110, 4, Slab.with_waterlogged(true));
    assert_eq!(crop_chance(&mut w, &env, CROP), 13);
    env.plant_tick(&mut w, 1, 0, SOIL);
    assert_eq!(env.growth[&SOIL], 7);
    assert_eq!(crop_chance(&mut w, &env, CROP), 7);
    reload(&mut w, &mut env);
    w.set(19, 110, 4, Slab);
    env.plant_tick(&mut w, 2, 0, SOIL);
    assert_eq!(env.growth[&SOIL], 6);
}

#[test]
fn dark_field_crops_wait_for_a_block_update_and_drop_only_once() {
    let mut w = World::with_generator(31, Generator::End);
    w.set(15, 109, 0, Farmland);
    for (seed, ripe, product) in [
        (Wheat, Wheat, 296),
        (Carrots, Carrots7, crate::alchemy::CARROT),
        (Potatoes, Potatoes7, crate::orchard::POTATO),
        (Beetroots, Beetroots3, crate::orchard::BEETROOT),
    ] {
        let mut env = Environment::default();
        w.set(22, 110, 0, Torch);
        assert_eq!(w.light_at(CROP, 0), 7);
        assert!(!env.plant(&mut w, 0, CROP, seed));
        w.set(21, 110, 0, Torch);
        assert!(env.plant(&mut w, 0, CROP, seed));
        let planted = get(&mut w, CROP);
        env.update(&mut w, 1, CROP, Default::default());
        assert_eq!(get(&mut w, CROP), planted);
        w.set(21, 110, 0, Air);
        env.plant_tick(&mut w, 2, 0, CROP);
        assert_eq!(get(&mut w, CROP), planted);
        env.update(&mut w, 3, CROP, Default::default());
        assert_eq!(get(&mut w, CROP), Air);
        assert_eq!(env.detached.len(), 1);
        env.detached.clear();
        w.set(15, 110, 0, ripe);
        env.update(&mut w, 4, CROP, Default::default());
        assert_eq!(get(&mut w, CROP), Air);
        assert!(
            env.detached
                .iter()
                .any(|&(p, s)| p == CROP && s.id == product)
        );
        let drops = env.detached.clone();
        env.update(&mut w, 5, CROP, Default::default());
        assert_eq!(env.detached, drops);
    }
    for stem in [PumpkinStem, MelonStem] {
        let mut env = Environment::default();
        w.set(15, 110, 0, Air);
        assert!(env.plant(&mut w, 0, CROP, stem));
        env.update(&mut w, 1, CROP, Default::default());
        assert_eq!(get(&mut w, CROP), stem.stem_at(0));
    }
}

#[test]
fn unloaded_wheat_waits_for_a_nearby_player_and_receives_one_draw_per_field() {
    let near = [15.5, 110., 3.5];
    let mut w = World::with_generator(76, Generator::End);
    let mut env = Environment::default();
    w.set(18, 109, 3, Water);
    w.set(20, 110, 0, Torch);
    for x in 14..=16 {
        for z in -1..=1 {
            w.set(x, 109, z, Farmland);
            env.plant_tick(&mut w, 0, 0, [x, 109, z]);
        }
    }
    assert!(env.plant(&mut w, 0, CROP, Wheat));
    reload(&mut w, &mut env);
    for t in 1..=68 {
        env.tick_plants(&mut w, t, 18000, &[[136., 110., 8.]]);
    }
    assert_eq!(w.loaded_block(CROP), None);
    reload(&mut w, &mut env);
    // The first winning draw is at 68 on this seed and soil. Two players
    // reloading the same section together cannot double that advance.
    for t in 1..=67 {
        env.tick_plants(&mut w, t, 18000, &[near, near]);
    }
    assert_eq!(w.loaded_block(CROP), Some(Wheat0));
    env.tick_plants(&mut w, 68, 18000, &[near, near]);
    assert_eq!(w.loaded_block(CROP), Some(Wheat1));
}

#[test]
fn open_sky_grows_field_crops_and_stems_even_at_midnight() {
    let mut w = World::new(76);
    let mut env = Environment::default();
    w.set(15, 109, 0, Farmland);
    for (seed, mature) in [
        (Wheat, Wheat),
        (Carrots, Carrots7),
        (Potatoes, Potatoes7),
        (Beetroots, Beetroots3),
        (PumpkinStem, PumpkinStem),
        (MelonStem, MelonStem),
    ] {
        for weather in [Weather::Clear, Weather::Thunder] {
            w.set(15, 110, 0, Air);
            env.weather = weather;
            assert!(env.plant(&mut w, 0, CROP, seed));
            for t in 1..=500 {
                env.plant_tick(&mut w, t, 18000, CROP);
                if get(&mut w, CROP) == mature {
                    break;
                }
            }
            assert_eq!(get(&mut w, CROP), mature, "{seed:?} {weather:?}");
        }
    }
}
