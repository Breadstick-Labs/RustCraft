//! A guest can change the pad while another is still on the home side.
use super::*;
use rustcraft_voxel::{ChunkPos, World, realms::END_ARRIVAL};

#[test]
fn delayed_arrival_repairs_the_pad_for_both_peers_after_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Delayed crossing", None)?;
    let (a, b) = ([41; 32], [42; 32]);
    realm.join(a, "Builder".into(), 2)?;
    realm.join(b, "Visitor".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..=3 {
        layer.world.set(x, 118, 0, Block::Stone);
    }
    layer.world.set(0, 119, 0, Block::EndPortal);
    realm
        .online
        .get_mut(&a)
        .unwrap()
        .player
        .relocate([0.5, 119., 0.5]);
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([3.5, 119., 0.5]);
    realm.step();
    let [x, y, z] = END_ARRIVAL;
    let pad = [x, y - 1, z];
    let builder = realm.online.get_mut(&a).unwrap();
    assert_eq!(builder.player.feet, [100.5, 50., 0.5]);
    builder.player.relocate([102.5, 50., 0.5]);
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    assert!(layer.life.change(&mut layer.world, pad, Block::Air));
    assert!(
        layer
            .life
            .change(&mut layer.world, [x, y, z + 1], Block::Bookshelf)
    );
    realm.step();
    realm.checkpoint().write()?;
    drop(realm);

    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let (info, mut left) = realm.join(a, "Builder".into(), 2)?;
    let (_, mut right) = realm.join(b, "Visitor".into(), 2)?;
    let mut worlds = [
        World::with_generator(info.seed, Generator::CURRENT.end()),
        World::with_generator(info.seed, Generator::CURRENT.end()),
    ];
    let apply = |world: &mut World, patch: crate::wire::Patch| {
        let edits = patch
            .cells
            .into_iter()
            .map(|(idx, s)| (idx, Block::from_state_id(s).unwrap()))
            .collect::<Vec<_>>();
        assert!(world.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &edits
        ));
    };
    for patch in realm.frame(&a, &mut left)?.patches {
        apply(&mut worlds[0], patch);
    }
    assert_eq!(worlds[0].get(x, y - 1, z), Block::Air);
    assert_eq!(realm.frame(&b, &mut right)?.generator, Generator::CURRENT);
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([0.5, 119., 0.5]);
    realm.step();
    for (i, (id, cursor)) in [(a, &mut left), (b, &mut right)].into_iter().enumerate() {
        let frame = realm.frame(&id, cursor)?;
        assert_eq!(frame.generator, Generator::CURRENT.end());
        assert_eq!(frame.peers.len(), 1);
        for patch in frame.patches {
            apply(&mut worlds[i], patch);
        }
        assert_eq!(worlds[i].get(x, y - 1, z), Block::Obsidian);
        assert_eq!(worlds[i].get(x, y, z + 1), Block::Bookshelf);
    }
    for _ in 0..40 {
        realm.step();
    }
    let guest = realm.frame(&b, &mut right)?;
    assert_eq!(guest.player.feet, [100.5, 50., 0.5]);
    assert!(guest.player.grounded());
    assert_eq!(guest.explorer.vitals.health, 20);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    assert_eq!(layer.world.get(x, y - 1, z), Block::Obsidian);
    assert_eq!(layer.world.get(x, y, z + 1), Block::Bookshelf);
    Ok(())
}

