use super::*;
use crate::progress::Mode;
use rustcraft_voxel::{ChunkPos, Generator, machines::Effect};

const P: Cell = [15, 115, 4];
const Q: Cell = [16, 115, 4];
const DIAMONDS: Stack = Stack {
    id: 264,
    meta: 0,
    count: 7,
};

fn aim([x, y, z]: Cell) -> Aim {
    Aim {
        feet: [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([x, y, z], [x, y, z + 1])),
        can_place: true,
    }
}

fn command(life: &mut Life, w: &mut World, a: &mut Explorer, p: Cell, command: Command) {
    life.act(w, a, aim(p), false, Some(command));
}

fn reload(life: &mut Life, w: &mut World) {
    let mut terrain = Vec::new();
    w.snapshot().write_to(&mut terrain).unwrap();
    *w = World::from_bytes(&terrain).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn only_the_opener_who_generates_bastion_loot_earns_the_achievement() {
    use crate::progress::Goal;
    let mut life = Life::default();
    let mut w = World::with_generator(1, Generator::NetherOres);
    let mut finder = Explorer::default();
    let mut visitor = Explorer {
        owner: 5,
        ..Default::default()
    };
    let p = [-410, 33, 248];
    let [x, y, z] = p;
    w.set(x, y + 1, z, Block::Stone);
    command(&mut life, &mut w, &mut visitor, p, Command::Use);
    assert_eq!(visitor.station, Station::Closed);
    assert!(!visitor.journal.has(Goal::BastionLoot));
    assert!(life.chest(p).is_none());
    // The nonconducting egg leaves the lid accessible. Seeing it above
    // the chest is separate from obtaining the egg in an inventory.
    w.set(x, y + 1, z, Block::DragonEgg);
    command(&mut life, &mut w, &mut finder, p, Command::Use);
    assert_eq!(finder.station, Station::Chest(p));
    assert!(finder.journal.has(Goal::BastionLoot));
    assert!(!finder.journal.has(Goal::DragonEgg));
    let rolled = *life.chest(p).unwrap();
    w.set(x, y + 1, z, Block::Air);
    reload(&mut life, &mut w);
    command(&mut life, &mut w, &mut visitor, p, Command::Use);
    assert_eq!(visitor.station, Station::Chest(p));
    assert!(!visitor.journal.has(Goal::BastionLoot));
    assert_eq!(life.chest(p), Some(&rolled));

    // A machine can materialize the loot before any player sees it.
    let auto = [231, 33, 7];
    life.prepare_storage(&mut w, auto);
    let mut late = Explorer::default();
    command(&mut life, &mut w, &mut late, auto, Command::Use);
    assert_eq!(late.station, Station::Chest(auto));
    assert!(!late.journal.has(Goal::BastionLoot));
}

#[test]
fn playlist_swaps_in_slot_order_with_a_single_cursor_across_reload() {
    let (mut l, mut w, mut actor) = (Life::default(), World::new(77), Explorer::default());
    let chest = [15, 116, 4];
    place(&mut l, &mut w, P, Block::Jukebox);
    actor.pack.items.belt[0] = Some(Stack::one(54));
    let hit = Aim {
        hit: Some((P, chest)),
        ..aim(P)
    };
    assert_eq!(
        l.act(&mut w, &mut actor, hit, false, Some(Command::Use))
            .changed,
        Some(chest)
    );
    assert!(l.open_storage(&mut w, chest));
    *l.storage_slot(chest, 0).unwrap() = Some(DIAMONDS);
    for (slot, id) in [(1, 2256), (5, 2257), (26, 2258)] {
        *l.storage_slot(chest, slot).unwrap() = Some(Stack::one(id));
    }
    l.step_machines(&mut w, &[aim(P).feet; 2]);
    assert_eq!(l.furnishings.records[&P].disc, 2256);
    assert_eq!(l.chest(chest).unwrap()[1], None);
    l.time = 2399;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.furnishings.records[&P].disc, 2256);
    l.time = 2400;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.furnishings.records[&P].disc, 2257);
    assert_eq!(l.chest(chest).unwrap()[5], Some(Stack::one(2256)));
    reload(&mut l, &mut w);
    assert_eq!(at(&mut w, P), Block::Jukebox);
    l.check_storage(&w);
    l.time += 2540;
    l.step_machines(&mut w, &[aim(P).feet; 2]);
    assert_eq!(l.furnishings.records[&P].disc, 2258);
    assert_eq!(l.chest(chest).unwrap()[26], Some(Stack::one(2257)));
    l.time += 2680;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.furnishings.records[&P].disc, 2256);
    assert_eq!(l.chest(chest).unwrap()[5], Some(Stack::one(2258)));
    assert_eq!(l.chest(chest).unwrap()[0], Some(DIAMONDS));
    assert_eq!(l.chest(chest).unwrap().iter().flatten().count(), 3);
    assert!(l.entities.is_empty());
}

#[test]
fn playlist_rejects_paired_chests_and_unrelated_containers_without_loading_terrain() {
    for (container, eligible) in [
        (Block::Chest, true),
        (Block::TrappedChest, true),
        (Block::WaxedOxidizedCopperChest, true),
        (Block::Chest.chest_pose(1, 1), false),
        (Block::CopperChest.chest_pose(3, 2), false),
        (Block::EnderChest, false),
        (Block::Barrel, false),
    ] {
        let (mut l, mut w) = (Life::default(), World::new(77));
        // Existing saves may have an inventory with no remembered cursor.
        let chest = [15, 116, 4];
        w.set(15, 115, 4, Block::Jukebox);
        w.set(15, 116, 4, container);
        let slot = Some(Stack::one(2256));
        l.environment.chests.entry(chest).or_insert([None; 27])[3] = slot;
        w.unload(ChunkPos::at(15, 4));
        l.check_storage(&w);
        l.tick_playlists(&mut w);
        assert!(w.loaded_block(P).is_none());
        assert_eq!(l.chest(chest).unwrap()[3], slot);
        if container == Block::Chest {
            w.set(16, 116, 4, Block::Chest);
            assert_eq!(at(&mut w, P), Block::Jukebox);
            l.tick_playlists(&mut w);
            assert!(!l.furnishings.records.contains_key(&P));
            w.set(16, 116, 4, Block::Air);
        }
        assert_eq!(at(&mut w, P), Block::Jukebox);
        l.tick_playlists(&mut w);
        assert_eq!(
            l.furnishings.records.contains_key(&P),
            eligible,
            "{container:?}"
        );
        assert_eq!(
            l.chest(chest).unwrap()[3],
            if eligible { None } else { slot }
        );
    }
}

#[test]
fn jukebox_drives_neighbors_only_during_playback_even_on_the_first_tick_after_reload() {
    let mut w = World::with_generator(70, Generator::Void);
    let (mut l, mut a) = (Life::default(), Explorer::default());
    let indirect = [15, 115, 6];
    place(&mut l, &mut w, P, Block::Jukebox);
    place(&mut l, &mut w, Q, Block::RedstoneWire);
    place(&mut l, &mut w, [15, 115, 5], Block::Stone);
    place(&mut l, &mut w, indirect, Block::RedstoneWire);
    w.set(14, 115, 4, Block::RedstoneLamp);
    // Even a stopped tray connects to dust, so it can't become a dot.
    assert!(!l.machines.interact(&mut w, Q, 0));
    a.pack.items.belt[0] = Some(Stack::one(2256));
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(l.machines.signal(P), 15);
    l.tick(&mut w, &[]);
    assert_eq!(l.machines.signal(Q), 15);
    assert_eq!(l.machines.signal(indirect), 0);
    assert_eq!(w.get(14, 115, 4), Block::LitRedstoneLamp);

    // A tray from a save predating playlist cursors still has a clock.
    l.playlists.clear();
    for (time, level) in [(2399, 15), (2400, 0)] {
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, P), Block::Jukebox);
        assert!(at(&mut w, Q).wire_lit());
        l.time = time - 1;
        l.tick(&mut w, &[]);
        assert_eq!(l.machines.signal(P), level);
        assert_eq!(l.machines.signal(Q), level);
        assert_eq!(l.machines.signal(indirect), 0);
        assert_eq!(l.furnishings.records[&P].disc, 2256);
    }
    for _ in 0..5 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(w.get(14, 115, 4), Block::RedstoneLamp);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    a.pack.items.belt[0] = Some(Stack::one(2257));
    command(&mut l, &mut w, &mut a, P, Command::Use);
    l.tick(&mut w, &[]);
    assert_eq!(l.machines.signal(Q), 15);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(l.machines.signal(P), 0);
    l.tick(&mut w, &[]);
    assert_eq!(l.machines.signal(Q), 0);
}

