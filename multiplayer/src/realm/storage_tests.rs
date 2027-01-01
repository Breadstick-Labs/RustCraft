use super::*;
use rustcraft_survival::{Slot, Stack, life::Body, progress::Mode};
use rustcraft_voxel::Block;

const SITE: [i32; 3] = [15, 111, 15];
const READER: Id = [1; 32];
const BUILDER: Id = [2; 32];

fn station(game: &mut Realm, block: Block) -> Result<Baseline> {
    let (_, view) = game.join(READER, "Reader".into(), 2)?;
    game.join(BUILDER, "Builder".into(), 2)?;
    for (id, x) in [(READER, 15.5), (BUILDER, 16.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 110., 18.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 14..=17 {
        for z in 14..=20 {
            for y in 109..=114 {
                layer
                    .world
                    .set(x, y, z, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
    }
    layer.life.change(&mut layer.world, SITE, block);
    layer
        .life
        .machines
        .edit(&mut layer.world, SITE, [0., 0., -1.], [0, -1, 0]);
    Ok(view)
}

#[test]
fn pick_and_mining_follow_only_the_target_dispenser_contents() -> Result<()> {
    use rustcraft_voxel::Generator;

    let dir = tempfile::tempdir()?;
    let map = dir.path().join("lush.rcvox");
    World::with_generator(33, Generator::LushCaves).save(&map)?;
    let mut game = Realm::open(dir.path(), "33", Some(&map))?;
    game.mode = Mode::Creative;
    station(&mut game, Block::Dispenser)?;

    let other = [16, 111, 15];
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.change(&mut layer.world, other, Block::Dispenser);
    let machines = &mut layer.life.machines;
    assert!(machines.load_dispenser(&mut layer.world, other, 601, 0, 64));
    assert!(machines.load_dispenser(&mut layer.world, SITE, 4, 0, 64));
    assert!(machines.load_dispenser(&mut layer.world, SITE, 323, 0, 16));
    let act = |game: &mut Realm, id, command, edit| -> Result<()> {
        game.input(
            &id,
            Input {
                command,
                edit,
                ..Default::default()
            },
        )?;
        game.step();
        Ok(())
    };
    game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(Stack::one(4));
    assert!(machines.load_dispenser(&mut layer.world, SITE, 323, 1, 16));
    act(&mut game, READER, Some(Command::PickBlock), None)?;
    assert_eq!(
        game.explorers[&READER].pack.items.belt[0],
        Some(Stack::one(23))
    );
    act(&mut game, READER, None, Some(Edit::Mine(SITE)))?;
    act(&mut game, BUILDER, None, Some(Edit::Mine(other)))?;
    let layer = &game.layers[&Dimension::Overworld];
    for cell in [SITE, other] {
        assert_eq!(layer.world.edited_block(cell), Some(Block::Air));
    }
    let mut cargo = layer
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some((s.id, s.meta, s.count)),
            _ => None,
        })
        .collect::<Vec<_>>();
    cargo.sort_unstable();
    assert_eq!(cargo, [(4, 0, 1), (323, 0, 1), (323, 1, 1), (601, 0, 1)]);
    Ok(())
}

#[test]
fn host_checkpoint_on_break_keeps_all_nine_stacks_after_two_restarts() -> Result<()> {
    for mode in [Mode::Creative, Mode::Survival] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "33", None)?;
        game.mode = mode;
        station(&mut game, Block::Dispenser)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..576 {
            assert!(
                layer
                    .life
                    .machines
                    .load_dispenser(&mut layer.world, SITE, 4, 0, 64)
            );
        }
        game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(Stack::one(278));
        for _ in 0..20 {
            game.input(
                &READER,
                Input {
                    edit: Some(Edit::Mine(SITE)),
                    ..Default::default()
                },
            )?;
            game.step();
            if game.layers[&Dimension::Overworld].life.machines.is_empty() {
                break;
            }
        }
        let verify = |game: &Realm| {
            let drops: Vec<_> = game.layers[&Dimension::Overworld]
                .life
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                drops.iter().filter(|s| s.id == 4 && s.count == 64).count(),
                9
            );
            assert_eq!(
                drops.iter().filter(|s| s.id == 23).count(),
                usize::from(mode == Mode::Survival)
            );
        };
        verify(&game);
        for _ in 0..2 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "33", None)?;
            verify(&game);
            assert_eq!(
                game.layers
                    .get_mut(&Dimension::Overworld)
                    .unwrap()
                    .world
                    .get(15, 111, 15),
                Block::Air
            );
        }
        let (_, mut baseline) = game.join(READER, "Reader".into(), 2)?;
        for _ in 0..6 {
            game.step();
        }
        verify(&game);
        let frame = game.frame(&READER, &mut baseline)?;
        assert_eq!(
            frame
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s.id == 4 && s.count == 64))
                .count(),
            9
        );
    }
    Ok(())
}

