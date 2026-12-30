//! End-to-end realm behavior across ticks, dimension changes and restarts.
mod arrival;
mod gate_guests;
mod gate_wind;
mod maps;
mod refight;
use super::Realm;
use crate::wire::{Dimension, Input};
use anyhow::Result;
use rustcraft_survival::life::{Command, Station};
use rustcraft_voxel::{Block, Generator, portals};

#[test]
fn storm_time_is_shared_by_both_clients_after_the_operator_changes_sunset() -> Result<()> {
    use rustcraft_survival::environment::{Lightning, Weather};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Stormwatch", None)?;
    let (_, mut first) = realm.join([1; 32], "First".into(), 2)?;
    let (_, mut second) = realm.join([2; 32], "Second".into(), 2)?;
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.time = 42;
    life.set_world_time(18000);
    life.environment.weather = Weather::Thunder;
    let strike = Lightning {
        at: [2, 80, 1],
        tick: 41,
    };
    life.environment.lightning = Some(strike);
    for frame in [
        realm.frame(&[1; 32], &mut first)?,
        realm.frame(&[2; 32], &mut second)?,
    ] {
        assert_eq!(frame.clock, 18000);
        assert_eq!(frame.simulation_clock, 42);
        assert_eq!(frame.weather, Weather::Thunder);
        assert_eq!(frame.lightning, Some(strike));
    }
    Ok(())
}
#[test]
fn host_swims_out_onto_a_bank() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "shore", None)?;
    let id = [8; 32];
    let (_, mut cursor) = realm.join(id, "Swimmer".into(), 1)?;
    let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in -1..=4 {
        for y in 115..125 {
            w.set(
                x,
                y,
                0,
                if y == 115 || (x >= 1 && y <= 119) {
                    Block::Stone
                } else if x < 1 && y <= 118 {
                    Block::Water
                } else {
                    Block::Air
                },
            );
        }
    }
    realm
        .online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([0.65, 117., 0.5]);
    for _ in 0..24 {
        realm.input(
            &id,
            Input {
                jump: true,
                movement: [0, 1],
                yaw: std::f32::consts::FRAC_PI_2,
                ..Default::default()
            },
        )?;
        realm.step();
    }
    let feet = realm.frame(&id, &mut cursor)?.player.feet;
    assert!(feet[0] > 1. && feet[1] >= 119.9, "{feet:?}");
    Ok(())
}

