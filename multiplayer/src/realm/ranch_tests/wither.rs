use super::*;

#[test]
fn both_observers_resume_one_awakening_and_count_one_rose_per_victim() -> Result<()> {
    for mode in [Mode::Creative, Mode::Survival] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "364", None)?;
        game.mode = mode;
        let mut views = join(&mut game)?;
        let cow = pen(&mut game, Creature::Cow, Block::Air);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        let l = &mut layer.life;
        l.rules.mob_griefing = false;
        l.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        l.entities.iter_mut().find(|e| e.id == cow).unwrap().health = 1;
        l.summon_wither([1.5, 116., -1.5]);
        let boss = l.entities.last_mut().unwrap();
        boss.form = rustcraft_survival::life::Form::Wither { spawn_ticks: 2 };
        let id = boss.id;
        game.step();
        for t in 0..4 {
            if t == 1 || t == 3 {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            if t == 2 {
                game.step();
            }
            for (who, view) in &mut views {
                let f = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
                let e = f.entities.iter().find(|e| e.id == id).unwrap();
                assert!(matches!(e.body, Body::Creature(Creature::Wither)));
                assert_eq!(
                    (e.form.spawn_ticks(), e.health),
                    if t < 2 { (1, 100) } else { (0, 300) }
                );
                // A zero-health body remains visible during its defeat animation.
                assert_eq!(
                    f.entities.iter().any(|e| e.id == cow && e.health > 0),
                    t < 2
                );
                let flower = rustcraft_survival::placement::pick(Block::WitherRose).unwrap();
                let roses = f
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Drop(s) if s==flower))
                    .count();
                let vulnerable = mode == Mode::Survival;
                assert_eq!(
                    roses,
                    if t < 2 {
                        0
                    } else if vulnerable {
                        3
                    } else {
                        1
                    }
                );
                assert_eq!(
                    f.explorer.vitals.health,
                    if t >= 2 && vulnerable { 0 } else { 20 }
                );
            }
        }
    }
    Ok(())
}
