use super::*;
use crate::{creative, placement};
use rustcraft_voxel::shape;

const POWER: Cell = [14, 115, 4];

fn step(l: &mut Life, w: &mut World, n: usize) {
    for _ in 0..n {
        l.time += 1;
        l.step_machines(w, &[]);
    }
}

fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

fn grid(ids: [u16; 9]) -> [Option<Stack>; 9] {
    ids.map(|id| (id != 0).then_some(Stack::one(id)))
}

#[test]
fn automation_items_are_unique_and_all_poses_have_one_drop_and_pick() {
    for (base, key, recipe, n) in [
        (Block::Dropper, "dropper", [4, 4, 4, 4, 0, 4, 4, 331, 4], 12),
        (
            Block::Crafter,
            "crafter",
            [265, 265, 265, 265, 58, 265, 331, 4377, 331],
            48,
        ),
    ] {
        let id = base.launch_id();
        let entries: Vec<_> = creative::search(key)
            .filter(|(i, _, _)| creative::key(*i as usize) == Some(key))
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1.id, id);
        let item = Stack::one(id);
        assert!(item.valid() && !Stack { meta: 1, ..item }.valid());
        assert_eq!(placement::block(item), Some(base));
        assert_eq!(crafter_result(&grid(recipe)), Some(item));
        let mut wrong = recipe;
        wrong[7] = 23;
        assert_ne!(crafter_result(&grid(wrong)), Some(item));
        let mut seen = 0;
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            seen += 1;
            let pose = b.automation().unwrap();
            assert_eq!(
                base.automation_pose(pose.front, pose.top, pose.triggered, pose.crafting),
                b
            );
            assert!(shape::at(b, [Block::Air; 4], true).full());
            assert_eq!(placement::pick(b), Some(item));
            assert_eq!(
                crate::mining::harvest_state(b, 278, false, true)
                    .unwrap()
                    .drop,
                Some(item)
            );
            assert_eq!(
                crate::mining::harvest_state(b, 0, false, true)
                    .unwrap()
                    .drop,
                (base == Block::Crafter).then_some(item)
            );
        }
        assert_eq!(seen, n);
    }
}

#[test]
fn automatic_feed_balances_enabled_wells_and_manual_gestures_cannot_bypass_a_lock() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(91), Explorer::default());
    place(&mut l, &mut w, P, Block::Crafter);
    command(&mut l, &mut w, &mut a, P, Command::Use);
    for i in [0, 3, 4, 5, 6, 7, 8, 9, 255] {
        command(
            &mut l,
            &mut w,
            &mut a,
            P,
            Command::Click(Slot::Chest(i), false),
        );
    }
    assert_eq!(a.station, Station::Crafter(P, 505));
    for mask in [504, 505] {
        command(
            &mut l,
            &mut w,
            &mut a,
            P,
            Command::Click(Slot::Chest(0), false),
        );
        assert_eq!(a.station, Station::Crafter(P, mask));
    }
    let mut spread = Spread::default();
    assert!(spread.visit(Slot::Chest(0), Stack::one(4), None));
    a.pack.cursor = stack(4, 6);
    for cmd in [
        Command::Click(Slot::Chest(0), true),
        Command::Spread(spread),
    ] {
        command(&mut l, &mut w, &mut a, P, cmd);
        assert_eq!(a.pack.cursor, stack(4, 6));
        assert_eq!(l.automation[&P].slots[0], None);
    }
    a.pack.items.belt[0] = a.pack.cursor.take();
    for cmd in [
        Command::MoveStack(Slot::Belt(0), Slot::Chest(0)),
        Command::SwapBelt(Slot::Chest(0), 0),
    ] {
        command(&mut l, &mut w, &mut a, P, cmd);
        assert_eq!(a.pack.items.belt[0], stack(4, 6));
    }
    command(&mut l, &mut w, &mut a, P, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(l.automation[&P].slots[1], stack(4, 6));
    command(&mut l, &mut w, &mut a, P, Command::Close);
    reload(&mut l, &mut w);
    assert_eq!(l.automation[&P].disabled, 505);
    let above = [15, 116, 4];
    assert!(l.change(&mut w, above, Block::Hopper));
    *l.hoppers.slot(above, 0).unwrap() = stack(4, 9);
    for _ in 0..65 {
        l.time += 1;
        l.tick_hoppers(&mut w, &[center(P)]);
    }
    assert_eq!(
        &l.automation[&P].slots[..3],
        &[None, stack(4, 8), stack(4, 7)]
    );
    assert!(l.change(&mut w, P, Block::Air));
    reload(&mut l, &mut w);
    l.check_storage(&w);
    assert_eq!(drops(&l, 4).iter().map(|s| s.count).sum::<u8>(), 15);
}

