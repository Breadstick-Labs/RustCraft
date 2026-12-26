use super::*;
use rustcraft_survival::life::Weapon;

#[test]
fn both_visitors_see_the_fortress_sword_but_only_the_target_withers() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "27", None)?;
    let mut views = join(&mut game)?;
    for (id, x) in [(FIRST, 93.5), (SECOND, 94.5)] {
        let explorer = game.explorers.get_mut(&id).unwrap();
        explorer.journey.teleported(Dimension::Nether);
        explorer.vitals.food = 15;
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 63., 127.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Nether).unwrap();
    for x in [77, 93, 109] {
        for z in [79, 95, 111] {
            layer.world.column(ChunkPos::at(x, z));
        }
    }
    layer.life.time = 19;
    layer.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
    layer.life.rules.spawn_monsters = true;
    game.step();
    let layer = game.layers.get_mut(&Dimension::Nether).unwrap();
    layer.life.rules.spawn_monsters = false;
    let e = layer
        .life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Creature(Creature::WitherSkeleton)))
        .unwrap();
    let [x, y, z] = e.at;
    let id = e.id;
    for (who, offset) in [(FIRST, 1.), (SECOND, 6.)] {
        game.online
            .get_mut(&who)
            .unwrap()
            .player
            .relocate([x, y, z + offset]);
    }
    game.step();
    for phase in 0..3 {
        if phase == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        } else if phase == 2 {
            // Withdraw both visitors along the bridge so the other
            // naturally spawned guards cannot land additional blows.
            for (who, x) in [(FIRST, 93.5), (SECOND, 94.5)] {
                game.online
                    .get_mut(&who)
                    .unwrap()
                    .player
                    .relocate([x, 63., 127.5]);
            }
            for _ in 0..41 {
                game.step();
            }
        }
        for (who, cursor) in &mut views {
            let display = Frame::from_scene(game.frame(who, cursor)?.decode_scene()?).unwrap();
            let expected = if *who == FIRST {
                if phase == 2 { 11 } else { 12 }
            } else {
                20
            };
            assert_eq!(display.explorer.vitals.health, expected, "phase {phase}");
            if phase < 2 {
                let guard = display.entities.iter().find(|e| e.id == id).unwrap();
                assert!(matches!(
                    guard.body,
                    Body::Creature(Creature::WitherSkeleton)
                ));
                assert_eq!(guard.weapon(), Weapon::StoneSword);
            }
        }
    }
    Ok(())
}
