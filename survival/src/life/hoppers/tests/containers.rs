use super::*;

#[test]
fn source_order_wins_until_an_earlier_stack_has_no_matching_destination() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Chest);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 0).unwrap() = stack(265, 2);
    *l.storage_slot(UP, 1).unwrap() = stack(4, 3);
    slots(&mut l, P)[0] = stack(4, 48);
    step(&mut l, &mut w, 1);
    assert_eq!(&l.hopper(P).unwrap()[..2], &[stack(4, 48), stack(265, 1)]);
    slots(&mut l, P)[1..].fill(stack(1, 64));
    step(&mut l, &mut w, 8);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 49));
    assert_eq!(&l.chest(UP).unwrap()[..2], &[stack(265, 1), stack(4, 2)]);
}

#[test]
fn both_halves_of_a_covered_double_chest_share_one_ordered_inventory() {
    let (mut l, mut w) = scene();
    let mate = offset(UP, [1, 0, 0]);
    for p in [mate, UP] {
        put(&mut l, &mut w, p, Block::Chest);
        put(&mut l, &mut w, offset(p, [0, 1, 0]), Block::Stone);
        l.prepare_storage(&mut w, p);
    }
    assert!(!l.open_storage(&mut w, UP));
    *l.storage_slot(UP, 27).unwrap() = stack(265, 3);
    *l.storage_slot(mate, 26).unwrap() = stack(4, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    step(&mut l, &mut w, 8);
    assert_eq!(l.hopper(P).unwrap()[1], stack(265, 1));
    assert_eq!(l.chest(mate).unwrap()[0], stack(265, 2));
    l.environment
        .chests
        .get_mut(&UP)
        .unwrap()
        .fill(stack(4, 64));
    let intake = offset(UP, [0, 1, 0]);
    put(&mut l, &mut w, intake, Block::Hopper);
    slots(&mut l, intake)[0] = stack(265, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.chest(mate).unwrap()[0], stack(265, 3));
    assert_eq!(l.hopper(intake).unwrap()[0], None);
}

#[test]
fn machine_slot_rules_and_player_smelt_credit_survive_automatic_extraction() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Furnace);
    let top = offset(UP, [0, 1, 0]);
    let side = offset(UP, [1, 0, 0]);
    put(&mut l, &mut w, top, Block::Hopper);
    put(&mut l, &mut w, side, Block::HopperWest);
    slots(&mut l, top)[0] = stack(1, 3);
    slots(&mut l, side)[0] = stack(4, 2);
    slots(&mut l, side)[1] = stack(263, 4);
    step(&mut l, &mut w, 1);
    assert_eq!(l.forge(UP).input, stack(1, 1));
    assert_eq!(l.forge(UP).fuel, stack(263, 1));
    assert_eq!(slots(&mut l, side)[0], stack(4, 2));
    assert_eq!(delay(&l, P), 0);
    l.forge(UP).output = stack(265, 1);
    l.forge(UP).fuel = stack(325, 1);
    l.furnace_xp.insert(UP, 250);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(265, 1));
    assert_eq!(l.furnace_xp[&UP], 250);
    step(&mut l, &mut w, 8);
    assert_eq!(l.hopper(P).unwrap()[1], stack(325, 1));
    // The side feed can load the next coal in the very tick the empty
    // bucket leaves. Both transfers consume exactly one item.
    assert_eq!(l.forge(UP).fuel, stack(263, 1));
    assert_eq!(slots(&mut l, side)[1], stack(263, 2));
    assert_eq!(l.furnace_xp[&UP], 250);
    put(&mut l, &mut w, UP, Block::Air);
    assert!(!l.furnace_xp.contains_key(&UP));
}

