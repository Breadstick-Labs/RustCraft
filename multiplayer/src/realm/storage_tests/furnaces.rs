use super::*;

fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

fn send(game: &mut Realm, who: Id, command: Command) -> Result<()> {
    game.input(
        &who,
        Input {
            command: Some(command),
            ..Default::default()
        },
    )
}

fn frame(game: &Realm, who: Id) -> Result<Frame> {
    let msg = game.frame(&who, &mut Baseline::default())?;
    Ok(postcard::from_bytes(&postcard::to_allocvec(&msg)?)?)
}

fn begin(game: &mut Realm, input: Stack) -> Result<()> {
    begin_at(game, Block::Furnace, input)
}

fn begin_at(game: &mut Realm, block: Block, input: Stack) -> Result<()> {
    begin_with_fuel(game, block, input, stack(263, 2))
}

fn begin_with_fuel(game: &mut Realm, block: Block, input: Stack, fuel: Stack) -> Result<()> {
    station(game, block)?;
    game.online
        .get_mut(&BUILDER)
        .unwrap()
        .player
        .relocate([15.5, 110., 18.5]);
    for id in [READER, BUILDER] {
        send(game, id, Command::Use)?;
    }
    game.step();
    for (id, slot, s) in [
        (READER, Slot::SmeltInput, input),
        (BUILDER, Slot::Fuel, fuel),
    ] {
        assert!(matches!(
            frame(game, id)?.explorer.station,
            Station::Furnace(SITE)
        ));
        game.explorers.get_mut(&id).unwrap().pack.cursor = Some(s);
        send(game, id, Command::Click(slot, false))?;
    }
    game.step();
    Ok(())
}

fn restart(game: Realm, path: &std::path::Path) -> Result<Realm> {
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(path, "41", None)?;
    game.join(READER, "Reader".into(), 2)?;
    game.join(BUILDER, "Builder".into(), 2)?;
    Ok(game)
}

#[test]
fn remote_swap_restarts_a_hot_recipe_before_either_view_is_sent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "41", None)?;
    begin(&mut game, Stack::one(337))?;
    for _ in 0..198 {
        game.step();
    }
    let hot = frame(&game, READER)?.furnace.unwrap();
    assert_eq!(hot.cook_ticks, 198);
    assert_eq!(hot.burn_total, 1600);
    game.explorers.get_mut(&BUILDER).unwrap().pack.items.belt[0] = Some(Stack::one(365));
    send(&mut game, BUILDER, Command::SwapBelt(Slot::SmeltInput, 0))?;
    game.step();
    for id in [READER, BUILDER] {
        let f = frame(&game, id)?.furnace.unwrap();
        assert_eq!(f.cook_ticks, 0);
        assert_eq!(f.burn_left, hot.burn_left - 1);
        assert_eq!(f.input, Some(Stack::one(365)));
        assert_eq!(f.output, None);
    }
    let mut game = restart(game, dir.path())?;
    assert_eq!(
        frame(&game, BUILDER)?.explorer.pack.items.belt[0],
        Some(Stack::one(337))
    );
    // Returning viewers load the neighboring column during station validation,
    // after the first simulation step. Only resident ticks spend fuel.
    let world = &game.layers[&Dimension::Overworld].world;
    assert!(world.loaded_block(SITE).is_none());
    game.step();
    assert_eq!(
        game.layers[&Dimension::Overworld].world.loaded_block(SITE),
        Some(Block::Furnace.furnace_state(true))
    );
    for id in [READER, BUILDER] {
        let f = frame(&game, id)?.furnace.unwrap();
        assert_eq!((f.cook_ticks, f.burn_left), (0, hot.burn_left - 1));
        assert_eq!(f.burn_total, hot.burn_total);
        assert_eq!(f.input, Some(Stack::one(365)));
        assert_eq!(f.output, None);
    }
    for _ in 0..199 {
        game.step();
    }
    let last = frame(&game, READER)?.furnace.unwrap();
    assert_eq!((last.cook_ticks, last.output), (199, None));
    game.step();
    for id in [READER, BUILDER] {
        let f = frame(&game, id)?.furnace.unwrap();
        assert_eq!(f.input, None);
        assert_eq!(f.output, Some(Stack::one(366)));
        assert_eq!(f.burn_left, hot.burn_left - 201);
    }
    Ok(())
}

#[test]
fn two_same_tick_withdrawals_and_a_restart_preserve_shared_output_and_experience() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "41", None)?;
    begin(&mut game, stack(15, 9))?;
    for _ in 0..1800 {
        game.step();
    }
    let f = frame(&game, BUILDER)?.furnace.unwrap();
    assert_eq!(f.output, Some(stack(265, 9)));
    assert_eq!(f.burn_left, 1401);
    game.explorers.get_mut(&READER).unwrap().pack.cursor = Some(stack(265, 60));
    game.explorers.get_mut(&BUILDER).unwrap().pack.items.belt[0] = Some(stack(265, 63));
    let slot = Slot::SmeltResult;
    send(&mut game, READER, Command::TakeOutput(slot))?;
    send(&mut game, BUILDER, Command::SwapBelt(slot, 0))?;
    game.step();
    for (id, share) in [(READER, 2), (BUILDER, 1)] {
        let view = frame(&game, id)?;
        assert_eq!(view.explorer.gear.progress, share);
        assert_eq!(view.furnace.unwrap().output, Some(stack(265, 4)));
    }
    assert_eq!(
        frame(&game, READER)?.explorer.pack.cursor,
        Some(stack(265, 64))
    );
    assert_eq!(
        frame(&game, BUILDER)?.explorer.pack.items.belt[0],
        Some(stack(265, 64))
    );
    let mut game = restart(game, dir.path())?;
    send(&mut game, READER, Command::TakeOutput(slot))?;
    send(&mut game, BUILDER, Command::QuickMove(slot))?;
    game.step();
    let game = restart(game, dir.path())?;
    let reader = frame(&game, READER)?;
    let builder = frame(&game, BUILDER)?;
    assert_eq!(reader.explorer.gear.progress, 2);
    assert_eq!(builder.explorer.gear.progress, 4);
    assert_eq!(builder.explorer.pack.items.belt[1], Some(stack(265, 4)));
    assert!(reader.furnace.unwrap().output.is_none());
    assert!(builder.furnace.unwrap().output.is_none());
    assert!(builder.encounter.rewards.is_empty());
    Ok(())
}

