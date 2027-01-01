//! Climate is local. The rest window uses the shared world clock and weather.
use super::record;
use crate::{
    environment::{Environment, Precipitation, Weather},
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, Generator, World, climate::Biome};
use serde_json::json;

const SEED: u64 = 79;

#[test]
fn rain_snow_shelter_and_rest_at_generated_columns() {
    use Biome::*;
    use Generator::*;
    use Precipitation::{Rain, Snow};
    // Pinned coordinates keep missing or moved climate regions visible.
    let launch = [
        (Ocean, -31, 0, Some(Rain)),
        (Plains, 0, 0, Some(Rain)),
        (Desert, -124, -217, None),
        (ExtremeHills, 93, 186, Some(Rain)),
        (Forest, -62, -155, Some(Rain)),
        (Taiga, -372, 93, Some(Snow)),
        (Swamp, -31, -186, Some(Rain)),
        (River, -124, -186, Some(Rain)),
        (FrozenRiver, 155, 124, Some(Snow)),
        (IcePlains, -248, -62, Some(Snow)),
        (MushroomIsland, -155, 0, Some(Rain)),
        (MushroomShore, 186, -31, Some(Rain)),
    ];
    let uplands = [
        (Ocean, -31, 0, Some(Rain)),
        (Plains, 0, 0, Some(Rain)),
        (Desert, -62, 0, None),
        (ExtremeHills, -124, 0, Some(Rain)),
        (Forest, 0, 124, Some(Rain)),
        (Taiga, 155, -62, Some(Snow)),
        (Swamp, -279, 0, Some(Rain)),
        (River, -62, -31, Some(Rain)),
        (FrozenRiver, 0, -403, Some(Snow)),
        (IcePlains, 248, 341, Some(Snow)),
        (MushroomIsland, 372, 0, Some(Rain)),
        (MushroomShore, 372, 62, Some(Rain)),
        (BirchGrove, 0, 93, Some(Rain)),
        (SandstoneBluffs, 0, -62, None),
        (HighPeaks, -217, 31, Some(Snow)),
    ];
    let woods = [
        (BirchGrove, 0, 88, Some(Rain)),
        (CherryGrove, 16, -112, Some(Rain)),
        (DappledForest, 0, -112, Some(Rain)),
        (DarkForest, 0, 104, Some(Rain)),
        (Desert, -32, 8, None),
        (ExtremeHills, -48, 48, Some(Rain)),
        (Forest, -8, 88, Some(Rain)),
        (FrozenRiver, 144, 320, Some(Snow)),
        (HighPeaks, -80, 72, Some(Snow)),
        (IcePlains, 152, -16, Some(Snow)),
        (Jungle, 72, -104, Some(Rain)),
        (MangroveSwamp, -104, -232, Some(Rain)),
        (MushroomIsland, -8, 0, Some(Rain)),
        (MushroomShore, 352, 0, Some(Rain)),
        (Ocean, -16, 0, Some(Rain)),
        (PaleGarden, 0, 128, Some(Rain)),
        (Plains, 0, 0, Some(Rain)),
        (River, 40, 32, Some(Rain)),
        (SandstoneBluffs, -24, 40, None),
        (Savanna, 40, -112, None),
        (Swamp, 240, 104, Some(Rain)),
        (Taiga, 136, -48, Some(Snow)),
    ];
    let mut reefs = woods.to_vec();
    reefs.push((WarmOcean, 152, 8, Some(Rain)));
    for (generator, cases) in [
        (Launch, &launch[..]),
        (LaunchWilderness, &launch),
        (Uplands, &uplands),
        (UplandsWilderness, &uplands),
        (EmeraldHighlands, &uplands),
        (EmeraldHighlandsWilderness, &uplands),
        (MasonVillages, &uplands),
        (Woodlands, &woods),
        (WoodlandsWilderness, &woods),
        (Quarry, &woods),
        (QuarryWilderness, &woods),
        (Bamboo, &woods),
        (BambooWilderness, &woods),
        (LushCaves, &woods),
        (LushCavesWilderness, &woods),
        (Reefs, &reefs),
        (ReefsWilderness, &reefs),
        (Apiaries, &reefs),
        (ApiariesWilderness, &reefs),
    ] {
        let mut w = World::with_generator(SEED, generator);
        for &(biome, x, z, expected) in cases {
            let key = format!("{generator:?}/{biome:?}");
            let ground = w.surface(x, z);
            assert_eq!(ground.biome, biome, "{key}");
            let feet = [x as f32 + 0.5, 116., z as f32 + 0.5];
            let mut skies = serde_json::Map::new();
            for sky in [Weather::Clear, Weather::Rain, Weather::Thunder] {
                let kind = if sky == Weather::Clear {
                    None
                } else {
                    expected
                };
                let open = sky.precipitation(&mut w, feet);
                assert_eq!(open, kind, "{key}");
                w.set(x, 118, z, Block::Glass);
                let covered = sky.precipitation(&mut w, feet);
                assert_eq!(covered, None);
                w.set(x, 118, z, Block::Air);
                assert_eq!(sky.precipitation(&mut w, feet), kind);
                skies.insert(
                    format!("{sky:?}"),
                    json!({"open":open.map(|k|format!("{k:?}")),"covered":covered.is_some()}),
                );
            }
            // Use both halves of a supported bed. The observer remains in the
            // sampled column, including over water and on the coast.
            for dz in -3..=0 {
                w.set(x, 115, z + dz, Block::Stone);
            }
            w.set(x, 116, z - 2, Block::BedFootNorth);
            w.set(x, 116, z - 3, Block::BedHeadNorth);
            let mut rest = serde_json::Map::new();
            for (sky, hour, allowed) in [
                (Weather::Clear, 12002, false),
                (Weather::Rain, 12002, true),
                (Weather::Rain, 6000, false),
                (Weather::Thunder, 6000, true),
            ] {
                let mut life = Life::default();
                life.environment.weather = sky;
                life.set_world_time(hour);
                let mut actor = Explorer::default();
                let aim = Aim {
                    feet,
                    direction: [0., -0.5, -0.866_025_4],
                    slot: 0,
                    hit: Some(([x, 116, z - 2], [x, 117, z - 2])),
                    can_place: true,
                };
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert_eq!(actor.bed, Some([x, 116, z - 3]));
                let entered = actor.interaction.resting();
                assert_eq!(entered, allowed, "{key} {sky:?} {hour}");
                rest.insert(format!("{sky:?}/{hour}"), json!(entered));
            }
            record(
                "climate",
                key,
                json!({"seed":SEED,"x":x,"z":z,"height":ground.height,"sky":skies,"rest":rest}),
            );
        }
    }
}