#[test]
fn short_pulse_survives_reload_crafts_once_and_returns_all_buckets_after_cake() {
    let (mut l, mut w) = (Life::default(), World::new(91));
    place(&mut l, &mut w, P, Block::Crafter);
    place(&mut l, &mut w, Q, Block::Chest);
    let items = grid([335, 335, 335, 353, 344, 353, 296, 296, 296]);
    l.automation.get_mut(&P).unwrap().slots = items;
    place(&mut l, &mut w, POWER, Block::RedstoneBlock);
    step(&mut l, &mut w, 1);
    assert!(at(&mut w, P).automation().unwrap().triggered);
    place(&mut l, &mut w, POWER, Block::Air);
    step(&mut l, &mut w, 3);
    assert_eq!(l.automation[&P].slots, items);
    reload(&mut l, &mut w);
    step(&mut l, &mut w, 1);
    let mut expected = [None; 27];
    expected[0] = stack(354, 1);
    expected[1] = stack(325, 3);
    assert_eq!(l.chest(Q), Some(&expected));
    assert!(drops(&l, 325).is_empty());
    assert_eq!(l.automation[&P].slots, [None; 9]);
    let pose = at(&mut w, P).automation().unwrap();
    assert!(pose.crafting && !pose.triggered);
    reload(&mut l, &mut w);
    step(&mut l, &mut w, 5);
    assert!(at(&mut w, P).automation().unwrap().crafting);
    step(&mut l, &mut w, 1);
    assert!(!at(&mut w, P).automation().unwrap().crafting);
    assert_eq!(l.chest(Q), Some(&expected));
    assert!(drops(&l, 325).is_empty());
}

#[test]
fn only_a_crafter_pulse_can_enlarge_a_map_and_each_pulse_gets_one_sheet() {
    use crate::travel::Dimension::Overworld;
    let (mut l, mut w, mut a) = (Life::default(), World::new(91), Explorer::default());
    place(&mut l, &mut w, P, Block::Crafter);
    place(&mut l, &mut w, Q, Block::Chest);
    let mut id = 0;
    l.atlas.survey(&w, &mut id, [15, 4]);
    let original = l.atlas.preview(id).unwrap();
    let source = Stack::chart(id, Overworld);
    let next = l.atlas.next_sheet().unwrap();
    let mut items = [stack(339, 2); 9];
    items[4] = Some(Stack { count: 2, ..source });
    l.automation.get_mut(&P).unwrap().slots = items;

    command(&mut l, &mut w, &mut a, P, Command::Use);
    assert!(matches!(a.station, Station::Crafter(..)));
    let player = Player::from_pose(aim(P).feet, 0., 0., 0);
    let before = a.pack.items.clone();
    for cmd in [
        Command::TakeOutput(Slot::CraftResult),
        Command::QuickMove(Slot::CraftResult),
    ] {
        let view = l.book_view(&a, &player);
        assert!(view.valid());
        assert_eq!(view.paper_result, Some(source));
        command(&mut l, &mut w, &mut a, P, cmd);
        assert!(a.pack.cursor.is_none());
        assert_eq!(a.pack.items, before);
        assert_eq!(l.automation[&P].slots, items);
        assert_eq!(l.atlas.next_sheet(), Some(next));
    }
    command(&mut l, &mut w, &mut a, P, Command::Close);
    place(&mut l, &mut w, POWER, Block::RedstoneBlock);
    step(&mut l, &mut w, 4);
    assert_eq!(l.atlas.next_sheet(), Some(next));
    reload(&mut l, &mut w);
    step(&mut l, &mut w, 12);
    let mut expected = [None; 27];
    expected[0] = Some(Stack::chart(next, Overworld));
    assert_eq!(l.chest(Q), Some(&expected));
    assert_eq!(l.atlas.preview(next).unwrap().0, original.0 + 1);
    assert_eq!(l.atlas.next_sheet(), Some(next + 1));
    assert_eq!(
        l.automation[&P].slots,
        items.map(|s| s.map(|s| Stack { count: 1, ..s }))
    );

    // A full container sends the new map out into the world exactly once.
    place(&mut l, &mut w, POWER, Block::Air);
    step(&mut l, &mut w, 2);
    l.environment.chests.insert(Q, [stack(1, 64); 27]);
    place(&mut l, &mut w, POWER, Block::RedstoneBlock);
    step(&mut l, &mut w, 12);
    reload(&mut l, &mut w);
    assert_eq!(drops(&l, 358), [Stack::chart(next + 1, Overworld)]);
    assert_eq!(l.atlas.next_sheet(), Some(next + 2));
    assert_eq!(l.atlas.preview(id).unwrap(), original);
    assert_eq!(l.automation[&P].slots, [None; 9]);
}

