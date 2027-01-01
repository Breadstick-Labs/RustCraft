use super::*;
#[test]
fn enderman_shows_one_hand_to_both_players_through_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "4167013", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Enderman, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.set_world_time(18000);
    layer.world.set(-2, 116, -2, Block::Gravel);
    game.step();
    for phase in 0..3 {
        if phase == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if phase == 2 {
            game.step();
        }
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(-2, 116, -2), Block::Air);
        assert_eq!(
            layer.world.get(0, 116, -1),
            if phase == 2 {
                Block::Gravel
            } else {
                Block::Air
            }
        );
        for (guest, baseline) in &mut views {
            let raw = game.frame(guest, baseline)?;
            let scene = Frame::from_scene(raw.decode_scene()?).expect("valid carried block");
            let e = scene.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(e.enderman_block(), (phase < 2).then_some(Block::Gravel));
            for (body, code, valid) in [
                (Body::Creature(Creature::Enderman), 255, false),
                (Body::Young(Creature::Enderman), 0, true),
                (Body::Young(Creature::Enderman), 19, false),
                (Body::Young(Creature::Enderman), 255, false),
            ] {
                let mut edited = raw.decode_scene()?;
                let actor = edited
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap();
                actor.body = body;
                actor.form = if code == 0 {
                    rustcraft_survival::life::Form::Natural
                } else {
                    rustcraft_survival::life::Form::CarriedBlock { slot: code }
                };
                assert_eq!(Frame::from_scene(edited).is_some(), valid, "{code}");
            }
        }
    }
    Ok(())
}
