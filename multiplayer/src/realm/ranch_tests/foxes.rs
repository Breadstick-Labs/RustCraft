use super::*;
use rustcraft_survival::life::MobSignal;

#[test]
fn fox_hunt_agrees_on_both_peers_after_two_restarts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let fox = pen(&mut game, Creature::Fox, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..=12 {
        for z in -4..=1 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..=122 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    let bait = [8.5, 116., -1.5];
    layer
        .life
        .entity(bait, Body::Creature(Creature::Chicken), 4);
    let hen = layer.life.entities.last().unwrap().id;
    let mut seen = [false; 3];
    for t in 1..=65 {
        // Keep the target fixed so a different roam choice cannot change the result.
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer
            .life
            .entities
            .iter_mut()
            .find(|e| e.id == hen)
            .unwrap()
            .at = bait;
        for id in [FIRST, SECOND] {
            game.input(
                &id,
                Input {
                    descend: true,
                    ..Default::default()
                },
            )?;
        }
        game.step();
        if t == 22 || t == 46 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        let life = &game.layers[&Dimension::Overworld].life;
        let authoritative = life.visible([0.5, 116., 0.5]);
        let hunter = authoritative.iter().find(|e| e.id == fox).unwrap();
        let prey = authoritative.iter().find(|e| e.id == hen).unwrap();
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?)
                .unwrap_or_else(|| panic!("invalid scene t{t} {:?}", f.entities));
            let get = |id| scene.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(get(fox).mob_signal(), hunter.mob_signal());
            assert!((get(fox).at[1] - hunter.at[1]).abs() < 0.01);
            assert_eq!(get(hen).health, prey.health);
        }
        seen[0] |= matches!(hunter.mob_signal(), MobSignal::Draw(0..=6)) && t >= 22;
        seen[1] |= matches!(hunter.mob_signal(), MobSignal::Draw(7..=19))
            && t >= 46
            && hunter.at[1] > 120.;
        if prey.health == 2 {
            seen[2] = true;
            break;
        }
    }
    assert_eq!(seen, [true; 3]);
    Ok(())
}

#[test]
fn fox_den_wakes_on_both_peers_after_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let fox = pen(&mut game, Creature::Fox, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.set_world_time(6000);
    layer.world.set(0, 118, -2, Block::Stone);
    for t in 1..=143 {
        if t == 141 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for id in [FIRST, SECOND] {
            game.input(
                &id,
                Input {
                    descend: id == FIRST || t < 143,
                    ..Default::default()
                },
            )?;
        }
        game.step();
        if t < 139 {
            continue;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let e = scene.entities.iter().find(|e| e.id == fox).unwrap();
            assert_eq!(
                e.fox_sleeping(),
                t < 143,
                "t={t}, id={id:?} {:?}",
                e.mob_signal()
            );
            assert!(!e.seated());
            assert!(!e.bonded());
        }
    }
    Ok(())
}

#[test]
fn fox_guard_reacts_only_to_a_real_pvp_hit() -> Result<()> {
    for (pvp, spear, armed) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, false),
        (true, false, true),
        (false, false, true),
    ] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        join(&mut game)?;
        game.configure(crate::host::RuleOptions {
            pvp: Some(pvp),
            difficulty: Some(rustcraft_survival::Difficulty::Normal),
            ..Default::default()
        });
        pen(&mut game, Creature::Fox, Block::Air);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer
            .life
            .entity([1.5, 116., -1.5], Body::Creature(Creature::Fox), 10);
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(199)
        });
        for t in 0..53 {
            if t <= 1 {
                game.online
                    .get_mut(&FIRST)
                    .unwrap()
                    .player
                    .relocate([0.5 + t as f32, 116., 0.5]);
            }
            game.input(
                &FIRST,
                Input {
                    descend: true,
                    pitch: -0.49,
                    command: (t < 2).then_some(Command::Use),
                    ..Default::default()
                },
            )?;
            game.input(
                &SECOND,
                Input {
                    descend: true,
                    ..Default::default()
                },
            )?;
            game.step();
        }
        let kit = game.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Young(Creature::Fox)))
            .expect("both adults were fed")
            .id;
        let blade = Stack {
            meta: 81,
            ..Stack::one(276)
        };
        if armed {
            let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
            for at in life.entities.iter().map(|e| e.at).collect::<Vec<_>>() {
                life.drop_stack(at, blade);
            }
            for _ in 0..16 {
                game.step();
            }
        }
        game.checkpoint().write()?;
        drop(game);
        game = Realm::open(dir.path(), "restored", None)?;
        let mut views = join(&mut game)?;
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([0.5, 116., -0.5]);
        game.online
            .get_mut(&FIRST)
            .unwrap()
            .player
            .relocate([0.5, 116., -2.5]);
        if spear {
            game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(536));
            // A jab requires a charged weapon after reconnecting.
            for _ in 0..24 {
                game.input(
                    &SECOND,
                    Input {
                        descend: true,
                        ..Default::default()
                    },
                )?;
                game.step();
            }
            game.online
                .get_mut(&FIRST)
                .unwrap()
                .player
                .relocate([0.5, 116., -3.]);
        }
        game.input(
            &SECOND,
            Input {
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        game.step();
        assert_eq!(game.explorers[&FIRST].vitals.health < 20, pvp);
        for _ in 0..10 {
            game.step();
        }
        assert_eq!(
            game.explorers[&SECOND].vitals.health < 20,
            pvp,
            "spear={spear} armed={armed}"
        );
        if armed {
            assert_eq!(
                game.explorers[&SECOND].vitals.health,
                if pvp { 12 } else { 20 }
            );
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let e = scene.entities.iter().find(|e| e.id == kit).unwrap();
            assert!(e.bonded() && !e.seated());
            if armed {
                assert_eq!(scene.village.fox_item(kit), Some(blade));
            }
            assert_eq!(
                matches!(e.mob_signal(), MobSignal::Follow | MobSignal::Strike(_)),
                pvp
            );
        }
    }
    Ok(())
}
