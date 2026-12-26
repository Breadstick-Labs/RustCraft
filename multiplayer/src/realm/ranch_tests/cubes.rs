use super::*;

#[test]
fn cube_contact_and_split_survive_a_host_restart_for_both_observers() -> Result<()> {
    for (kind, size) in [(Creature::Slime, 3), (Creature::MagmaCube, 1)] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut views = join(&mut game)?;
        let id = pen(&mut game, kind, Block::Air);
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
        let e = life.entities.last_mut().unwrap();
        assert!(e.set_cube_size(size));
        e.at[2] = -0.5;
        for (who, _) in &views {
            game.explorers.get_mut(who).unwrap().vitals.food = 15;
        }
        game.step();
        let mut children = Vec::new();
        for step in 0..4 {
            if step == 1 || step == 3 {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            } else if step == 2 {
                let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
                life.entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .health = 0;
                game.step();
                children = game.layers[&Dimension::Overworld]
                    .life
                    .entities
                    .iter()
                    .filter_map(|e| Some((e.id, e.cube_size()?, e.health, e.at)))
                    .collect();
                if size == 1 {
                    assert!(children.is_empty());
                } else {
                    assert!((2..=4).contains(&children.len()));
                    assert!(
                        children
                            .iter()
                            .all(|&(who, n, hp, _)| who != id && n == 1 && hp == 1)
                    );
                }
            }
            for (who, view) in &mut views {
                assert_eq!(game.explorers[who].vitals.exact_health(), 15.5);
                let raw = game.frame(who, view)?;
                let client = Frame::from_scene(raw.decode_scene()?).expect("valid cube scene");
                assert_eq!(client.explorer.vitals.health, 16);
                if step < 2 {
                    let parent = client.entities.iter().find(|e| e.id == id).unwrap();
                    assert_eq!(parent.cube_size(), Some(size));
                } else {
                    // A death animation may still show the parent at zero HP.
                    assert!(!client.entities.iter().any(|e| e.id == id && e.health != 0));
                    let shown: Vec<_> = client
                        .entities
                        .iter()
                        .filter(|e| e.id != id)
                        .filter_map(|e| Some((e.id, e.cube_size()?, e.health, e.at)))
                        .collect();
                    assert_eq!(shown, children);
                }
            }
        }
    }
    Ok(())
}