#[test]
fn specialized_furnaces_share_progress_and_resume_the_same_recipe_after_restart() -> Result<()> {
    for (block, input, output) in [
        (Block::SmokerWest, 365, 366),
        (Block::BlastFurnaceEast, 4103, 647),
    ] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "41", None)?;
        begin_at(&mut game, block, Stack::one(input))?;
        for _ in 0..99 {
            game.step();
        }
        for who in [READER, BUILDER] {
            let f = frame(&game, who)?.furnace.unwrap();
            assert_eq!((f.cook_ticks, f.burn_left, f.output), (99, 702, None));
            assert_eq!(f.burn_total, 800);
        }
        let mut game = restart(game, dir.path())?;
        // The first simulation tick precedes the returning readers'
        // station validation. Wait for residency without spending fuel.
        let world = &game.layers[&Dimension::Overworld].world;
        assert!(world.loaded_block(SITE).is_none());
        game.step();
        let paused = frame(&game, READER)?.furnace.unwrap();
        assert_eq!((paused.cook_ticks, paused.burn_left), (99, 702));
        assert_eq!(
            game.layers[&Dimension::Overworld].world.loaded_block(SITE),
            Some(block.furnace_state(true))
        );
        game.step();
        let layer = &game.layers[&Dimension::Overworld];
        assert_eq!(
            layer.world.edited_block(SITE),
            Some(block.furnace_state(true))
        );
        for who in [READER, BUILDER] {
            let f = frame(&game, who)?.furnace.unwrap();
            assert_eq!(
                (f.cook_ticks, f.input, f.output),
                (0, None, Some(Stack::one(output)))
            );
        }
        send(&mut game, READER, Command::QuickMove(Slot::SmeltResult))?;
        game.step();
        assert!(frame(&game, READER)?.furnace.unwrap().output.is_none());
    }
    Ok(())
}

fn check_chicken(
    game: &Realm,
    face: Block,
    cook: u16,
    burn: u16,
    sticks: u8,
    done: bool,
) -> Result<()> {
    let world = &game.layers[&Dimension::Overworld].world;
    assert_eq!(world.loaded_block(SITE), Some(face));
    let pos = ChunkPos::at(SITE[0], SITE[2]);
    for who in [READER, BUILDER] {
        let msg = game.frame(&who, &mut Baseline::default())?;
        let view = Frame::from_scene(msg.decode_scene()?).expect("valid furnace scene");
        let oven = view.furnace.expect("open furnace");
        assert_eq!((oven.cook_ticks, oven.burn_left), (cook, burn));
        assert_eq!(oven.fuel, (sticks > 0).then(|| stack(280, sticks)));
        assert_eq!(oven.input, (!done).then_some(Stack::one(365)));
        assert_eq!(oven.output, done.then_some(Stack::one(366)));

        let patch = view
            .patches
            .iter()
            .find(|p| (p.x, p.z) == (pos.x, pos.z))
            .expect("station patch");
        let cells: Vec<_> = patch
            .cells
            .iter()
            .map(|&(index, state)| (index, Block::from_state_id(state).expect("valid state")))
            .collect();
        let mut remote = World::with_generator(41, view.generator);
        assert!(remote.apply_edits(pos, &cells));
        let seen = remote.edited_block(SITE).expect("station in client patch");
        assert_eq!(seen, face, "viewer {}", who[0]);
        assert_eq!(seen.emission(), if burn == 0 { 0 } else { 13 });
    }
    Ok(())
}

#[test]
fn lit_furnace_faces_keep_the_last_cooking_tick_and_cool_for_both_players() -> Result<()> {
    for (cold, hot) in [
        (Block::FurnaceNorth, Block::LitFurnaceNorth),
        (Block::FurnaceEast, Block::LitFurnaceEast),
        (Block::FurnaceWest, Block::LitFurnaceWest),
        (Block::Furnace, Block::LitFurnace),
    ] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "41", None)?;
        // Two sticks provide exactly one ordinary cook, with no spare fuel.
        begin_with_fuel(&mut game, cold, Stack::one(365), stack(280, 2))?;
        check_chicken(&game, cold, 0, 0, 2, false)?;
        game.step();
        check_chicken(&game, hot, 1, 100, 1, false)?;
        for _ in 1..199 {
            game.step();
        }
        check_chicken(&game, hot, 199, 2, 0, false)?;
        let mut game = restart(game, dir.path())?;
        assert!(
            game.layers[&Dimension::Overworld]
                .world
                .loaded_block(SITE)
                .is_none()
        );
        // Rejoining loads the station after the first simulation tick.
        game.step();
        check_chicken(&game, hot, 199, 2, 0, false)?;
        game.step();
        check_chicken(&game, hot, 0, 1, 0, true)?;
        game.step();
        check_chicken(&game, cold, 0, 0, 0, true)?;
        for face in [cold, hot] {
            let mined = rustcraft_survival::harvest(face.launch_id(), 257, false, true).unwrap();
            assert_eq!(mined.drop, Some(Stack::one(61)));
        }
    }
    Ok(())
}