#[test]
fn side_feed_preserves_worn_rods_when_fuel_is_full_after_reload() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Furnace);
    let side = offset(UP, [1, 0, 0]);
    put(&mut l, &mut w, side, Block::HopperWest);
    let pick = stack(257, 1);
    let rod = Some(Stack {
        meta: 63,
        ..Stack::one(346)
    });
    *slots(&mut l, side) = [pick, rod, rod, None, None];
    step(&mut l, &mut w, 1);
    assert_eq!(l.forge(UP).fuel, rod);
    assert_eq!(l.hopper(side).unwrap(), &[pick, None, rod, None, None]);

    reload(&mut l, &mut w);
    // The side hopper and the furnace straddle a chunk boundary.
    assert_eq!(at(&mut w, side), Block::HopperWest);
    assert_eq!(at(&mut w, UP), Block::Furnace);
    step(&mut l, &mut w, 8);
    assert_eq!(delay(&l, side), 0);
    assert_eq!(l.hopper(side).unwrap(), &[pick, None, rod, None, None]);
    assert_eq!(l.hopper(P).unwrap(), &[None; 5]);
    let f = l.furnace_at(UP).unwrap();
    assert_eq!((f.input, f.fuel, f.output), (None, rod, None));
}

#[test]
fn locked_drain_finishes_a_complete_paid_batch_and_releases_exactly_one_awaiting_bottle() {
    let (mut l, mut w) = scene();
    let top = offset(UP, [0, 1, 0]);
    let side = offset(UP, [1, 0, 0]);
    let lever = offset(P, [-1, 0, 0]);
    put(&mut l, &mut w, offset(lever, [0, -1, 0]), Block::Stone);
    put(&mut l, &mut w, lever, Block::Lever);
    assert!(l.machines.interact(&mut w, lever, l.time));
    put(&mut l, &mut w, UP, Block::BrewingStand);
    put(&mut l, &mut w, top, Block::Hopper);
    put(&mut l, &mut w, side, Block::HopperWest);
    slots(&mut l, top)[0] = stack(4, 2);
    slots(&mut l, top)[1] = stack(372, 1);
    slots(&mut l, side)[0] = stack(372, 2);
    slots(&mut l, side)[1] = stack(377, 1);
    slots(&mut l, side)[2] = stack(373, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.stand(UP).ingredient, stack(372, 1));
    assert_eq!(l.stand(UP).fuel.powder, stack(377, 1));
    assert_eq!(l.stand(UP).occupancy(), 0);
    step(&mut l, &mut w, 8);
    assert_eq!(l.stand(UP).occupancy(), 1);
    assert_eq!(at(&mut w, UP).brewing_wells(), Some(1));
    l.tick_stands(&mut w);
    assert_eq!(l.stand(UP).remaining, 400);
    assert_eq!(l.stand(UP).fuel.charges, 19);
    for i in 0..400 {
        if i == 231 {
            reload(&mut l, &mut w);
            for p in [UP, side] {
                at(&mut w, p);
            }
        }
        step(&mut l, &mut w, 1);
        l.tick_stands(&mut w);
    }
    assert_eq!(l.stand(UP).remaining, 0);
    assert_eq!(l.stand(UP).bottles[0].unwrap().meta, 16);
    assert_eq!(l.hopper(P).unwrap(), &[None; 5]);
    assert!(l.machines.interact(&mut w, lever, l.time));
    step(&mut l, &mut w, 1);
    assert_eq!(at(&mut w, UP).brewing_wells(), Some(0));
    assert_eq!(l.hopper(P).unwrap()[0].unwrap().meta, 16);
    assert_eq!(l.stand(UP).fuel.charges, 19);
    assert_eq!(l.stand(UP).ingredient, None);
    assert_eq!(slots(&mut l, top)[0], stack(4, 2));
    assert_eq!(slots(&mut l, side)[0], stack(372, 2));
}

#[test]
fn unlocked_drain_interrupts_a_batch_and_takes_returned_glass_only_after_wells() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::BrewingStand);
    let s = l.stand(UP);
    s.ingredient = stack(372, 1);
    s.bottles[2] = stack(373, 1);
    s.fuel.powder = stack(377, 1);
    l.tick_stands(&mut w);
    assert_eq!(l.stand(UP).remaining, 400);
    step(&mut l, &mut w, 1);
    assert_eq!(l.stand(UP).remaining, 0);
    assert_eq!(l.stand(UP).fuel.charges, 19);
    assert_eq!(l.stand(UP).ingredient, stack(372, 1));
    let side = offset(UP, [1, 0, 0]);
    put(&mut l, &mut w, side, Block::HopperWest);
    slots(&mut l, side)[0] = stack(374, 64);
    l.stand(UP).ingredient = stack(374, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.stand(UP).bottles[0], stack(374, 1));
    assert_eq!(slots(&mut l, side)[0], stack(374, 63));
    slots(&mut l, side)[0] = None;
    step(&mut l, &mut w, 7);
    assert_eq!(l.stand(UP).ingredient, stack(374, 1));
    step(&mut l, &mut w, 8);
    assert_eq!(l.stand(UP).ingredient, None);
    assert_eq!(l.hopper(P).unwrap()[1], stack(374, 2));
}

