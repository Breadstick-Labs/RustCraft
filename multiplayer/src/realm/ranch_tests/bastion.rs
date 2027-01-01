use super::*;
use rustcraft_survival::life::Weapon;

#[test]
fn two_visitors_share_one_bastion_guard_detail_across_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "3905553", None)?;
    let mut views = join(&mut game)?;
    for (id, x) in [(FIRST, -71.5), (SECOND, -70.5)] {
        game.explorers
            .get_mut(&id)
            .unwrap()
            .journey
            .teleported(Dimension::Nether);
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 51., -199.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Nether).unwrap();
    for x in [-88, -72, -56] {
        for z in [-216, -200, -184] {
            layer.world.column(ChunkPos::at(x, z));
        }
    }
    game.step();

    fn detail<T: std::ops::Deref<Target = rustcraft_survival::life::Actor>>(
        entities: &[T],
    ) -> Vec<(u64, Creature, rustcraft_survival::life::MobKit, Weapon)> {
        entities
            .iter()
            .filter_map(|e| {
                let Body::Creature(kind @ (Creature::Piglin | Creature::PiglinBrute)) = e.body
                else {
                    return None;
                };
                Some((e.id, kind, e.kit, e.weapon()))
            })
            .collect()
    }
    let expected = detail(&game.layers[&Dimension::Nether].life.entities);
    assert!(
        expected
            .iter()
            .filter(|(_, k, _, w)| *k == Creature::PiglinBrute && *w == Weapon::GoldenAxe)
            .count()
            >= 2
    );
    assert!(expected.iter().any(|(_, k, _, _)| *k == Creature::Piglin));
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            game.step();
        }
        assert_eq!(
            detail(&game.layers[&Dimension::Nether].life.entities),
            expected
        );
        for (who, cursor) in &mut views {
            let display = Frame::from_scene(game.frame(who, cursor)?.decode_scene()?).unwrap();
            assert_eq!(detail(&display.entities), expected);
        }
    }
    Ok(())
}
