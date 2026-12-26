use super::*;
use rustcraft_survival::life::{MobKit, Weapon};

#[test]
fn piglin_inspection_reaches_both_observers_and_survives_a_checkpoint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "Trade", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Piglin, Block::Air);
    let before = game.layers[&Dimension::Overworld]
        .life
        .entities
        .last()
        .unwrap()
        .kit;
    for (guest, _) in &views {
        game.explorers.get_mut(guest).unwrap().gear.armor[0] = Some(Stack::one(314));
    }
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(266));
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        assert_eq!(game.explorers[&FIRST].pack.items.belt[0], None);
        let resident = game.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .find(|e| e.id == id)
            .unwrap();
        assert_eq!(resident.kit, before);
        for (who, cursor) in &mut views {
            let raw = game.frame(who, cursor)?;
            let display = Frame::from_scene(raw.decode_scene()?).expect("valid inspection");
            let shown = display.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(u32::from(shown.kit), u32::from(before) | (1 << 19));
            assert_eq!(shown.weapon(), resident.weapon());
            assert!(shown.kit.inspecting_gold() && !shown.kit.keeping_gold());
            let extra =
                postcard::to_allocvec(&shown.kit)?.len() - postcard::to_allocvec(&before)?.len();
            assert!(extra <= 2);
            for invalid in 0..7 {
                let mut bad = raw.decode_scene()?;
                let e = bad.frame.entities.iter_mut().find(|e| e.id == id).unwrap();
                match invalid {
                    0 => e.health = 0,
                    1 => e.body = Body::Creature(Creature::PiglinBrute),
                    2 => e.body = Body::Young(Creature::Piglin),
                    3 => e.body = Body::Drop(Stack::one(266)),
                    4 => e.kit = MobKit::try_from(1 << 20).unwrap(),
                    5 => e.kit = e.kit.with_shell(true),
                    _ => e.id = 0,
                }
                assert!(Frame::from_scene(bad).is_none(), "{invalid}");
            }
            for flags in [1, 2, 3] {
                let mut child = raw.decode_scene()?;
                let e = child
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap();
                e.body = Body::Young(Creature::Piglin);
                e.kit = MobKit::try_from(flags << 19)
                    .unwrap()
                    .with_weapon(Weapon::Bare);
                assert!(Frame::from_scene(child).is_some());
            }
        }
    }
    for _ in 0..120 {
        game.step();
    }
    for (who, cursor) in &mut views {
        let display = Frame::from_scene(game.frame(who, cursor)?.decode_scene()?).unwrap();
        let shown = display.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(shown.kit, before);
    }
    Ok(())
}

#[test]
fn a_zombified_child_keeps_one_main_hand_in_both_frames_after_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "Gilded", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Piglin, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
    e.body = Body::Young(Creature::Piglin);
    e.kit = e.kit.with_left_handed(true);
    life.entity([0.5, 116., -1.5], Body::Drop(Stack::one(266)), 1);
    for _ in 0..301 {
        game.step();
    }
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (who, cursor) in &mut views {
            let raw = game.frame(who, cursor)?;
            let display = Frame::from_scene(raw.decode_scene()?).unwrap();
            let e = display.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(e.body, Body::Young(Creature::Pigman)));
            assert!(e.kit.left_handed() && e.kit.keeping_gold() && !e.kit.inspecting_gold());
            assert_eq!(e.weapon(), Weapon::Bare);
            for invalid in 0..7 {
                let mut bad = raw.decode_scene()?;
                let e = bad.frame.entities.iter_mut().find(|e| e.id == id).unwrap();
                match invalid {
                    0 => e.body = Body::Creature(Creature::Pigman),
                    1 => e.body = Body::Young(Creature::Zombie),
                    2 => e.kit = e.kit.with_weapon(Weapon::GoldenSword),
                    3 => e.kit = e.kit.with_shell(true),
                    4 => e.health = 0,
                    _ => {
                        e.kit = MobKit::try_from(if invalid == 5 { 1 << 19 } else { 3 << 19 })
                            .unwrap()
                            .with_weapon(Weapon::Bare)
                    }
                }
                assert!(Frame::from_scene(bad).is_none(), "{invalid}");
            }
        }
    }
    Ok(())
}