#[test]
fn dispensers_and_overlapping_carts_use_the_first_compatible_physical_slot() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Rail);
    let id = l
        .fleet
        .launch(
            &mut w,
            rustcraft_voxel::vehicles::VehicleKind::ChestCart,
            UP,
            [0., 0., 1.],
        )
        .unwrap();
    assert!(l.fleet.store(id, 265, 0, 64));
    assert!(l.fleet.store(id, 4, 0, 64));
    l.drop_stack([-0.5, 112.4, 3.5], Stack::one(264));
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(265, 1));
    assert_eq!(l.entities.len(), 1);
    put(&mut l, &mut w, UP, Block::Dispenser);
    for (item, meta) in [(210, 0), (4, 0)] {
        assert!(l.machines.load_dispenser(&mut w, UP, item, meta, 64));
    }
    step(&mut l, &mut w, 8);
    assert_eq!(l.hopper(P).unwrap()[1], stack(210, 1));
    assert_eq!(l.fleet.stored_stacks().collect::<Vec<_>>(), vec![(4, 0, 1)]);
    assert_eq!(
        l.machines.stored_stacks().collect::<Vec<_>>(),
        vec![(4, 0, 1)]
    );
    put(&mut l, &mut w, DOWN, Block::Dispenser);
    step(&mut l, &mut w, 8);
    assert_eq!(
        l.machines.stored_stacks().collect::<Vec<_>>(),
        vec![(265, 0, 1)]
    );
}

#[test]
fn playlist_rotates_before_hopper_extraction_and_releases_after_detachment() {
    let (mut l, mut w) = scene();
    let chest = offset(UP, [0, 1, 0]);
    put(&mut l, &mut w, UP, Block::Jukebox);
    put(&mut l, &mut w, chest, Block::CopperChest);
    l.prepare_storage(&mut w, chest);
    *l.storage_slot(chest, 0).unwrap() = stack(2256, 1);
    *l.storage_slot(chest, 5).unwrap() = stack(2257, 1);
    l.tick(&mut w, &[]);
    assert_eq!(l.furnishings.records[&UP].disc, 2256);
    let started = l.furnishings.records[&UP].started;
    l.time = started + 2399;
    l.tick(&mut w, &[]);
    assert_eq!(l.furnishings.records[&UP].disc, 2257);
    assert_eq!(l.chest(chest).unwrap()[5], stack(2256, 1));
    assert_eq!(l.hopper(P).unwrap()[0], None);
    put(&mut l, &mut w, chest, Block::Air);
    l.time += 2539;
    l.tick(&mut w, &[]);
    assert_eq!(l.hopper(P).unwrap()[0], stack(2257, 1));
    assert!(!l.furnishings.records.contains_key(&UP));
}

#[test]
fn disc_lock_covers_playback_but_releases_the_same_record_at_its_real_end() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Jukebox);
    let watcher = offset(UP, [-1, 0, 0]);
    put(&mut l, &mut w, watcher, Block::Observer);
    let top = offset(UP, [0, 1, 0]);
    put(&mut l, &mut w, top, Block::Hopper);
    slots(&mut l, top)[0] = stack(2256, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.furnishings.records[&UP].disc, 2256);
    step(&mut l, &mut w, 1);
    assert_eq!(at(&mut w, P), Block::DisabledHopper);
    step(&mut l, &mut w, 2);
    assert_eq!(l.machines.signal(watcher), 15);
    step(&mut l, &mut w, 2);
    assert_eq!(l.machines.signal(watcher), 0);
    l.time = 2399;
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], None);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(2256, 1));
    assert!(!l.furnishings.records.contains_key(&UP));
    assert_eq!(l.machines.signal(watcher), 0);
    step(&mut l, &mut w, 3);
    assert_eq!(l.machines.signal(watcher), 15);
}