#[test]
fn new_and_saved_visitors_can_rejoin_a_built_over_origin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    let old = [51; 32];
    let (first, _) = game.join(old, "Builder".into(), 2)?;
    let [x, y, z] = first.player.feet.map(|v| v.floor() as i32);
    game.leave(&old);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    for dx in -2..=2 {
        layer.world.set(x + dx, y - 1, z, Block::Stone);
        for dy in 0..=2 {
            layer.world.set(x + dx, y + dy, z, Block::Air);
        }
    }
    for dy in 0..=1 {
        layer
            .life
            .change(&mut layer.world, [x, y + dy, z], Block::Stone);
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "ignored", None)?;
    for (id, name) in [(old, "Builder"), ([52; 32], "Newcomer")] {
        let (arrival, _) = game.join(id, name.into(), 2)?;
        let layer = &game.layers[&Dimension::Overworld];
        assert_ne!(arrival.player.feet, first.player.feet);
        assert!(!arrival.player.obstructed_by_edit(&layer.world));
        assert_eq!(layer.world.edited_block([x, y, z]), Some(Block::Stone));
        assert_eq!(layer.world.edited_block([x, y + 1, z]), Some(Block::Stone));
    }
    Ok(())
}

#[test]
fn end_return_and_respawn_avoid_lava_at_the_original_spawn() -> Result<()> {
    use rustcraft_survival::{Stack, encounter::Ending};
    for restart in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "77", None)?;
        let id = [51; 32];
        let (arrival, _) = game.join(id, "Traveler".into(), 2)?;
        let [x, y, z] = arrival.player.feet.map(|v| v.floor() as i32);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        for dx in -2..=2 {
            for dz in -2..=2 {
                layer.world.set(x + dx, y - 1, z + dz, Block::Stone);
                layer.world.set(x + dx, y, z + dz, Block::Stone);
                for dy in 1..=3 {
                    layer.world.set(x + dx, y + dy, z + dz, Block::Air);
                }
            }
        }
        layer.life.change(&mut layer.world, [x, y, z], Block::Lava);
        let layer = game.layers.get_mut(&Dimension::End).unwrap();
        layer.world.set(2, 115, 2, Block::Stone);
        layer.world.set(2, 116, 2, Block::EndPortal);
        let actor = game.explorers.get_mut(&id).unwrap();
        actor.journey.dimension = Dimension::End;
        actor.journey.ending = Ending::Seen;
        actor.pack.items.belt[0] = Some(Stack::one(264));
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([2.5, 116., 2.5]);
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "ignored", None)?;
            game.join(id, "Traveler".into(), 2)?;
        }
        game.step();
        let safe = game.online[&id].player.feet;
        assert_eq!(game.explorers[&id].journey.dimension, Dimension::Overworld);
        assert_ne!(safe, arrival.player.feet);
        for _ in 0..60 {
            game.step();
        }
        let actor = &game.explorers[&id];
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(264)));
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(x, y, z), Block::Lava);
        // Force a death separately to exercise the ordinary respawn route.
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate(arrival.player.feet);
        for _ in 0..60 {
            game.step();
            if game.explorers[&id].vitals.health == 0 {
                break;
            }
        }
        assert_eq!(game.explorers[&id].vitals.health, 0);
        game.input(
            &id,
            Input {
                command: Some(Command::Respawn),
                ..Default::default()
            },
        )?;
        game.step();
        assert_eq!(game.online[&id].player.feet, safe);
        for _ in 0..60 {
            game.step();
        }
        assert_eq!(game.explorers[&id].vitals.health, 20);
        assert_eq!(game.explorers[&id].journal.deaths, 1);
    }
    Ok(())
}

