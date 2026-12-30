//! Current frame contents, player privacy and server-side action checks.
use super::*;
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

#[test]
fn invalid_spawns_and_peer_updates_stop_before_entering_the_game() -> Result<()> {
    use crate::wire::Welcome;
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "49", None)?;
    let owner = [40; 32];
    let (mut arrival, _) = realm.join(owner, "Owner".into(), 2)?;
    arrival.player.slot = 9;
    assert!(Welcome::Ready(arrival).into_arrival().is_err());
    realm.join([41; 32], "Guest".into(), 2)?;
    let frame = realm.frame(&owner, &mut Baseline::default())?;
    assert!(Frame::from_scene(frame.decode_scene()?).is_some());
    let mut bad = frame.decode_scene()?;
    bad.frame.player.slot = 9;
    assert!(Frame::from_scene(bad).is_none());
    let mut bad = frame.decode_scene()?;
    bad.frame.peers[0].yaw = f32::NAN;
    assert!(Frame::from_scene(bad).is_none());
    Ok(())
}

#[test]
fn a_crawling_builder_cannot_place_through_a_standing_visitors_head() -> Result<()> {
    use rustcraft_survival::progress::Mode;
    let mut game = Simulation::new(61, rustcraft_voxel::Generator::CURRENT, Mode::Survival)?;
    let builder = [41; 32];
    let visitor = [42; 32];
    game.join(builder, "Builder".into(), 2)?;
    game.join(visitor, "Visitor".into(), 2)?;
    let dim = Dimension::Overworld;
    let world = &mut game.layers.get_mut(&dim).unwrap().world;
    for x in 8..=9 {
        for z in 5..=9 {
            world.set(x, 119, z, Block::Stone);
            for y in 120..=123 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    world.set(8, 121, 8, Block::Stone);
    world.set(8, 121, 5, Block::Stone);
    let pitch = 1.1_f32.atan2(2.5);
    let mut low = Player::from_pose([8.5, 120.01, 8.5], 0., 0., 0);
    low.reconcile_launch(Some([0., -2., 0.]));
    low.glide_step(world, true, false, false).unwrap();
    assert!(low.prone() && !low.gliding());
    game.online.get_mut(&builder).unwrap().player = low;
    game.explorers.get_mut(&builder).unwrap().pack.items.belt[0] = Some(Stack::one(3));
    let site = [8, 121, 6];
    // The visitor acts second. The first turn must already reserve the
    // head cell, and moving just the visitor must free it next time.
    for (x, placed) in [(8.5, false), (9.5, true)] {
        game.online
            .get_mut(&visitor)
            .unwrap()
            .relocate([x, 120., 6.5]);
        game.input(
            &builder,
            Input {
                command: Some(Command::Use),
                edit: Some(Edit::Place(site)),
                pitch,
                ..Default::default()
            },
        )?;
        game.step();
        assert!(game.online[&builder].player.prone());
        assert_eq!(game.online[&visitor].player.overlaps(site.into()), !placed);
        assert_eq!(
            game.layers.get_mut(&dim).unwrap().world.get(8, 121, 6),
            if placed { Block::Dirt } else { Block::Air }
        );
        assert_eq!(
            game.explorers[&builder].pack.items.belt[0],
            (!placed).then_some(Stack::one(3))
        );
    }
    Ok(())
}

#[test]
fn placement_denial_includes_the_blocking_cube_behind_a_dense_column() -> Result<()> {
    use rustcraft_survival::progress::Mode;
    let mut game = Simulation::new(61, rustcraft_voxel::Generator::CURRENT, Mode::Survival)?;
    let id = [41; 32];
    let (_, mut baseline) = game.join(id, "Builder".into(), 1)?;
    let dim = Dimension::Overworld;
    let center = ChunkPos { x: 0, z: 0 };
    let edge = ChunkPos { x: 0, z: -1 };
    let site = [8, 119, -1];
    let dirt = Some(Stack::one(3));
    game.explorers.get_mut(&id).unwrap().pack.items.belt[0] = dirt;
    game.online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([8.5, 120., 0.5]);
    let world = &mut game.layers.get_mut(&dim).unwrap().world;
    world.set(8, 119, -1, Block::Stone);
    for z in -2..=1 {
        world.set(8, 119, z, Block::Dirt);
        for y in 120..=123 {
            world.set(8, y, z, Block::Air);
        }
    }
    let place = |cell| Input {
        command: Some(Command::Use),
        edit: Some(Edit::Place(cell)),
        pitch: -2.12_f32.atan2(1.5),
        ..Default::default()
    };
    // A stale hint off the live ray cannot prioritize a remote cell.
    game.input(&id, place([8, 119, -2]))?;
    game.step();
    assert_eq!(game.online[&id].blocking, None);
    // The intended cube is now the first surface. No extra block can
    // appear on its near face. A fresh sample clears the old priority.
    game.input(&id, place(site))?;
    game.step();
    assert_eq!(game.online[&id].blocking, Some(site));
    game.input(&id, Input::default())?;
    game.step();
    assert_eq!(game.online[&id].blocking, None);
    // A slow reader misses one tick after the next attempt.
    game.input(&id, place(site))?;
    game.step();
    game.step();
    assert_eq!(game.online[&id].blocking, Some(site));
    let layer = game.layers.get_mut(&dim).unwrap();
    assert_eq!(layer.world.get(8, 120, -1), Block::Air);
    // Fill the two overlay budgets away from the standing player.
    let cells: Vec<_> = (0..98_304)
        .filter(|i| !(180..190).contains(&(i / 256)))
        .map(|i| (i, Block::Glass))
        .collect();
    for pos in [center, edge] {
        assert!(layer.world.apply_edits(pos, &cells));
        layer.revision += 1;
        layer.revisions.insert(pos, layer.revision);
    }
    let ordinary = Baseline::default().patches(layer, dim, center, None);
    assert_eq!(ordinary.len(), 1);
    assert_eq!(ordinary[0].z, 0);
    let view = game.frame(&id, &mut baseline)?;
    assert_eq!(view.placed(), None);
    assert_eq!(view.explorer.pack.items.belt[0], dirt);
    let patch = view.patches.iter().find(|p| p.z == -1).unwrap();
    assert_eq!(
        patch.cells,
        [((119 + 64) * 256 + 15 * 16 + 8, Block::Dirt.state_id())]
    );
    game.online.get_mut(&id).unwrap().relocate([8.5, 120., 0.5]);
    assert_eq!(game.online[&id].blocking, None);
    Ok(())
}

#[test]
fn edit_receipts_must_belong_to_one_resolved_action_in_the_current_layer() -> Result<()> {
    let mut sim = Simulation::new(
        94,
        rustcraft_voxel::Generator::CURRENT,
        rustcraft_survival::progress::Mode::Survival,
    )?;
    let id = [7; 32];
    let (_, mut baseline) = sim.join(id, "Owner".into(), 1)?;
    sim.input(&id, Input::default())?;
    sim.step();
    let mut view = sim.frame(&id, &mut baseline)?;
    let previous = crate::EditReceipt {
        sequence: view.resolved.through,
        tick: view.simulation_clock,
        state: Block::Dirt.state_id(),
        cell: [0, 119, 0],
    };
    view.mined = Some(previous);
    assert_eq!(
        Frame::from_scene(view.decode_scene()?).unwrap().mined,
        Some(previous)
    );
    view.placement = Some(previous);
    assert!(Frame::from_scene(view.decode_scene()?).is_none());
    view.placement = None;
    for invalid in [
        crate::EditReceipt {
            sequence: 0,
            ..previous
        },
        crate::EditReceipt {
            sequence: previous.sequence + 1,
            ..previous
        },
        crate::EditReceipt {
            tick: previous.tick + 1,
            ..previous
        },
        crate::EditReceipt {
            state: Block::Air.state_id(),
            ..previous
        },
        crate::EditReceipt {
            state: u16::MAX,
            ..previous
        },
        crate::EditReceipt {
            cell: [0, view.generator.max_y(), 0],
            ..previous
        },
        crate::EditReceipt {
            cell: [i32::MIN, 0, 0],
            ..previous
        },
    ] {
        view.mined = Some(invalid);
        assert!(
            Frame::from_scene(view.decode_scene()?).is_none(),
            "{invalid:?}"
        );
    }
    Ok(())
}

#[test]
fn personal_storage_survives_checkpoint_and_is_sent_only_to_its_owner() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let owner = [41; 32];
    let guest = [42; 32];
    let mut realm = Realm::open(dir.path(), "49", None)?;
    realm.join(owner, "Owner".into(), 2)?;
    realm.join(guest, "Guest".into(), 2)?;
    let base = |r: &Realm| r.frame(&owner, &mut Baseline::default());
    let observer = |r: &Realm| -> Result<Vec<u8>> {
        Ok(postcard::to_allocvec(
            &r.frame(&guest, &mut Baseline::default())?.scene(),
        )?)
    };
    let before = postcard::to_allocvec(&base(&realm)?)?;
    let other = observer(&realm)?;
    let mut slots = [None; 27];
    slots[26] = Some(Stack::one(246));
    realm
        .explorers
        .get_mut(&owner)
        .unwrap()
        .restore_ender_slots(slots);
    // No second copy in the positional Explorer or in the nearby player's frame.
    assert_eq!(postcard::to_allocvec(&base(&realm)?)?, before);
    assert_eq!(observer(&realm)?, other);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "49", None)?;
    realm.join(owner, "Owner".into(), 2)?;
    realm.join(guest, "Guest".into(), 2)?;
    for (id, expected) in [(owner, slots), (guest, [None; 27])] {
        let frame = realm.frame(&id, &mut Baseline::default())?;
        assert_eq!(frame.explorer.ender_slots(), &expected);
        let scene = frame.decode_scene()?;
        assert_eq!(scene.personal_storage, expected);
        assert_eq!(scene.frame.explorer.ender_slots(), &[None; 27]);
        let decoded = Frame::from_scene(scene).unwrap();
        assert_eq!(decoded.explorer.ender_slots(), &expected);
    }
    Ok(())
}