#[test]
fn second_peer_breaking_a_half_closes_the_first_peers_view_before_the_frame() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "99", None)?;
    game.mode = Mode::Creative;
    let mut view = station(&mut game, Block::Chest)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let mate = [16, 111, 15];
    layer.life.change(&mut layer.world, mate, Block::Chest);
    game.input(
        &READER,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    assert_eq!(game.frame(&READER, &mut view)?.chest.unwrap().len(), 54);
    game.explorers.get_mut(&READER).unwrap().pack.cursor = Some(Stack::one(264));
    game.input(
        &READER,
        Input {
            command: Some(Command::Click(Slot::Chest(27), false)),
            ..Default::default()
        },
    )?;
    game.step();
    assert_eq!(
        game.frame(&READER, &mut view)?.chest.unwrap()[27],
        Some(Stack::one(264))
    );
    game.input(
        &BUILDER,
        Input {
            edit: Some(Edit::Mine(mate)),
            ..Default::default()
        },
    )?;
    game.step();
    let frame = game.frame(&READER, &mut view)?;
    assert!(matches!(frame.explorer.station, Station::Closed));
    assert!(frame.chest.is_none());
    assert_eq!(
        frame
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s.id==264))
            .count(),
        1
    );
    assert_eq!(
        game.layers[&Dimension::Overworld]
            .life
            .chest_view(SITE)
            .unwrap(),
        vec![None; 27]
    );
    Ok(())
}

mod furnaces;

#[test]
fn two_generated_halves_share_one_loot_view_across_restarts() -> Result<()> {
    // A mine and a dungeon meet on a column boundary. Approach from +X
    // so each peer targets a different lid using the server's block picker.
    let dir = tempfile::tempdir()?;
    // Only older saves allow the two structures to overlap.
    let map = dir.path().join("overlap.rcworld");
    World::with_generator(17884, rustcraft_voxel::Generator::Apiaries).save(&map)?;
    let mut game = Realm::open(dir.path(), "17884", Some(&map))?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in [207, 208] {
        assert_eq!(layer.world.get(47, 22, z), Block::Chest);
        layer.world.set(47, 21, z, Block::Stone);
        layer.world.set(47, 23, z, Block::Air);
        for x in 48..=51 {
            for y in 20..=24 {
                layer
                    .world
                    .set(x, y, z, if y == 20 { Block::Stone } else { Block::Air });
            }
        }
    }
    let reader = |r: &Realm, id| -> Result<Frame> {
        let frame = r.frame(&id, &mut Baseline::default())?;
        Ok(postcard::from_bytes(&postcard::to_allocvec(&frame)?)?)
    };
    let both = |r: &mut Realm, command| -> Result<()> {
        for id in [READER, BUILDER] {
            r.input(
                &id,
                Input {
                    yaw: 1.5 * std::f32::consts::PI,
                    command: Some(command),
                    ..Default::default()
                },
            )?;
        }
        r.step();
        Ok(())
    };
    let restart = |game: Realm| -> Result<(Realm, Vec<Option<Stack>>)> {
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "ignored", None)?;
        for (id, z, name) in [(READER, 207, "Reader"), (BUILDER, 208, "Builder")] {
            game.join(id, name.into(), 2)?;
            game.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([50.5, 21., z as f32 + 0.5]);
        }
        both(&mut game, Command::Use)?;
        let reader_view = reader(&game, READER)?;
        let builder_view = reader(&game, BUILDER)?;
        assert!(matches!(
            reader_view.explorer.station,
            Station::Chest([47, 22, 207])
        ));
        assert!(matches!(
            builder_view.explorer.station,
            Station::Chest([47, 22, 208])
        ));
        let slots = reader_view.chest.unwrap();
        assert_eq!(slots.len(), 54);
        assert_eq!(builder_view.chest.as_ref(), Some(&slots));
        Ok((game, slots))
    };
    let inventory = |r: &Realm, slots: &[Option<Stack>]| {
        let mut totals = BTreeMap::new();
        let held = [READER, BUILDER].into_iter().flat_map(|id| {
            let items = &r.explorers[&id].pack.items;
            items.belt.iter().chain(&items.bag)
        });
        for stack in slots.iter().chain(held).flatten() {
            *totals.entry((stack.id, stack.meta)).or_insert(0u32) += u32::from(stack.count);
        }
        totals
    };
    let (mut game, mut slots) = restart(game)?;
    let original = inventory(&game, &slots);
    for base in [0, 27] {
        let i = base
            + slots[base..base + 27]
                .iter()
                .position(Option::is_some)
                .unwrap();
        both(&mut game, Command::QuickMove(Slot::Chest(i as u8)))?;
        slots[i] = None;
        for id in [READER, BUILDER] {
            assert_eq!(reader(&game, id)?.chest.as_ref(), Some(&slots));
        }
        assert_eq!(inventory(&game, &slots), original);
    }
    both(&mut game, Command::Close)?;
    game.leave(&READER);
    game.leave(&BUILDER);
    let (reopened, saved) = restart(game)?;
    assert_eq!(saved, slots);
    assert_eq!(inventory(&reopened, &saved), original);
    Ok(())
}