#[test]
fn a_crafter_rechecks_the_survey_and_paper_before_spending_either() {
    use crate::travel::Dimension::{Nether, Overworld};
    let (mut l, mut w) = (Life::default(), World::new(91));
    place(&mut l, &mut w, P, Block::Crafter);
    let a = Explorer {
        station: Station::Crafter(P, 0),
        ..Default::default()
    };
    let mut id = 0;
    l.atlas.survey(&w, &mut id, [15, 4]);
    let locked = l.atlas.fork(id, true).unwrap();
    let widest = l.atlas.fork(id, false).unwrap();
    assert!(!l.atlas.can_zoom(widest));
    let next = l.atlas.next_sheet().unwrap();
    let source = Stack::chart(id, Overworld);
    for invalid in [
        Stack::one(358),
        Stack::chart(id, Nether),
        Stack::chart(locked, Overworld),
        Stack::chart(widest, Overworld),
        Stack::chart(next, Overworld),
        Stack::one(820).mark_map([8, 8]).unwrap(),
        source,
    ] {
        let mut items = [stack(339, 1); 9];
        items[4] = Some(invalid);
        l.automation.get_mut(&P).unwrap().slots = items;
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 1);
        if invalid == source {
            assert_eq!(l.paper_result(&a), Some(source));
            items[0] = None;
            l.automation.get_mut(&P).unwrap().slots = items;
        }
        assert_eq!(l.paper_result(&a), None);
        step(&mut l, &mut w, 11);
        assert_eq!(l.automation[&P].slots, items);
        assert_eq!(l.atlas.next_sheet(), Some(next));
        assert!(drops(&l, 358).is_empty());
        place(&mut l, &mut w, POWER, Block::Air);
        step(&mut l, &mut w, 2);
    }
}

#[test]
fn cake_crafter_fills_the_last_bucket_stack_and_spills_only_the_excess() {
    let (mut l, mut w) = (Life::default(), World::new(91));
    place(&mut l, &mut w, P, Block::Crafter);
    place(&mut l, &mut w, Q, Block::Barrel);
    let mut storage = [stack(1, 64); 27];
    storage[0] = None;
    storage[1] = stack(325, 15);
    l.environment.chests.insert(Q, storage);
    l.automation.get_mut(&P).unwrap().slots = grid([335, 335, 335, 353, 344, 353, 296, 296, 296]);
    place(&mut l, &mut w, POWER, Block::RedstoneBlock);
    step(&mut l, &mut w, 5);
    reload(&mut l, &mut w);
    step(&mut l, &mut w, 7);

    storage[0] = stack(354, 1);
    storage[1] = stack(325, 16);
    assert_eq!(l.chest(Q), Some(&storage));
    assert_eq!(l.automation[&P].slots, [None; 9]);
    assert_eq!(drops(&l, 325), [Stack::one(325); 2]);
    assert!(drops(&l, 335).is_empty() && drops(&l, 354).is_empty());
}