#[test]
fn jukebox_occupancy_pulses_an_observer_and_vibrates_across_a_save() {
    let (mut l, mut a) = (Life::default(), Explorer::default());
    let mut w = World::with_generator(72, Generator::Void);
    place(&mut l, &mut w, Q, Block::Jukebox);
    place(&mut l, &mut w, P, Block::Observer);
    let sensor = [17, 115, 4];
    w.set(17, 115, 4, Block::SculkSensor);
    l.step_machines(&mut w, &[]);
    a.pack.items.belt[0] = Some(Stack::one(2256));
    for start in [1, 2410] {
        l.time = start;
        command(&mut l, &mut w, &mut a, Q, Command::Use);
        l.step_machines(&mut w, &[]);
        assert_eq!(l.machines.signal(P), 0);
        assert_eq!(l.furnishings.records.contains_key(&Q), start == 1);
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, Q), Block::Jukebox);
        assert_eq!(at(&mut w, P), Block::observer([1, 0, 0], false));
        l.check_storage(&w);
        for elapsed in 1..=5 {
            l.time = start + elapsed;
            l.step_machines(&mut w, &[]);
            assert_eq!(
                l.machines.signal(P),
                if matches!(elapsed, 2 | 3) { 15 } else { 0 }
            );
            if elapsed == 1 {
                assert_eq!(l.machines.sculk_frequency(sensor), 11);
            }
        }
        if start == 1 {
            // Let the sensor finish its active and cooldown phases before
            // skipping to the song's final ticks.
            for t in [32, 42].into_iter().chain(2399..=2409) {
                l.time = t;
                l.step_machines(&mut w, &[]);
                assert_eq!(l.machines.signal(P), 0);
            }
            assert_eq!(l.machines.signal(Q), 0);
            assert!(l.furnishings.records.contains_key(&Q));
        }
    }
}

#[test]
fn playlist_comparator_tracks_the_current_tray_across_a_chunk_seam() {
    let (mut l, mut w) = (Life::default(), World::new(77));
    let chest = [15, 116, 4];
    place(&mut l, &mut w, P, Block::Jukebox);
    place(&mut l, &mut w, Q, Block::Comparator);
    let watcher = [14, 115, 4];
    place(&mut l, &mut w, watcher, Block::Observer);
    assert!(l.change(&mut w, chest, Block::Chest));
    l.prepare_storage(&mut w, chest);
    *l.storage_slot(chest, 0).unwrap() = Some(Stack::one(2256));
    *l.storage_slot(chest, 9).unwrap() = Some(Stack::one(2262));
    for (time, signal) in [(0, 1), (2400, 7)] {
        for t in time..=time + 4 {
            l.time = t;
            l.step_machines(&mut w, &[]);
            assert_eq!(l.machines.signal(P), 15);
            // The first record fills the empty tray. Later swaps preserve occupancy.
            assert_eq!(
                l.machines.signal(watcher),
                if matches!(t, 2 | 3) { 15 } else { 0 }
            );
        }
        assert_eq!(l.machines.signal(Q), signal);
    }
    assert!(l.change(&mut w, chest, Block::Air));
    for t in 5640..=5642 {
        l.time = t;
        l.step_machines(&mut w, &[]);
    }
    assert_eq!(l.machines.signal(P), 0);
    assert_eq!(l.machines.signal(Q), 7);
}

#[test]
fn playlist_ejection_advances_immediately_and_breaking_drops_only_the_tray() {
    let (mut l, mut w, mut actor) = (Life::default(), World::new(77), Explorer::default());
    let chest = [15, 116, 4];
    place(&mut l, &mut w, P, Block::Jukebox);
    actor.pack.items.belt[0] = Some(Stack::one(2256));
    command(&mut l, &mut w, &mut actor, P, Command::Use);
    assert!(actor.pack.items.belt[0].is_none());
    assert!(l.change(&mut w, chest, Block::TrappedChest));
    assert!(l.open_storage(&mut w, chest));
    *l.storage_slot(chest, 6).unwrap() = Some(Stack::one(2257));
    l.time = 8;
    command(&mut l, &mut w, &mut actor, P, Command::Use);
    assert_eq!(drops(&l, 2256), [Stack::one(2256)]);
    assert!(l.entities[0].at[1] > 117.);
    assert_eq!(l.furnishings.records[&P].disc, 2257);
    assert_eq!(l.furnishings.records[&P].started, 8);
    assert_eq!(l.machines.signal(P), 15);
    assert!(l.chest(chest).unwrap()[6].is_none());
    l.time += 2540;
    l.tick_playlists(&mut w);
    assert_eq!(l.furnishings.records[&P].started, l.time);
    *l.storage_slot(chest, 1).unwrap() = Some(Stack::one(2258));
    assert!(l.change(&mut w, P, Block::Air));
    l.tick_playlists(&mut w);
    assert_eq!(drops(&l, 2257), [Stack::one(2257)]);
    assert_eq!(l.machines.signal(P), 0);
    assert!(!l.playlists.contains_key(&P));
    assert!(!l.furnishings.records.contains_key(&P));
    assert_eq!(l.chest(chest).unwrap()[1], Some(Stack::one(2258)));
}

#[test]
fn saved_chest_keeps_harness_colors_and_legacy_saddles_separate() {
    let mut life = Life::default();
    let saddle: Stack = serde_json::from_str(r#"{"id":329,"meta":0,"count":1}"#).unwrap();
    let mut contents = [None; 27];
    contents[0] = Some(saddle);
    for meta in 0..16 {
        contents[1 + meta as usize] = Some(Stack {
            meta,
            ..Stack::one(708)
        });
    }
    life.environment.chests.insert(P, contents);
    let encoded = serde_json::to_vec(&life).unwrap();
    let loaded: Life = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(loaded.chest(P), Some(&contents));
    for bad in [
        Stack {
            meta: 16,
            ..Stack::one(708)
        },
        Stack {
            count: 2,
            ..Stack::one(708)
        },
    ] {
        life.environment.chests.get_mut(&P).unwrap()[1] = Some(bad);
        assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&life).unwrap()).is_err());
    }
}

fn drops(life: &Life, item: u16) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item => Some(s),
            _ => None,
        })
        .collect()
}

fn place(life: &mut Life, w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y - 1, z, Block::Obsidian);
    assert!(life.change(w, [x, y, z], b));
    life.machines.edit(w, [x, y, z], [1., 0., 0.], [0, -1, 0]);
}

fn occupied_shelf_and_lectern() -> (Life, World) {
    let (mut life, mut w) = (Life::default(), World::new(77));
    place(&mut life, &mut w, P, Block::OakShelf);
    place(&mut life, &mut w, Q, Block::Lectern);
    life.furnishings.shelves.insert(
        P,
        crate::furnishings::Shelf {
            id: Block::OakShelf.launch_id(),
            slots: [Some(DIAMONDS), None, Some(Stack::one(280))],
        },
    );
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(386));
    command(&mut life, &mut w, &mut actor, Q, Command::Use);
    assert!(actor.pack.items.belt[0].is_none());
    life.release_detached(&mut w);
    life.check_storage(&w);
    assert!(life.library.positions().eq([Q]));
    assert!(life.entities.is_empty());
    (life, w)
}

#[test]
fn burning_shelves_and_lecterns_spill_once_even_across_a_pending_save() {
    for (shelf, lectern, save_first) in [
        (Block::Fire, Block::Air, false),
        (Block::Air, Block::Fire, true),
    ] {
        let (mut life, mut w) = occupied_shelf_and_lectern();
        assert!(life.environment.set(&mut w, 1, P, shelf));
        assert!(life.environment.set(&mut w, 1, Q, lectern));
        for save in [save_first, true] {
            if save {
                reload(&mut life, &mut w);
            }
            life.release_detached(&mut w);
            life.check_storage(&w);
            assert!(life.furnishings.shelves.is_empty());
            assert!(life.library.positions().next().is_none());
            assert_eq!(drops(&life, 264), [DIAMONDS]);
            assert_eq!(drops(&life, 280), [Stack::one(280)]);
            assert_eq!(drops(&life, 386), [Stack::one(386)]);
        }
    }
}

