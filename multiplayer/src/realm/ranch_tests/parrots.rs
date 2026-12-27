use super::*;
use rustcraft_survival::life::Feedback;

#[test]
fn both_peers_see_the_cookie_but_only_the_owner_gets_the_notice() -> Result<()> {
    for feeder in [FIRST, SECOND] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut views = join(&mut game)?;
        let bird = pen(&mut game, Creature::Parrot, Block::Air);
        let owner = game.explorers[&FIRST].owner;
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.entities.last_mut().unwrap().health = 6;
        let mut saved = serde_json::to_value(&*life)?;
        saved["environment"]["owner"] = serde_json::json!({bird.to_string():owner});
        saved["environment"]["sitting"] = serde_json::json!([bird]);
        *life = serde_json::from_value(saved)?;
        game.explorers.get_mut(&feeder).unwrap().pack.items.belt[0] = Some(Stack::one(357));
        game.input(
            &feeder,
            Input {
                pitch: -0.52,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        for step in 0..=8 {
            game.step();
            if step == 0 || step == 1 || step == 8 {
                for (peer, view) in &mut views {
                    let f = game.frame(peer, view)?;
                    let scene = Frame::from_scene(f.decode_scene()?).unwrap();
                    let e = scene.entities.iter().find(|e| e.id == bird).unwrap();
                    assert_eq!(e.health, 0);
                    assert_eq!(e.parrot_poison_age().is_some(), step < 7);
                    assert_eq!(e.pet_meal_age(), None);
                    assert_eq!(scene.explorer.journal.kills, u32::from(*peer == feeder));
                    if step > 0 {
                        assert_eq!(
                            scene.interaction.notice.map(|v| v.0),
                            (*peer == FIRST).then_some(Feedback::ParrotLost)
                        );
                    }
                }
            }
        }
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "restored", None)?;
        let mut views = join(&mut game)?;
        game.step();
        for (peer, view) in &mut views {
            let f = game.frame(peer, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            assert!(scene.entities.iter().all(|e| e.id != bird));
            assert_eq!(scene.interaction.notice, None);
            assert_eq!(scene.explorer.journal.kills, u32::from(*peer == feeder));
        }
    }
    Ok(())
}

#[test]
fn the_same_dancer_can_perch_and_release_once_for_both_clients() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let bird = pen(&mut game, Creature::Parrot, Block::Air);
    let owner = game.explorers[&FIRST].owner;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    life.entities.last_mut().unwrap().health = 6;
    life.entities.last_mut().unwrap().at = [2.5, 116., -1.5];
    layer.world.set(0, 117, -2, Block::Jukebox);
    let mut saved = serde_json::to_value(&*life)?;
    saved["environment"]["owner"] = serde_json::json!({bird.to_string():owner});
    *life = serde_json::from_value(saved)?;
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(2256));
    game.input(
        &FIRST,
        Input {
            pitch: -0.06,
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    for tick in 1..=124 {
        if tick == 4 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if (6..=101).contains(&tick) {
            let feet = game.online[&FIRST].player.feet;
            let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
            l.entities.iter_mut().find(|e| e.id == bird).unwrap().at = feet;
        }
        if tick == 123 {
            game.explorers.get_mut(&FIRST).unwrap().vitals.hit(1);
        }
        game.step();
        if matches!(tick, 2 | 5 | 101 | 122 | 123 | 124) {
            for (peer, view) in &mut views {
                let f = game.frame(peer, view)?;
                let scene = Frame::from_scene(f.decode_scene()?).unwrap();
                let mut birds = scene.entities.iter().filter(|e| e.id == bird);
                let e = birds.next().unwrap();
                assert!(birds.next().is_none());
                assert_eq!(e.parrot_dancing(), tick < 6, "t{tick}");
                assert_eq!(
                    e.parrot_shoulder(),
                    (101..=122).contains(&tick).then_some(true),
                    "t{tick}"
                );
            }
        }
    }
    Ok(())
}