#[test]
fn placed_wall_sign_is_scoped_to_nearby_peers_and_survives_host_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "fieldcraft", None)?;
    let owner = [3; 32];
    let visitor = [9; 32];
    let (_, mut a) = realm.join(owner, "Maker".into(), 2)?;
    let (_, mut b) = realm.join(visitor, "Reader".into(), 2)?;
    let feet = [0.5, 119., 0.5];
    realm.online.get_mut(&owner).unwrap().player.relocate(feet);
    realm
        .online
        .get_mut(&visitor)
        .unwrap()
        .player
        .relocate([96.5, 119., 0.5]);
    let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in [0, 96] {
        w.set(x, 118, 0, Block::Stone);
        for y in 119..=122 {
            for z in -3..=0 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w.set(0, 120, -3, Block::Stone);
    realm.explorers.get_mut(&owner).unwrap().pack.items.belt[0] =
        Some(rustcraft_survival::Stack::one(323));
    realm.input(
        &owner,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    realm.step();
    let p = [0, 120, -2];
    let frame = realm.frame(&owner, &mut a)?;
    assert!(matches!(frame.explorer.station, Station::Sign(q) if q == p));
    assert!(frame.explorer.pack.items.belt[0].is_none());
    let mut words = ['\0'; 15];
    words[..4].copy_from_slice(&['P', 'i', 'e', 'r']);
    realm.input(
        &owner,
        Input {
            command: Some(Command::WriteSign(1, words)),
            ..Default::default()
        },
    )?;
    realm.step();
    assert_eq!(
        realm.frame(&owner, &mut a)?.furnishings.signs[&p][1],
        "Pier"
    );
    assert!(realm.frame(&visitor, &mut b)?.furnishings.signs.is_empty());
    // A visitor who cannot reach the board has no sign editor or edit authority.
    realm.input(
        &visitor,
        Input {
            command: Some(Command::WriteSign(0, words)),
            ..Default::default()
        },
    )?;
    realm.step();
    realm.checkpoint().write()?;
    drop(realm);
    let mut restored = Realm::open(dir.path(), "different seed", None)?;
    let (_, mut cursor) = restored.join(visitor, "Reader".into(), 2)?;
    restored
        .online
        .get_mut(&visitor)
        .unwrap()
        .player
        .relocate(feet);
    let marks = restored.frame(&visitor, &mut cursor)?.furnishings;
    assert_eq!(marks.signs[&p], ["", "Pier", "", ""]);
    assert_eq!(marks.attachments[&p], [0, 120, -3]);
    Ok(())
}

#[test]
fn a_creative_pickup_updates_the_collectors_pack_and_both_views() -> Result<()> {
    use rustcraft_survival::{Stack, life::Body, progress::Mode};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Harvest", None)?;
    let collector = [1; 32];
    let viewer = [2; 32];
    let (_, mut a) = realm.join(collector, "Builder".into(), 2)?;
    let (_, mut b) = realm.join(viewer, "Viewer".into(), 2)?;
    realm.explorers.get_mut(&collector).unwrap().mode = Mode::Creative;
    let feet = [0.5, 119., 0.5];
    realm
        .online
        .get_mut(&collector)
        .unwrap()
        .player
        .relocate(feet);
    realm
        .online
        .get_mut(&viewer)
        .unwrap()
        .player
        .relocate([3.5, 119., 0.5]);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in [0, 3] {
        layer.world.set(x, 118, 0, Block::Stone);
        for y in 119..=121 {
            layer.world.set(x, y, 0, Block::Air);
        }
    }
    let cane = Stack::one(338);
    layer.life.drop_stack(feet, cane);
    let visible = |frame: &crate::Frame| {
        frame
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s == cane))
    };
    for _ in 0..9 {
        realm.step();
    }
    assert!(visible(&realm.frame(&viewer, &mut b)?));
    realm.step();
    let collected = realm.frame(&collector, &mut a)?;
    let observed = realm.frame(&viewer, &mut b)?;
    assert_eq!(collected.explorer.pack.items.belt[0], Some(cane));
    assert!(observed.explorer.pack.items.belt[0].is_none());
    assert!(!visible(&collected) && !visible(&observed));
    Ok(())
}

#[test]
fn creative_use_reaches_both_clients_and_a_skipped_frame_keeps_the_effect() -> Result<()> {
    use rustcraft_survival::{creative, life::Body, progress::Mode};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Workshop", None)?;
    let first = [1; 32];
    let second = [2; 32];
    let (_, mut builder) = realm.join(first, "Builder".into(), 2)?;
    let (_, mut viewer) = realm.join(second, "Viewer".into(), 2)?;
    for (id, x) in [(first, 0.5), (second, 3.5)] {
        realm.explorers.get_mut(&id).unwrap().mode = Mode::Creative;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 119., 0.5]);
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..=3 {
        layer.world.set(x, 118, 0, Block::Stone);
        for z in -3..=0 {
            for y in 119..=122 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    let cell = [0, 120, -3];
    layer.world.set(0, 120, -3, Block::Tnt);
    let index = creative::search("259").next().unwrap().0;
    for cmd in [
        Command::Inventory,
        Command::CreativeAssign(index, 2),
        Command::Close,
        Command::Use,
    ] {
        realm.input(
            &first,
            Input {
                slot: 2,
                command: Some(cmd),
                ..Input::default()
            },
        )?;
        realm.step();
    }
    for frame in [
        realm.frame(&first, &mut builder)?,
        realm.frame(&second, &mut viewer)?,
    ] {
        assert!(
            frame
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::PrimedTnt(80)))
        );
        assert!(frame.blast_effects.is_empty());
    }
    for _ in 0..83 {
        realm.step();
    }
    let frame = realm.frame(&second, &mut viewer)?;
    let wire = postcard::to_allocvec(&frame)?;
    let received: crate::Frame = postcard::from_bytes(&wire)?;
    assert_eq!(
        received.blast_effects,
        [(received.simulation_clock - 3, cell)]
    );
    assert!(
        !received
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::PrimedTnt(_)))
    );
    assert_eq!(
        realm.frame(&first, &mut builder)?.blast_effects,
        received.blast_effects
    );
    Ok(())
}