#[test]
fn queued_support_loss_keeps_contents_of_rebuilt_shelves_and_lecterns() {
    let (mut life, mut w) = occupied_shelf_and_lectern();
    assert!(life.environment.set(&mut w, 1, P, Block::Air));
    assert!(life.environment.set(&mut w, 1, Q, Block::Fire));
    let replacement = Block::wood_shelf(0, 3, 1, false);
    w.set(P[0], P[1], P[2], replacement);
    w.set(Q[0], Q[1], Q[2], Block::PoweredReadingLecternEast);
    reload(&mut life, &mut w);
    life.release_detached(&mut w);
    life.check_storage(&w);
    assert_eq!(at(&mut w, P), replacement);
    assert_eq!(at(&mut w, Q), Block::PoweredReadingLecternEast);
    assert_eq!(life.furnishings.shelves[&P].slots[0], Some(DIAMONDS));
    assert!(life.library.positions().eq([Q]));
    assert!(life.entities.is_empty());
}

#[test]
fn break_step_save_keeps_whole_stacks_once_and_obeys_tool_and_mode() {
    for (mode, tool, base) in [
        (Mode::Creative, None, 0),
        (Mode::Survival, None, 0),
        (Mode::Survival, Some(Stack::one(278)), 1),
    ] {
        for quantity in [1_usize, 64, 576] {
            let (mut w, mut l, mut actor) = (World::new(77), Life::default(), Explorer::default());
            actor.mode = mode;
            place(&mut l, &mut w, P, Block::Dispenser);
            for _ in 0..quantity {
                actor.pack.items.belt[0] = Some(Stack::one(4));
                command(&mut l, &mut w, &mut actor, P, Command::Use);
                assert_eq!(actor.pack.items.belt[0].is_some(), mode == Mode::Creative);
            }
            actor.pack.items.belt[0] = tool;
            for _ in 0..400 {
                if l.act(&mut w, &mut actor, aim(P), true, None).changed == Some(P) {
                    break;
                }
            }
            l.take_changes();
            let check = |life: &Life| {
                let stacks = drops(life, 4);
                assert_eq!(stacks.len(), quantity.div_ceil(64));
                assert_eq!(
                    stacks.iter().map(|s| usize::from(s.count)).sum::<usize>(),
                    quantity
                );
                assert_eq!(drops(life, 23).len(), base);
            };
            check(&l);
            for _ in 0..2 {
                reload(&mut l, &mut w);
                assert_eq!(at(&mut w, P), Block::Air);
                check(&l);
            }
            for _ in 0..6 {
                l.tick(&mut w, &[]);
            }
            check(&l);
        }
    }
}

#[test]
fn machine_removal_is_durable_without_consuming_notes_or_other_pending_pulses() {
    for edit in [true, false] {
        let (mut w, mut l) = (World::new(86), Life::default());
        let lever = [14, 115, 4];
        let second = [13, 115, 4];
        let note = [18, 115, 4];
        for p in [P, second] {
            place(&mut l, &mut w, p, Block::Dispenser);
        }
        place(&mut l, &mut w, lever, Block::Lever);
        place(&mut l, &mut w, note, Block::NoteBlock);
        for _ in 0..17 {
            assert!(l.machines.load_dispenser(&mut w, P, 35, 11, 64));
        }
        assert!(l.machines.load_dispenser(&mut w, P, 358, 0x1234, 1));
        assert!(l.machines.load_dispenser(&mut w, second, 264, 0, 64));
        assert!(l.machines.interact(&mut w, lever, 0));
        l.tick(&mut w, &[]);
        assert!(l.machines.interact(&mut w, note, 1));
        w.set(P[0], P[1], P[2], Block::Air);
        if edit {
            l.machines.edit(&mut w, P, [0.; 3], [0, -1, 0]);
        } else {
            l.machines.neighbor_change(P);
            l.machines.tick(&mut w, 2);
        }
        assert!(
            matches!(l.machines.take_effects()[..],[Effect::Note { at, pitch: 1 }] if at == note)
        );
        assert!(drops(&l, 35).is_empty());
        reload(&mut l, &mut w);
        for _ in 2..=4 {
            l.tick(&mut w, &[]);
        }
        assert_eq!(
            drops(&l, 35),
            [Stack {
                id: 35,
                meta: 11,
                count: 17
            }]
        );
        assert_eq!(
            drops(&l, 358),
            [Stack {
                id: 358,
                meta: 0x1234,
                count: 1
            }]
        );
        assert!(drops(&l, 264).is_empty());
        reload(&mut l, &mut w);
        for _ in 5..=9 {
            l.tick(&mut w, &[]);
        }
        assert_eq!(drops(&l, 264), [Stack::one(264)]);
        assert_eq!(drops(&l, 35).len(), 1);
        assert_eq!(drops(&l, 358).len(), 1);
    }
}

#[test]
fn dispenser_use_never_falls_through_to_an_unrelated_item_action() {
    let (mut w, mut l, mut a) = (World::new(22), Life::default(), Explorer::default());
    place(&mut l, &mut w, P, Block::Dispenser);
    a.vitals.food = 10;
    let potion = Stack {
        id: 373,
        meta: 16,
        count: 1,
    };
    for item in [potion, Stack::one(332), Stack::one(344), Stack::one(368)] {
        a.pack.items.belt[0] = Some(item);
        command(&mut l, &mut w, &mut a, P, Command::Use);
        assert!(a.pack.items.belt[0].is_none());
    }
    for id in 11..16 {
        assert!(l.machines.load_dispenser(&mut w, P, id, 0, 64));
    }
    for id in [366, 4, 373] {
        a.pack.items.belt[0] = Some(Stack::one(id));
        command(&mut l, &mut w, &mut a, P, Command::Use);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(id)));
        assert!(!a.interaction.eating());
    }
    assert_eq!(a.vitals.food, 10);
    assert!(l.entities.is_empty());
    assert_eq!(at(&mut w, [15, 115, 5]), Block::Air);
    assert!(l.change(&mut w, P, Block::Stone));
    assert_eq!(drops(&l, 373), [potion]);
    assert_eq!(l.entities.len(), 9);
}

