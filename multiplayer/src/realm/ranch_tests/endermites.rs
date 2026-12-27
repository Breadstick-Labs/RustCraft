use super::*;

#[test]
fn endermite_disappears_in_both_views_on_the_last_active_tick_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Endermite, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut saved = serde_json::to_value(&*life)?;
    saved["entities"][0]["age"] = 2398.into();
    saved["entities"][0]["health"] = 8.into();
    *life = serde_json::from_value(saved)?;
    game.step();
    for phase in 0..3 {
        if phase == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        } else if phase == 2 {
            let w = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().world;
            assert_eq!(w.get(0, 115, -2), Block::Stone);
            game.step();
        }
        for (guest, baseline) in &mut views {
            let scene = Frame::from_scene(game.frame(guest, baseline)?.decode_scene()?)
                .expect("valid scene");
            let mob = scene.entities.iter().find(|e| e.id == id);
            assert_eq!(mob.is_some(), phase < 2);
            if let Some(mite) = mob {
                assert!(matches!(mite.body, Body::Creature(Creature::Endermite)));
                assert_eq!(mite.health, 8);
            }
        }
    }
    Ok(())
}