#[test]
fn peers_see_heads_and_keep_the_metadata_of_equipment_and_pottery() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let viewer = [41; 32];
    let wearer = [42; 32];
    realm.join(viewer, "Viewer".into(), 2)?;
    realm.join(wearer, "Wearer".into(), 2)?;
    let book = Stack {
        meta: 1,
        ..Stack::one(403)
    };
    let mut boots = Stack::one(313);
    boots.enchant(book.spells());
    let warm = Stack {
        meta: (1 << 12) | 3,
        ..Stack::one(4328)
    };
    let cold = Stack {
        meta: (1 << 20) | 6,
        ..Stack::one(4328)
    };
    let slot = realm.online[&wearer].player.slot;
    for head in 4320..=4326 {
        let actor = realm.explorers.get_mut(&wearer).unwrap();
        actor.gear.armor[0] = Some(Stack::one(head));
        let frame = realm.frame(&viewer, &mut Baseline::default())?;
        assert_eq!(frame.peers[0].armor[0], head);
    }
    let mut fishing_book = Stack::one(403);
    let spells = rustcraft_survival::enchant::roll(346, 30, 48).unwrap();
    fishing_book.enchant(spells);
    assert_eq!(fishing_book.spells(), spells);
    assert_eq!(spells.level(rustcraft_survival::enchant::LURE), 3);
    assert_eq!(
        spells.level(rustcraft_survival::enchant::LUCK_OF_THE_SEA),
        3
    );
    for stack in [boots, book, fishing_book, warm, cold] {
        realm.explorers.get_mut(&wearer).unwrap().pack.items.belt[slot] = Some(stack);
        let frame = realm.frame(&viewer, &mut Baseline::default())?;
        let copy: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(copy.peers[0].held, Some(stack));
    }
    // A private map belongs to the wearer. A peer can see the type,
    // but the host never discloses which sheet or destination it carries.
    for (id, meta) in [(358, 12), (822, (16_000_000 << 25) | 16_000_000)] {
        let original = Stack::checked(id, meta, 1).unwrap();
        realm.explorers.get_mut(&wearer).unwrap().pack.items.belt[slot] = Some(original);
        let frame = realm.frame(&viewer, &mut Baseline::default())?;
        let mut scene = frame.decode_scene()?;
        assert_eq!(scene.frame.peers[0].held, Some(Stack::one(id)));
        assert_eq!(
            realm.explorers[&wearer].pack.items.belt[slot],
            Some(original)
        );
        scene.frame.peers[0].held = Some(original);
        assert!(Frame::from_scene(scene).is_none());
    }
    Ok(())
}