#[test]
fn network_frame_tracks_only_the_block_being_mined() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "cracks", None)?;
    let id = [5; 32];
    let (_, mut cursor) = realm.join(id, "Miner".into(), 1)?;
    realm
        .online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([0.5, 119., 0.5]);
    let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    world.set(0, 118, 0, Block::Stone);
    for z in -3..=0 {
        for y in 119..=122 {
            world.set(0, y, z, Block::Air);
        }
    }
    let cell = [0, 120, -3];
    world.set(0, 120, -3, Block::Log);
    let mining = Input {
        edit: Some(crate::Edit::Mine(cell)),
        slot: 2,
        ..Default::default()
    };
    realm.input(&id, mining)?;
    realm.step();
    let frame = realm.frame(&id, &mut cursor)?;
    assert_eq!(frame.mining_cell, Some(cell));
    assert!(frame.explorer.progress > 0.);
    realm.input(&id, Input::default())?;
    realm.step();
    assert_eq!(realm.frame(&id, &mut cursor)?.mining_cell, None);
    // A desktop player who stops sending samples also releases their inputs.
    realm.input(&id, mining)?;
    for _ in 0..5 {
        realm.step();
    }
    assert_eq!(realm.frame(&id, &mut cursor)?.mining_cell, Some(cell));
    realm.step();
    let expired = realm.frame(&id, &mut cursor)?;
    assert_eq!(expired.mining_cell, None);
    assert_eq!(expired.player.slot, 2);
    Ok(())
}

#[test]
fn contested_mining_commits_one_edit_one_tool_use_and_one_reward_across_restart() -> Result<()> {
    use rustcraft_survival::{Stack, life::Body};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "quarry", None)?;
    let miners = [[1; 32], [2; 32]];
    let feet = [0.5, 119., 0.5];
    let cell = [0, 120, -4];
    for id in miners {
        realm.join(id, format!("Miner{}", id[0]), 2)?;
        realm.online.get_mut(&id).unwrap().player.relocate(feet);
        realm.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(278));
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.pvp = false;
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -5..=0 {
        layer.world.set(0, 118, z, Block::Stone);
        for y in 119..=122 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    layer.world.set(0, 120, -4, Block::DiamondOre);
    for tick in 1..=12 {
        for id in miners {
            realm.input(
                &id,
                Input {
                    edit: Some(crate::Edit::Mine(cell)),
                    ..Default::default()
                },
            )?;
        }
        realm.step();
        for id in miners {
            assert_eq!(
                realm.explorers[&id].mining_cell(),
                (tick < 12).then_some(cell)
            );
        }
    }
    // Both miners see the removal. Only the winning recipient receives
    // the mining effect, even when both were looking at the same cell.
    for (index, id) in miners.into_iter().enumerate() {
        let view = realm.frame(&id, &mut Default::default())?;
        assert_eq!(view.resolved.through, 12);
        assert_eq!(
            view.mined
                .map(|edit| (edit.sequence, edit.cell, edit.state)),
            (index == 0).then_some((12, cell, Block::DiamondOre.state_id()))
        );
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "quarry", None)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(0, 120, -4), Block::Air);
    assert_eq!(layer.life.encounter.view(feet).rewards.len(), 1);
    let gems: Vec<_> = layer
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 264 => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(gems, [Stack::one(264)]);
    for (index, id) in miners.into_iter().enumerate() {
        realm.join(id, format!("Miner{}", id[0]), 2)?;
        assert!(realm.frame(&id, &mut Default::default())?.mined.is_none());
        let actor = &realm.explorers[&id];
        assert_eq!(
            actor.pack.items.belt[0].unwrap().damage(),
            u16::from(index == 0)
        );
        assert_eq!(actor.journal.mined.contains_key(&56), index == 0);
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 119., -3.5]);
    }
    for _ in 0..16 {
        realm.step();
    }
    let xp: Vec<_> = miners
        .iter()
        .map(|id| {
            let gear = &realm.explorers[id].gear;
            gear.levels * 7 + gear.progress
        })
        .collect();
    assert!((3..=7).contains(&xp[0]));
    assert_eq!(xp[1], 0);
    assert!(
        realm.layers[&Dimension::Overworld]
            .life
            .encounter
            .view(feet)
            .rewards
            .is_empty()
    );
    let gathered: u32 = miners
        .iter()
        .flat_map(|id| realm.explorers[id].pack.items.belt)
        .flatten()
        .filter(|s| s.id == 264)
        .map(|s| u32::from(s.count))
        .sum();
    assert_eq!(gathered, 1);
    Ok(())
}

