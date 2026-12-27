use super::*;

const THIRD: Id = [3; 32];

#[test]
fn camel_passengers_add_one_count_plus_a_mount_and_peer_per_pair() -> Result<()> {
    use rustcraft_survival::life::horses::HorseView;
    let mut view = HorseView::default();
    let old = postcard::to_allocvec(&(&view.cages, &view.animals, &view.jockeys))?.len();
    assert_eq!(postcard::to_allocvec(&view)?.len() - old, 1);
    view.rear.push((u64::MAX, 2));
    assert_eq!(postcard::to_allocvec(&view)?.len() - old, 12);
    Ok(())
}

#[test]
fn camel_driver_and_passenger_have_relative_indexes_promote_and_leave_on_restart() -> Result<()> {
    for kind in [Creature::Camel, Creature::CamelHusk] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let [a, b] = join(&mut game)?;
        let mut observers = [a, b, (THIRD, game.join(THIRD, "Watcher".into(), 3)?.1)];
        let id = pen(&mut game, kind, Block::Air);
        game.online
            .get_mut(&THIRD)
            .unwrap()
            .player
            .relocate([2., 116., 0.5]);
        game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(329));
        // Reverse ID order relative to the seats. The visitor drives.
        for who in [SECOND, SECOND, FIRST] {
            press(&mut game, &who, Command::Use)?;
            game.step();
        }
        let mount = Some(Ride::Horse(id));
        assert_eq!(game.explorers[&SECOND].mount, mount);
        assert_eq!(game.explorers[&FIRST].mount, mount);
        for &source in &[FIRST, SECOND] {
            let hp = game.explorers[&FIRST].vitals.health;
            let other = game.explorers[&SECOND].vitals.health;
            let driver = source == SECOND;
            game.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .rules
                .pvp = true;
            game.input(
                &source,
                Input {
                    yaw: if driver { std::f32::consts::PI } else { 0. },
                    command: Some(Command::Attack),
                    ..Default::default()
                },
            )?;
            game.step();
            assert_eq!(game.explorers[&FIRST].vitals.health, hp);
            assert_eq!(game.explorers[&SECOND].vitals.health, other);
        }
        for (viewer, baseline) in &mut observers {
            let f = game.frame(viewer, baseline)?;
            assert!(
                f.horses.valid(&f.entities, &f.explorer, f.peers.len()),
                "{} {:?} {:?}",
                viewer[0],
                f.horses,
                f.explorer.mount
            );
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            let relative = |id: Id, name: &str| {
                if *viewer == id {
                    0
                } else {
                    1 + shown.peers.iter().position(|p| p.name == name).unwrap() as u8
                }
            };
            let front = relative(SECOND, "Visitor");
            let rear = relative(FIRST, "Farmer");
            assert_eq!(shown.horses.animal(id).unwrap().rider, Some(front));
            assert_eq!(shown.horses.rear, [(id, rear)]);
            let seat = |n: u8| {
                if n == 0 {
                    shown.player.feet
                } else {
                    shown.peers[usize::from(n - 1)].feet
                }
            };
            let at = shown.entities.iter().find(|e| e.id == id).unwrap().at;
            for (index, d) in [(front, 0.5), (rear, 0.7)] {
                let pos = seat(index);
                assert!((pos[1] - at[1] - 1.4).abs() < 0.0001);
                assert!(((pos[0] - at[0]).hypot(pos[2] - at[2]) - d).abs() < 0.0001);
            }
            for links in [
                vec![(id, front)],
                vec![(id, rear), (id, rear)],
                vec![(id, 255)],
                vec![(999, rear)],
            ] {
                let mut bad = f.decode_scene()?;
                bad.frame.horses.rear = links;
                assert!(Frame::from_scene(bad).is_none());
            }
            let mut bad = f.decode_scene()?;
            bad.frame
                .horses
                .animals
                .iter_mut()
                .find(|m| m.id == id)
                .unwrap()
                .rider = None;
            assert!(Frame::from_scene(bad).is_none());
        }
        let before = game.online[&SECOND].player.feet;
        game.leave(&SECOND);
        assert_eq!(game.online[&FIRST].player.feet, before);
        let mut returned = game.join(SECOND, "Visitor".into(), 3)?.1;
        let fresh = game.frame(&SECOND, &mut returned)?;
        assert_eq!(fresh.explorer.mount, None);
        assert_eq!(fresh.horses.animal(id).unwrap().rider, Some(1));
        assert!(fresh.horses.rear.is_empty());
        game.input(
            &FIRST,
            Input {
                movement: [0, 1],
                ..Default::default()
            },
        )?;
        game.step();
        assert!(game.online[&FIRST].player.feet[2] < before[2]);
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "restored", None)?;
        for (viewer, mut baseline) in join(&mut game)? {
            let f = game.frame(&viewer, &mut baseline)?;
            assert!(Frame::from_scene(f.decode_scene()?).is_some());
            assert_eq!(f.explorer.mount, None);
            assert!(f.horses.rear.is_empty());
            let m = f.horses.animal(id).unwrap();
            assert_eq!(m.rider, None);
            assert_eq!(m.tack.saddle, Some(Stack::one(329)));
        }
    }
    Ok(())
}