#[test]
fn all_shell_colors_reach_both_observers_after_checkpoint() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature, ShulkerShell};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "49", None)?;
    let peers = [([41; 32], "Fern"), ([42; 32], "Reed")];
    for (id, name) in peers {
        realm.join(id, name.into(), 2)?;
    }
    let feet = realm.online[&peers[0].0].player.feet;
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut shells = Vec::new();
    for dye in 0..16 {
        let mut at = feet;
        at[0] += 2. * f32::from(dye % 4);
        at[2] += 2. * f32::from(dye / 4);
        life.entity(at, Body::Creature(Creature::Shulker), 30);
        let shell = ShulkerShell {
            face: dye % 6,
            open: dye % 2 == 1,
            dye: Some(dye),
        };
        let e = life.entities.last_mut().unwrap();
        e.form = rustcraft_survival::life::Form::Shulker(shell);
        shells.push((e.id, shell));
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "49", None)?;
    for (id, name) in peers {
        realm.join(id, name.into(), 2)?;
    }
    for (id, _) in peers {
        let frame = realm.frame(&id, &mut Baseline::default())?;
        let copy = Frame::from_scene(frame.decode_scene()?).unwrap();
        for (key, shell) in &shells {
            let e = copy.entities.iter().find(|e| e.id == *key).unwrap();
            assert_eq!(e.form.shell(), *shell);
        }
    }
    Ok(())
}