#[test]
fn delayed_single_deposit_cannot_exchange_a_stack_with_another_players_deposit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "33", None)?;
    station(&mut game, Block::Chest)?;
    let send = |game: &mut Realm, id, command| {
        game.input(
            &id,
            Input {
                command: Some(command),
                ..Default::default()
            },
        )
    };
    for (id, x) in [(READER, 15.15), (BUILDER, 15.85)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 110., 18.5]);
        send(&mut game, id, Command::Use)?;
    }
    game.step();
    let mut view = Baseline::default();
    let before = game.frame(&BUILDER, &mut view)?;
    assert_eq!(before.chest.unwrap()[0], None);
    let carried = Stack {
        count: 64,
        ..Stack::one(264)
    };
    let deposit = Stack::one(3);
    game.explorers.get_mut(&READER).unwrap().pack.cursor = Some(deposit);
    game.explorers.get_mut(&BUILDER).unwrap().pack.cursor = Some(carried);
    send(&mut game, READER, Command::Click(Slot::Chest(0), false))?;
    for _ in 0..4 {
        game.step();
    }
    send(&mut game, BUILDER, Command::Click(Slot::Chest(0), true))?;
    game.step();
    let after = game.frame(&BUILDER, &mut view)?;
    assert_eq!(after.chest.unwrap()[0], Some(deposit));
    assert_eq!(after.explorer.pack.cursor, Some(carried));
    assert!(game.explorers[&READER].pack.cursor.is_none());
    Ok(())
}

#[test]
fn earthen_host_persists_transactions_and_releases_contents_once() -> Result<()> {
    for (b, item, signal) in [
        (Block::chiseled_bookshelf(2, 0), 340, 2),
        (Block::wood_shelf(12, 2, 0, false), 278, 2),
        (Block::DecoratedPot, 278, 15),
    ] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "33", None)?;
        game.mode = Mode::Survival;
        let mut view = station(&mut game, b)?;
        game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(Stack::one(item));
        let press = |game: &mut Realm| -> Result<()> {
            game.input(
                &READER,
                Input {
                    command: Some(Command::Use),
                    ..Default::default()
                },
            )?;
            game.step();
            Ok(())
        };
        press(&mut game)?;
        assert_eq!(game.explorers[&READER].pack.items.belt[0], None);
        assert!(game.frame(&READER, &mut view)?.chest.is_none());
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "33", None)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.life.earthen_signal(SITE), Some(signal));
        let restored = layer.world.get(15, 111, 15);
        assert_eq!(restored.shelf_mask(), b.shelf_mask().map(|_| 2));
        assert!(layer.life.change(&mut layer.world, SITE, Block::Air));
        layer.life.reconcile_cell(&mut layer.world, SITE);
        assert_eq!(
            layer
                .life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(item)))
                .count(),
            1
        );
    }
    Ok(())
}