#[test]
fn full_target_retains_dropper_but_partial_target_spills_excess_craft_and_bottle() {
    for b in [Block::Dropper, Block::Crafter] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, b);
        place(&mut l, &mut w, Q, Block::Barrel);
        l.environment.chests.insert(Q, [stack(1, 64); 27]);
        *l.storage_slot(Q, 0).unwrap() = stack(353, 63);
        l.automation.get_mut(&P).unwrap().slots[8] = stack(620, 2);
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 12);
        let craft = b == Block::Crafter;
        assert_eq!(
            l.automation[&P].slots[8],
            stack(620, if craft { 1 } else { 2 })
        );
        assert_eq!(
            l.chest(Q).unwrap()[0],
            stack(353, if craft { 64 } else { 63 })
        );
        assert_eq!(
            drops(&l, 353).iter().map(|s| s.count).sum::<u8>(),
            if craft { 2 } else { 0 }
        );
        assert_eq!(drops(&l, 374).len(), usize::from(craft));
        assert!(drops(&l, 620).is_empty());
    }
}

#[test]
fn dropper_draw_matches_across_host_and_browser() {
    // Three occupied slots yield different remainders if the seed is
    // truncated to 32 bits before selecting the item.
    let mut w = World::new(64);
    let mut life = Life {
        time: 101,
        ..Life::default()
    };
    let p = [8, 116, 8];
    place(&mut life, &mut w, p, Block::Dropper);
    let device = life.automation.get_mut(&p).unwrap();
    device.slots = grid([4, 0, 0, 0, 265, 0, 0, 0, 264]);
    reload(&mut life, &mut w);
    life.automate(&mut w, p);
    assert_eq!(
        life.automation[&p].slots,
        grid([4, 0, 0, 0, 265, 0, 0, 0, 0])
    );
    assert_eq!(drops(&life, 264), [Stack::one(264)]);
}

#[test]
fn dropper_samples_late_and_ejects_an_arrow_as_an_item_even_when_quasi_powered() {
    for b in [Block::Dropper, Block::Crafter] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, b);
        assert!(l.change(&mut w, [15, 117, 4], Block::RedstoneBlock));
        l.machines.neighbor_change(P);
        step(&mut l, &mut w, 4);
        assert_eq!(
            at(&mut w, P).automation().unwrap().triggered,
            b == Block::Dropper
        );
        l.automation.get_mut(&P).unwrap().slots[7] = stack(262, 2);
        step(&mut l, &mut w, 1);
        step(&mut l, &mut w, 10);
        assert_eq!(drops(&l, 262).len(), usize::from(b == Block::Dropper));
        assert_eq!(
            l.automation[&P].slots[7],
            stack(262, if b == Block::Dropper { 1 } else { 2 })
        );
    }
}

#[test]
fn comparator_distinguishes_fullness_from_occupied_or_disabled() {
    for b in [Block::Dropper, Block::Crafter] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, b);
        place(&mut l, &mut w, Q, Block::Comparator);
        let d = l.automation.get_mut(&P).unwrap();
        d.slots[0] = stack(4, 64);
        d.slots[1] = stack(4, 1);
        if d.crafter {
            d.disabled = 508;
        }
        step(&mut l, &mut w, 4);
        assert_eq!(
            l.machines.signal(Q),
            if b == Block::Crafter { 9 } else { 2 }
        );
    }
}

