use super::*;

#[test]
fn armadillo_age_and_brush_response_match_on_both_clients_after_a_restart() -> Result<()> {
    for young in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "111", None)?;
        join(&mut game)?;
        let id = pen(&mut game, Creature::Armadillo, Block::Stone);
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
        e.health = 12;
        let body = if young {
            Body::Young(Creature::Armadillo)
        } else {
            Body::Creature(Creature::Armadillo)
        };
        e.body = body;
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([2.25, 116., 0.5]);
        let pitch = if young { -0.64 } else { -0.59 };
        game.input(
            &FIRST,
            Input {
                pitch,
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        game.step();
        assert_eq!(
            game.layers[&Dimension::Overworld]
                .life
                .entities
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .health,
            11
        );
        for _ in 0..13 {
            game.step();
        }
        game.checkpoint().write()?;
        drop(game);
        game = Realm::open(dir.path(), "returned", None)?;
        let mut views = join(&mut game)?;
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(679));
        game.input(
            &FIRST,
            Input {
                pitch,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
        assert_eq!(
            game.explorers[&FIRST].pack.items.belt[0].unwrap().damage(),
            if young { 0 } else { 16 }
        );
        for (owner, baseline) in &mut views {
            let scene = Frame::from_scene(game.frame(owner, baseline)?.decode_scene()?).unwrap();
            let shell = scene.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(
                (shell.body, young),
                (Body::Creature(Creature::Armadillo), false)
                    | (Body::Young(Creature::Armadillo), true)
            ));
            assert_eq!(shell.health, 11);
            assert_eq!(
                shell.form.armor().roll,
                rustcraft_survival::life::form::Roll::Closed
            );
            assert_eq!(shell.form.armor().brushed, !young);
            assert_eq!(
                scene
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(702)))
                    .count(),
                usize::from(!young)
            );
        }
    }
    Ok(())
}