#[test]
fn sentries_hatchlings_and_falling_blocks_keep_their_identity_in_frames() -> Result<()> {
    use rustcraft_survival::{
        alchemy::{Dose, Effect},
        life::{Body, Creature},
    };
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let feet = realm.online[&id].player.feet;
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let kinds = [
        Creature::Dolphin,
        Creature::HappyGhast,
        Creature::Frog,
        Creature::Turtle,
        Creature::Sniffer,
    ];
    for kind in kinds {
        life.entity(feet, Body::Young(kind), 6);
        life.entity(feet, Body::Creature(kind), 10);
    }
    life.entity(feet, Body::Creature(Creature::Shulker), 30);
    life.entity(
        feet,
        Body::ShulkerBullet {
            velocity: [0.1, 0., 0.],
        },
        1,
    );
    for id in [4379, 4388] {
        life.entity(feet, Body::FallingBlock { id, descent: 81 }, 1);
    }
    let effects = [
        Effect::Levitation,
        Effect::DolphinsGrace,
        Effect::SlowFalling,
        Effect::Haste,
        Effect::ConduitPower,
    ];
    for effect in effects {
        realm
            .explorers
            .get_mut(&id)
            .unwrap()
            .gear
            .effects
            .push(Dose {
                effect,
                ticks: 200,
                amplifier: 0,
                splash: false,
            });
    }
    let host = realm.frame(&id, &mut Baseline::default())?;
    let frame: Frame = postcard::from_bytes(&postcard::to_allocvec(&host)?)?;
    let bodies = || frame.entities.iter().map(|e| e.body);
    for kind in kinds {
        assert!(bodies().any(|b| matches!(b, Body::Young(k) if k == kind)));
        assert!(bodies().any(|b| matches!(b, Body::Creature(k) if k == kind)));
    }
    assert!(bodies().any(|b| matches!(b, Body::Creature(Creature::Shulker))));
    assert!(
        bodies().any(|b| matches!(b, Body::ShulkerBullet {velocity} if velocity == [0.1, 0., 0.]))
    );
    for material in [4379, 4388] {
        assert!(
            bodies().any(|b| matches!(b, Body::FallingBlock {id, descent: 81} if id == material))
        );
    }
    for effect in effects {
        assert_eq!(frame.explorer.gear.active(effect), Some(0));
    }
    Ok(())
}

#[test]
fn placement_actions_device_sounds_and_notes_round_trip() -> Result<()> {
    use rustcraft_voxel::{
        CopperSound,
        machines::{DeviceEvent, DeviceSound, Instrument, Note, ResourceSound},
    };
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    frame.resolved.through = 2;
    frame.placement = Some(crate::EditReceipt {
        sequence: 2,
        tick: 1,
        state: Block::HayBlockX.state_id(),
        cell: [1, 2, 3],
    });
    frame.field_actions = vec![
        (1, FieldAction::Strip),
        (2, FieldAction::Scrape),
        (3, FieldAction::RemoveWax),
        (4, FieldAction::Wax),
    ];
    let at = [0, 110, 0];
    let tick = 1;
    frame.devices = [
        DeviceSound::Lever(true),
        DeviceSound::TripwireAttach,
        DeviceSound::TripwireDetach,
        DeviceSound::TripwireClick(true),
        DeviceSound::TripwireClick(false),
        DeviceSound::MudFall(false),
        DeviceSound::MudFall(true),
        DeviceSound::PotFall,
        DeviceSound::ResourceFall(ResourceSound::Grass),
        DeviceSound::ChainFall,
        DeviceSound::CopperFall(CopperSound::Copper),
        DeviceSound::CopperFall(CopperSound::Grate),
        DeviceSound::CopperFall(CopperSound::Chain),
        DeviceSound::CopperFall(CopperSound::Bulb),
        DeviceSound::CopperBulb(false),
        DeviceSound::CopperBulb(true),
        DeviceSound::SculkSensor(true),
        DeviceSound::SculkSensor(false),
        DeviceSound::FoxSniff,
        DeviceSound::FoxSpit,
        DeviceSound::SculkBloom,
        DeviceSound::SculkShriek,
    ]
    .into_iter()
    .map(|sound| DeviceEvent { at, tick, sound })
    .collect();
    frame.notes = [Block::HayBlock, Block::BoneBlock, Block::PackedIce]
        .into_iter()
        .map(|b| Note {
            at,
            tick,
            pitch: 14,
            instrument: Instrument::above(b),
        })
        .collect();
    let copy: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    assert_eq!(copy.placement, frame.placement);
    assert_eq!(copy.placed(), frame.placement);
    assert_eq!(copy.field_actions, frame.field_actions);
    assert_eq!(copy.devices, frame.devices);
    assert_eq!(postcard::to_allocvec(&DeviceSound::SculkBloom)?, [35]);
    assert_eq!(postcard::to_allocvec(&DeviceSound::FoxSniff)?, [36]);
    assert_eq!(postcard::to_allocvec(&DeviceSound::FoxSpit)?, [37]);
    assert_eq!(copy.notes.len(), 3);
    for (note, voice) in
        copy.notes
            .iter()
            .zip([Instrument::Banjo, Instrument::Xylophone, Instrument::Chime])
    {
        assert_eq!((note.pitch, note.instrument), (14, voice));
    }
    Ok(())
}

