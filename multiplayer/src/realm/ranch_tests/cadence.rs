use super::*;
use rustcraft_survival::{Difficulty, life::MobSignal};

#[test]
fn both_players_see_one_zombie_restart_after_a_checkpoint() -> Result<()> {
    let direct = encounter(false)?;
    assert_eq!(direct, encounter(true)?);
    Ok(())
}

fn encounter(restore: bool) -> Result<Vec<u64>> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "11241", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Zombie, Block::Air);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([2.5, 116., 0.5]);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.difficulty = Difficulty::Normal;
    layer.life.rules.advance_time = false;
    layer.life.set_world_time(15_000);
    for z in -10..=-5 {
        layer.world.set(0, 115, z, Block::Stone);
        for y in 116..=120 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    layer.life.entities[0].at = [0.5, 116., -9.5];
    let mut swings = [Vec::new(), Vec::new()];
    for t in 1..=160 {
        game.step();
        for (i, (peer, view)) in views.iter_mut().enumerate() {
            let f = game.frame(peer, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let e = scene.entities.iter().find(|e| e.id == id).unwrap();
            if e.mob_signal() == MobSignal::Strike(0) {
                swings[i].push(t);
            }
        }
        if restore && swings[0].first().is_some_and(|first| t == first + 8) {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if swings[0].len() == 3 {
            break;
        }
    }
    assert_eq!(swings[0], swings[1]);
    let [turns, _] = swings;
    assert_eq!(turns.len(), 3, "{turns:?}");
    assert!((10..20).contains(&(turns[1] - turns[0])), "{turns:?}");
    assert_eq!(turns[2] - turns[1], 20);
    assert_eq!(game.explorers[&SECOND].vitals.health, 20);
    assert!(game.explorers[&FIRST].vitals.health < 20);
    Ok(turns)
}

#[test]
fn two_observers_keep_the_same_pair_of_approaching_zombies_across_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "11241", None)?;
    let mut views = join(&mut game)?;
    let left = pen(&mut game, Creature::Zombie, Block::Air);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([0.5, 116., -3.5]);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.difficulty = Difficulty::Normal;
    layer.life.rules.advance_time = false;
    layer.life.set_world_time(15_000);
    layer.life.entities[0].at = [-0.5, 116., 0.5];
    layer
        .life
        .entity([1.5, 116., 0.5], Body::Creature(Creature::Zombie), 20);
    let right = layer.life.entities.last().unwrap().id;
    let mut saved = false;
    let mut struck = [false; 2];
    for _ in 0..65 {
        game.step();
        let mut first = None;
        for (peer, view) in &mut views {
            let scene = Frame::from_scene(game.frame(peer, view)?.decode_scene()?).unwrap();
            let pair = [left, right].map(|id| {
                let e = scene.entities.iter().find(|e| e.id == id).unwrap();
                (e.at, e.mob_signal())
            });
            if let Some(prior) = first {
                assert_eq!(prior, pair);
            }
            first = Some(pair);
            // A real victim can move after the first hit. Follow the
            // attackers and their swings rather than a fixed world point.
            for (seen, (_, pose)) in struck.iter_mut().zip(pair) {
                *seen |= pose == MobSignal::Strike(0);
            }
        }
        if !saved && struck.contains(&true) {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            saved = true;
        }
    }
    assert!(saved && struck == [true, true], "{struck:?}");
    assert_eq!(game.explorers[&SECOND].vitals.health, 20);
    assert!(game.explorers[&FIRST].vitals.health < 20);
    Ok(())
}

#[test]
fn juvenile_repeat_survives_a_host_restart_and_moves_only_the_victims_health() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "11241", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Zombie, Block::Air);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([2.5, 116., 1.5]);
    game.explorers.get_mut(&FIRST).unwrap().vitals.food = 15;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.difficulty = Difficulty::Normal;
    layer.life.rules.advance_time = false;
    layer.life.set_world_time(15_000);
    for z in -36..=-5 {
        layer.world.set(0, 115, z, Block::Stone);
        for y in 116..=120 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    layer.life.entities[0].body = Body::Young(Creature::Zombie);
    layer.life.entities[0].at = [0.5, 116., -34.5];
    let mut swings = Vec::new();
    for tick in 1..=245 {
        if !swings.is_empty() {
            game.online
                .get_mut(&FIRST)
                .unwrap()
                .player
                .relocate([0.5, 116., 1.5]);
        }
        game.step();
        if tick < 100 {
            continue;
        }
        let mut first = None;
        for (who, view) in &mut views {
            let frame = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
            let e = frame.entities.iter().find(|e| e.id == id).unwrap();
            if *who == FIRST {
                first = Some((e.at, e.mob_signal()));
                if e.mob_signal() == MobSignal::Strike(0) {
                    swings.push(tick);
                }
                assert_eq!(frame.explorer.vitals.health, 20 - swings.len() as u8 * 3);
            } else {
                assert_eq!(first, Some((e.at, e.mob_signal())));
                assert_eq!(frame.explorer.vitals.health, 20);
            }
        }
        if swings.first() == Some(&tick) {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if swings.len() == 3 {
            break;
        }
    }
    assert_eq!(swings.len(), 3, "{swings:?}");
    assert_eq!(swings[1] - swings[0], 20, "{swings:?}");
    assert_eq!(swings[2] - swings[1], 20);
    Ok(())
}
