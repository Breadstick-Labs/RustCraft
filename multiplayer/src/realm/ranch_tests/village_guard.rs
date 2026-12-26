use super::*;

#[test]
fn both_visitors_see_the_same_sleepers_and_guard_after_restarts() -> Result<()> {
    use Creature::{IronGolem, Villager};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    for id in [FIRST, SECOND] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 1.5]);
    }
    let dim = Dimension::Overworld;
    let layer = game.layers.get_mut(&dim).unwrap();
    let (life, w) = (&mut layer.life, &mut layer.world);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.rules.advance_time = false;
    life.time = 99;
    life.set_world_time(15000);
    for x in -14..=14 {
        for z in -14..=10 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=124 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    for x in -2..=2 {
        w.set(x, 116, -3, Block::BedHeadNorth);
        w.set(x, 116, -2, Block::BedFootNorth);
        life.entity([x as f32 + 0.5, 116., -3.5], Body::Creature(Villager), 20);
    }
    let mut guard = None;
    for step in 0..4 {
        if step == 1 || step == 3 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            let w = &mut game.layers.get_mut(&dim).unwrap().world;
            for x in [-1, 0] {
                for z in [-1, 0] {
                    w.get(x, 116, z);
                }
            }
        }
        if step == 2 {
            let life = &mut game.layers.get_mut(&dim).unwrap().life;
            life.time = 1199;
            life.set_world_time(5000);
        }
        game.step();
        for (id, view) in &mut views {
            let f = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            let people = f
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Villager)))
                .collect::<Vec<_>>();
            assert_eq!(people.len(), 5);
            assert!(people.iter().all(|e| e.villager_sleeping() == (step < 2)));
            if step < 2 {
                for e in people {
                    assert_eq!(e.at, [e.id as f32 - 2.5, 116.6875, -2.5]);
                }
            }
            let mut guards = f
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(IronGolem)));
            if step >= 2 {
                let e = guards.next().unwrap();
                assert_eq!(e.id, *guard.get_or_insert(e.id));
                assert_eq!(e.health, 100);
            }
            assert!(guards.next().is_none());
        }
    }
    Ok(())
}