#[test]
fn dropper_rearms_and_obeys_disabled_crafter_input_and_hopper_extraction() {
    let (mut l, mut w) = (Life::default(), World::new(91));
    place(&mut l, &mut w, P, Block::Dropper);
    place(&mut l, &mut w, Q, Block::Crafter);
    l.automation.get_mut(&P).unwrap().slots[4] = stack(4, 2);
    l.automation.get_mut(&Q).unwrap().disabled = 1;
    for count in 1..=2 {
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 12);
        assert_eq!(l.automation[&Q].slots[count], stack(4, 1));
        assert_eq!(l.automation[&Q].slots[0], None);
        assert!(drops(&l, 4).is_empty());
        place(&mut l, &mut w, POWER, Block::Air);
        step(&mut l, &mut w, 1);
    }
    assert_eq!(l.automation[&P].slots[4], None);
    let below = [Q[0], Q[1] - 1, Q[2]];
    assert!(l.change(&mut w, below, Block::Hopper));
    l.tick_hoppers(&mut w, &[center(Q)]);
    assert_eq!(l.hopper(below).unwrap()[0], stack(4, 1));
    assert_eq!(l.automation[&Q].slots[1], None);
    assert_eq!(l.automation[&Q].slots[2], stack(4, 1));
}

#[test]
fn reject_impossible_masks_or_duplicate_saved_devices_and_load_an_older_save() {
    let mut l = Life::default();
    let old = serde_json::to_value(&l).unwrap();
    assert!(old.get("automation").is_none());
    l = serde_json::from_value(old).unwrap();
    l.register_automation(P, Block::Crafter);
    l.automation.get_mut(&P).unwrap().slots[0] = stack(4, 2);
    let saved = serde_json::to_value(&l).unwrap();
    for (mask, crafter) in [(1, true), (512, true), (2, false)] {
        let mut altered = saved.clone();
        let device = &mut altered["automation"][0][1];
        device["disabled"] = mask.into();
        device["crafter"] = crafter.into();
        assert!(serde_json::from_value::<Life>(altered).is_err());
    }
    let mut altered = saved;
    let entries = altered["automation"].as_array_mut().unwrap();
    entries.push(entries[0].clone());
    assert!(serde_json::from_value::<Life>(altered).is_err());
}

#[test]
fn place_from_belt_faces_the_placer_and_replacement_cancels_the_armed_output() {
    for b in [Block::Crafter, Block::Dropper] {
        for look in [[0., 0., -1.], [-0.1, -0.99, 0.], [0.1, 0.99, 0.]] {
            let (mut l, mut w, mut a) = (Life::default(), World::new(91), Explorer::default());
            a.mode = Mode::Survival;
            a.pack.items.belt[0] = stack(b.launch_id(), 1);
            let support = [15, 114, 4];
            w.set(15, 114, 4, Block::Obsidian);
            let mut target = aim(P);
            target.direction = look;
            target.hit = Some((support, P));
            target.can_place = false;
            l.act(&mut w, &mut a, target, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], stack(b.launch_id(), 1));
            target.can_place = true;
            l.act(&mut w, &mut a, target, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], None);
            let pose = at(&mut w, P).automation().unwrap();
            let expected = if look[1] == 0. {
                [0, 0, 1]
            } else {
                [0, -look[1].signum() as i32, 0]
            };
            assert_eq!(pose.front, expected);
            if b == Block::Crafter && look[1] != 0. {
                assert_eq!(pose.top, [-1, 0, 0]);
            }
            l.automation.get_mut(&P).unwrap().slots[0] = stack(17, 1);
            place(&mut l, &mut w, POWER, Block::RedstoneBlock);
            step(&mut l, &mut w, 1);
            assert!(at(&mut w, P).automation().unwrap().triggered);
            place(&mut l, &mut w, P, Block::Air);
            place(&mut l, &mut w, POWER, Block::Air);
            place(&mut l, &mut w, P, b);
            l.automation.get_mut(&P).unwrap().slots[0] = stack(17, 1);
            step(&mut l, &mut w, 6);
            assert_eq!(l.automation[&P].slots[0], stack(17, 1));
            assert_eq!(drops(&l, 17), [Stack::one(17)]);
        }
    }
}