#[test]
fn only_the_overworld_clock_starts_rain() {
    for (generator, rains) in [
        (Generator::Uplands, true),
        (Generator::EmeraldHighlands, true),
        (Generator::MasonVillages, true),
        (Generator::Woodlands, true),
        (Generator::WoodlandsWilderness, true),
        (Generator::Quarry, true),
        (Generator::QuarryWilderness, true),
        (Generator::Bamboo, true),
        (Generator::BambooWilderness, true),
        (Generator::LushCaves, true),
        (Generator::LushCavesWilderness, true),
        (Generator::Reefs, true),
        (Generator::ReefsWilderness, true),
        (Generator::Apiaries, true),
        (Generator::ApiariesWilderness, true),
        (Generator::NetherGroves, false),
        (Generator::NetherQuarry, false),
        (Generator::Nether, false),
        (Generator::End, false),
    ] {
        let mut w = World::with_generator(SEED, generator);
        let mut env = Environment::default();
        env.tick(&mut w, 1, &[]);
        assert_eq!(env.weather, Weather::Clear);
        // Jump past the longest clear interval, preserving the scheduled state.
        env.tick(&mut w, 250_000, &[]);
        let sky = env.weather;
        let wet = sky.precipitation(&mut w, [0.5, 116., 0.5]);
        assert_eq!(sky, if rains { Weather::Rain } else { Weather::Clear });
        assert_eq!(wet, rains.then_some(Precipitation::Rain));
        record(
            "climate_clock",
            format!("{generator:?}"),
            json!({"seed":SEED,"tick":250000,"sky":format!("{sky:?}"),"precipitation":wet.map(|k|format!("{k:?}"))}),
        );
    }
}