fn hot_furnace(raw: Stack) -> Furnace {
    let mut f = Furnace {
        input: Some(raw),
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..199 {
        f.tick();
    }
    assert_eq!(f.cook_ticks, 199);
    f
}

#[test]
fn cursor_swap_restarts_the_recipe_but_topping_up_or_changing_log_species_does_not() {
    let mut pack = Pack::default();
    for (input, held, continues) in [
        (Stack::one(337), Stack::one(365), false),
        (Stack::one(337), Stack::one(337), true),
        (
            Stack::one(17),
            Stack {
                meta: 2,
                ..Stack::one(17)
            },
            true,
        ),
    ] {
        let mut f = hot_furnace(input);
        let heat = f.burn_left;
        pack.cursor = Some(held);
        assert!(pack.click(Slot::SmeltInput, false, false, Some(&mut f)));
        f = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        assert_eq!(f.burn_left, heat);
        f.tick();
        assert_eq!(f.output.is_some(), continues);
        if !continues {
            assert_eq!(pack.cursor, Some(input));
            assert_eq!(f.cook_ticks, 1);
            for _ in 1..200 {
                f.tick();
            }
            assert_eq!(f.output, Some(Stack::one(366)));
        }
    }
}

#[test]
fn furnace_transactions_bind_progress_to_the_live_input_across_reload() {
    for cmd in [
        Command::MoveStack(Slot::Belt(0), Slot::SmeltInput),
        Command::SwapBelt(Slot::SmeltInput, 0),
        Command::QuickMove(Slot::SmeltInput),
    ] {
        let (mut w, mut l, mut a) = (World::new(3), Life::default(), Explorer::default());
        place(&mut l, &mut w, P, Block::Furnace);
        command(&mut l, &mut w, &mut a, P, Command::Use);
        *l.forge(P) = hot_furnace(Stack::one(337));
        a.pack.items.belt[0] = Some(Stack::one(365));
        command(&mut l, &mut w, &mut a, P, cmd);
        if matches!(cmd, Command::QuickMove(_)) {
            assert!(l.forge(P).input.is_none());
            command(&mut l, &mut w, &mut a, P, Command::QuickMove(Slot::Belt(0)));
        }
        assert_eq!(l.forge(P).input, Some(Stack::one(365)));
        assert_eq!(l.forge(P).cook_ticks, 0);
        assert!(
            a.pack
                .items
                .belt
                .iter()
                .chain(&a.pack.items.bag)
                .any(|s| *s == Some(Stack::one(337)))
        );
        reload(&mut l, &mut w);
        l.tick(&mut w, &[]);
        assert_eq!(l.furnace_at(P).unwrap().cook_ticks, 0);
        assert!(at(&mut w, P).is_furnace());
        l.tick(&mut w, &[]);
        let f = l.furnace_at(P).unwrap();
        assert_eq!(f.cook_ticks, 1);
        assert_eq!(f.output, None);
        assert!(at(&mut w, P).is_furnace());
        assert!(drops(&l, 365).is_empty());
    }
}

#[test]
fn both_lids_are_checked_before_loot_and_before_any_inventory_gesture() {
    let (mut w, mut l) = (World::new(6), Life::default());
    for p in [P, Q] {
        place(&mut l, &mut w, p, Block::Chest);
    }
    let mut a = Explorer::default();
    for cover in [Block::Stone, Block::Barrier] {
        w.set(16, 116, 4, cover);
        command(&mut l, &mut w, &mut a, P, Command::Use);
        assert!(matches!(a.station, Station::Closed), "{cover:?}");
        assert!(l.chest(P).is_none() && l.chest(Q).is_none());
    }
    for b in [
        Block::Glass,
        Block::TintedGlass,
        Block::Leaves,
        Block::Slab,
        Block::Ice,
        Block::Chest,
        Block::Glowstone,
        Block::SeaLantern,
        Block::CopperBulb,
        Block::RedstoneBlock,
    ] {
        w.set(16, 116, 4, b);
        assert!(l.open_storage(&mut w, P), "{b:?}");
        assert!(l.open_storage(&mut w, Q), "{b:?}");
    }
    *l.storage_slot(P, 0).unwrap() = Some(DIAMONDS);
    let mut spread = Spread::default();
    assert!(spread.visit(Slot::Chest(3), Stack::one(265), None));
    for cmd in [
        Command::Click(Slot::Chest(0), false),
        Command::QuickMove(Slot::Chest(0)),
        Command::MoveStack(Slot::Chest(0), Slot::Belt(1)),
        Command::SwapBelt(Slot::Chest(0), 2),
        Command::Spread(spread),
    ] {
        for (open, cover) in [(P, Q), (Q, P)] {
            w.set(cover[0], 116, 4, Block::Air);
            command(&mut l, &mut w, &mut a, open, Command::Use);
            assert!(matches!(a.station, Station::Chest(_)));
            a.pack.cursor = Some(Stack::one(265));
            w.set(cover[0], 116, 4, Block::Stone);
            command(&mut l, &mut w, &mut a, open, cmd);
            assert!(matches!(a.station, Station::Closed));
            assert!(a.pack.cursor.is_none());
            assert_eq!(l.chest(P).unwrap()[0], Some(DIAMONDS));
            assert_eq!(l.chest(P).unwrap()[3], None);
            w.set(cover[0], 116, 4, Block::Air);
        }
    }
    assert!(
        a.pack
            .items
            .belt
            .iter()
            .chain(&a.pack.items.bag)
            .any(|s| s.is_some_and(|s| s.id == 265 && s.count == 10))
    );
}

#[test]
fn either_lid_of_a_posed_chest_pair_checks_conduction_for_players_and_golems() {
    for chest in [Block::Chest, Block::TrappedChest, Block::CopperChest] {
        let (mut w, mut l) = (World::with_generator(6, Generator::Void), Life::default());
        let first = chest.chest_pose(2, 1);
        place(&mut l, &mut w, P, first);
        place(&mut l, &mut w, Q, first.chest_partner(P).unwrap().1);
        let pair = [Some(P), Some(Q)];
        for [x, y, z] in [P, Q] {
            for (cover, clear) in [(Block::Barrier, false), (Block::RedstoneBlock, true)] {
                w.set(x, y + 1, z, cover);
                for p in [P, Q] {
                    assert_eq!(
                        l.accessible_halves(&mut w, p),
                        clear.then_some(pair),
                        "{chest:?} at {p:?} with {cover:?} over {x}"
                    );
                }
                assert_eq!(l.golem_chest_lid_clear(&w, pair), clear);
                assert_eq!(l.hopper_chest(&mut w, P), Some(pair));
            }
            w.set(x, y + 1, z, Block::Air);
        }
    }
}

#[test]
fn ender_chests_check_conduction_but_ignore_sitting_cats() {
    let (mut w, mut l, mut a) = (
        World::with_generator(6, Generator::Void),
        Life::default(),
        Explorer::default(),
    );
    place(&mut l, &mut w, P, Block::EnderChest);
    w.set(15, 116, 4, Block::Barrier);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(a.station, Station::Closed);
    w.set(15, 116, 4, Block::RedstoneBlock);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(a.station, Station::Chest(P));
    assert!(a.personal);
    w.set(15, 116, 4, Block::Barrier);
    command(
        &mut l,
        &mut w,
        &mut a,
        P,
        Command::QuickMove(Slot::Chest(0)),
    );
    assert_eq!(a.station, Station::Closed);

    w.set(15, 116, 4, Block::Air);
    l.spawn_creature([15.5, 116., 4.5], Creature::Cat);
    let id = l.entities[0].id;
    l.environment.owner.insert(id, a.owner);
    l.environment.sitting.insert(id);
    assert!(l.cat_blocks_lid(P));
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(a.station, Station::Chest(P));
    assert!(a.personal);
    assert!(l.chest(P).is_none());
}

#[test]
fn replacing_either_half_cannot_redirect_another_viewers_slot_zero() {
    for replace in [false, true] {
        let (mut w, mut l, mut a) = (World::new(31), Life::default(), Explorer::default());
        for p in [P, Q] {
            place(&mut l, &mut w, p, Block::Chest);
        }
        command(&mut l, &mut w, &mut a, Q, Command::Use);
        *l.storage_slot(P, 0).unwrap() = Some(DIAMONDS);
        *l.storage_slot(P, 27).unwrap() = Some(Stack::one(263));
        l.change(&mut w, P, Block::Air);
        if replace {
            place(&mut l, &mut w, P, Block::Chest);
            assert!(l.open_storage(&mut w, P));
            *l.storage_slot(P, 0).unwrap() = Some(Stack::one(266));
        }
        command(
            &mut l,
            &mut w,
            &mut a,
            Q,
            Command::QuickMove(Slot::Chest(0)),
        );
        assert!(matches!(a.station, Station::Closed));
        assert_eq!(drops(&l, 264), [DIAMONDS]);
        assert_eq!(l.chest(Q).unwrap()[0], Some(Stack::one(263)));
        if replace {
            assert_eq!(l.chest(P).unwrap()[0], Some(Stack::one(266)));
        }
    }
}

fn stock(l: &mut Life, w: &mut World, p: Cell, b: Block) -> Vec<Stack> {
    place(l, w, p, b);
    match b {
        Block::Chest => {
            assert!(l.open_storage(w, p));
            *l.storage_slot(p, 4).unwrap() = Some(DIAMONDS);
            vec![DIAMONDS]
        }
        Block::Furnace => {
            let f = l.forge(p);
            f.input = Some(Stack::one(337));
            f.fuel = Some(Stack::one(263));
            f.output = Some(Stack::one(336));
            vec![Stack::one(337), Stack::one(263), Stack::one(336)]
        }
        Block::BrewingStand => {
            let stand = l.stand(p);
            stand.fuel.powder = Some(Stack::one(377));
            stand.ingredient = Some(Stack::one(372));
            stand.bottles[0] = Some(Stack::one(373));
            stand.tick();
            vec![Stack::one(372), Stack::one(373)]
        }
        Block::Jukebox => {
            l.furnishings.records.insert(
                p,
                crate::furnishings::Record {
                    disc: 2256,
                    started: 4,
                },
            );
            vec![Stack::one(2256)]
        }
        Block::StandingSign => {
            assert!(l.furnishings.set_sign(w, p, 0, b"before"));
            l.furnishings.attachments.insert(p, [p[0], p[1] - 1, p[2]]);
            vec![]
        }
        Block::Dispenser => {
            for _ in 0..DIAMONDS.count {
                assert!(l.machines.load_dispenser(w, p, 264, 0, 64));
            }
            vec![DIAMONDS]
        }
        _ => unreachable!(),
    }
}

fn verify_removal(l: &Life, p: Cell, contents: &[Stack]) {
    assert!(l.chest(p).is_none());
    assert!(l.furnace_at(p).is_none());
    assert!(!l.brewing.iter().any(|v| v.0 == p));
    assert!(!l.furnishings.records.contains_key(&p));
    assert!(!l.furnishings.signs.contains_key(&p));
    assert!(!l.furnishings.attachments.contains_key(&p));
    for &expected in contents {
        assert_eq!(drops(l, expected.id), [expected]);
    }
}

const STORES: [Block; 6] = [
    Block::Chest,
    Block::BrewingStand,
    Block::Furnace,
    Block::Dispenser,
    Block::StandingSign,
    Block::Jukebox,
];

#[test]
fn dragon_clears_station_data_even_outside_observation_and_across_saves() {
    for b in STORES {
        let (mut w, mut l) = (World::with_generator(63, Generator::End), Life::default());
        let observer = [[160., 79., 2.]];
        for _ in 0..4 {
            l.tick(&mut w, &observer);
        }
        let dragon = l.encounter.dragon.as_ref().unwrap();
        let p = cell(dragon.position);
        let contents = stock(&mut l, &mut w, p, b);
        l.tick(&mut w, &observer);
        assert_eq!(at(&mut w, p), Block::Air);
        verify_removal(&l, p, &contents);
        reload(&mut l, &mut w);
        for _ in 0..402 {
            l.tick(&mut w, &[]);
        }
        verify_removal(&l, p, &contents);
        if b == Block::Chest {
            let mate = [p[0] + 1, p[1], p[2]];
            place(&mut l, &mut w, mate, b);
            assert!(l.open_storage(&mut w, mate));
            assert_eq!(l.chest_view(mate).unwrap(), vec![None; 27]);
        }
    }
}

#[test]
fn manual_and_world_removals_retire_storage_once_and_replacements_start_empty() {
    for b in STORES {
        for method in ["creative", "blast", "legacy"] {
            let (mut w, mut l) = (World::new(16), Life::default());
            let contents = stock(&mut l, &mut w, P, b);
            match method {
                "creative" => {
                    let mut a = Explorer {
                        mode: Mode::Creative,
                        ..Default::default()
                    };
                    assert_eq!(l.act(&mut w, &mut a, aim(P), true, None).changed, Some(P));
                }
                "blast" => {
                    let blast = l.machines.detonate(&mut w, P, 4, 0);
                    l.apply_blast(&mut w, blast);
                }
                _ => {
                    // Old saves could retain an inventory after a direct terrain edit.
                    w.set(P[0], P[1], P[2], Block::Air);
                    reload(&mut l, &mut w);
                    l.tick(&mut w, &[]);
                }
            }
            assert_eq!(at(&mut w, P), Block::Air);
            verify_removal(&l, P, &contents);
            reload(&mut l, &mut w);
            l.reconcile_cell(&mut w, P);
            l.tick(&mut w, &[]);
            verify_removal(&l, P, &contents);
            place(&mut l, &mut w, P, b);
            match b {
                Block::Chest => {
                    assert!(l.open_storage(&mut w, P));
                    assert_eq!(l.chest(P), Some(&[None; 27]));
                }
                Block::Furnace => assert!(l.forge(P).input.is_none()),
                Block::BrewingStand => assert_eq!(l.stand(P).remaining, 0),
                _ => {}
            }
        }
    }
}

#[test]
fn no_processing_in_air_or_reloading_distant_columns() {
    let (mut w, mut l) = (World::new(9), Life::default());
    let mut a = Explorer::default();
    let mut expected = stock(&mut l, &mut w, P, Block::Furnace);
    expected.extend(stock(&mut l, &mut w, Q, Block::BrewingStand));
    command(&mut l, &mut w, &mut a, Q, Command::Use);
    l.tick(&mut w, &[]);
    assert!(l.forge(P).burn_left > 0);
    assert!(at(&mut w, P).is_furnace());
    expected.retain(|s| s.id != 263);
    for [x, y, z] in [P, Q] {
        w.set(x, y, z, Block::Air);
        w.unload(ChunkPos::at(x, z));
    }
    l.tick(&mut w, &[]);
    for p in [P, Q] {
        assert!(w.loaded(ChunkPos::at(p[0], p[2])).is_none());
        verify_removal(&l, p, &expected);
    }
    l.tick_actor(&mut w, &mut a, aim(Q).feet, false);
    assert!(matches!(a.station, Station::Closed));
    assert!(a.gear.stand.is_none());
    assert!(l.brewing.is_empty());
}

#[test]
fn failed_push_leaves_inventory_and_processing_owned_by_the_original_cell() {
    for b in [
        Block::Chest,
        Block::Dispenser,
        Block::Furnace,
        Block::BrewingStand,
    ] {
        let (mut w, mut l) = (World::new(18), Life::default());
        let mut contents = stock(&mut l, &mut w, P, b);
        let switch = [13, 115, 4];
        place(&mut l, &mut w, [14, 115, 4], Block::Piston);
        place(&mut l, &mut w, switch, Block::Lever);
        assert!(l.machines.interact(&mut w, switch, 0));
        for _ in 0..4 {
            l.tick(&mut w, &[]);
        }
        assert_eq!(
            at(&mut w, P).furnace_state(false).launch_id(),
            b.launch_id()
        );
        assert_eq!(at(&mut w, Q), Block::Air);
        assert!(l.entities.is_empty());
        if b == Block::Furnace {
            contents.retain(|s| s.id != 263);
            assert_eq!(l.forge(P).cook_ticks, 4);
        }
        reload(&mut l, &mut w);
        assert!(l.change(&mut w, P, Block::Stone));
        verify_removal(&l, P, &contents);
    }
}

#[test]
fn an_invalidated_station_returns_a_full_inventory_cursor_only_once() {
    let (mut w, mut l, mut a) = (World::new(33), Life::default(), Explorer::default());
    a.mode = Mode::Creative;
    place(&mut l, &mut w, P, Block::BrewingStand);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert!(matches!(a.station, Station::Brew(_)));
    let full = Some(Stack {
        count: 64,
        ..Stack::one(4)
    });
    a.pack.items.belt.fill(full);
    a.pack.items.bag.fill(full);
    a.pack.cursor = Some(DIAMONDS);
    l.change(&mut w, P, Block::Air);
    place(&mut l, &mut w, P, Block::BrewingStand);
    let mut other = Explorer::default();
    command(&mut l, &mut w, &mut other, P, Command::Use);
    command(
        &mut l,
        &mut w,
        &mut a,
        P,
        Command::Click(Slot::Brew(3), false),
    );
    assert!(matches!(a.station, Station::Closed));
    assert!(a.gear.stand.is_none());
    assert!(a.pack.cursor.is_none());
    assert!(l.stand(P).ingredient.is_none());
    l.close(&mut a, aim(P).feet);
    reload(&mut l, &mut w);
    assert_eq!(drops(&l, 264), [DIAMONDS]);
}

#[test]
fn editing_requires_a_live_sign_within_reach_and_an_explicit_reopen() {
    for block in [Block::StandingSign, Block::WallSign] {
        let (mut w, mut life, mut a) = (World::new(77), Life::default(), Explorer::default());
        let write = Command::WriteSign(3, ['B'; 15]);
        let back = block == Block::WallSign;
        place(&mut life, &mut w, P, block);
        command(&mut life, &mut w, &mut a, P, Command::Use);
        assert!(matches!(a.station, Station::Sign(_)));
        let mut lost = aim(P);
        lost.hit = None;
        life.act(&mut w, &mut a, lost, false, Some(write));
        assert!(!life.furnishings.signs.contains_key(&P));
        command(&mut life, &mut w, &mut a, P, write);
        assert_eq!(
            life.furnishings.signs.face(&P, back).unwrap()[3],
            "B".repeat(15)
        );
        let mut distant = aim(P);
        distant.feet[0] += 10.;
        life.act(
            &mut w,
            &mut a,
            distant,
            false,
            Some(Command::WriteSign(3, ['C'; 15])),
        );
        assert!(matches!(a.station, Station::Closed));
        command(
            &mut life,
            &mut w,
            &mut a,
            P,
            Command::WriteSign(3, ['D'; 15]),
        );
        assert_eq!(
            life.furnishings.signs.face(&P, back).unwrap()[3],
            "B".repeat(15)
        );
        command(&mut life, &mut w, &mut a, P, Command::Use);
        assert!(life.change(&mut w, P, Block::Air));
        command(&mut life, &mut w, &mut a, P, write);
        assert!(matches!(a.station, Station::Closed));
        assert!(!life.furnishings.signs.contains_key(&P));
        place(&mut life, &mut w, P, block);
        command(&mut life, &mut w, &mut a, P, Command::Use);
        command(&mut life, &mut w, &mut a, P, write);
        assert_eq!(
            life.furnishings.signs.face(&P, back).unwrap()[3],
            "B".repeat(15)
        );
    }
}

#[test]
fn sign_limits_reject_invalid_rows_and_text_without_creating_records() {
    let mut w = World::new(77);
    let mut life = Life::default();
    place(&mut life, &mut w, P, Block::StandingSign);
    let marks = &mut life.furnishings;
    for (row, bytes) in [
        (4, &b"invalid"[..]),
        (255, b""),
        (0, b"1234567890123456"),
        (0, b"\xff"),
        (0, b"\n"),
    ] {
        assert!(!marks.set_sign(&mut w, P, row, bytes));
        assert!(!marks.signs.contains_key(&P));
    }
    for row in 0..4 {
        let line = "水".repeat(15);
        assert!(marks.set_sign(&mut w, P, row, line.as_bytes()));
        assert!(!marks.set_sign(&mut w, P, row, b"\t"));
        assert_eq!(marks.signs[&P][usize::from(row)], line);
    }
    assert!(marks.set_sign(&mut w, P, 2, b"a\0ignored"));
    assert_eq!(marks.signs[&P][2], "a");
}

#[test]
fn chest_rows_keep_independent_pairs_facing_and_drops() {
    for id in [54, 239, 241] {
        for (look, step) in [
            ([0., 0., -1.], [1, 0, 0]),
            ([1., 0., 0.], [0, 0, 1]),
            ([0., 0., 1.], [-1, 0, 0]),
            ([-1., 0., 0.], [0, 0, -1]),
        ] {
            let (mut l, mut w, mut a) = (Life::default(), World::new(1), Explorer::default());
            let row = [0, 1, 2, 3].map(|n| [15 + n * step[0], 115, 4 + n * step[2]]);
            for p in row {
                let below = [p[0], 114, p[2]];
                w.set(below[0], 114, below[2], Block::Stone);
                a.pack.items.belt[0] = Some(Stack::one(id));
                let mut ray = aim(p);
                ray.direction = look;
                ray.hit = Some((below, p));
                assert_eq!(
                    l.act(&mut w, &mut a, ray, false, Some(Command::Use))
                        .changed,
                    Some(p)
                );
                assert_eq!(at(&mut w, p).chest_front(), look.map(|x| -x as i32));
            }
            reload(&mut l, &mut w);
            for i in [0, 2] {
                let p = row[i];
                let q = row[i + 1];
                assert_eq!(at(&mut w, p).chest_partner(p), Some((q, at(&mut w, q))));
                assert!(l.open_storage(&mut w, q));
                assert_eq!(l.chest_view(q).unwrap(), vec![None; 54]);
                *l.storage_slot(q, 27).unwrap() = Some(DIAMONDS);
                assert_eq!(l.chest_view(p).unwrap()[27], Some(DIAMONDS));
            }
            assert!(l.change(&mut w, row[0], Block::Air));
            assert_eq!(at(&mut w, row[1]).chest_side(), 0);
            assert!(l.open_storage(&mut w, row[1]));
            assert_eq!(l.chest_view(row[1]).unwrap()[0], Some(DIAMONDS));
            assert_eq!(l.chest_view(row[2]).unwrap().len(), 54);
        }
    }
}

#[test]
fn copper_chests_require_stone_or_copper_but_always_release_their_contents() {
    for finish in 0..8 {
        let chest = Block::from_item(241, finish).unwrap().chest_pose(1, 0);
        for (tool, recover) in [(270, false), (285, false), (274, true), (762, true)] {
            let mut w = World::with_generator(42, Generator::Void);
            let (mut l, mut a) = (Life::default(), Explorer::default());
            place(&mut l, &mut w, P, chest);
            assert!(l.open_storage(&mut w, P));
            *l.storage_slot(P, 7).unwrap() = Some(DIAMONDS);
            a.pack.items.belt[0] = Some(Stack::one(tool));
            for _ in 0..400 {
                if l.act(&mut w, &mut a, aim(P), true, None).changed == Some(P) {
                    break;
                }
            }
            assert_eq!(at(&mut w, P), Block::Air);
            assert_eq!(drops(&l, 264), [DIAMONDS]);
            let expected = Stack {
                meta: finish,
                ..Stack::one(241)
            };
            assert_eq!(
                drops(&l, 241).as_slice(),
                recover.then_some(expected).as_slice(),
                "{chest:?} with {tool}"
            );
        }
    }
}

#[test]
fn placed_copper_chest_pairs_share_the_lighter_finish_and_keep_the_old_slots() {
    for (existing, placed, finish) in [(3, 1, 1), (5, 7, 5), (6, 3, 2), (2, 4, 0)] {
        let mut w = World::with_generator(42, Generator::Void);
        let (mut l, mut a) = (Life::default(), Explorer::default());
        let first = Block::from_item(241, existing).unwrap().chest_pose(2, 0);
        place(&mut l, &mut w, P, first);
        assert!(l.open_storage(&mut w, P));
        *l.storage_slot(P, 7).unwrap() = Some(DIAMONDS);
        let mut viewer = Explorer {
            station: Station::Chest(P),
            ..Default::default()
        };
        assert!(l.validate_station(&mut w, &mut viewer, aim(P).feet));

        let ground = [16, 114, 4];
        w.set(16, 114, 4, Block::Stone);
        a.pack.items.belt[0] = Some(Stack {
            meta: placed,
            ..Stack::one(241)
        });
        let ray = Aim {
            hit: Some((ground, Q)),
            ..aim(Q)
        };
        assert_eq!(
            l.act(&mut w, &mut a, ray, false, Some(Command::Use))
                .changed,
            Some(Q)
        );
        assert_eq!(a.pack.items.belt[0], None);
        assert!(!l.validate_station(&mut w, &mut viewer, aim(P).feet));
        assert_eq!(viewer.station, Station::Closed);
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, P).chest_partner(P), Some((Q, at(&mut w, Q))));
        for p in [P, Q] {
            let pick = crate::placement::pick(at(&mut w, p)).unwrap();
            assert_eq!(
                pick,
                Stack {
                    meta: finish,
                    ..Stack::one(241)
                }
            );
            assert!(l.open_storage(&mut w, p));
            let view = l.chest_view(p).unwrap();
            assert_eq!(view.len(), 54);
            assert_eq!(view[7], Some(DIAMONDS));
            assert_eq!(view.iter().flatten().count(), 1);
        }
    }
}