#[test]
fn dropper_refuses_a_covered_chest_and_a_powered_dropper() {
    for dest in [Block::Chest, Block::Dropper] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, Block::Dropper);
        place(&mut l, &mut w, Q, dest);
        l.automation.get_mut(&P).unwrap().slots[8] = stack(264, 1);
        if dest == Block::Chest {
            w.set(16, 116, 4, Block::Stone);
        } else {
            place(&mut l, &mut w, [17, 115, 4], Block::RedstoneBlock);
        }
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 5);
        assert_eq!(l.automation[&P].slots[8], stack(264, 1));
        assert!(drops(&l, 264).is_empty());
        assert!(
            !l.machines
                .audible_devices(l.time, center(P))
                .any(|e| e.at == P)
        );
    }
}

#[test]
fn empty_or_failed_recipe_pulses_click_once_and_do_not_consume() {
    use rustcraft_voxel::machines::DeviceSound;
    for b in [Block::Crafter, Block::Dropper] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, b);
        let initial = if b == Block::Crafter {
            stack(262, 1)
        } else {
            None
        };
        l.automation.get_mut(&P).unwrap().slots[1] = initial;
        for power in [Block::RedstoneBlock, Block::Air, Block::RedstoneBlock] {
            place(&mut l, &mut w, POWER, power);
            step(&mut l, &mut w, 1);
        }
        step(&mut l, &mut w, 4);
        let events = l
            .machines
            .audible_devices(l.time, center(P))
            .filter(|e| e.at == P)
            .map(|e| (e.tick, e.sound))
            .collect::<Vec<_>>();
        assert_eq!(events, [(5, DeviceSound::Empty)]);
        assert_eq!(l.automation[&P].slots[1], initial);
        assert!(!at(&mut w, P).automation().unwrap().crafting);
        assert!(l.entities.is_empty());
    }
}

#[test]
fn ominous_crafter_only_copies_after_two_washes_and_returns_the_template() {
    let mut banner = Stack::ominous_banner();
    for washes in 0..=2 {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, Block::Crafter);
        place(&mut l, &mut w, Q, Block::Chest);
        let mut inputs = grid([4257, 4257, 0, 0, 0, 0, 0, 0, 0]);
        inputs[0] = Some(banner);
        l.automation.get_mut(&P).unwrap().slots = inputs;
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 1);
        reload(&mut l, &mut w);
        step(&mut l, &mut w, 4);
        reload(&mut l, &mut w);
        assert!(drops(&l, 4257).is_empty());
        if washes < 2 {
            assert_eq!(l.automation[&P].slots, inputs);
            assert!(l.chest(Q).is_none_or(|c| c.iter().all(Option::is_none)));
        } else {
            assert_eq!(l.automation[&P].slots, [None; 9]);
            assert_eq!(
                &l.chest(Q).unwrap()[..2],
                &[Some(Stack { count: 2, ..banner }), None]
            );
        }
        banner = banner.wash_banner().unwrap();
    }
}

#[test]
fn a_shield_crafter_consumes_the_pattern_once_and_preserves_a_blocked_recipe() {
    let banner = Stack::ominous_banner();
    let mut shield = Stack::one(crate::life::combat::SHIELD);
    shield.set_damage(335);
    shield.record_work(2);
    let painted = shield.decorate_shield(banner).unwrap();
    for input in [shield, painted] {
        let (mut life, mut world) = (Life::default(), World::new(91));
        place(&mut life, &mut world, P, Block::Crafter);
        place(&mut life, &mut world, Q, Block::Chest);
        let mut slots = [None; 9];
        slots[1] = Some(input);
        slots[6] = Some(Stack { count: 2, ..banner });
        life.automation.get_mut(&P).unwrap().slots = slots;
        place(&mut life, &mut world, POWER, Block::RedstoneBlock);
        step(&mut life, &mut world, 1);
        reload(&mut life, &mut world);
        step(&mut life, &mut world, 4);
        reload(&mut life, &mut world);
        assert!(drops(&life, banner.id).is_empty());
        if input == shield {
            slots[1] = None;
            slots[6] = Some(banner);
            assert_eq!(&life.chest(Q).unwrap()[..2], &[Some(painted), None]);
        } else {
            assert!(
                life.chest(Q)
                    .is_none_or(|chest| chest.iter().all(Option::is_none))
            );
        }
        assert_eq!(life.automation[&P].slots, slots);
    }
}