#[test]
fn a_previous_visits_pearl_cannot_pull_a_returning_player_off_target() -> Result<()> {
    use rustcraft_survival::Stack;
    for restart in [false, true] {
        for route in ["gate", "teleport", "respawn"] {
            let dir = tempfile::tempdir()?;
            let mut game = Realm::open(dir.path(), "77", None)?;
            let (a, b) = ([51; 32], [52; 32]);
            game.join(a, "Visitor".into(), 2)?;
            game.join(b, "Builder".into(), 2)?;
            let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
            layer
                .life
                .gates
                .push(portals::build_gate(&mut layer.world, [0, 110, 0]));
            for y in 110..=113 {
                for z in -4..=-2 {
                    layer.world.set(0, y, z, Block::Air);
                }
                layer.world.set(0, y, -5, Block::Stone);
                layer.world.set(20, y, 0, Block::Air);
            }
            layer.world.set(20, 109, 0, Block::Stone);
            game.online
                .get_mut(&a)
                .unwrap()
                .player
                .relocate([0.5, 110., 0.5]);
            game.online
                .get_mut(&b)
                .unwrap()
                .player
                .relocate([20.5, 110., 0.5]);
            game.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(Stack::one(368));
            for _ in 0..79 {
                game.step();
            }
            game.input(
                &a,
                Input {
                    command: Some(Command::Use),
                    ..Default::default()
                },
            )?;
            game.step();
            assert_eq!(game.explorers[&a].journey.dimension, Dimension::Nether);
            assert!(game.explorers[&a].pack.items.belt[0].is_none());
            // Builder keeps the other layer running until the pearl lands.
            for _ in 0..20 {
                game.step();
            }
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "ignored", None)?;
                game.join(a, "Visitor".into(), 2)?;
                game.join(b, "Builder".into(), 2)?;
            }
            let gate = game.online[&a].player.feet;
            match route {
                "gate" => {
                    let mut out = gate;
                    out[2] += 1.;
                    game.online.get_mut(&a).unwrap().player.relocate(out);
                    for _ in 0..80 {
                        game.step();
                    }
                    game.online.get_mut(&a).unwrap().player.relocate(gate);
                    for _ in 0..80 {
                        game.step();
                    }
                }
                "respawn" => {
                    let actor = game.explorers.get_mut(&a).unwrap();
                    actor.vitals.health = 0;
                    game.input(
                        &a,
                        Input {
                            command: Some(Command::Respawn),
                            ..Default::default()
                        },
                    )?;
                    game.step();
                }
                _ => game.teleport_to(a, b)?,
            }
            assert_eq!(game.explorers[&a].journey.dimension, Dimension::Overworld);
            let destination = game.online[&a].player.feet;
            let health = game.explorers[&a].vitals.health;
            game.step();
            assert_eq!(
                game.online[&a].player.feet, destination,
                "{route} restart={restart}"
            );
            assert_eq!(game.explorers[&a].vitals.health, health);
        }
    }
    Ok(())
}

#[test]
fn new_gate_checks_live_bodies_even_before_their_first_frame() -> Result<()> {
    for (present, x) in [(true, -13.5), (true, -14.05), (false, -13.5)] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Resident", None)?;
        let (a, b) = ([11; 32], [12; 32]);
        realm.join(a, "Visitor".into(), 2)?;
        let src = [-2, 116, -2];
        let dest = portals::scale_nether(src, false);
        let source = realm.layers.get_mut(&Dimension::Nether).unwrap();
        source
            .life
            .gates
            .push(portals::build_gate(&mut source.world, src));
        realm.explorers.get_mut(&a).unwrap().journey.dimension = Dimension::Nether;
        realm
            .online
            .get_mut(&a)
            .unwrap()
            .player
            .relocate([-1.5, 116., -1.5]);
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for ([u, y, z], _) in portals::gate_layout(dest) {
            layer
                .world
                .set(u, y, z, if y < 116 { Block::Obsidian } else { Block::Air });
        }
        for _ in 0..79 {
            realm.step();
        }
        // Arrive on the last tick. The second pose overlaps the pillar
        // with a shoulder even though the feet center is in another cell.
        realm.join(b, "Resident".into(), 2)?;
        let p = [x, 116., -15.5];
        realm.online.get_mut(&b).unwrap().player.relocate(p);
        if !present {
            realm.leave(&b);
        }
        realm.step();
        assert_eq!(realm.explorers[&a].journey.dimension, Dimension::Overworld);
        let gates = &realm.layers[&Dimension::Overworld].life.gates;
        assert_eq!(gates.len(), 1);
        assert_eq!(gates[0] != dest, present);
        if present {
            assert_eq!(realm.online[&b].player.feet, p);
        } else {
            realm.join(b, "Resident".into(), 2)?;
        }
        for id in [a, b] {
            assert!(
                !realm.online[&id]
                    .player
                    .obstructed_by_edit(&realm.layers[&Dimension::Overworld].world)
            );
        }
    }
    Ok(())
}