#[test]
fn crouching_joins_only_a_matching_chest_side_and_aligns_to_the_selected_half() {
    for (first, item, pair) in [
        (Block::Chest.chest_pose(2, 0), 54, true),
        (Block::TrappedChest.chest_pose(0, 0), 239, true),
        (Block::CopperChest.chest_pose(2, 0), 241, true),
        (Block::Chest.chest_pose(1, 0), 54, false),
        (Block::Chest.chest_pose(2, 0), 239, false),
        (Block::Chest.chest_pose(2, 1), 54, false),
    ] {
        let mut w = World::with_generator(42, Generator::Void);
        let (mut l, mut a) = (Life::default(), Explorer::default());
        place(&mut l, &mut w, P, first);
        let mut player = Player::new(w.seed());
        player.feet = [18.5, 114., 4.5];
        player.yaw = -std::f32::consts::FRAC_PI_2;
        player.pitch = 0.;
        player.sneaking = true;
        let hand = Some(Stack::one(item));
        a.pack.items.belt[0] = hand;
        let ray = crate::placement::target(&mut w, &player, hand).unwrap();
        assert_eq!(ray.hit, (P, Q));
        let aim = Aim {
            feet: player.feet,
            direction: player.forward().into(),
            slot: 0,
            hit: Some(ray.hit),
            can_place: ray.clear_of(&player),
        };
        let out = l.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(out.changed, Some(Q));
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], None);
        let placed = at(&mut w, Q);
        assert_eq!(placed.launch_id(), item);
        if pair {
            assert_eq!(placed.chest_turn(), first.chest_turn());
            assert_eq!(placed.chest_partner(Q), Some((P, at(&mut w, P))));
        } else {
            assert_eq!(placed.chest_turn(), 1);
            assert_eq!(placed.chest_side(), 0);
            assert_eq!(at(&mut w, P), first);
        }
    }
}