#[test]
fn small_overlaps_at_the_rim_and_floor_still_collect_a_drop() {
    let (mut life, mut world) = (Life::default(), World::new(79));
    let p = [1, 0, 3];
    put(&mut life, &mut world, p, Block::Hopper);
    world.set(1, 1, 3, Block::Air);
    let side = 1.0_f32 - 0.125;
    let floor = 7.0_f32 / 16.;
    for (x, y, inside) in [
        (side, 1., false),
        (side.next_up(), 1., true),
        (1.5, floor, false),
        (1.5, floor.next_up(), true),
        (1.5, 2., false),
        (1.5, 2.0_f32.next_down(), true),
    ] {
        let mut trial = life.clone();
        trial.drop_stack([x, y, 3.5], Stack::one(4));
        step(&mut trial, &mut world, 1);
        assert_eq!(
            trial.hopper(p).unwrap()[0],
            inside.then(|| Stack::one(4)),
            "{x} {y}"
        );
        assert_eq!(trial.entities.len(), usize::from(!inside));
    }
}

#[test]
fn specialized_furnace_ports_feed_and_drain_without_claiming_experience() {
    for (block, input, output, credit) in [
        (Block::BlastFurnace, 604, 605, 14),
        (Block::Smoker, 516, 517, 7),
    ] {
        let (mut l, mut w) = scene();
        let top = offset(UP, [0, 1, 0]);
        let side = offset(UP, [1, 0, 0]);
        put(&mut l, &mut w, UP, block);
        put(&mut l, &mut w, top, Block::Hopper);
        put(&mut l, &mut w, side, Block::HopperWest);
        slots(&mut l, top)[0] = stack(input, 1);
        slots(&mut l, side)[0] = stack(1, 1);
        slots(&mut l, side)[1] = stack(327, 1);
        step(&mut l, &mut w, 1);
        assert_eq!(l.forge(UP).input, stack(input, 1));
        assert_eq!(l.forge(UP).fuel, stack(327, 1));
        reload(&mut l, &mut w);
        assert_eq!(at(&mut w, UP), block);
        assert_eq!(at(&mut w, side), Block::HopperWest);
        for _ in 0..110 {
            l.tick(&mut w, &[center(P)]);
            l.take_changes();
        }
        assert_eq!(
            &l.hopper(P).unwrap()[..2],
            &[stack(325, 1), stack(output, 1)]
        );
        assert_eq!(l.forge(UP).burn_left, 9891);
        assert_eq!(l.furnace_xp[&UP], credit);
        assert_eq!(slots(&mut l, side)[0], stack(1, 1));
        put(&mut l, &mut w, UP, Block::Air);
        assert!(!l.furnace_xp.contains_key(&UP));
    }
}