#[test]
fn frog_gate_opposite_crossings_move_each_frog_once_across_restart() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Frogs", None)?;
    let travelers = [
        ([1; 32], Dimension::Overworld),
        ([2; 32], Dimension::Nether),
    ];
    for (id, dim) in travelers {
        realm.join(id, format!("Player{}", id[0]), 2)?;
        let layer = realm.layers.get_mut(&dim).unwrap();
        layer
            .life
            .gates
            .push(portals::build_gate(&mut layer.world, [0, 99, 0]));
        realm.explorers.get_mut(&id).unwrap().journey.dimension = dim;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 99., 0.5]);
    }
    for _ in 0..79 {
        realm.step();
    }
    for (id, dim) in travelers {
        let life = &mut realm.layers.get_mut(&dim).unwrap().life;
        life.entity([1.5, 99., 0.5], Body::Creature(Creature::Frog), 7);
        life.entities.last_mut().unwrap().fleece = id[0];
    }
    realm.step();
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "", None)?;
    for (id, source) in travelers {
        let (resumed, mut cursor) = realm.join(id, format!("Player{}", id[0]), 2)?;
        assert_ne!(resumed.dimension, source);
        let frame = realm.frame(&id, &mut cursor)?;
        let frogs: Vec<_> = frame
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Frog)))
            .collect();
        assert_eq!(frogs.len(), 1);
        assert_eq!(
            (frogs[0].at, frogs[0].health, frogs[0].fleece),
            (resumed.player.feet, 7, id[0])
        );
    }
    Ok(())
}

#[test]
fn a_blocked_crossing_keeps_the_source_pack_until_a_fresh_attempt() -> Result<()> {
    use rustcraft_survival::{Stack, progress::Goal};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Full landing", None)?;
    let (a, b) = ([13; 32], [14; 32]);
    realm.join(a, "Visitor".into(), 2)?;
    realm.join(b, "Resident".into(), 2)?;
    let src = [0, 116, 0];
    let source = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    source
        .life
        .gates
        .push(portals::build_gate(&mut source.world, src));
    let start = [0.5, 116., 0.5];
    realm.online.get_mut(&a).unwrap().player.relocate(start);
    let actor = realm.explorers.get_mut(&a).unwrap();
    actor.station = Station::Pack;
    actor.pack.cursor = Some(Stack::one(264));
    actor.pack.grid.slots[0] = Some(Stack::one(17));
    for g in [
        Goal::Pack,
        Goal::Wood,
        Goal::Bench,
        Goal::Pick,
        Goal::Furnace,
        Goal::Iron,
        Goal::Diamonds,
    ] {
        assert!(actor.journal.award(g));
    }
    // Leave one possible build, with the resident in a future pillar.
    let dest = realm.layers.get_mut(&Dimension::Nether).unwrap();
    for x in -16i32..=16 {
        for z in -16i32..=16 {
            if x == 0 || z == 0 || x.abs() == z.abs() || (x.abs() <= 3 && z.abs() <= 2) {
                for y in 4..=125 {
                    dest.world.set(x, y, z, Block::Bedrock);
                }
            }
        }
    }
    for ([x, y, z], _) in portals::gate_layout(src) {
        dest.world
            .set(x, y, z, if y < 116 { Block::Obsidian } else { Block::Air });
    }
    realm.explorers.get_mut(&b).unwrap().journey.dimension = Dimension::Nether;
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([2.5, 116., 0.5]);
    for _ in 0..79 {
        realm.step();
    }
    use rustcraft_survival::life::{Body, Creature};
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entity([1.5, 116., 0.5], Body::Creature(Creature::Frog), 7);
    let frog = life.entities.last().unwrap().id;
    realm.step();
    realm.step();
    assert!(
        realm.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .any(|e| e.id == frog && matches!(e.body, Body::Creature(Creature::Frog)))
    );
    let actor = &realm.explorers[&a];
    assert_eq!(actor.journey.dimension, Dimension::Overworld);
    assert_eq!(realm.online[&a].player.feet, start);
    assert_eq!(actor.station, Station::Pack);
    assert_eq!(actor.pack.cursor, Some(Stack::one(264)));
    assert_eq!(actor.pack.grid.slots[0], Some(Stack::one(17)));
    assert!(!actor.journal.has(Goal::Nether));
    let dest = realm.layers.get_mut(&Dimension::Nether).unwrap();
    assert!(dest.life.gates.is_empty());
    for ([x, y, z], _) in portals::gate_layout(src) {
        assert_eq!(
            dest.world.get(x, y, z),
            if y < 116 { Block::Obsidian } else { Block::Air }
        );
    }
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([2.5, 116., 1.5]);
    realm
        .online
        .get_mut(&a)
        .unwrap()
        .player
        .relocate([0.5, 116., 1.5]);
    for _ in 0..10 {
        realm.step();
    }
    realm.online.get_mut(&a).unwrap().player.relocate(start);
    for _ in 0..80 {
        realm.step();
    }
    let actor = &realm.explorers[&a];
    assert_eq!(actor.journey.dimension, Dimension::Nether);
    assert!(actor.journal.has(Goal::Nether));
    assert_eq!(actor.station, Station::Closed);
    assert_eq!(actor.pack.cursor, None);
    assert_eq!(actor.pack.grid.slots[0], None);
    assert_eq!(
        actor.pack.items.belt[..2],
        [Some(Stack::one(17)), Some(Stack::one(264))]
    );
    Ok(())
}

