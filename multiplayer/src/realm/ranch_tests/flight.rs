use super::harness::harness;
use super::*;

#[test]
fn a_blocked_promotion_keeps_the_same_position_for_driver_and_observer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let [_, (_, mut driver)] = join(&mut game)?;
    const VIEWER: Id = [3; 32];
    let mut viewer = game.join(VIEWER, "Watcher".into(), 3)?.1;
    let id = pen(&mut game, Creature::HappyGhast, Block::Air);
    for who in [FIRST, SECOND, VIEWER] {
        game.online
            .get_mut(&who)
            .unwrap()
            .player
            .relocate([0.5, 116., 1.5]);
    }
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(harness(11));
    for who in [FIRST, FIRST, SECOND] {
        press(&mut game, &who, Command::Use)?;
        game.step();
    }
    let old = game.online[&FIRST].player.feet;
    let next = game.online[&SECOND].player.feet;
    assert_ne!(old, next);
    let [x, y, z] = old.map(|n| n.floor() as i32);
    game.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(x, y + 1, z, Block::Stone);
    game.leave(&FIRST);
    for t in 0..14 {
        if t == 12 {
            game.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .set(x, y + 1, z, Block::Air);
        }
        game.step();
        let here = if t < 12 { next } else { old };
        let local = Frame::from_scene(game.frame(&SECOND, &mut driver)?.decode_scene()?).unwrap();
        let remote = Frame::from_scene(game.frame(&VIEWER, &mut viewer)?.decode_scene()?).unwrap();
        assert_eq!(local.horses.animal(id).unwrap().rider, Some(0));
        assert_eq!(local.player.feet, here);
        assert_eq!(remote.horses.animal(id).unwrap().rider, Some(1));
        assert_eq!(remote.peers[0].feet, here);
    }
    Ok(())
}

#[test]
fn four_flying_riders_keep_join_order_in_every_view_and_promote_on_leave() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let [a, b] = join(&mut game)?;
    const THIRD: Id = [3; 32];
    const FOURTH: Id = [4; 32];
    const FIFTH: Id = [5; 32];
    let crew = [
        (THIRD, "Three"),
        (SECOND, "Visitor"),
        (FOURTH, "Four"),
        (FIRST, "Farmer"),
    ];
    let mut observers = [
        a,
        b,
        (THIRD, game.join(THIRD, "Three".into(), 3)?.1),
        (FOURTH, game.join(FOURTH, "Four".into(), 4)?.1),
        (FIFTH, game.join(FIFTH, "Watcher".into(), 5)?.1),
    ];
    let id = pen(&mut game, Creature::HappyGhast, Block::Air);
    for (who, _) in &observers {
        game.online
            .get_mut(who)
            .unwrap()
            .player
            .relocate([0.5, 116., 1.5]);
    }
    game.explorers.get_mut(&THIRD).unwrap().pack.items.belt[0] = Some(harness(11));
    for who in [THIRD, THIRD, SECOND, FOURTH, FIRST, FIFTH] {
        press(&mut game, &who, Command::Use)?;
        game.step();
    }
    assert!(game.explorers[&FIFTH].mount.is_none());
    for (who, _) in crew {
        assert_eq!(
            game.explorers[&who].mount,
            Some(Ride::Horse(id)),
            "{}",
            who[0]
        );
    }
    for (viewer, base) in &mut observers {
        let f = game.frame(viewer, base)?;
        let shown = Frame::from_scene(f.decode_scene()?).unwrap();
        let [driver, right, back, left] = crew.map(|(who, name)| {
            if *viewer == who {
                0
            } else {
                1 + shown.peers.iter().position(|p| p.name == name).unwrap() as u8
            }
        });
        assert_eq!(shown.horses.animal(id).unwrap().rider, Some(driver));
        assert_eq!(shown.horses.rear, [(id, right), (id, back), (id, left)]);
        let at = shown.entities.iter().find(|e| e.id == id).unwrap().at;
        let seat = |n: u8| {
            if n == 0 {
                shown.player.feet
            } else {
                shown.peers[usize::from(n - 1)].feet
            }
        };
        for (n, [x, z]) in [
            (driver, [0., -1.7]),
            (right, [1.7, 0.]),
            (back, [0., 1.7]),
            (left, [-1.7, 0.]),
        ] {
            let p = seat(n);
            assert!(
                (p[0] - at[0] - x).abs() < 0.0001
                    && (p[1] - at[1] - 4.).abs() < 0.0001
                    && (p[2] - at[2] - z).abs() < 0.0001
            );
        }
        for extras in [
            vec![(id, driver)],
            vec![(id, back), (id, back)],
            vec![(id, u8::MAX)],
            vec![(id + 1, right)],
            vec![(id, right), (id, back), (id, left), (id, 0)],
        ] {
            let mut bad = f.decode_scene()?;
            bad.frame.horses.rear = extras;
            assert!(Frame::from_scene(bad).is_none());
        }
        let mut bad = f.decode_scene()?;
        bad.frame
            .horses
            .animals
            .iter_mut()
            .find(|a| a.id == id)
            .unwrap()
            .tack
            .armor = None;
        assert!(Frame::from_scene(bad).is_none());
    }
    let before = game.online[&THIRD].player.feet;
    game.leave(&THIRD);
    assert_eq!(game.online[&SECOND].player.feet, before);
    let f = game.frame(&SECOND, &mut observers[1].1)?;
    let shown = Frame::from_scene(f.decode_scene()?).unwrap();
    assert_eq!(shown.horses.animal(id).unwrap().rider, Some(0));
    assert_eq!(shown.horses.rear.len(), 2);
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "restored", None)?;
    for (who, mut view) in join(&mut game)? {
        let f = game.frame(&who, &mut view)?;
        let shown = Frame::from_scene(f.decode_scene()?).unwrap();
        assert_eq!(shown.explorer.mount, None);
        assert_eq!(shown.horses.animal(id).unwrap().tack.harness(), Some(11));
        assert_eq!(shown.horses.animal(id).unwrap().rider, None);
        assert!(shown.horses.rear.is_empty());
    }
    Ok(())
}
