use super::*;

#[test]
fn allay_heals_once_on_return_even_when_both_guests_rejoin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    join(&mut game)?;
    let id = pen(&mut game, Creature::Allay, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let courier = layer.life.entities.iter_mut().find(|e| e.id == id).unwrap();
    courier.at[1] = 117.;
    courier.health = 17;
    let charm = Stack::one(705);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(charm);
    game.input(
        &FIRST,
        Input {
            pitch: -0.15,
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    for _ in 0..8 {
        game.step();
    }
    assert_eq!(game.explorers[&FIRST].pack.items.belt[0], None);
    for guest in [FIRST, SECOND] {
        game.online
            .get_mut(&guest)
            .unwrap()
            .player
            .relocate([192.5, 116., 0.5]);
    }
    game.step();
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "rejoin", None)?;
    let mut views = join(&mut game)?;
    for guest in [SECOND, FIRST] {
        game.online
            .get_mut(&guest)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let courier = layer.life.entities.iter().find(|e| e.id == id).unwrap();
    assert_eq!(serde_json::to_value(courier)?["age"], 8);
    // A returning player simulates the courier once its column is resident.
    let [x, _, z] = courier.at.map(|c| c.floor() as i32);
    assert_eq!(layer.world.get(x, 115, z), Block::Stone);
    for turn in 9..=20 {
        game.step();
        let layer = &game.layers[&Dimension::Overworld];
        let active = layer.life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(serde_json::to_value(active)?["age"], turn, "{active:?}");
        for (guest, baseline) in &mut views {
            let view = frame(&game, guest, baseline)?;
            assert_eq!(view.village.allay_item(id), Some(charm));
            let courier = view.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(courier.health, 17 + turn / 10, "turn {turn}");
        }
    }
    Ok(())
}

#[test]
fn allay_note_across_the_column_boundary_is_heard_once_and_remembered_after_rejoin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Allay, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let courier = layer.life.entities.iter_mut().find(|e| e.id == id).unwrap();
    courier.at = [-1.9, 117.14, -2.5];
    let note = [0, 117, -3];
    layer.world.set(0, 117, -3, Block::NoteBlock);
    game.input(
        &FIRST,
        Input {
            pitch: -0.04,
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    for (guest, baseline) in &mut views {
        let view = frame(&game, guest, baseline)?;
        assert_eq!(view.notes.iter().filter(|n| n.at == note).count(), 1);
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "rejoin", None)?;
    let mut views = join(&mut game)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(-2, 115, -3), Block::Stone);
    layer.world.unload(rustcraft_voxel::ChunkPos::at(0, -3));
    for turn in 1..=3 {
        if turn == 3 {
            let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
            assert_eq!(layer.world.get(0, 117, -3), Block::NoteBlock);
        }
        game.step();
        if turn >= 2 {
            let life = &game.layers[&Dimension::Overworld].life;
            let snapshot = serde_json::to_value(life)?;
            assert_eq!(
                snapshot["families"]["allays"][id.to_string()]["rhythm"]["note"][0],
                serde_json::json!(note)
            );
        }
        let mut positions = Vec::new();
        for (guest, baseline) in &mut views {
            let view = frame(&game, guest, baseline)?;
            assert!(!view.notes.iter().any(|n| n.at == note));
            positions.push(view.entities.iter().find(|e| e.id == id).unwrap().at);
        }
        assert_eq!(positions[0], positions[1]);
    }
    Ok(())
}
