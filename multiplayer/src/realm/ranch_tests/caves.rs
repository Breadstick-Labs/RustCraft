use super::*;

#[test]
fn both_players_see_the_cave_spider_but_only_the_victim_keeps_the_venom() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "73", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::CaveSpider, Block::Air);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([2.5, 116., 1.5]);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    life.set_world_time(18_000);
    for _ in 0..60 {
        game.step();
        if game.explorers[&FIRST].poison > 0 {
            break;
        }
    }
    for elapsed in 0..=1 {
        if elapsed == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            game.step();
        }
        for (who, cursor) in &mut views {
            let display = Frame::from_scene(game.frame(who, cursor)?.decode_scene()?).unwrap();
            let attacker = display.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(
                attacker.body,
                Body::Creature(Creature::CaveSpider)
            ));
            let actor = display.explorer;
            let expected = if *who == FIRST {
                (18, 140 - elapsed)
            } else {
                (20, 0)
            };
            assert_eq!((actor.vitals.health, actor.poison), expected);
        }
    }
    Ok(())
}