#[test]
fn workshop_quote_round_trip_is_checked_against_the_live_server_input() -> Result<()> {
    use rustcraft_survival::stonecutting::Target;
    let mut life = Life::default();
    let mut world = World::new(44);
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    world.set(0, 116, 0, Block::SmithingTable);
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    for (slot, id) in actor.pack.grid.slots.iter_mut().zip([662, 276, 644]) {
        *slot = Some(Stack::one(id));
    }
    let view: Explorer = postcard::from_bytes(&postcard::to_allocvec(&actor)?)?;
    let quote = view.workshop().unwrap();
    let cmd: Command =
        postcard::from_bytes(&postcard::to_allocvec(&quote.command(Target::Cursor))?)?;
    actor.pack.grid.slots[1] = Some(Stack::one(278));
    life.act(&mut world, &mut actor, aim, false, Some(cmd));
    assert!(actor.pack.cursor.is_none());
    assert_eq!(actor.pack.grid.slots[0], Some(Stack::one(662)));
    actor.pack.grid.slots[1] = Some(Stack::one(276));
    life.act(&mut world, &mut actor, aim, false, Some(cmd));
    assert_eq!(actor.pack.cursor, Some(Stack::one(663)));
    assert!(actor.pack.grid.slots.iter().all(Option::is_none));
    Ok(())
}

