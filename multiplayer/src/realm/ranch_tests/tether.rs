use super::*;

#[test]
fn one_lead_becomes_four_straps_for_both_clients_until_the_first_snip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    pen(&mut game, Creature::Horse, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 1..=6 {
        for z in -3..=3 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..122 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer
        .life
        .entity([4., 116., 0.5], Body::Creature(Creature::HappyGhast), 20);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(420));
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    for (id, view) in &mut views {
        let snapshot = frame(&game, id, view)?;
        assert_eq!(snapshot.leads.len(), 1);
        assert_eq!(snapshot.leads[0].local, *id == FIRST);
    }
    let click = Input {
        yaw: std::f32::consts::FRAC_PI_2,
        command: Some(Command::Use),
        ..Input::default()
    };
    game.input(
        &FIRST,
        Input {
            descend: true,
            ..click
        },
    )?;
    game.step();
    for restore in [false, true] {
        if restore {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        let mut peer = None;
        for (id, view) in &mut views {
            let snapshot = frame(&game, id, view)?;
            assert_eq!(snapshot.leads.len(), 4);
            assert!(snapshot.leads.iter().all(|l| !l.local && !l.knot));
            if let Some(previous) = peer {
                assert_eq!(snapshot.leads, previous);
            }
            peer = Some(snapshot.leads);
        }
    }
    for id in [SECOND, FIRST] {
        game.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(359));
        game.input(&id, click)?;
    }
    game.step();
    let mut wear = 0;
    for (id, view) in &mut views {
        let snapshot = frame(&game, id, view)?;
        assert!(snapshot.leads.is_empty());
        wear += snapshot.explorer.pack.items.belt[0].unwrap().damage();
    }
    assert_eq!(wear, 1);
    Ok(())
}

#[test]
fn both_clients_see_the_same_loaded_boat_before_restart_and_after_cutting() -> Result<()> {
    use rustcraft_voxel::vehicles::VehicleKind;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    pen(&mut game, Creature::HappyGhast, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in -2..=6 {
        for z in -5..=3 {
            for y in 116..=132 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer.life.entities[0].at = [4., 116., 0.5];
    layer.world.set(0, 115, -3, Block::PackedIce);
    let kind = VehicleKind::ChestBoat(621);
    let boat = layer
        .life
        .fleet
        .launch(&mut layer.world, kind, [0, 115, -3], [0., 0., -1.])
        .unwrap();
    *layer.life.fleet.window_slot(boat, 16).unwrap() = (264, 0, 3);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(420));
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    game.input(
        &FIRST,
        Input {
            yaw: std::f32::consts::FRAC_PI_2,
            descend: true,
            command: Some(Command::Use),
            ..Input::default()
        },
    )?;
    game.step();
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.entities[0].at = [0.5, 125., -2.5];
    game.online
        .get_mut(&FIRST)
        .unwrap()
        .player
        .relocate([0.5, 129., -2.5]);
    for _ in 0..6 {
        game.step();
    }

    for restore in [false, true] {
        if restore {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            assert_eq!(f.leads.len(), 4);
            assert!(f.leads.iter().all(|l| !l.local));
            let v = f
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Vehicle(k, _) if k == kind))
                .unwrap();
            assert_eq!(v.at, [0.5, 117.5, -2.5]);
        }
    }
    game.explorers.get_mut(&SECOND).unwrap().pack.items.belt[0] = Some(Stack::one(359));
    game.input(
        &SECOND,
        Input {
            pitch: 0.06,
            command: Some(Command::Use),
            ..Input::default()
        },
    )?;
    for _ in 0..12 {
        game.step();
    }
    for (id, view) in &mut views {
        let f = frame(&game, id, view)?;
        assert!(f.leads.is_empty());
        let v = f
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Vehicle(k, _) if k == kind))
            .unwrap();
        assert_eq!(v.at, [0.5, 116., -2.5]);
    }
    assert_eq!(
        game.explorers[&SECOND].pack.items.belt[0].unwrap().damage(),
        1
    );
    let layer = &game.layers[&Dimension::Overworld];
    assert_eq!(
        layer.life.fleet.vehicle_chest_slots(boat).unwrap()[16],
        (264, 0, 3)
    );
    Ok(())
}
