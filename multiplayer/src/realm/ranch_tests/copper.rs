use super::*;
use rustcraft_survival::life::FieldAction;

#[test]
fn copper_two_wax_requests_and_one_statue_match_for_both_guests_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "726", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::CopperGolem, Block::Stone);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.entities.last_mut().unwrap().set_patina(2);
    compete(&mut game, Stack::one(603))?;
    for (player, view) in &mut views {
        let f = frame(&game, player, view)?;
        assert_eq!(
            f.explorer.pack.items.belt[0],
            (*player == SECOND).then_some(Stack::one(603))
        );
        assert_eq!(
            f.field_actions.last().map(|e| e.1),
            (*player == FIRST).then_some(FieldAction::Wax)
        );
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "restored", None)?;
    let mut views = join(&mut game)?;
    game.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .time = 600_000;
    game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(258));
    press(&mut game, &SECOND, Command::Use)?;
    game.step();
    assert_eq!(
        game.explorers[&SECOND].pack.items.belt[0].unwrap().damage(),
        1
    );
    game.step();
    for (t, stage) in [(1_656_021, Some(3)), (1_656_022, None)] {
        game.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .time = t - 1;
        game.step();
        for (guest, view) in &mut views {
            let f = game.frame(guest, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let golem = scene.entities.iter().find(|e| e.id == id);
            assert_eq!(golem.map(|e| e.form.coat()), stage);
            let statues: Vec<_> = f
                .patches
                .iter()
                .flat_map(|p| &p.cells)
                .filter_map(|&(_, b)| Block::from_state_id(b)?.copper_statue())
                .collect();
            if stage.is_none() {
                assert_eq!(statues.len(), 1);
                assert_eq!((statues[0].finish, statues[0].pose), (3, 2));
            } else {
                assert!(statues.is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn lantern_cast_shows_both_visitors_the_same_seal_and_stage_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "726", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    for guest in [FIRST, SECOND] {
        game.online
            .get_mut(&guest)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -2..=2 {
        for z in -4..=1 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer.world.set(0, 116, -2, Block::WaxedWeatheredCopper);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(91));
    game.input(
        &FIRST,
        Input {
            pitch: -0.30,
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    let id = game.layers[&Dimension::Overworld].life.entities[0].id;
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (guest, view) in &mut views {
            let f = game.frame(guest, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            let golem = scene.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(golem.form.coat(), 2);
            let chests: Vec<_> = scene
                .patches
                .iter()
                .flat_map(|p| &p.cells)
                .filter_map(|&(_, b)| Block::from_state_id(b))
                .filter(|b| b.launch_id() == 241)
                .collect();
            assert_eq!(chests.len(), 1);
            assert_eq!(chests[0].chest_turn(), 2);
            assert_eq!(chests[0].patina(), Block::WaxedWeatheredCopper.patina());
            if *guest == FIRST {
                assert_eq!(scene.explorer.pack.items.belt[0], None);
            }
        }
    }
    Ok(())
}
