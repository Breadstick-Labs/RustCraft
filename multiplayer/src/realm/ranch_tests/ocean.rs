//! Authority, relative seats, and disk custody through the public frame codec.
use super::*;

fn tame(game: &mut Realm, kind: Creature) -> u64 {
    let id = pen(game, kind, Block::Water);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let (life, w) = (&mut layer.life, &mut layer.world);
    for x in -4..=4 {
        for z in -20..=2 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=123 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    life.entities.last_mut().unwrap().health = 15;
    let keeper = game.explorers.get_mut(&FIRST).unwrap();
    keeper.reset_fall();
    let aim = Aim {
        feet: [0.5, 116., 0.5],
        direction: [0., -0.52, -0.854],
        hit: None,
        slot: 0,
        can_place: false,
    };
    keeper.pack.items.belt[0] = Some(Stack {
        count: 64,
        ..Stack::one(518)
    });
    for _ in 0..64 {
        life.time += 1;
        life.act(w, keeper, aim, false, Some(Command::Use));
        if life
            .visible(aim.feet)
            .iter()
            .any(|e| e.id == id && e.bonded())
        {
            keeper.pack.items.belt[0] = None;
            return id;
        }
    }
    panic!("Could not tame {kind:?}");
}

#[test]
fn nautilus_visitor_controls_the_seat_and_restart_returns_it_empty() -> Result<()> {
    for kind in [Creature::Nautilus, Creature::ZombieNautilus] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut views = join(&mut game)?;
        let id = tame(&mut game, kind);
        let visitor = game.explorers.get_mut(&SECOND).unwrap();
        visitor.reset_fall();
        visitor.pack.items.belt[0] = Some(Stack::one(329));
        visitor.pack.items.belt[1] = Some(Stack::one(530));
        for slot in 0..=2 {
            game.input(
                &SECOND,
                Input {
                    command: Some(Command::Use),
                    pitch: -0.55,
                    slot,
                    ..Default::default()
                },
            )?;
            game.step();
        }
        assert_eq!(game.explorers[&SECOND].mount, Some(Ride::Horse(id)));
        let position = game.online[&SECOND].player.feet;
        for i in 0..10 {
            game.input(
                &SECOND,
                Input {
                    pitch: 0.4,
                    jump: i < 9,
                    movement: [0, 1],
                    ..Default::default()
                },
            )?;
            game.input(
                &FIRST,
                Input {
                    movement: [0, -1],
                    ..Default::default()
                },
            )?;
            game.step();
        }
        let launch = game.online[&SECOND].player.feet;
        assert!(
            launch[1] > position[1] + 0.6 && launch[2] < position[2] - 1.8,
            "{position:?} to {launch:?}"
        );
        for restart in [false, true] {
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            for (viewer, view) in &mut views {
                let mut raw = game.frame(viewer, view)?;
                let f = Frame::from_scene(raw.decode_scene()?).unwrap();
                let slot = raw.horses.animals.iter_mut().find(|a| a.id == id).unwrap();
                slot.tack.armor = Some(Stack::one(514));
                assert!(Frame::from_scene(raw.decode_scene()?).is_none());
                let e = f.entities.iter().find(|e| e.id == id).unwrap();
                assert!(e.bonded());
                assert!(matches!(e.body, Body::Creature(k) if k == kind));
                let shell = f.horses.animal(id).unwrap();
                assert!(shell.tame);
                assert_eq!(shell.tack.saddle, Some(Stack::one(329)));
                assert_eq!(shell.tack.armor, Some(Stack::one(530)));
                assert_eq!(
                    shell.rider,
                    (!restart).then_some(u8::from(*viewer == FIRST))
                );
                assert_eq!(
                    f.explorer.mount,
                    (!restart && *viewer == SECOND).then_some(Ride::Horse(id))
                );
                if !restart {
                    assert!((launch[1] - e.at[1] - 1.1375).abs() < 1e-5);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn nautilus_jockey_keeps_both_ids_the_trident_and_the_shell_for_both_viewers() -> Result<()> {
    use rustcraft_survival::life::{Jockey, Weapon};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mount = pen(&mut game, Creature::ZombieNautilus, Block::Water);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    let body = life.entities.last_mut().unwrap();
    body.health = 15;
    body.paint(1);
    let [x, y, z] = body.at;
    life.entity([x, y + 0.4375, z], Body::Creature(Creature::Drowned), 20);
    let e = life.entities.last_mut().unwrap();
    e.kit = e.kit.with_weapon(Weapon::Trident).with_shell(true);
    let rider = e.id;
    let pair = Jockey { mount, rider };
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = serde_json::json!([pair]);
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let full = Frame::from_scene(f.decode_scene()?).expect("valid coral jockey");
            assert_eq!(full.horses.jockeys, [pair]);
            let mount = full.entities.iter().find(|e| e.id == mount).unwrap();
            let spear = full.entities.iter().find(|e| e.id == rider).unwrap();
            assert_eq!(mount.form.coat(), 1);
            assert!(!mount.bonded());
            assert!(spear.carries_shell());
            assert_eq!(spear.weapon(), Weapon::Trident);
            for mode in 0..3 {
                let mut bad = f.decode_scene()?;
                let e = bad
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == rider)
                    .unwrap();
                match mode {
                    0 => e.body = Body::Young(Creature::Drowned),
                    1 => e.kit = e.kit.with_weapon(Weapon::FishingRod),
                    _ => e.at[1] += 0.125,
                }
                assert!(Frame::from_scene(bad).is_none());
            }
        }
    }
    Ok(())
}