#[test]
fn logic_operator_queue_restart_and_live_aim() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::progress::Mode;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let id = [8; 32];
    let guest = [7; 32];
    ops.joined(id, "Maker".into());
    ops.joined(guest, "Other".into());
    let program = "/logic command repeat unconditional always night";
    assert!(ops.run(Some(id), program, 0).is_err());
    assert!(ops.run(None, "give Maker 4394", 0).is_err());
    ops.run(None, "op Maker", 0)?;
    assert!(ops.run(Some(id), "/give Other 4397", 50).is_err());
    let mut r = Realm::open_with_rules(dir.path(), "99", None, Mode::Creative, true)?;
    r.join(id, "Maker".into(), 3)?;
    let (Action::Give(player, item), _) = ops.run(Some(id), "/give Maker 4394", 100)? else {
        panic!()
    };
    r.give(player, item)?;
    let actor = r.explorers.get_mut(&id).unwrap();
    assert!(actor.pack.items.belt.contains(&Some(item)));
    let slot = actor
        .pack
        .items
        .belt
        .iter()
        .position(|s| *s == Some(item))
        .unwrap() as u8;
    r.online.get_mut(&id).unwrap().relocate([0.5, 115., 2.5]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 114, 2, Block::Stone);
    layer.world.set(0, 116, -1, Block::Stone);
    let place = Input {
        slot,
        command: Some(Command::Use),
        ..Default::default()
    };
    let wire = postcard::to_allocvec(&place)?;
    r.input(&id, postcard::from_bytes(&wire)?)?;
    ops.run(None, "deop Maker", 150)?;
    r.refresh_logic_access(|p| ops.is_operator(p));
    r.step();
    let block = |r: &mut Realm| {
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(0, 116, 0)
    };
    assert_eq!(block(&mut r), Block::Air);
    ops.run(None, "op Maker", 200)?;
    r.input(&id, postcard::from_bytes(&wire)?)?;
    r.refresh_logic_access(|p| ops.is_operator(p));
    r.step();
    assert_eq!(block(&mut r), Block::CommandBlock);
    let (Action::Logic(who, edit), _) = ops.run(Some(id), program, 250)? else {
        panic!()
    };
    assert_eq!(who, id);
    // A nearer obstruction appearing before application takes precedence.
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 116, 1, Block::Stone);
    assert!(r.edit_logic(who, edit).is_err());
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 116, 1, Block::Air);
    assert!(r.edit_logic(who, edit)?.contains("armed"));
    r.step();
    r.step();
    assert_eq!(block(&mut r), Block::RepeatingCommandBlock);
    assert_eq!(r.layers[&Dimension::Overworld].life.world_time(), 13000);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "99", None)?;
    r.join(id, "Maker".into(), 3)?;
    r.set_time(1000);
    for _ in 0..3 {
        r.step();
    }
    assert_eq!(block(&mut r), Block::RepeatingCommandBlock);
    assert!(!r.layers[&Dimension::Overworld].life.night());
    assert!(
        r.edit_logic(
            who,
            rustcraft_survival::life::logic::Edit::parse("inspect").unwrap()
        )?
        .contains("inactive")
    );
    r.explorers.get_mut(&id).unwrap().mode = Mode::Survival;
    assert!(r.edit_logic(who, edit).is_err());
    assert!(r.give(id, item).is_err());
    for (i, bad) in [
        "mode 1",
        "save 0 1 1",
        "save 4 4 5",
        "save 1 1 1 extra",
        "connect 9",
        "command impulse unconditional power stop",
        "command repeat conditional always day extra",
        "inspect 0 116 0",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            ops.run(Some(id), &format!("/logic {bad}"), 300 + 50 * i as u64)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn logic_game_test_operator_permissions_and_persistent_result() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::progress::Mode;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let id = [8; 32];
    ops.joined(id, "Maker".into());
    ops.joined([7; 32], "Guest".into());
    assert!(ops.run(Some(id), "/test run", 0).is_err());
    assert!(ops.run(None, "test run", 0).is_err());
    ops.run(None, "op Maker", 0)?;
    assert!(ops.run(Some(id), "/give Guest 4399", 50).is_err());
    assert!(ops.run(Some(id), "/give Guest 4400", 50).is_err());
    assert!(ops.run(Some(id), "/test log /op Guest", 50).is_err());
    let mut r = Realm::open_with_rules(dir.path(), "99", None, Mode::Creative, true)?;
    r.join(id, "Maker".into(), 3)?;
    for item_id in [4399, 4400] {
        let (Action::Give(player, item), _) =
            ops.run(Some(id), &format!("/give Maker {item_id}"), 100)?
        else {
            panic!()
        };
        r.give(player, item)?;
        assert!(r.explorers[&id].pack.items.belt.contains(&Some(item)));
    }
    r.online.get_mut(&id).unwrap().relocate([0.5, 115., 2.5]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 114, 2, Block::Stone);
    layer.world.set(0, 116, 0, Block::TestInstanceBlock);
    layer.world.set(1, 116, 0, Block::TestBlock);
    layer.world.set(2, 116, 0, Block::TestAccept);
    let (Action::Logic(who, edit), _) = ops.run(Some(id), "/test run", 150)? else {
        panic!()
    };
    assert_eq!(who, id);
    let block = |r: &mut Realm| {
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(0, 116, 0)
    };
    r.explorers.get_mut(&id).unwrap().mode = Mode::Survival;
    assert!(r.edit_logic(who, edit).is_err());
    assert_eq!(block(&mut r), Block::TestInstanceBlock);
    r.explorers.get_mut(&id).unwrap().mode = Mode::Creative;
    // Looking at the nearby Start must never run the instance by proximity.
    r.online.get_mut(&id).unwrap().player.yaw = 0.53;
    assert!(r.edit_logic(who, edit).is_err());
    assert_eq!(block(&mut r), Block::TestInstanceBlock);
    r.online.get_mut(&id).unwrap().player.yaw = 0.;
    assert!(r.edit_logic(who, edit)?.contains("Running"));
    assert_eq!(block(&mut r), Block::TestRunning);
    r.step();
    assert_eq!(block(&mut r), Block::TestPassed);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "99", None)?;
    r.join(id, "Maker".into(), 3)?;
    assert_eq!(block(&mut r), Block::TestPassed);
    ops.run(None, "deop Maker", 200)?;
    assert!(ops.run(Some(id), "/test reset", 250).is_err());
    Ok(())
}

#[test]
fn give_stacks_fresh_maps_but_keeps_bottles_and_boxes_in_separate_slots() -> Result<()> {
    use crate::operators::{Action, Operators};
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let mut r = Realm::open(dir.path(), "99", None)?;
    let id = [8; 32];
    ops.joined(id, "Maker".into());
    r.join(id, "Maker".into(), 3)?;
    let (Action::Give(player, maps), _) = ops.run(None, "/give Maker 358 64", 0)? else {
        panic!()
    };
    assert_eq!(r.give(player, maps)?, "Gave 64 of item 358");
    assert_eq!(
        r.explorers[&id].pack.items.belt[0],
        Stack::checked(358, 0, 64)
    );
    for (slot, code) in [(1, 373), (3, 4337)] {
        let (Action::Give(player, item), _) = ops.run(None, &format!("/give Maker {code} 2"), 0)?
        else {
            panic!()
        };
        assert!(!item.valid_for_transfer());
        assert_eq!(r.give(player, item)?, format!("Gave 2 of item {code}"));
        assert_eq!(
            &r.explorers[&id].pack.items.belt[slot..slot + 2],
            &[Some(Stack::one(code)); 2]
        );
    }
    Ok(())
}