#[test]
fn passage_simultaneous_respawns_share_one_saved_nether_charge() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Shared anchor", None)?;
    let peers = [([13; 32], "North"), ([14; 32], "South")];
    let site = [320, 100, 0];
    for (id, name) in peers {
        realm.join(id, name.into(), 2)?;
        realm.explorers.get_mut(&id).unwrap().anchor = Some(site);
    }
    let w = &mut realm.layers.get_mut(&Dimension::Nether).unwrap().world;
    w.set(320, 100, 0, Block::RespawnAnchor1);
    w.set(320, 99, -1, Block::Stone);
    w.set(320, 100, -1, Block::Air);
    w.set(320, 101, -1, Block::Air);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Other", None)?;
    for (id, name) in peers {
        realm.join(id, name.into(), 2)?;
        let a = realm.explorers.get_mut(&id).unwrap();
        assert_eq!(a.anchor, Some(site));
        a.vitals.health = 0;
        realm.input(
            &id,
            Input {
                command: Some(Command::Respawn),
                ..Default::default()
            },
        )?;
    }
    realm.step();
    let mut used = 0;
    for (id, _) in peers {
        let actor = &realm.explorers[&id];
        assert_eq!(actor.vitals.health, 20);
        if actor.journey.dimension == Dimension::Nether {
            used += 1;
            assert_eq!(realm.online[&id].player.feet, [320.5, 100., -0.5]);
            assert_eq!(actor.anchor, Some(site));
        } else {
            assert_eq!(actor.journey.dimension, Dimension::Overworld);
            assert_eq!(actor.anchor, None);
        }
    }
    assert_eq!(used, 1);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let w = &mut realm.layers.get_mut(&Dimension::Nether).unwrap().world;
    assert_eq!(w.get(320, 100, 0), Block::RespawnAnchor);
    Ok(())
}