#[test]
fn crouching_on_top_of_a_chest_does_not_join_a_neighboring_single() {
    let mut w = World::with_generator(42, Generator::Void);
    let (mut l, mut a) = (Life::default(), Explorer::default());
    let single = Block::Chest.chest_pose(2, 0);
    let below = [16, 114, 4];
    place(&mut l, &mut w, below, single);
    place(&mut l, &mut w, P, single);
    let mut player = Player::new(w.seed());
    player.feet = aim(Q).feet;
    player.yaw = 0.;
    player.pitch = (-0.625_f32).atan2(3.);
    player.sneaking = true;
    let hand = Some(Stack::one(54));
    a.pack.items.belt[0] = hand;
    let ray = crate::placement::target(&mut w, &player, hand).unwrap();
    assert_eq!(ray.hit, (below, Q));
    let aim = Aim {
        direction: player.forward().into(),
        hit: Some(ray.hit),
        can_place: ray.clear_of(&player),
        ..aim(Q)
    };
    let out = l.act_from(
        &mut w,
        &mut a,
        aim,
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert_eq!(out.changed, Some(Q));
    assert_eq!(a.pack.items.belt[0], None);
    for cell in [below, P, Q] {
        assert_eq!(at(&mut w, cell), single);
    }
}

#[test]
fn chest_private_inventory_and_trap_signal_follow_the_viewer() {
    let (mut l, mut w, mut a, mut b) = (
        Life::default(),
        World::new(1),
        Explorer::default(),
        Explorer::default(),
    );
    for p in [P, Q] {
        place(&mut l, &mut w, p, Block::EnderChest);
    }
    a.pack.cursor = Some(DIAMONDS);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    command(
        &mut l,
        &mut w,
        &mut a,
        P,
        Command::Click(Slot::Chest(0), false),
    );
    l.close(&mut a, aim(P).feet);
    a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    command(&mut l, &mut w, &mut a, Q, Command::Use);
    command(&mut l, &mut w, &mut b, Q, Command::Use);
    assert_eq!(l.viewer_storage(&a).unwrap()[0], Some(DIAMONDS));
    assert_eq!(l.viewer_storage(&b).unwrap()[0], None);
    assert_eq!(l.open_chest(&a), Some(OpenChest::Block(Q)));
    assert_eq!(l.open_chest(&a), l.open_chest(&b));
    l.close(&mut a, aim(Q).feet);
    l.close(&mut b, aim(Q).feet);
    place(&mut l, &mut w, P, Block::TrappedChest);
    let dust = [15, 115, 5];
    place(&mut l, &mut w, dust, Block::RedstoneWire);
    assert!(!l.machines.interact(&mut w, dust, 0));
    for player in [&mut a, &mut b] {
        command(&mut l, &mut w, player, P, Command::Use);
    }
    assert_eq!(l.open_chest(&a), Some(OpenChest::Block(P)));
    assert_eq!(l.machines.signal(P), 2);
    l.machines.tick(&mut w, 1);
    assert_eq!(l.machines.signal(dust), 2);
    l.close(&mut a, aim(P).feet);
    assert_eq!(l.machines.signal(P), 1);
    l.close(&mut b, aim(P).feet);
    assert_eq!(l.machines.signal(P), 0);
}

#[test]
fn trapped_chest_viewers_power_only_the_conductor_below_and_release_on_reload() {
    for (floor, conducts) in [(Block::Stone, true), (Block::Glass, false)] {
        let mut w = World::with_generator(8, Generator::Void);
        let mut l = Life::default();
        let mut viewers = [Explorer::default(), Explorer::default()];
        let below = [16, 114, 4];
        let side = [15, 115, 6];
        place(&mut l, &mut w, P, Block::TrappedChest);
        w.set(15, 114, 4, floor);
        place(&mut l, &mut w, below, Block::RedstoneWire);
        place(&mut l, &mut w, [15, 115, 5], Block::Stone);
        place(&mut l, &mut w, side, Block::RedstoneWire);
        l.machines.tick(&mut w, 0);
        for (tick, index, count) in [(1, 0, 1), (2, 1, 2), (3, 1, 1), (4, 0, 0), (5, 0, 1)] {
            let viewer = &mut viewers[index];
            if viewer.station == Station::Closed {
                command(&mut l, &mut w, viewer, P, Command::Use);
            } else {
                l.close(viewer, aim(P).feet);
            }
            l.machines.tick(&mut w, tick);
            assert_eq!(l.machines.signal(P), count);
            assert_eq!(l.machines.signal(below), if conducts { count } else { 0 });
            assert_eq!(l.machines.signal(side), 0);
        }
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, P), Block::TrappedChest);
        assert_eq!(at(&mut w, below).wire_lit(), conducts);
        l.check_storage(&w);
        l.machines.tick(&mut w, 6);
        assert_eq!(l.machines.signal(P), 0);
        assert_eq!(l.machines.signal(below), 0);
        assert!(!at(&mut w, below).wire_lit());
    }
}