#[test]
fn bulk_bucket_gifts_report_only_the_room_in_valid_stacks() -> Result<()> {
    use crate::operators::{Action, Operators};
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let mut r = Realm::open(dir.path(), "99", None)?;
    let id = [8; 32];
    ops.joined(id, "Maker".into());
    r.join(id, "Maker".into(), 3)?;
    let (Action::Give(player, item), _) = ops.run(None, "give Maker 325 64", 0)? else {
        panic!()
    };
    let full = Stack {
        count: 16,
        ..Stack::one(325)
    };
    assert_eq!(r.give(player, item)?, "Gave 64 of item 325");
    let inv = &mut r.explorers.get_mut(&id).unwrap().pack.items;
    assert_eq!(&inv.belt[..4], &[Some(full); 4]);
    inv.belt.fill(Some(full));
    inv.bag.fill(Some(full));
    inv.belt[4] = None;
    inv.bag[2] = Some(Stack { count: 15, ..full });
    assert_eq!(r.give(player, item)?, "Gave 17 of item 325");
    assert_eq!(r.give(player, item)?, "Gave 0 of item 325");
    assert!(r.give(player, Stack { meta: 1, ..item }).is_err());
    let inv = &r.explorers[&id].pack.items;
    assert!(inv.belt.iter().chain(&inv.bag).all(|v| *v == Some(full)));
    let inv = &mut r.explorers.get_mut(&id).unwrap().pack.items;
    inv.belt[..3].fill(None);
    let (Action::Give(player, tack), _) = ops.run(None, "give Maker 512 4", 0)? else {
        panic!()
    };
    assert_eq!(r.give(player, tack)?, "Gave 3 of item 512");
    assert_eq!(
        &r.explorers[&id].pack.items.belt[..3],
        &[Some(Stack::one(512)); 3]
    );
    Ok(())
}

#[test]
fn special_actors_keep_their_bodies_in_both_viewers_frames() -> Result<()> {
    use rustcraft_survival::life::{
        Body,
        Creature::{Giant, Illusioner},
    };
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let owner = [41; 32];
    let guest = [42; 32];
    realm.join(owner, "Player".into(), 2)?;
    realm.join(guest, "Visitor".into(), 2)?;
    let feet = realm.online[&owner].player.feet;
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entity(feet, Body::Creature(Giant), 100);
    life.entity(feet, Body::Creature(Illusioner), 32);

    for peer in [owner, guest] {
        let frame = realm.frame(&peer, &mut Baseline::default())?;
        let visible = Frame::from_scene(frame.decode_scene()?).expect("valid observer frame");
        for (kind, health) in [(Giant, 100), (Illusioner, 32)] {
            let mut found = visible
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(k) if k == kind));
            assert_eq!(found.next().unwrap().health, health);
            assert!(found.next().is_none());
        }
        assert!(
            !visible
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Young(_)))
        );
    }
    Ok(())
}

#[test]
fn tide_inlay_reaches_observer_after_a_checkpoint_without_exposing_wear() -> Result<()> {
    use rustcraft_survival::{life::Station, trim::worn_piece, workshop::Kind};
    for (id, template) in [(310, 729), (725, 729), (310, 744), (725, 760)] {
        let root = tempfile::tempdir()?;
        let mut realm = Realm::open(root.path(), "49", None)?;
        let viewer = [41; 32];
        let wearer = [42; 32];
        realm.join(viewer, "Viewer".into(), 2)?;
        realm.join(wearer, "Wearer".into(), 2)?;
        let actor = realm.explorers.get_mut(&wearer).unwrap();
        let plain = Stack {
            meta: 58,
            ..Stack::one(id)
        };
        actor.station = Station::Workshop([0; 3], Kind::Smithing);
        actor.pack.grid.slots[..3].copy_from_slice(&[
            Some(Stack::one(template)),
            Some(plain),
            Some(Stack::one(388)),
        ]);
        let adorned = actor.workshop().unwrap().result;
        assert_eq!(adorned.trim().unwrap().template(), template);
        actor.pack.grid.slots.fill(None);
        actor.station = Station::Closed;
        actor.gear.armor[0] = Some(adorned);
        realm.checkpoint().write()?;
        drop(realm);
        let mut realm = Realm::open(root.path(), "49", None)?;
        realm.join(viewer, "Viewer".into(), 2)?;
        realm.join(wearer, "Wearer".into(), 2)?;
        assert_eq!(realm.explorers[&wearer].gear.armor[0], Some(adorned));
        for stack in [
            adorned,
            Stack {
                meta: adorned.meta - 1,
                ..adorned
            },
            plain,
        ] {
            realm.explorers.get_mut(&wearer).unwrap().gear.armor[0] = Some(stack);
            let frame = realm.frame(&viewer, &mut Baseline::default())?;
            let copy: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            let appearance = copy.peers[0].armor[0];
            assert_eq!(worn_piece(appearance), (id, stack.trim()));
            assert_eq!(
                appearance,
                if stack == plain {
                    id
                } else {
                    adorned.worn_appearance()
                }
            );
        }
    }
    Ok(())
}