#[test]
fn end_fight_restarts_and_returns_each_explorer_to_the_original_world() -> Result<()> {
    use rustcraft_survival::progress::Goal;
    use rustcraft_survival::{dragon::Phase, encounter::Ending};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "End through the looking glass", None)?;
    let first = [4; 32];
    let second = [9; 32];
    let (_, mut a) = realm.join(first, "Aster".into(), 2)?;
    let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
    let overworld = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    overworld.world.set(5, 110, 2, Block::Bookshelf);
    for x in 0..=1 {
        overworld.world.set(x, 119, 0, Block::EndPortal);
        overworld.world.set(x, 118, 0, Block::Stone);
    }
    realm.online.get_mut(&first).unwrap().player.feet = [0.5, 119., 0.5];
    realm.online.get_mut(&second).unwrap().player.feet = [1.5, 119., 0.5];
    realm.step();
    realm.step();
    assert_eq!(
        realm.frame(&first, &mut a)?.generator,
        Generator::CURRENT.end()
    );
    assert_eq!(
        realm
            .frame(&second, &mut b)?
            .encounter
            .dragon
            .as_ref()
            .unwrap()
            .health,
        200
    );
    let boss = realm
        .layers
        .get_mut(&Dimension::End)
        .unwrap()
        .life
        .encounter
        .dragon
        .as_mut()
        .unwrap();
    boss.shatter(2);
    boss.hit(40, true);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "different", None)?;
    let (arrival, mut a) = realm.join(first, "Aster".into(), 2)?;
    let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
    assert_eq!(arrival.dimension, Dimension::End);
    assert!(arrival.completed.has(Goal::End));
    assert!(!arrival.completed.has(Goal::Dragon));
    for id in [&first, &second] {
        let frame = realm.frame(id, &mut b)?;
        assert!(frame.explorer.journal.has(Goal::End));
        assert!(!frame.explorer.journal.has(Goal::DragonKill));
        let boss = frame.encounter.dragon.unwrap();
        assert_eq!(boss.health, 160);
        assert_eq!(boss.crystals & 4, 0);
    }
    for _ in 0..12 {
        realm.step();
    }
    realm
        .layers
        .get_mut(&Dimension::End)
        .unwrap()
        .life
        .encounter
        .dragon
        .as_mut()
        .unwrap()
        .hit(200, true);
    // Both players have returned to a saved fight. A builder places a
    // roof around the center shaft during the last phase.
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    let roof = (1..120)
        .rev()
        .find(|&y| layer.world.get(0, y, 0) == Block::EndStone)
        .unwrap()
        + 2;
    for x in -3..=3 {
        for z in -3..=3 {
            if (x, z) != (0, 0) {
                layer
                    .life
                    .change(&mut layer.world, [x, roof, z], Block::Obsidian);
            }
        }
    }
    for _ in 0..201 {
        realm.step();
    }
    let frame = realm.frame(&first, &mut a)?;
    assert_eq!(frame.encounter.dragon.unwrap().phase, Phase::Finished);
    // The fixture defeated the dragon without a player hit. Neither
    // watching the fight nor leaving the End confers that kill.
    assert!(!frame.explorer.journal.has(Goal::DragonKill));
    assert!(!frame.explorer.journal.has(Goal::Dragon));
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    let y = (1..120)
        .find(|&y| layer.world.get(1, y, 0) == Block::EndPortal)
        .unwrap();
    assert!(y > roof);
    assert_eq!(layer.world.get(1, roof, 0), Block::Obsidian);
    for dy in 1..=2 {
        assert_eq!(layer.world.get(1, y + dy, 0), Block::Air);
    }
    realm.online.get_mut(&first).unwrap().player.feet = [1.5, y as f32, 0.5];
    realm.step();
    let returned = realm.frame(&first, &mut a)?;
    assert_eq!(returned.generator, Generator::CURRENT);
    assert_eq!(returned.explorer.journey.ending, Ending::Reading);
    assert!(returned.explorer.journal.has(Goal::Dragon));
    assert!(!returned.explorer.journal.has(Goal::DragonKill));
    assert!(
        !realm
            .frame(&second, &mut b)?
            .explorer
            .journal
            .has(Goal::Dragon)
    );
    assert_eq!(
        realm.frame(&second, &mut b)?.generator,
        Generator::CURRENT.end()
    );
    realm.input(
        &first,
        Input {
            command: Some(Command::DismissEnding),
            ..Default::default()
        },
    )?;
    realm.step();
    assert_eq!(
        realm.frame(&first, &mut a)?.explorer.journey.ending,
        Ending::Seen
    );
    assert_eq!(
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(5, 110, 2),
        Block::Bookshelf
    );
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "different", None)?;
    let (arrival, mut a) = realm.join(first, "Aster".into(), 2)?;
    assert_eq!(arrival.dimension, Dimension::Overworld);
    assert!(arrival.completed.has(Goal::End));
    assert!(arrival.completed.has(Goal::Dragon));
    assert!(!arrival.completed.has(Goal::DragonKill));
    assert_eq!(
        realm.frame(&first, &mut a)?.explorer.journey.ending,
        Ending::Seen
    );
    assert_eq!(
        realm.layers[&Dimension::End]
            .life
            .encounter
            .dragon
            .as_ref()
            .unwrap()
            .phase,
        Phase::Finished
    );
    Ok(())
}
#[test]
fn defeated_end_city_sentries_stay_gone_after_unload_park_and_checkpoint() -> Result<()> {
    use Dimension::{End, Overworld};
    use rustcraft_survival::{
        Difficulty, Stack,
        life::{Body, Creature},
    };
    use rustcraft_voxel::ChunkPos;
    use std::collections::BTreeSet;

    const VISITOR: [u8; 32] = [8; 32];
    const SHIP: [f32; 3] = [-941.5, 65., -1199.5];
    const WALL: [f32; 3] = [-939.5, 66., -1199.5];
    let ship_chunk = ChunkPos::at(-940, -1200);
    let residents = |realm: &Realm| -> BTreeSet<_> {
        realm.layers[&End]
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Shulker)) && e.health != 0)
            .map(|e| e.id)
            .collect()
    };
    let cross = |realm: &mut Realm, from| {
        let world = &mut realm.layers.get_mut(&from).unwrap().world;
        world.set(0, 118, 0, Block::Stone);
        world.set(0, 119, 0, Block::EndPortal);
        realm
            .online
            .get_mut(&VISITOR)
            .unwrap()
            .relocate([0.5, 119., 0.5]);
        realm.step();
    };
    let advance = |realm: &mut Realm, ticks| {
        for _ in 0..ticks {
            realm.step();
        }
    };
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "3905553", None)?;
    for layer in realm.layers.values_mut() {
        layer.life.rules.difficulty = Difficulty::Peaceful;
    }
    let (_, mut baseline) = realm.join(VISITOR, "Fern".into(), 1)?;
    cross(&mut realm, Overworld);
    assert_eq!(
        realm.frame(&VISITOR, &mut baseline)?.generator,
        Generator::CURRENT.end()
    );
    let island = realm.online[&VISITOR].player.feet;
    realm.online.get_mut(&VISITOR).unwrap().relocate(SHIP);
    advance(&mut realm, 21);
    let mut survivors = residents(&realm);
    assert_eq!(survivors.len(), 8);
    let frame = realm.frame(&VISITOR, &mut baseline)?;
    let victim = frame
        .entities
        .iter()
        .find(|e| e.at == WALL && matches!(e.body, Body::Creature(Creature::Shulker)))
        .unwrap()
        .id;
    assert!(survivors.remove(&victim));
    realm.explorers.get_mut(&VISITOR).unwrap().pack.items.belt[0] = Some(Stack::one(276));
    for _ in 0..30 {
        realm.input(
            &VISITOR,
            Input {
                yaw: std::f32::consts::FRAC_PI_2,
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        advance(&mut realm, 10);
        if !residents(&realm).contains(&victim) {
            break;
        }
    }
    assert_eq!(realm.explorers[&VISITOR].journal.kills, 1);
    assert_eq!(residents(&realm), survivors);
    realm.online.get_mut(&VISITOR).unwrap().relocate(island);
    advance(&mut realm, 81);
    assert!(realm.layers[&End].world.loaded(ship_chunk).is_none());
    cross(&mut realm, End);
    assert_eq!(
        realm.frame(&VISITOR, &mut baseline)?.generator,
        Generator::CURRENT
    );
    realm.input(
        &VISITOR,
        Input {
            command: Some(Command::DismissEnding),
            ..Default::default()
        },
    )?;
    let parked = realm.layers[&End].life.time;
    advance(&mut realm, 3);
    assert_eq!(realm.layers[&End].life.time, parked);
    realm.checkpoint().write()?;
    drop(realm);

    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    let (arrival, mut baseline) = realm.join(VISITOR, "Fern".into(), 1)?;
    assert_eq!(arrival.dimension, Overworld);
    assert_eq!(realm.layers[&End].life.time, parked);
    assert_eq!(residents(&realm), survivors);
    advance(&mut realm, 81);
    cross(&mut realm, Overworld);
    assert_eq!(
        realm.frame(&VISITOR, &mut baseline)?.generator,
        Generator::CURRENT.end()
    );
    realm.online.get_mut(&VISITOR).unwrap().relocate(SHIP);
    advance(&mut realm, 41);
    assert_eq!(residents(&realm), survivors);
    Ok(())
}

#[test]
fn two_players_cross_seam_gate_independently_and_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "paired", None)?;
    let first = [1; 32];
    let second = [2; 32];
    let (_, mut cursor) = realm.join(first, "Traveler".into(), 2)?;
    let (_, mut other) = realm.join(second, "Builder".into(), 2)?;
    let src = [-16, 99, 15];
    let feet = [-15.5, 99., 15.5];
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .gates
        .push(portals::build_gate(&mut layer.world, src));
    layer.world.set(-18, 99, 15, Block::DiamondOre);
    realm.online.get_mut(&first).unwrap().player.feet = feet;
    realm.online.get_mut(&second).unwrap().player.feet = [-15.5, 99., 14.5];
    assert_eq!(realm.frame(&first, &mut cursor)?.peers.len(), 1);
    let pose = Input {
        yaw: 1.75,
        pitch: -0.38,
        slot: 6,
        ..Default::default()
    };
    realm.input(&first, pose)?;
    let still_facing = |player: rustcraft_voxel::player::Player| {
        assert_eq!(
            (player.yaw, player.pitch, player.slot),
            (pose.yaw, pose.pitch, usize::from(pose.slot))
        );
    };
    for _ in 0..80 {
        realm.step();
    }
    let frame = realm.frame(&first, &mut cursor)?;
    assert_eq!(frame.generator, Generator::CURRENT.nether());
    assert!(frame.peers.is_empty());
    assert!(realm.frame(&second, &mut other)?.peers.is_empty());
    still_facing(frame.player);
    // A no-input sample after arriving must not reset the restored pose.
    realm.step();
    let settled = realm.frame(&first, &mut cursor)?;
    still_facing(settled.player);
    let nether_feet = settled.player.feet;
    let layer = realm.layers.get_mut(&Dimension::Nether).unwrap();
    assert_eq!(
        layer.world.get(-2, nether_feet[1] as i32, 1),
        Block::NetherPortal
    );
    layer.world.set(1, 100, -1, Block::Bookshelf);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "another seed", None)?;
    let (resumed, mut cursor) = realm.join(first, "Traveler".into(), 2)?;
    assert_eq!(resumed.dimension, Dimension::Nether);
    still_facing(resumed.player);
    assert_eq!(resumed.player.feet, nether_feet);
    assert_eq!(
        realm
            .layers
            .get_mut(&Dimension::Nether)
            .unwrap()
            .world
            .get(1, 100, -1),
        Block::Bookshelf
    );
    let (_, mut other) = realm.join(second, "Builder".into(), 2)?;
    for _ in 0..4 {
        realm.step();
    }
    assert_eq!(
        realm.frame(&first, &mut cursor)?.generator,
        Generator::CURRENT.nether()
    );
    realm.explorers.get_mut(&first).unwrap().vitals.health = 0;
    realm.input(
        &first,
        Input {
            command: Some(Command::Respawn),
            ..Default::default()
        },
    )?;
    realm.step();
    let frame = realm.frame(&first, &mut cursor)?;
    assert_eq!(frame.explorer.journey.dimension, Dimension::Overworld);
    assert_eq!(frame.player.slot, 0, "respawning still starts a fresh life");
    assert_eq!(frame.generator, realm.frame(&second, &mut other)?.generator);
    assert_eq!(
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(-18, 99, 15),
        Block::DiamondOre
    );
    Ok(())
}