#[test]
fn shulker_break_closes_both_peers_and_rejects_payload_replay() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "99", None)?;
    game.mode = Mode::Creative;
    let mut view = station(&mut game, Block::RedShulkerBox)?;
    game.online
        .get_mut(&BUILDER)
        .unwrap()
        .player
        .relocate([15.8, 110., 18.5]);
    let command = |game: &mut Realm, cmd| -> Result<()> {
        game.input(
            &READER,
            Input {
                command: Some(cmd),
                ..Default::default()
            },
        )?;
        game.step();
        Ok(())
    };
    command(&mut game, Command::Use)?;
    assert_eq!(game.frame(&READER, &mut view)?.chest.unwrap().len(), 27);
    game.explorers.get_mut(&READER).unwrap().pack.cursor = Some(Stack::one(264));
    command(&mut game, Command::Click(Slot::Chest(26), false))?;
    assert_eq!(
        game.frame(&READER, &mut view)?.chest.unwrap()[26],
        Some(Stack::one(264))
    );
    game.input(
        &BUILDER,
        Input {
            edit: Some(Edit::Mine(SITE)),
            ..Default::default()
        },
    )?;
    game.step();
    command(&mut game, Command::Click(Slot::Chest(26), false))?;
    let frame = game.frame(&READER, &mut view)?;
    assert!(matches!(frame.explorer.station, Station::Closed));
    assert!(frame.chest.is_none());
    assert_eq!(frame.explorer.pack.cursor, None);
    // Check the ticket on the host. The wire drop must keep its color
    // without handing either peer a copy of the storage ticket.
    let mut drops = game.layers[&Dimension::Overworld]
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some((e.id, s)),
            _ => None,
        });
    let (id, held) = drops.next().unwrap();
    assert!(held.is_shulker_box() && held.has_payload());
    assert_eq!(drops.next(), None);
    for host in [frame, game.frame(&BUILDER, &mut Baseline::default())?] {
        assert!(Frame::from_scene(host.decode_scene()?).is_some());
        let mut scene = host.decode_scene()?;
        let mut visible = scene
            .frame
            .entities
            .iter_mut()
            .filter(|e| matches!(e.body, Body::Drop(_)));
        let drop = visible.next().unwrap();
        assert_eq!(drop.id, id);
        assert!(
            matches!(drop.body, Body::Drop(s) if s == Stack::one(Block::RedShulkerBox.launch_id()))
        );
        assert!(visible.next().is_none());
        drop.body = Body::Drop(held);
        assert!(Frame::from_scene(scene).is_none());
    }
    assert!(game.give(BUILDER, held).is_err());
    game.checkpoint().write()?;
    game.explorers.get_mut(&BUILDER).unwrap().pack.items.bag[0] = Some(held);
    game.leave(&BUILDER);
    assert!(game.checkpoint().write().is_err());
    drop(game);
    let restored = Realm::open(dir.path(), "ignored", None)?;
    assert_eq!(restored.explorers[&BUILDER].pack.items.bag[0], None);
    assert_eq!(
        restored.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==held))
            .count(),
        1
    );
    Ok(())
}

#[test]
fn automation_windows_share_locks_and_items_across_frames_and_host_restart() -> Result<()> {
    for b in [Block::Crafter, Block::Dropper] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "33", None)?;
        game.mode = Mode::Survival;
        let mut view = station(&mut game, b)?;
        let send = |game: &mut Realm, id, command| -> Result<()> {
            game.input(
                &id,
                Input {
                    command: Some(command),
                    ..Default::default()
                },
            )?;
            game.step();
            Ok(())
        };
        game.online
            .get_mut(&BUILDER)
            .unwrap()
            .player
            .relocate([15.85, 110., 18.5]);
        for id in [READER, BUILDER] {
            send(&mut game, id, Command::Use)?;
        }
        let crafter = b == Block::Crafter;
        let expected = if crafter {
            Station::Crafter(SITE, 1)
        } else {
            Station::Dropper(SITE)
        };
        send(&mut game, BUILDER, Command::Click(Slot::Chest(0), false))?;
        // The observer has sent nothing since the builder toggled the mask.
        assert_eq!(game.frame(&READER, &mut view)?.explorer.station, expected);
        let gift = Stack::one(17);
        game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(gift);
        if crafter {
            send(&mut game, READER, Command::SwapBelt(Slot::Chest(0), 0))?;
            assert_eq!(game.explorers[&READER].pack.items.belt[0], Some(gift));
        }
        send(&mut game, READER, Command::QuickMove(Slot::Belt(0)))?;
        assert!(game.explorers[&READER].pack.items.belt[0].is_none());
        let mut slots = vec![None; 9];
        slots[usize::from(crafter)] = Some(gift);
        for id in [READER, BUILDER] {
            let mut frame = game.frame(&id, &mut view)?;
            let decoded = hopper_tests::decode(&frame)?.unwrap();
            assert_eq!(decoded.explorer.station, expected);
            assert_eq!(decoded.chest.as_ref(), Some(&slots));
            if crafter {
                frame.explorer.station = Station::Crafter(SITE, 3);
                assert!(hopper_tests::decode(&frame)?.is_none());
                frame.explorer.station = expected.clone();
            }
            frame.chest.as_mut().unwrap().pop();
            assert!(hopper_tests::decode(&frame)?.is_none());
        }
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "ignored", None)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.life.storage_view(&expected), Some(slots));
        layer.life.change(&mut layer.world, SITE, Block::Air);
        layer.life.reconcile_cell(&mut layer.world, SITE);
        assert_eq!(
            layer
                .life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==gift))
                .count(),
            1
        );
    }
    Ok(())
}