#[test]
fn an_ordinary_update_saves_bytes_and_decodes_without_a_previous_packet() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "49", None)?;
    let owner = [40; 32];
    let (_, mut baseline) = realm.join(owner, "Owner".into(), 2)?;
    realm.join([41; 32], "Guest".into(), 2)?;
    realm.frame(&owner, &mut baseline)?;
    realm.step();
    let frame = realm.frame(&owner, &mut baseline)?;
    let plain = postcard::to_allocvec(&frame.scene())?;
    assert!(plain.len() < 1024);
    let packet = frame.web_packet()?;
    assert!(
        packet.len() < plain.len(),
        "{} bytes on the wire for a {} byte view",
        packet.len(),
        plain.len()
    );
    let received = Frame::from_web_packet(&packet)?;
    assert_eq!(postcard::to_allocvec(&received.scene())?, plain);
    Ok(())
}

#[test]
fn operator_tools_require_a_live_role_for_grants_stick_use_and_cart_launch() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::progress::Mode;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let id = [8; 32];
    let guest = [7; 32];
    ops.joined(id, "Maker".into());
    ops.joined(guest, "Guest".into());
    let mut r = Realm::open_with_rules(dir.path(), "99", None, Mode::Creative, true)?;
    r.join(id, "Maker".into(), 3)?;
    let target = |r: &mut Realm| {
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(0, 116, 0)
    };
    r.online.get_mut(&id).unwrap().relocate([0.5, 115., 2.5]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 114, 2, Block::Stone);
    layer.world.set(0, 115, 0, Block::Stone);
    layer.world.set(0, 116, 0, Block::Log);
    assert!(ops.run(Some(guest), "/logic cart night", 0).is_err());
    ops.run(None, "op Maker", 50)?;
    for (i, (tool, pitch)) in [(837, 0.), (836, (-0.56_f32).atan2(2.))]
        .into_iter()
        .enumerate()
    {
        let now = 100 + i as u64 * 500;
        assert!(
            ops.run(Some(id), &format!("/give Guest {tool}"), now)
                .is_err()
        );
        let (Action::Give(player, item), _) =
            ops.run(Some(id), &format!("/give Maker {tool}"), now + 50)?
        else {
            panic!()
        };
        r.explorers.get_mut(&id).unwrap().mode = Mode::Survival;
        assert!(r.give(player, item).is_err());
        r.explorers.get_mut(&id).unwrap().mode = Mode::Creative;
        r.give(player, item)?;
        let slot = r.explorers[&id]
            .pack
            .items
            .belt
            .iter()
            .position(|s| *s == Some(item))
            .unwrap() as u8;
        if tool == 836 {
            r.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .set(0, 116, 0, Block::Rail);
        }
        let wire = postcard::to_allocvec(&Input {
            slot,
            pitch,
            command: Some(Command::Use),
            ..Default::default()
        })?;
        r.input(&id, postcard::from_bytes(&wire)?)?;
        ops.run(None, "deop Maker", now + 100)?;
        r.refresh_logic_access(|key| ops.is_operator(key));
        r.step();
        if tool == 837 {
            assert_eq!(target(&mut r), Block::Log);
        } else {
            assert!(ops.run(Some(id), "/logic cart night", now + 150).is_err());
            let layer = &r.layers[&Dimension::Overworld];
            assert_eq!(layer.life.fleet.views().count(), 0);
        }
        ops.run(None, "op Maker", now + 200)?;
        r.refresh_logic_access(|key| ops.is_operator(key));
        r.input(&id, postcard::from_bytes(&wire)?)?;
        r.step();
        assert_eq!(
            r.explorers[&id].pack.items.belt[usize::from(slot)],
            Some(item)
        );
        if tool == 837 {
            assert_eq!(
                target(&mut r),
                Block::Log.property_edits(false)[0].next.unwrap()
            );
        } else {
            let layer = &r.layers[&Dimension::Overworld];
            assert_eq!(layer.life.fleet.views().count(), 1);
            r.online.get_mut(&id).unwrap().player.pitch = 0.;
            let (Action::Logic(who, edit), _) =
                ops.run(Some(id), "/logic cart night", now + 250)?
            else {
                panic!()
            };
            assert!(r.edit_logic(who, edit)?.contains("Armed"));
            assert!(
                ops.run(Some(id), "/logic cart /give Guest 1", now + 300)
                    .is_err()
            );
        }
    }
    Ok(())
}