#[test]
fn passage_anchor_explosion_hits_bystanders_once_on_either_side_of_actor_turn() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Blast", None)?;
    let peers = [([11; 32], -1), ([12; 32], 0), ([13; 32], 1)];
    for (id, x) in peers {
        realm.join(id, format!("Peer{}", id[0]), 3)?;
        let p = &mut realm.online.get_mut(&id).unwrap().player;
        p.relocate([x as f32 + 0.5, 110., 2.5]);
        p.yaw = 0.;
        p.pitch = 0.;
    }
    let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in -2..=2 {
        for z in -2..=3 {
            w.set(x, 109, z, Block::Obsidian);
            for y in 110..=113 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w.set(0, 111, 0, Block::RespawnAnchor1);
    realm.input(
        &[12; 32],
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    realm.step();
    assert_eq!(realm.layers[&Dimension::Overworld].life.blasts().len(), 1);
    for (id, _) in peers {
        let a = &realm.explorers[&id];
        assert_eq!(a.vitals.health, 0);
        assert_eq!(a.journal.deaths, 1);
    }
    Ok(())
}

#[test]
fn channel_support_edits_across_an_unloaded_boundary_reach_current_players() -> Result<()> {
    use rustcraft_survival::{alchemy::Effect, channel};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Channels", None)?;
    let id = [15; 32];
    realm.join(id, "Diver".into(), 1)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    let w = &mut layer.world;
    w.set(15, 185, 4, Block::BeaconSpeed);
    for x in 14..=16 {
        for z in 3..=5 {
            w.set(x, 184, z, Block::IronBlock);
        }
    }
    for x in 14..=16 {
        for y in 184..=186 {
            for z in 10..=12 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    w.set(15, 185, 11, Block::WetConduit);
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            if dx.abs().max(dz.abs()) == 2 {
                w.set(15 + dx, 185, 11 + dz, Block::Prismarine);
            }
        }
    }
    w.set(8, 184, 8, Block::Stone);
    w.set(8, 185, 8, Block::Water);
    realm.checkpoint().write()?;
    drop(realm);

    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let (_, mut cursor) = realm.join(id, "Diver".into(), 1)?;
    realm
        .online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([8.5, 185., 8.5]);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.time = 79;
    layer.world.unload(ChunkPos::at(16, 8));
    realm.step();
    let w = &realm.layers[&Dimension::Overworld].world;
    assert_eq!(w.loaded_block([16, 184, 4]), None);
    let frame = realm.frame(&id, &mut cursor)?;
    assert_eq!(frame.explorer.gear.active(Effect::Speed), Some(0));
    assert_eq!(frame.explorer.gear.active(Effect::ConduitPower), Some(0));
    assert_eq!(frame.explorer.movement_speed(false), 1.2);
    assert_eq!(frame.explorer.gear.active(Effect::WaterBreathing), Some(0));
    let mut peer = World::with_generator(w.seed(), frame.generator);
    for patch in frame.patches {
        let edits = patch
            .cells
            .into_iter()
            .map(|(i, s)| (i, Block::from_state_id(s).unwrap()))
            .collect::<Vec<_>>();
        assert!(peer.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &edits
        ));
    }
    let beacon = [15, 185, 4];
    let conduit = [15, 185, 11];
    assert_eq!(channel::beacon(&peer, beacon).tier, 0);
    assert_eq!(channel::conduit(&peer, conduit), 0);
    peer.get(8, 185, 8);
    assert_eq!(channel::beacon(&peer, beacon).tier, 1);
    assert_eq!(channel::conduit(&peer, conduit), 16);
    assert_eq!(peer.loaded_count(), 1);
    peer.set(16, 184, 4, Block::Air);
    peer.set(16, 185, 11, Block::Air);
    peer.unload(ChunkPos::at(16, 8));
    assert_eq!(channel::beacon(&peer, beacon).tier, 0);
    assert_eq!(channel::conduit(&peer, conduit), 0);
    assert_eq!(peer.loaded_count(), 1);
    Ok(())
}