#[test]
fn blocked_box_refuses_nesting_without_losing_packed_cargo_across_reload() {
    use crate::travel::Dimension;
    for device in [Block::Dropper, Block::Crafter] {
        let (mut l, mut w) = (Life::default(), World::new(91));
        place(&mut l, &mut w, P, Block::ShulkerBox);
        *l.storage_slot(P, 26).unwrap() = Some(DIAMONDS);
        place(&mut l, &mut w, P, Block::Air);
        let Body::Drop(packed) = l.entities.pop().unwrap().body else {
            panic!()
        };
        place(&mut l, &mut w, P, device);
        place(&mut l, &mut w, Q, Block::BlueShulkerBox);
        w.set(Q[0], Q[1] + 1, Q[2], Block::Stone);
        assert!(!l.open_storage(&mut w, Q));
        let slots = &mut l.automation.get_mut(&P).unwrap().slots;
        slots[0] = Some(packed);
        if device == Block::Crafter {
            slots[1] = Some(Stack::one(351));
        }
        place(&mut l, &mut w, POWER, Block::RedstoneBlock);
        step(&mut l, &mut w, 4);
        reload(&mut l, &mut w);
        assert_eq!(l.automation[&P].slots[0], Some(packed));
        assert!(Life::valid_apiaries([(Dimension::Overworld, &l)], []));
        step(&mut l, &mut w, 1);
        if device == Block::Dropper {
            assert_eq!(l.automation[&P].slots[0], Some(packed));
            assert!(l.entities.is_empty());
        } else {
            assert_eq!(l.automation[&P].slots, [None; 9]);
            assert_eq!(drops(&l, 4353), [Stack { id: 4353, ..packed }]);
        }
        step(&mut l, &mut w, 8);
        reload(&mut l, &mut w);
        assert_eq!(l.chest(Q).unwrap(), &[None; 27]);
        assert_eq!(l.shulkers.packed[&packed.meta][26], Some(DIAMONDS));
        assert!(Life::valid_apiaries([(Dimension::Overworld, &l)], []));
    }
}

#[test]
fn an_automatic_crafter_recipe_counts_live_witnesses_on_the_output_tick() {
    use crate::progress::Goal;
    let (mut l, mut w) = (Life::default(), World::new(91));
    place(&mut l, &mut w, P, Block::Crafter);
    place(&mut l, &mut w, Q, Block::Barrel);
    l.witnesses_at(&[
        (9, Some([15., 115., 2.])),
        (10, Some([24.25, 115., 4.])),
        (11, None),
        (12, Some([24.31, 115., 4.])),
        (13, Some([15., 106., 4.])),
        (14, Some([15., 106., 4.])),
    ]);
    // Feet are a metre below the box. Only a standing player overlaps.
    l.growth_slots[5].height = rustcraft_voxel::player::PRONE_HEIGHT;
    let recipe = grid([265, 265, 265, 265, 58, 265, 331, 4377, 331]);
    l.automation.get_mut(&P).unwrap().slots = recipe;
    assert_eq!(crate::life::crafter_result(&recipe), Some(Stack::one(4378)));
    assert!(l.achievements.is_empty());
    l.automate(&mut w, P);
    for owner in 9..=14 {
        let mut a = Explorer {
            owner,
            ..Default::default()
        };
        l.achievements.deliver(&mut a);
        assert_eq!(
            a.journal.has(Goal::CrafterCraft),
            matches!(owner, 9 | 10 | 13)
        );
    }
    assert!(l.automation[&P].slots.iter().all(Option::is_none));
    l.automate(&mut w, P);
    assert!(l.achievements.is_empty());
}