#[test]
fn copper_chest_recoating_preserves_both_halves_and_cargo() {
    let (mut l, mut w) = (Life::default(), World::new(1));
    let first = Block::CopperChest.chest_pose(2, 1);
    place(&mut l, &mut w, P, first);
    place(&mut l, &mut w, Q, first.chest_partner(P).unwrap().1);
    assert!(l.open_storage(&mut w, P));
    *l.storage_slot(Q, 53).unwrap() = Some(DIAMONDS);
    for meta in [1, 2, 3, 7, 3, 2, 6, 2, 1, 5, 1, 0, 4, 0] {
        let old = at(&mut w, P);
        let finish = Block::from_item(241, meta).unwrap().patina().unwrap();
        let next = old.with_patina(finish).unwrap();
        assert!(l.environment.recoat(&mut w, l.time, P, old, next));
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, Q).patina(), Some(finish));
        assert!(l.open_storage(&mut w, Q));
        assert_eq!(l.chest_view(P).unwrap()[53], Some(DIAMONDS));
    }
}

#[test]
fn locked_chest_is_a_decorative_block_without_shared_storage() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(1), Explorer::default());
    place(&mut l, &mut w, P, Block::LockedChest);
    reload(&mut l, &mut w);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(at(&mut w, P), Block::LockedChest);
    assert!(matches!(a.station, Station::Closed));
    assert!(l.chest_view(P).is_none());
}

#[test]
fn blast_leaves_one_chest_free_to_rejoin_without_losing_items() {
    let (mut l, mut w) = (Life::default(), World::new(1));
    let first = Block::Chest.chest_pose(2, 1);
    place(&mut l, &mut w, P, first);
    place(&mut l, &mut w, Q, first.chest_partner(P).unwrap().1);
    assert!(l.open_storage(&mut w, P));
    *l.storage_slot(P, 27).unwrap() = Some(DIAMONDS);
    // Machine blasts edit terrain before the survival layer receives the event.
    w.set(P[0], P[1], P[2], Block::Air);
    l.apply_blast(
        &mut w,
        rustcraft_voxel::machines::Blast {
            at: P,
            center: P.map(|n| n as f32 + 0.5),
            power: 4.,
            broken: [(P, first)].into(),
            ..Default::default()
        },
    );
    assert_eq!(at(&mut w, Q).chest_side(), 0);
    let single = Block::Chest.chest_pose(2, 0);
    place(&mut l, &mut w, P, single);
    l.join_chest(&mut w, P, single, None);
    assert!(l.open_storage(&mut w, Q));
    assert_eq!(l.chest_view(Q).unwrap()[27], Some(DIAMONDS));
}

