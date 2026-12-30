//! Growth uses live bodies. An offline visitor can return after the tree grows.
use super::*;
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

#[test]
fn simultaneous_placement_cannot_redirect_the_losing_click() -> Result<()> {
    const PLAYERS: [Id; 2] = [[1; 32], [2; 32]];
    const SITE: [i32; 3] = [0, 117, -2];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    r.join(PLAYERS[0], "Farmer".into(), 2)?;
    r.join(PLAYERS[1], "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -3..=3 {
        layer.world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    layer.world.set(0, 117, -3, Block::Stone);
    let dirt = Stack::one(3);
    for (id, z) in PLAYERS.into_iter().zip([1.5, 2.5]) {
        let player = &mut r.online.get_mut(&id).unwrap().player;
        player.relocate([0.5, 116., z]);
        player.yaw = 0.;
        player.pitch = 0.;
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(dirt);
        let target = rustcraft_survival::placement::target(&mut layer.world, player, Some(dirt));
        assert_eq!(target.map(|t| t.destination), Some(SITE));
    }
    for id in PLAYERS {
        r.input(
            &id,
            Input {
                edit: Some(Edit::Place(SITE)),
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
    }
    // Both players have room for a second cube. After the first edit the
    // other ray hits dirt and would otherwise place one block closer.
    let tick = r.advance();
    let mut changed = tick.actions.iter().filter(|a| a.changed.is_some());
    let winner = changed.next().expect("one accepted placement");
    assert_eq!(winner.changed, Some(SITE));
    assert!(changed.next().is_none());
    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
    assert_eq!(world.get(0, 117, -2), Block::Dirt);
    assert_eq!(world.get(0, 117, -1), Block::Air);
    for id in PLAYERS {
        let frame = r.frame(&id, &mut Baseline::default())?;
        assert_eq!(
            frame.explorer.pack.items.belt[0],
            (id != winner.id).then_some(dirt)
        );
        assert_eq!(
            frame.placed().map(|p| p.cell),
            (id == winner.id).then_some(SITE)
        );
        assert_eq!(
            frame.placed().map(|p| (p.tick, p.state)),
            (id == winner.id).then_some((frame.simulation_clock, Block::Dirt.state_id()))
        );
    }
    Ok(())
}

#[test]
fn repeated_offhand_slab_uses_the_merge_cell_after_a_main_hand_pickup() -> Result<()> {
    const ID: Id = [1; 32];
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    r.join(ID, "Builder".into(), 1)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for z in -4..=1 {
        layer.world.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    let player = &mut r.online.get_mut(&ID).unwrap().player;
    player.relocate([0.5, 116., 0.5]);
    player.yaw = 0.;
    player.pitch = -0.61;
    let actor = r.explorers.get_mut(&ID).unwrap();
    actor.pack.items.belt[0] = None;
    actor.gear.offhand = Some(Stack {
        count: 2,
        ..Stack::one(44)
    });
    for (command, expected) in [
        (Command::Use, Block::Slab),
        (Command::RepeatUse, Block::DoubleSlab),
    ] {
        r.input(
            &ID,
            Input {
                pitch: -0.61,
                edit: Some(Edit::Place(SITE)),
                command: Some(command),
                ..Default::default()
            },
        )?;
        r.step();
        let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
        assert_eq!(world.get(0, 116, -2), expected);
        assert_eq!(world.get(0, 117, -2), Block::Air);
        let actor = r.explorers.get_mut(&ID).unwrap();
        if matches!(command, Command::Use) {
            assert_eq!(actor.interaction.hand, rustcraft_survival::life::Hand::Off);
            actor.pack.items.belt[0] = Some(Stack::one(4));
            let fresh = actor.targeting_for_use(0, false);
            let player = &r.online[&ID].player;
            assert_eq!(
                rustcraft_survival::placement::target(world, player, fresh)
                    .unwrap()
                    .destination,
                [0, 117, -2]
            );
        }
    }
    let actor = &r.explorers[&ID];
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(4)));
    assert_eq!(actor.gear.offhand, None);
    Ok(())
}

#[test]
fn fertilizer_respects_the_chunk_seam_and_a_returning_visitor_gets_safe_footing() -> Result<()> {
    const A: Id = [1; 32];
    const B: Id = [2; 32];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "Field", None)?;
    r.join(A, "Farmer".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 12..=19 {
        for z in -3..=4 {
            layer.world.set(x, 115, z, Block::Grass);
            for y in 116..=124 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer.world.set(15, 116, 0, Block::SpruceSapling);
    let dose = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(dose);
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([15.5, 116., 3.5]);
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([16.15, 116., 0.5]);
    let use_dose = Input {
        pitch: -0.4,
        command: Some(Command::Use),
        ..Default::default()
    };
    r.input(&A, use_dose)?;
    r.step();
    assert_eq!(r.explorers[&A].pack.items.belt[0], Some(dose));
    assert!(
        r.frame(&A, &mut Baseline::default())?
            .field_actions
            .is_empty()
    );
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 116, 0), Block::SpruceSapling);
    assert_eq!(layer.world.get(15, 115, 0), Block::Grass);
    r.leave(&B);
    // With the obstruction gone, only bone meal can start growth.
    let pigment = Stack::dye(15).unwrap();
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(pigment);
    r.input(&A, use_dose)?;
    r.step();
    assert_eq!(r.explorers[&A].pack.items.belt[0], Some(pigment));
    assert_eq!(
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(15, 116, 0),
        Block::SpruceSapling
    );
    assert!(
        r.frame(&A, &mut Baseline::default())?
            .field_actions
            .is_empty()
    );
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(dose);
    r.input(&A, use_dose)?;
    r.step();
    assert!(r.explorers[&A].pack.items.belt[0].is_none());
    assert_eq!(r.explorers[&A].journal.used[&351], 1);
    let frame = r.frame(&A, &mut Baseline::default())?;
    assert_eq!(
        frame.field_actions,
        [(frame.simulation_clock, FieldAction::Grow)]
    );
    assert_eq!(frame.placement, None);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "Field", None)?;
    let (back, _) = r.join(B, "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 116, 0), Block::SpruceLog);
    assert!(!back.player.obstructed_by_edit(&layer.world));
    assert_ne!(back.player.feet, [16.15, 116., 0.5]);
    r.input(
        &B,
        Input {
            movement: [1, 0],
            ..Default::default()
        },
    )?;
    r.step();
    assert!(r.online[&B].player.feet[0] > back.player.feet[0]);
    Ok(())
}

#[test]
fn field_feedback_tracks_only_the_owner_across_repeated_and_skipped_replies() -> Result<()> {
    const A: Id = [1; 32];
    const B: Id = [2; 32];
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    r.join(A, "Farmer".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    l.life.rules.spawn_animals = false;
    l.life.rules.spawn_monsters = false;
    for z in -4..=2 {
        for y in 115..=120 {
            l.world
                .set(0, y, z, if y == 115 { Block::Stone } else { Block::Air });
        }
    }
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([0.5, 116., 0.8]);
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([0.5, 116., 2.5]);
    let belt = &mut r.explorers.get_mut(&A).unwrap().pack.items.belt;
    belt[0] = Some(Stack::one(278));
    belt[1] = Some(Stack::one(290));
    belt[2] = Some(Stack {
        meta: 15,
        count: 2,
        ..Stack::one(351)
    });
    let read = |r: &Realm, id| -> Result<Frame> {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(f.placement, None);
        Ok(f)
    };
    let mine = Input {
        pitch: -0.45,
        edit: Some(Edit::Mine(SITE)),
        ..Default::default()
    };
    l.life.change(&mut l.world, SITE, Block::Ice);
    r.input(
        &A,
        Input {
            edit: Some(Edit::Mine([1, 116, -2])),
            ..mine
        },
    )?;
    r.step();
    assert!(read(&r, A)?.field_actions.is_empty());
    // The world replaces ice while the player is part way through a stroke.
    r.input(&A, mine)?;
    r.step();
    assert!(r.explorers[&A].progress > 0.);
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    l.life.change(&mut l.world, SITE, Block::Water);
    r.step();
    assert!(read(&r, A)?.field_actions.is_empty());
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    l.life.change(&mut l.world, SITE, Block::Ice);
    for _ in 0..20 {
        r.input(&A, mine)?;
        r.step();
        if !r.online[&A].field_actions.is_empty() {
            break;
        }
    }
    let f = read(&r, A)?;
    let tick = f.simulation_clock;
    let ice = (tick, FieldAction::BreakIce(SITE));
    assert_eq!(f.field_actions, [ice]);
    assert!(f.mined.is_none(), "ice already owns the field cue");
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(l.world.get(0, 116, -2), Block::Water);
    l.life.change(&mut l.world, SITE, Block::Dirt);
    let press = Input {
        slot: 1,
        pitch: -0.45,
        edit: Some(Edit::Place([0, 116, -1])),
        command: Some(Command::Use),
        ..Default::default()
    };
    r.input(&A, press)?;
    r.step();
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(l.world.get(0, 116, -2), Block::Farmland);
    l.world.set(0, 115, -2, Block::Farmland);
    l.life.change(&mut l.world, SITE, Block::Wheat5);
    let fertilize = Input {
        slot: 2,
        pitch: -0.57,
        edit: None,
        ..press
    };
    for _ in 0..2 {
        r.input(&A, fertilize)?;
        r.step();
        assert_eq!(r.explorers[&A].pack.items.belt[2].unwrap().count, 1);
    }
    let till = (tick + 1, FieldAction::Till);
    let grow = (tick + 2, FieldAction::Grow);
    for _ in 0..2 {
        let farmer = read(&r, A)?;
        assert_eq!(farmer.field_actions, [ice, till, grow]);
        assert!(farmer.mined.is_none() && farmer.placement.is_none());
        assert!(read(&r, B)?.field_actions.is_empty());
    }
    for _ in 0..5 {
        r.step();
    }
    assert_eq!(read(&r, A)?.field_actions, [till, grow]);
    r.leave(&A);
    r.join(A, "Farmer".into(), 2)?;
    assert!(read(&r, A)?.field_actions.is_empty());
    // A stale placement hint must not turn a fresh terrain change into
    // confirmation. Direct uses without a hint were exercised above.
    let l = r.layers.get_mut(&Dimension::Overworld).unwrap();
    l.life.change(&mut l.world, SITE, Block::Dirt);
    r.input(
        &A,
        Input {
            edit: Some(Edit::Place([1, 116, -1])),
            ..press
        },
    )?;
    r.step();
    assert!(read(&r, A)?.field_actions.is_empty());
    Ok(())
}