#[test]
fn earthen_ports_keep_book_order_and_one_physical_stack_after_reload() {
    let (mut life, mut world) = scene();
    put(&mut life, &mut world, UP, Block::ChiseledBookshelf);
    put(&mut life, &mut world, DOWN, Block::DecoratedPot);
    assert!(!life.fill_earthen(&mut world, UP, Stack::one(4), None));
    // Both books are valid physical items. A plain book has no slot tag.
    let first = Stack::one(340);
    let second = Stack::one(386);
    assert!(!life.fill_earthen(&mut world, UP, Stack { meta: 5, ..first }, Some(5)));
    for (slot, book) in [(5, second), (1, first)] {
        assert!(life.fill_earthen(&mut world, UP, book, Some(slot)));
    }
    slots(&mut life, P).fill(stack(1, 64));
    slots(&mut life, P)[0] = stack(1, 63);
    // A hopper with no compatible slot still visits both books.
    put(&mut life, &mut world, DOWN, Block::Stone);
    step(&mut life, &mut world, 1);
    assert_eq!(life.earthen_signal(UP), Some(6));
    slots(&mut life, P).fill(None);
    put(&mut life, &mut world, DOWN, Block::DecoratedPot);
    step(&mut life, &mut world, 1);
    assert_eq!(life.earthen_signal(UP), Some(2));
    assert_eq!(at(&mut world, UP).shelf_mask(), Some(32));
    reload(&mut life, &mut world);
    assert_eq!(at(&mut world, UP).shelf_mask(), Some(32));
    step(&mut life, &mut world, 8);
    assert_eq!(life.earthen_signal(UP), Some(6));
    assert_eq!(life.earthen_signal(DOWN), Some(1));
    assert_eq!(at(&mut world, UP).shelf_mask(), Some(0));
    step(&mut life, &mut world, 8);
    assert_eq!(life.hopper(P).unwrap()[0], Some(second));
    assert_eq!(
        life.empty_earthen(&mut world, DOWN, None, |_| true),
        Some(first)
    );
    assert_eq!(life.earthen_signal(DOWN), Some(0));
    assert!(
        life.empty_earthen(&mut world, DOWN, None, |_| true)
            .is_none()
    );
}

#[test]
fn shulker_covered_hopper_access_refuses_boxes_but_transfers_ordinary_goods() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::BlackShulkerBox);
    put(&mut l, &mut w, DOWN, Block::ShulkerBox);
    put(&mut l, &mut w, offset(UP, [0, 1, 0]), Block::Glass);
    assert!(!l.open_storage(&mut w, UP));
    *l.storage_slot(UP, 26).unwrap() = stack(264, 1);
    slots(&mut l, P)[0] = stack(4353, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[1], stack(264, 1));
    assert_eq!(l.chest(UP).unwrap()[26], None);
    step(&mut l, &mut w, 8);
    assert_eq!(l.chest(DOWN).unwrap()[0], stack(264, 1));
    assert_eq!(l.hopper(P).unwrap()[0], stack(4353, 1));
    assert_eq!(l.hopper(P).unwrap()[1], None);
}

#[test]
fn wood_shelf_ports_move_one_item_left_to_right() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::OakShelf);
    put(&mut l, &mut w, DOWN, Block::WarpedShelf);
    for _ in 0..65 {
        assert!(l.fill_earthen(&mut w, UP, Stack::one(4), None));
    }
    assert_eq!(
        l.furnishings.shelves[&UP].slots,
        [stack(4, 64), stack(4, 1), None]
    );
    reload(&mut l, &mut w);
    step(&mut l, &mut w, 9);
    assert_eq!(
        l.furnishings.shelves[&UP].slots,
        [stack(4, 62), stack(4, 1), None]
    );
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    assert_eq!(
        l.furnishings.shelves[&DOWN].slots,
        [stack(4, 1), None, None]
    );
}

#[test]
fn empty_bucket_enters_from_the_side_once_and_drains_after_drying_a_sponge() {
    let (mut l, mut w) = scene();
    let side = offset(UP, [1, 0, 0]);
    put(&mut l, &mut w, UP, Block::Furnace);
    put(&mut l, &mut w, side, Block::HopperWest);
    slots(&mut l, P).fill(stack(1, 64));
    slots(&mut l, side)[0] = stack(325, 16);
    step(&mut l, &mut w, 9);
    assert_eq!(l.forge(UP).fuel, stack(325, 1));
    assert_eq!(slots(&mut l, side)[0], stack(325, 15));
    slots(&mut l, side)[0] = None;
    let furnace = l.forge(UP);
    furnace.input = stack(4232, 1);
    furnace.burn_left = 2;
    furnace.cook_ticks = 199;
    furnace.tick();
    assert_eq!(furnace.fuel, stack(326, 1));
    reload(&mut l, &mut w);
    assert_eq!(at(&mut w, P), Block::Hopper);
    slots(&mut l, P)[..2].fill(None);
    step(&mut l, &mut w, 9);
    assert_eq!(&slots(&mut l, P)[..2], &[stack(19, 1), stack(326, 1)]);
    assert_eq!(l.forge(UP).fuel, None);
}