#[test]
fn two_guests_cannot_both_eat_the_last_serving() -> Result<()> {
    use rustcraft_voxel::{ChunkPos, World};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "64", None)?;
    let a = [7; 32];
    let b = [8; 32];
    let (arrival, mut left) = realm.join(a, "Rowan".into(), 2)?;
    let (_, mut right) = realm.join(b, "Ivy".into(), 2)?;
    let mut first = World::with_generator(arrival.seed, arrival.generator);
    let mut second = World::with_generator(arrival.seed, arrival.generator);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -6..=0 {
        layer.world.set(16, 118, z, Block::Stone);
        for y in 119..=122 {
            layer.world.set(16, y, z, Block::Air);
        }
    }
    layer.world.set(16, 119, -3, Block::cake(3));
    for (id, z) in [(a, 0.5), (b, -5.5)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([16.875, 119., z]);
        realm.explorers.get_mut(&id).unwrap().vitals.food = 10;
    }
    for remaining in [1, 0] {
        for (id, yaw) in [(a, 0.), (b, std::f32::consts::PI)] {
            realm.input(
                &id,
                Input {
                    yaw,
                    pitch: (-1.37_f32).atan2(3.),
                    command: Some(Command::Use),
                    ..Default::default()
                },
            )?;
        }
        realm.step();
        for (id, cursor, map) in [(a, &mut left, &mut first), (b, &mut right, &mut second)] {
            for patch in realm.frame(&id, cursor)?.patches {
                let states: Vec<_> = patch
                    .cells
                    .into_iter()
                    .map(|(idx, s)| (idx, Block::from_state_id(s).unwrap()))
                    .collect();
                assert!(map.apply_edits(
                    ChunkPos {
                        x: patch.x,
                        z: patch.z
                    },
                    &states
                ));
            }
            assert_eq!(map.get(16, 119, -3), Block::cake(remaining));
        }
        let mut food = [a, b].map(|id| realm.explorers[&id].vitals.food);
        food.sort();
        assert_eq!(food, if remaining == 1 { [12, 12] } else { [12, 14] });
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "another", None)?;
    assert_eq!(
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(16, 119, -3),
        Block::Air
    );
    Ok(())
}