// A clear-sky control at the same tick distinguishes weather from ordinary
// fuel loss. The dimension cases inject wet flags independently of scheduling.
#[test]
fn only_exposed_local_rain_clears_temporary_fire_and_afterburn() {
    use Generator::*;
    for (generator, x, z, biome, rain) in [
        (Uplands, 0, 0, "plains", true),
        (Uplands, -62, 0, "desert", false),
        (Uplands, 0, -62, "bluffs", false),
        (Uplands, -217, 31, "peaks", false),
        (Nether, 0, 0, "nether", false),
        (End, 0, 0, "end", false),
    ] {
        let mut w = World::with_generator(SEED, generator);
        let feet = [x as f32 + 0.5, 116., z as f32 + 0.5];
        for roof in [false, true] {
            for sky in [Weather::Clear, Weather::Rain, Weather::Thunder] {
                let wet = rain && !roof && sky != Weather::Clear;
                let lid = if roof { Block::Glass } else { Block::Air };
                for y in 115..128 {
                    w.set(x, y, z, Block::Air);
                }
                w.set(x, 118, z, lid);
                let local = sky.precipitation(&mut w, feet);
                assert_eq!(local == Some(Precipitation::Rain), wet);
                if matches!(generator, Nether | End) {
                    assert_eq!(local, None);
                }
                let mut life = Life::default();
                life.environment.weather = sky;
                life.time = 2;
                let mut ticks = Vec::new();
                for (hazard, expected) in [
                    (Block::Air, if wet { (20, 0) } else { (19, 19) }),
                    (Block::Fire, (19, 160)),
                    (Block::Lava, (16, 300)),
                ] {
                    let mut a = Explorer::default();
                    a.vitals.fire_ticks = 20;
                    w.set(x, 116, z, hazard);
                    life.tick_actor(&mut w, &mut a, feet, false);
                    assert_eq!((a.vitals.health, a.vitals.fire_ticks), expected);
                    ticks.push(a.vitals.fire_ticks);
                }
                // Compare burning on entry with walking through the
                // weather for one step before entering the basin.
                w.set(x, 116, z, Block::CauldronFull);
                let mut visitor = Explorer::default();
                visitor.vitals.fire_ticks = 20;
                life.tick_actor(&mut w, &mut visitor, [feet[0], 116.3125, feet[2]], false);
                let water = w.get(x, 116, z).cauldron_level().unwrap();
                assert_eq!(water, 2);
                assert_eq!((visitor.vitals.fire_ticks, visitor.vitals.health), (0, 20));
                w.set(x, 116, z, Block::Air);
                visitor.vitals.fire_ticks = 19;
                life.tick_actor(&mut w, &mut visitor, feet, false);
                w.set(x, 116, z, Block::CauldronFull);
                life.time += 1;
                life.tick_actor(&mut w, &mut visitor, [feet[0], 116.3125, feet[2]], false);
                let later = w.get(x, 116, z).cauldron_level().unwrap();
                assert_eq!(later, if wet { 3 } else { 2 });
                assert_eq!(visitor.vitals.fire_ticks, 0);
                w.set(x, 118, z, Block::Air);
                // Flames also check the four neighboring columns for rain.
                // Give the sheltered control an overhang on every side.
                for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    w.set(x + dx, 117, z + dz, lid);
                }
                let mut flames = Vec::new();
                for support in [Block::Planks, Block::Netherrack] {
                    let mut env = Environment::default();
                    env.tick(&mut w, 1, &[]);
                    env.tick(&mut w, 250000, &[]);
                    env.weather = sky;
                    w.set(x, 115, z, support);
                    w.set(x, 116, z, Block::Air);
                    env.set(&mut w, 250000, [x, 116, z], Block::Fire);
                    env.tick(&mut w, 250001, &[feet]);
                    // A surviving flame can advance one age on this tick.
                    let result = w.get(x, 116, z);
                    if support == Block::Netherrack || !wet {
                        assert!(
                            matches!(result.fire_age(), Some(0..=1)),
                            "{biome}/{roof}/{sky:?}/{support:?}: {result:?}"
                        );
                    } else {
                        assert_eq!(result, Block::Air, "{biome}/{sky:?}");
                    }
                    flames.push(result.fire_age().is_some());
                }
                record(
                    "climate_fire",
                    format!("{biome}/{sky:?}/{roof}"),
                    json!({
                        "local":local.map(|k|format!("{k:?}")),"planks":flames[0],"netherrack":flames[1],
                        "afterburn":ticks[0],"fire":ticks[1],"lava":ticks[2],"basin":water,"after_walk":later
                    }),
                );
            }
        }
    }
}