#[test]
fn barrel_poses_have_one_portable_item_and_a_full_collision_box() {
    let barrel = Stack::one(4250);
    assert_eq!(crate::placement::block(barrel), Some(Block::Barrel));
    assert_eq!(barrel.fuel_ticks(), 300);
    let (_, full, _) = crate::creative::search("barrel")
        .find(|(_, s, _)| s.id == 4250)
        .unwrap();
    assert_eq!(
        full,
        Stack {
            count: 64,
            ..barrel
        }
    );
    assert!(!Stack { meta: 1, ..barrel }.valid());
    let mut grid = crate::CraftGrid::default();
    for (i, id) in [5, 138, 5, 5, 0, 5, 5, 138, 5].into_iter().enumerate() {
        grid.slots[i] = (id != 0).then_some(Stack {
            meta: i as u64,
            ..Stack::one(id)
        });
    }
    assert_eq!(grid.result(true), Some(barrel));
    assert_eq!(grid.result(false), None);
    grid.slots[1] = Some(Stack::one(44));
    assert_eq!(grid.result(true), None);

    for (turn, front) in [
        [0, 0, -1],
        [1, 0, 0],
        [0, 0, 1],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
    ]
    .into_iter()
    .enumerate()
    {
        let placed = Block::Barrel.facing(front.map(|n| -n as f32));
        assert_eq!(placed.barrel_turn(), turn as u8);
        assert!(!placed.barrel_open());
        for open in [false, true] {
            let pose = placed.barrel_pose(turn as u8, open);
            assert_eq!(pose.barrel_front(), front);
            assert_eq!(pose.barrel_open(), open);
            assert_eq!(crate::placement::pick(pose), Some(barrel));
            assert!(rustcraft_voxel::shape::at(pose, [Block::Air; 4], true).full());
            assert_eq!(rustcraft_voxel::lighting::opacity(pose), 15);
            use rustcraft_voxel::machines::Instrument;
            assert_eq!(Instrument::above(pose), Instrument::Bass);
            let hand = crate::mining::harvest_state(pose, 0, false, true).unwrap();
            let axe = crate::mining::harvest_state(pose, 279, false, true).unwrap();
            assert_eq!((hand.ticks, axe.ticks), (75, 10));
            assert_eq!((hand.drop, axe.drop), (Some(barrel), Some(barrel)));
        }
    }
}

#[test]
fn covered_barrels_stay_separate_after_reload_and_spill_once_during_use() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(88), Explorer::default());
    for [x, y, z] in [P, Q] {
        place(&mut l, &mut w, [x, y, z], Block::BarrelUp);
        w.set(x, y + 1, z, Block::Stone);
        assert!(l.open_storage(&mut w, [x, y, z]));
        assert!(l.storage_slot([x, y, z], 27).is_none());
    }
    *l.storage_slot(P, 26).unwrap() = Some(DIAMONDS);
    reload(&mut l, &mut w);
    l.check_storage(&w);
    assert_eq!(at(&mut w, P), Block::BarrelUp);
    assert_eq!(l.chest_view(Q).unwrap(), vec![None; 27]);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert_eq!(l.viewer_storage(&a).unwrap()[26], Some(DIAMONDS));
    assert_eq!(l.open_chest(&a), Some(OpenChest::Block(P)));
    let mut miner = Explorer::default();
    miner.pack.items.belt[0] = Some(Stack::one(279));
    for _ in 0..10 {
        l.act(&mut w, &mut miner, aim(P), true, None);
    }
    assert_eq!(at(&mut w, P), Block::Air);
    l.reconcile_cell(&mut w, P);
    assert_eq!(drops(&l, 4250), [Stack::one(4250)]);
    assert_eq!(drops(&l, 264), [DIAMONDS]);
    assert!(l.change(&mut w, P, Block::BarrelDown));
    assert!(l.open_storage(&mut w, P));
    assert!(!l.validate_station(&mut w, &mut a, aim(P).feet));
    assert_eq!(l.open_chest(&a), None);
    assert_eq!(l.chest_view(P).unwrap(), vec![None; 27]);
}
mod automation;
mod shulkers;
mod stew;

#[test]
fn ancient_city_sculk_is_first_touch_only_and_survives_an_unopened_blast() {
    use rustcraft_voxel::structures::Kind;
    const SEED: u64 = 3_905_553;
    let p = [582, -26, -147];
    let source = ChestSource::Landmark(Kind::AncientCity);
    let original = initial_contents(SEED, p, source);
    let mut expected = original;
    *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(Stack::one(4331));
    for version in 1..=46 {
        let g = Generator::from_version(version).unwrap();
        let mut life = Life::default();
        life.prepare_chest(SEED, g, p, Some(source));
        let slots = if matches!(version, 41 | 46) {
            &expected
        } else {
            &original
        };
        assert_eq!(life.chest(p), Some(slots), "version {version}");
    }
    for g in [Generator::CopperVeins, Generator::Trials] {
        for hopper in [false, true] {
            let mut w = World::with_generator(SEED, g);
            let mut life = Life::default();
            assert_eq!(w.chest_source(p), Some(source));
            if hopper {
                let below = [p[0], p[1] - 1, p[2]];
                assert!(life.change(&mut w, below, Block::Hopper));
                life.machines.edit(&mut w, below, [1., 0., 0.], [0, -1, 0]);
                assert!(life.chest(p).is_none());
                life.tick_hoppers(&mut w, &[center(p)]);
                assert_eq!(life.hopper(below).unwrap()[0], Some(Stack::one(4331)));
                reload(&mut life, &mut w);
            }
            assert!(life.open_storage(&mut w, p));
            assert_eq!(
                life.chest(p),
                Some(if hopper { &original } else { &expected })
            );
            life.environment.chests.get_mut(&p).unwrap().fill(None);
            reload(&mut life, &mut w);
            assert!(life.open_storage(&mut w, p));
            assert_eq!(life.chest(p), Some(&[None; 27]));
            let chest = at(&mut w, p);
            assert!(life.change(&mut w, p, Block::Air));
            assert!(life.change(&mut w, p, chest));
            assert_eq!(w.chest_source(p), None);
            assert!(life.open_storage(&mut w, p));
            assert_eq!(life.chest(p), Some(&[None; 27]));
        }
        let mut w = World::with_generator(SEED, g);
        let mut life = Life::default();
        let blast = life.machines.detonate(&mut w, p, 5, life.time);
        assert_eq!(blast.site_chests.get(&p), Some(&source));
        assert_eq!(w.chest_source(p), None);
        assert!(life.chest(p).is_none());
        life.apply_blast(&mut w, blast);
        assert_eq!(drops(&life, 4331), vec![Stack::one(4331)]);
        assert!(life.chest(p).is_none());
    }
}

#[test]
fn ancient_city_sculk_uses_shared_chamber_rolls_and_excludes_the_center() {
    use rustcraft_voxel::structures::Kind;
    let seed = 3_905_553;
    for g in [Generator::CopperVeins, Generator::Trials] {
        let mut w = World::with_generator(seed, g);
        let mut life = Life::default();
        let source = ChestSource::Landmark(Kind::AncientCity);
        for (p, additions) in [
            ([554, -26, -125], &[(4330, 7), (4330, 8)][..]),
            ([-7494, -26, 3683], &[(4332, 1), (4331, 1)]),
            ([-7542, -26, 4371], &[(4332, 3)]),
            ([580, -25, -125], &[]),
            // The same pool applied at the center would yield catalyst and sculk.
            ([-7208, -19, -4536], &[]),
        ] {
            assert_eq!(w.chest_source(p), Some(source), "{p:?}");
            let mut expected = initial_contents(seed, p, source);
            for &(id, count) in additions {
                *expected.iter_mut().find(|s| s.is_none()).unwrap() = Some(Stack {
                    count,
                    ..Stack::one(id)
                });
            }
            life.prepare_chest(seed, g, p, Some(source));
            assert_eq!(life.chest(p), Some(&expected), "{p:?}");
        }
        let p = [582, -26, -147];
        let other = ChestSource::Landmark(Kind::TrialChambers);
        life.prepare_chest(seed, g, p, Some(other));
        assert_eq!(life.chest(p), Some(&initial_contents(seed, p, other)));
        life.environment.chests.get_mut(&p).unwrap()[0] = Some(DIAMONDS);
        let saved = *life.chest(p).unwrap();
        reload(&mut life, &mut w);
        life.prepare_chest(seed, g, p, Some(source));
        assert_eq!(life.chest(p), Some(&saved));
    }
}
