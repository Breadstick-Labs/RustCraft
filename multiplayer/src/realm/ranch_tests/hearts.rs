use super::*;
use rustcraft_survival::life::{DEATH_TICKS, MobSignal};
use std::f32::consts::PI;

#[test]
fn creaking_watch_and_release_reach_both_clients_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "1", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let (life, w) = (&mut layer.life, &mut layer.world);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = true;
    life.rules.advance_time = false;
    life.set_world_time(13000);
    for x in 3..=13 {
        for z in 2..=12 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let heart = [8, 117, 6];
    life.change(w, heart, Block::creaking_heart(1, 0, true));
    for y in [116, 118] {
        life.change(w, [8, y, 6], Block::PaleOakLog);
    }
    for _ in 0..30 {
        life.tick(w, &[[8.5, 116., 8.5]]);
    }
    let walker = life
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Creature(Creature::Creaking)))
        .unwrap();
    let resident = walker.id;
    let start = [6.5, 116., 5.5];
    walker.at = start;
    for step in 0..5 {
        if step == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if step == 3 {
            let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.life.change(&mut layer.world, heart, Block::Air);
        }
        for (id, z) in [(FIRST, 7.5), (SECOND, 11.5)] {
            game.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([6.5, 116., z]);
            game.input(
                &id,
                Input {
                    yaw: if id == SECOND && step < 2 { 0. } else { PI },
                    ..Default::default()
                },
            )?;
        }
        game.step();
        if step == 4 {
            for _ in 0..DEATH_TICKS {
                game.step();
            }
        }
        let layer = &game.layers[&Dimension::Overworld];
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?)
                .unwrap_or_else(|| panic!("step {step}, actors {:?}", f.entities));
            let body = scene.entities.iter().find(|e| e.id == resident);
            if step == 3 {
                // The defeat remains visible, with neither tether nor gaze.
                let dead = body.unwrap();
                assert_eq!(dead.health, 0);
                assert!(!dead.creaking_awake());
                assert!(!dead.creaking_frozen());
                continue;
            }
            if step == 4 {
                assert!(body.is_none());
                continue;
            }
            let body = body.unwrap();
            let host = layer
                .life
                .entities
                .iter()
                .find(|e| e.id == resident)
                .unwrap();
            assert_eq!(body.at, host.at);
            assert_eq!(body.at == start, step < 2);
            assert_eq!(body.creaking_frozen(), step < 2);
            assert!(body.creaking_awake());
            assert_eq!(
                body.mob_signal(),
                if step < 2 {
                    MobSignal::Rest
                } else {
                    MobSignal::Follow
                }
            );
        }
    }
    Ok(())
}
