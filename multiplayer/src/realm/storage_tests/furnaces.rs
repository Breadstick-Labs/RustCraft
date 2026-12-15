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
    station(game, Block::Furnace)?;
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
        (BUILDER, Slot::Fuel, stack(263, 2)),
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
    for _ in 0..199 {
        game.step();
    }
    assert_eq!(frame(&game, READER)?.furnace.unwrap().output, None);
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
