use super::*;

#[test]
fn both_peers_see_the_same_silverfish_alarm_or_a_lethal_first_hit() -> Result<()> {
    for hp in [1, 8] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "113", None)?;
        let mut views = join(&mut game)?;
        let id = pen(&mut game, Creature::Silverfish, Block::Air);
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([2.5, 116., 0.5]);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer
            .life
            .entities
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .health = hp;
        let home = [2, 115, 0];
        layer
            .life
            .change(&mut layer.world, home, Block::InfestedStone);
        game.input(
            &FIRST,
            Input {
                pitch: -0.68,
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        game.step();
        for elapsed in 0..=30 {
            if elapsed == 8 || elapsed == 25 {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            if elapsed > 0 {
                game.step();
            }
            if !matches!(elapsed, 0 | 8 | 17 | 21 | 25 | 30) {
                continue;
            }
            let layer = &game.layers[&Dimension::Overworld];
            let called = hp > 1 && elapsed >= 21;
            let host = if called {
                Block::Air
            } else {
                Block::InfestedStone
            };
            assert_eq!(layer.world.loaded_block(home), Some(host), "{elapsed} {hp}");
            let mut first = None;
            for (who, cursor) in &mut views {
                let f = game.frame(who, cursor)?;
                let shown = Frame::from_scene(f.decode_scene()?)
                    .unwrap_or_else(|| panic!("invalid scene {elapsed} {hp} {}", who[0]));
                let bugs = shown
                    .entities
                    .iter()
                    .filter(|e| {
                        e.health > 0 && matches!(e.body, Body::Creature(Creature::Silverfish))
                    })
                    .map(|e| (e.id, e.health))
                    .collect::<Vec<_>>();
                assert_eq!(
                    bugs.len(),
                    usize::from(hp > 1) + usize::from(called),
                    "{elapsed} {hp}"
                );
                if hp > 1 {
                    assert!(bugs.iter().any(|&(key, h)| key == id && h < hp));
                }
                if let Some(other) = &first {
                    assert_eq!(&bugs, other);
                } else {
                    first = Some(bugs);
                }
            }
        }
    }
    Ok(())
}