#[test]
fn a_cushion_saves_its_rider_but_both_peers_receive_only_the_pose() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    game.mode = Mode::Survival;
    station(&mut game, Block::Stone)?;
    let seat = [15, 110, 16];
    game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(Stack::one(811));
    let press = |game: &mut Realm| -> Result<()> {
        game.input(
            &READER,
            Input {
                pitch: -0.68,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
        Ok(())
    };
    press(&mut game)?;
    let empty = game.layers[&Dimension::Overworld].life.furnishings.cushions[&seat];
    press(&mut game)?;
    let occupied = game.layers[&Dimension::Overworld].life.furnishings.cushions[&seat];
    assert_ne!(occupied, empty);
    assert_eq!(game.explorers[&READER].mount, Some(Ride::Cushion(seat)));

    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "ignored", None)?;
    game.join(READER, "Reader".into(), 2)?;
    game.join(BUILDER, "Builder".into(), 2)?;
    for id in [READER, BUILDER] {
        let mut frame = game.frame(&id, &mut Baseline::default())?;
        let decoded = hopper_tests::decode(&frame)?.unwrap();
        assert_eq!(decoded.furnishings.cushions[&seat], empty);
        assert_eq!(
            decoded.explorer.mount,
            (id == READER).then_some(Ride::Cushion(seat))
        );
        assert_eq!(decoded.peers.len(), 1);
        assert_eq!(decoded.peers[0].gesture.sitting, id == BUILDER);
        frame.furnishings.cushions.insert(seat, occupied);
        assert!(hopper_tests::decode(&frame)?.is_none());
    }
    assert_eq!(
        game.layers[&Dimension::Overworld].life.furnishings.cushions[&seat],
        occupied
    );
    Ok(())
}

#[test]
fn bundle_preview_belongs_to_the_active_window_and_rejects_a_replayed_ticket() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    game.mode = Mode::Survival;
    let mut view = station(&mut game, Block::Chest)?;
    game.online
        .get_mut(&BUILDER)
        .unwrap()
        .player
        .relocate([15.85, 110., 18.5]);
    let actor = game.explorers.get_mut(&READER).unwrap();
    actor.pack.items.belt[0] = Some(Stack::one(780));
    actor.pack.items.belt[1] = Some(Stack {
        count: 3,
        ..Stack::one(4)
    });
    let send = |r: &mut Realm, id, command| -> Result<()> {
        r.input(
            &id,
            Input {
                command: Some(command),
                ..Default::default()
            },
        )?;
        r.step();
        Ok(())
    };
    send(&mut game, READER, Command::Inventory)?;
    send(&mut game, READER, Command::Click(Slot::Belt(1), false))?;
    send(&mut game, READER, Command::Click(Slot::Belt(0), false))?;
    let mut frame = game.frame(&READER, &mut view)?;
    let packed = frame.explorer.pack.items.belt[0].unwrap();
    assert_eq!(packed.bundle_weight(), Some(3));
    let decoded = hopper_tests::decode(&frame)?.unwrap();
    let expected = Some((rustcraft_survival::labels::name(Some(Stack::one(4))), 3, 0));
    assert_eq!(decoded.explorer.bundle_preview.next_out(packed), expected);
    frame.explorer.pack.items.belt[0] = Some(Stack::one(780));
    assert!(hopper_tests::decode(&frame)?.is_none());
    send(&mut game, BUILDER, Command::Inventory)?;
    let other = game.frame(&BUILDER, &mut view)?;
    assert!(
        hopper_tests::decode(&other)?
            .unwrap()
            .explorer
            .bundle_preview
            .next_out(packed)
            .is_none()
    );

    send(&mut game, READER, Command::Close)?;
    let closed = game.frame(&READER, &mut view)?;
    assert!(closed.explorer.bundle_preview.next_out(packed).is_none());
    send(&mut game, READER, Command::Use)?;
    send(&mut game, READER, Command::QuickMove(Slot::Belt(0)))?;
    send(&mut game, BUILDER, Command::Close)?;
    send(&mut game, BUILDER, Command::Use)?;
    let open = game.frame(&BUILDER, &mut view)?;
    let decoded = hopper_tests::decode(&open)?.unwrap();
    assert!(decoded.chest.as_ref().unwrap().contains(&Some(packed)));
    assert_eq!(decoded.explorer.bundle_preview.next_out(packed), expected);
    Ok(())
}