#[test]
fn player_and_monster_share_a_camel_until_disconnect_or_restart() -> Result<()> {
    use rustcraft_survival::life::{Jockey, Weapon};
    for (disconnect, blocked) in [(false, false), (true, false), (false, true), (true, true)] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut viewers = join(&mut game)?;
        let mount = pen(&mut game, Creature::CamelHusk, Block::Air);
        let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let [x, y, z] = l.entities.last().unwrap().at;
        l.entity([x, y + 1.3, z + 0.5], Body::Creature(Creature::Husk), 20);
        let e = l.entities.last_mut().unwrap();
        e.kit = e.kit.with_weapon(Weapon::IronSpear);
        let pair = Jockey { mount, rider: e.id };
        let mut data = serde_json::to_value(&*l)?;
        data["jockeys"] = serde_json::json!([pair]);
        *l = serde_json::from_value(data)?;
        assert!(l.valid_horses());
        game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(329));
        for id in [SECOND, SECOND, FIRST] {
            press(&mut game, &id, Command::Use)?;
            game.step();
        }
        assert_eq!(game.explorers[&SECOND].mount, Some(Ride::Horse(mount)));
        assert_eq!(game.explorers[&FIRST].mount, None);
        for (id, base) in &mut viewers {
            let f = game.frame(id, base)?;
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            assert_eq!(shown.horses.jockeys, [pair]);
            let n = u8::from(*id == FIRST);
            assert_eq!(shown.horses.animal(mount).unwrap().rider, Some(n));
            assert!(shown.horses.rear.is_empty());
            let mut bad = f.decode_scene()?;
            bad.frame.horses.rear.push((mount, 1 - n));
            assert!(Frame::from_scene(bad).is_none());
            let mut bad = f.decode_scene()?;
            bad.frame
                .entities
                .iter_mut()
                .find(|e| e.id == pair.rider)
                .unwrap()
                .at[1] += 0.05;
            assert!(Frame::from_scene(bad).is_none());
        }
        if blocked {
            game.input(
                &SECOND,
                Input {
                    yaw: std::f32::consts::FRAC_PI_2,
                    ..Default::default()
                },
            )?;
            game.step();
            let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
            let [x, y, z] = layer
                .life
                .entities
                .iter()
                .find(|e| e.id == mount)
                .unwrap()
                .at;
            let roof = [
                x.floor() as i32,
                y.floor() as i32 + 3,
                (z + 0.7).floor() as i32,
            ];
            assert!(layer.life.change(&mut layer.world, roof, Block::Stone));

            let mut cold = Layer::new(World::new(42), layer.life.clone());
            let actor = &game.explorers[&SECOND];
            let player = &game.online[&SECOND].player;
            let mut stale = actor.clone();
            stale.owner = game.explorers[&FIRST].owner;
            cold.prepare_camel_exit(&stale, player);
            cold.prepare_camel_exit(&Explorer::default(), player);
            let mut remote = *player;
            remote.relocate([256., 116., 256.]);
            cold.prepare_camel_exit(actor, &remote);
            assert_eq!(cold.world.loaded_count(), 0);
            cold.prepare_camel_exit(actor, player);
            assert!((1..=4).contains(&cold.world.loaded_count()));
        }
        let expected = (!blocked).then_some(pair);
        if disconnect {
            game.leave(&SECOND);
            let f = game.frame(&FIRST, &mut viewers[0].1)?;
            assert!(Frame::from_scene(f.decode_scene()?).is_some());
            assert_eq!(f.horses.animal(mount).unwrap().rider, None);
            assert_eq!(f.horses.jockeys, expected.as_slice());
        }
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "restored", None)?;
        for (viewer, mut base) in join(&mut game)? {
            let f = game.frame(&viewer, &mut base)?;
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            assert_eq!(
                shown.horses.jockeys,
                expected.as_slice(),
                "{disconnect} {blocked}"
            );
            let h = shown.horses.animal(mount).unwrap();
            assert_eq!(h.rider, None);
            assert_eq!(h.tack.saddle, Some(Stack::one(329)));
            let pos = |id| shown.entities.iter().find(|e| e.id == id).unwrap().at;
            let [x, y, z] = pos(mount);
            if blocked {
                let [a, b, c] = pos(pair.rider);
                assert!((a - x).abs().max((c - z).abs()) >= 1.15);
                assert_eq!(b, y);
            } else {
                assert_eq!(pos(pair.rider), [x, y + 1.3, z + 0.5]);
            }
        }
    }
    Ok(())
}

#[test]
fn a_desert_meeting_point_has_the_same_camel_for_both_peers_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "3905553", None)?;
    let mut id = None;
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
        }
        let mut views = join(&mut game)?;
        for (viewer, x) in [(FIRST, -1335.5), (SECOND, -1333.5)] {
            game.online
                .get_mut(&viewer)
                .unwrap()
                .relocate([x, 74., 40.5]);
        }
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.column(ChunkPos::at(-1336, 40));
        layer.life.time = if restart { 39 } else { 19 };
        layer.life.set_world_time(18_000);
        layer.life.rules.spawn_monsters = false;
        game.step();
        for (viewer, baseline) in &mut views {
            let f = game.frame(viewer, baseline)?;
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            let mut camels = shown
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Camel)));
            let camel = camels.next().expect("meeting point camel");
            assert!(camels.next().is_none());
            assert_eq!(camel.id, *id.get_or_insert(camel.id));
            let [x, y, z] = camel.at;
            assert!((x + 1335.5).hypot(z - 40.5) < 0.5 && (y - 68.).abs() < 0.1);
        }
    }
    Ok(())
}