#[test]
fn both_views_and_the_first_checkpoint_agree_on_a_lethal_drink() -> Result<()> {
    use rustcraft_survival::{Stack, life::Body};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Dawn", None)?;
    let owner = [1; 32];
    let witness = [2; 32];
    let (_, mut a) = realm.join(owner, "Explorer".into(), 2)?;
    let (_, mut b) = realm.join(witness, "Witness".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for (id, x) in [(owner, 0), (witness, 6)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x as f32 + 0.5, 116., 0.5]);
        layer.world.set(x, 115, 0, Block::Stone);
        for y in 116..120 {
            layer.world.set(x, y, 0, Block::Air);
        }
    }
    let actor = realm.explorers.get_mut(&owner).unwrap();
    actor.vitals.health = 10;
    actor.poison = 102;
    actor.gear.levels = 11;
    actor.gear.armor[0] = Some(Stack::one(298));
    actor.pack.items.belt[0] = Some(Stack {
        meta: 8236,
        ..Stack::one(373)
    });
    actor.pack.items.belt[1] = Some(Stack::one(264));
    realm.input(
        &owner,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    realm.step();
    for _ in 0..32 {
        let a = &realm.explorers[&owner];
        assert!(a.interaction.eating());
        assert_eq!(a.journal.deaths, 0);
        assert_eq!(a.pack.items.belt[0].unwrap().id, 373);
        realm.input(&owner, Input::default())?;
        realm.step();
    }

    let check = |frame: &crate::wire::Frame| {
        let mut drops = frame
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s.id),
                _ => None,
            })
            .collect::<Vec<_>>();
        drops.sort_unstable();
        assert_eq!(drops, [264, 298, 374]);
    };
    let dead = realm.frame(&owner, &mut a)?;
    assert_eq!(dead.explorer.vitals.health, 0);
    assert_eq!(dead.explorer.journal.deaths, 1);
    check(&dead);
    check(&realm.frame(&witness, &mut b)?);
    realm.checkpoint().write()?;
    drop(realm);

    let mut restored = Realm::open(dir.path(), "other", None)?;
    let (_, mut a) = restored.join(owner, "Explorer".into(), 2)?;
    let (_, mut b) = restored.join(witness, "Witness".into(), 2)?;
    restored.step();
    check(&restored.frame(&owner, &mut a)?);
    restored.input(
        &owner,
        Input {
            command: Some(Command::Respawn),
            ..Default::default()
        },
    )?;
    restored.step();
    let alive = restored.frame(&owner, &mut a)?.explorer;
    assert_eq!(alive.vitals.health, 20);
    assert_eq!(alive.poison, 0);
    assert_eq!(alive.journal.deaths, 1);
    assert_eq!(alive.gear.levels, 0);
    assert!(alive.pack.items.belt.iter().all(Option::is_none));
    assert!(alive.gear.armor.iter().all(Option::is_none));
    check(&restored.frame(&witness, &mut b)?);
    Ok(())
}

