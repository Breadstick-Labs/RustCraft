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
        World::with_generator(info.seed, Generator::End),
        World::with_generator(info.seed, Generator::End),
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
        assert_eq!(frame.generator, Generator::End);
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
