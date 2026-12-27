use super::*;

#[test]
fn strider_control_is_private_but_passengers_and_tack_are_shared() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut observers = join(&mut game)?;
    let id = pen(&mut game, Creature::Strider, Block::Air);
    let hand = |game: &mut Realm, who: &Id, item| {
        game.explorers.get_mut(who).unwrap().pack.items.belt[0] = Some(Stack::one(item));
    };
    hand(&mut game, &SECOND, 329);
    press(&mut game, &SECOND, Command::Use)?;
    game.step();
    hand(&mut game, &SECOND, 707);
    press(&mut game, &SECOND, Command::Use)?;
    game.step();
    assert_eq!(game.explorers[&SECOND].mount, Some(Ride::Horse(id)));
    hand(&mut game, &FIRST, 707);
    let before = game.online[&SECOND].player.feet;
    press(&mut game, &FIRST, Command::Use)?;
    press(&mut game, &SECOND, Command::Use)?;
    game.step();
    assert!(game.online[&SECOND].player.feet[2] < before[2]);
    assert_eq!(game.explorers[&FIRST].mount, None);
    for (viewer, base) in &mut observers {
        let f = game.frame(viewer, base)?;
        assert!(f.horses.valid(&f.entities, &f.explorer, f.peers.len()));
        let shown = Frame::from_scene(f.decode_scene()?).unwrap();
        let m = shown.horses.animal(id).unwrap();
        assert_eq!(m.tack.saddle, Some(Stack::one(329)));
        assert_eq!(m.rider, Some(u8::from(*viewer == FIRST)));
        assert_eq!(
            shown.explorer.pack.items.belt[0],
            Some(Stack {
                meta: u64::from(*viewer == SECOND),
                ..Stack::one(707)
            })
        );
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "restored", None)?;
    for (viewer, mut base) in join(&mut game)? {
        let f = Frame::from_scene(game.frame(&viewer, &mut base)?.decode_scene()?).unwrap();
        assert_eq!(f.explorer.mount, None);
        assert_eq!(f.horses.animal(id).unwrap().rider, None);
        assert_eq!(
            f.horses.animal(id).unwrap().tack.saddle,
            Some(Stack::one(329))
        );
        assert_eq!(
            f.explorer.pack.items.belt[0],
            Some(Stack {
                meta: u64::from(viewer == SECOND),
                ..Stack::one(707)
            })
        );
    }
    Ok(())
}

#[test]
fn both_viewers_see_the_human_on_the_saddled_upper_strider() -> Result<()> {
    use Creature::Strider;
    use rustcraft_survival::life::Jockey;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mount = pen(&mut game, Strider, Block::Air);
    let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    l.entity([0.5, 117.7, -1.5], Body::Creature(Strider), 20);
    let rider = l.entities.last().unwrap().id;
    let pair = Jockey { mount, rider };
    let mut disk = serde_json::to_value(&*l)?;
    disk["jockeys"] = serde_json::json!([pair]);
    *l = serde_json::from_value(disk)?;
    assert!(l.valid_horses());
    for item in [329, 707] {
        game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(item));
        game.input(
            &SECOND,
            Input {
                pitch: 0.4,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
    }
    assert_eq!(game.explorers[&SECOND].mount, Some(Ride::Horse(rider)));
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, base) in &mut views {
            let f = game.frame(id, base)?;
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            assert_eq!(shown.horses.jockeys, [pair]);
            assert_eq!(shown.horses.animal(mount).unwrap().rider, None);
            let upper = shown.horses.animal(rider).unwrap();
            assert_eq!(upper.tack.saddle, Some(Stack::one(329)));
            assert_eq!(upper.rider, (!restart).then_some(u8::from(*id == FIRST)));
            assert_eq!(
                shown.explorer.mount,
                (!restart && *id == SECOND).then_some(Ride::Horse(rider))
            );
            if !restart {
                let mut bad = f.decode_scene()?;
                bad.frame
                    .horses
                    .animals
                    .iter_mut()
                    .find(|h| h.id == rider)
                    .unwrap()
                    .tack
                    .saddle = None;
                assert!(Frame::from_scene(bad).is_none());
            }
        }
    }
    Ok(())
}

#[test]
fn both_viewers_see_strider_jockeys_before_and_after_restart() -> Result<()> {
    use Creature::{Pigman, Strider};
    use rustcraft_survival::life::{Jockey, Weapon};
    for (body, height, pig) in [
        (Body::Creature(Pigman), 1., true),
        (Body::Young(Pigman), 1.5125, true),
        (Body::Young(Strider), 1.7, false),
        (Body::Creature(Strider), 1.7, false),
    ] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut views = join(&mut game)?;
        let mount = pen(&mut game, Strider, Block::Air);
        if pig {
            game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(329));
            press(&mut game, &SECOND, Command::Use)?;
            game.step();
        }
        let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let mut at = l.entities.iter().find(|e| e.id == mount).unwrap().at;
        at[1] += height;
        l.entity(at, body, 20);
        let e = l.entities.last_mut().unwrap();
        if pig {
            e.kit = e.kit.with_weapon(Weapon::FungusRod);
        }
        let pair = Jockey { mount, rider: e.id };
        let mut disk = serde_json::to_value(&*l)?;
        disk["jockeys"] = serde_json::json!([pair]);
        *l = serde_json::from_value(disk)?;
        assert!(l.valid_horses());
        for restart in [false, true] {
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            for (id, base) in &mut views {
                let f = game.frame(id, base)?;
                let shown = Frame::from_scene(f.decode_scene()?).unwrap();
                assert_eq!(shown.horses.jockeys, [pair]);
                assert_eq!(
                    shown.horses.animal(mount).unwrap().tack.saddle,
                    pig.then_some(Stack::one(329))
                );
                let r = shown.entities.iter().find(|e| e.id == pair.rider).unwrap();
                assert_eq!(r.weapon() == Weapon::FungusRod, pig);
                let mut bad = f.decode_scene()?;
                let e = bad
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == pair.rider)
                    .unwrap();
                e.at[1] += 0.125;
                assert!(Frame::from_scene(bad).is_none());
                if pig {
                    let mut bad = f.decode_scene()?;
                    bad.frame
                        .horses
                        .animals
                        .iter_mut()
                        .find(|h| h.id == mount)
                        .unwrap()
                        .tack
                        .saddle = None;
                    assert!(Frame::from_scene(bad).is_none());
                }
            }
        }
    }
    Ok(())
}