#[test]
fn sign_replacement_expires_every_old_editor_before_the_next_write() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Pier", None)?;
    let [first, second, maker] = [[1; 32], [2; 32], [3; 32]];
    let p = [0, 120, -2];
    let feet = [0.5, 119., 0.5];
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 118, 0, Block::Stone);
    layer.world.set(0, 120, -3, Block::Stone);
    layer.life.change(&mut layer.world, p, Block::WallSign);
    layer.life.furnishings.attachments.insert(p, [0, 120, -3]);
    layer
        .life
        .furnishings
        .set_sign(&mut layer.world, p, 0, b"original");
    let mut views = Vec::new();
    for id in [first, second, maker] {
        views.push(realm.join(id, format!("Guest{}", id[0]), 3)?.1);
        realm.online.get_mut(&id).unwrap().player.relocate(feet);
        if id != maker {
            realm.input(
                &id,
                Input {
                    command: Some(Command::Use),
                    ..Default::default()
                },
            )?;
        }
    }
    realm.step();
    for id in [first, second] {
        assert!(matches!(realm.explorers[&id].station,Station::Sign(q) if q==p));
    }
    // Two editors observed the same line. The first write to arrive wins,
    // even when neither editor had a chance to see the other's change.
    let mut expected = ['\0'; 15];
    for (dst, c) in expected.iter_mut().zip("original".chars()) {
        *dst = c;
    }
    for (id, letter) in [(first, 'a'), (second, 'b')] {
        realm.input(
            &id,
            Input {
                command: Some(Command::EditSign {
                    row: 0,
                    expected,
                    text: [letter; 15],
                }),
                ..Default::default()
            },
        )?;
        realm.step();
    }
    for (id, view) in [first, second].into_iter().zip(&mut views) {
        assert_eq!(
            realm.frame(&id, view)?.furnishings.signs[&p][0],
            "a".repeat(15)
        );
    }
    // Remove and place again without giving the original editors a tick
    // to see air. The replacement opens immediately for its own placer.
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    assert!(layer.life.change(&mut layer.world, p, Block::Air));
    let actor = realm.explorers.get_mut(&maker).unwrap();
    actor.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(323));
    let aim = rustcraft_survival::life::Aim {
        feet,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 120, -3], p)),
        can_place: true,
    };
    assert_eq!(
        layer
            .life
            .act(&mut layer.world, actor, aim, false, Some(Command::Use))
            .changed,
        Some(p)
    );
    for (id, row, c) in [(first, 0, 'x'), (second, 1, 'y'), (maker, 2, '水')] {
        realm.input(
            &id,
            Input {
                command: Some(Command::WriteSign(row, [c; 15])),
                ..Default::default()
            },
        )?;
    }
    realm.step();
    for (id, view) in [first, second, maker].into_iter().zip(&mut views) {
        let frame = realm.frame(&id, view)?;
        assert_eq!(
            frame.furnishings.signs[&p],
            ["", "", "水水水水水水水水水水水水水水水", ""]
        );
        assert_eq!(frame.furnishings.attachments[&p], [0, 120, -3]);
        assert_eq!(
            matches!(frame.explorer.station, Station::Sign(_)),
            id == maker
        );
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Pier", None)?;
    let (_, mut view) = realm.join(maker, "Maker".into(), 3)?;
    realm.input(
        &maker,
        Input {
            command: Some(Command::WriteSign(2, ['z'; 15])),
            ..Default::default()
        },
    )?;
    realm.step();
    let saved = realm.frame(&maker, &mut view)?;
    assert!(matches!(saved.explorer.station, Station::Closed));
    assert_eq!(saved.furnishings.signs[&p][2], "水".repeat(15));
    realm.input(
        &maker,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    realm.step();
    realm.input(
        &maker,
        Input {
            command: Some(Command::WriteSign(2, ['a'; 15])),
            ..Default::default()
        },
    )?;
    realm.step();
    assert_eq!(
        realm.frame(&maker, &mut view)?.furnishings.signs[&p][2],
        "a".repeat(15)
    );
    realm.leave(&maker);
    realm.join(maker, "Maker".into(), 3)?;
    assert!(matches!(realm.explorers[&maker].station, Station::Closed));
    Ok(())
}
