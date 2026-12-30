//! A receipt counts on the successful transfer, even before opening the pack.
use super::*;
use crate::progress::Goal;
use rustcraft_voxel::vehicles::VehicleKind;

const SITE: Cell = [0, 116, -2];

fn prepare(a: &mut Explorer, goal: Goal) {
    if let Some(parent) = goal.parent() {
        prepare(a, parent);
        assert!(a.journal.award(parent));
    }
}

fn act(l: &mut Life, w: &mut World, a: &mut Explorer, cmd: Command) {
    l.act(w, a, AIM, false, Some(cmd));
}

fn restore_legacy_craft_log(a: &mut Explorer) {
    let mut old = serde_json::to_value(&a.journal).unwrap();
    old.as_object_mut().unwrap().remove("legacy_crafts");
    a.journal = serde_json::from_value(old).unwrap();
}

#[test]
fn opening_a_chest_leaves_the_inventory_milestone_for_the_pack() {
    let mut w = World::with_generator(11, Generator::End);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(0, 116, -2, Block::Chest);
    let aim = Aim {
        hit: Some((SITE, [0, 116, -1])),
        ..AIM
    };
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.station, Station::Chest(SITE));
    act(&mut l, &mut w, &mut a, Command::Close);
    assert!(!a.journal.has(Goal::Pack));
    act(&mut l, &mut w, &mut a, Command::Inventory);
    assert_eq!(a.station, Station::Pack);
    assert!(a.journal.has(Goal::Pack));
    act(&mut l, &mut w, &mut a, Command::Close);
    let restored: Explorer = reload(&a);
    assert!(restored.journal.has(Goal::Pack));
    restored.gear.assert_xp(0);
}

#[test]
fn a_changed_slot_checks_its_own_item_and_every_complete_set() {
    let mut a = Explorer {
        station: Station::Pack,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(264)
    });
    a.pack.items.belt[1] = Some(Stack::one(4));
    for (slot, id) in a.pack.items.bag.iter_mut().zip(668..=671) {
        *slot = Some(Stack::one(id));
    }
    a.recover_inventory_progress();
    for goal in [Goal::Diamonds, Goal::NetheriteArmor] {
        assert!(a.journal.revoke(goal, None));
    }
    let mut w = World::new(17);
    let mut l = Life::default();
    let first_reward = (a.gear.levels, a.gear.progress);
    act(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(8), false));
    assert!(!a.journal.has(Goal::NetheriteArmor), "empty slot");
    act(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(1), false));
    assert!(a.journal.has(Goal::NetheriteArmor));
    assert!(!a.journal.has(Goal::Diamonds));
    let paid = (a.gear.levels, a.gear.progress);
    assert_ne!(first_reward, paid);
    act(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(1), false));
    assert!(!a.journal.has(Goal::Diamonds));
    act(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(0), true));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
    assert!(
        a.journal.has(Goal::Diamonds),
        "one diamond remains in the changed slot"
    );
    assert_eq!((a.gear.levels, a.gear.progress), paid);
}

#[test]
fn an_equipment_change_and_a_new_container_have_distinct_slot_listeners() {
    let mut a = Explorer::default();
    a.gear.offhand = Some(Stack::one(264));
    a.gear.armor[0] = Some(Stack::one(306));
    a.pack.items.bag[2] = Some(Stack::one(265));
    a.recover_inventory_progress();
    for goal in [Goal::Diamonds, Goal::IronArmor, Goal::Iron] {
        assert!(a.journal.revoke(goal, None));
    }
    let before = a.holdings();
    a.station = Station::Chest(SITE);
    before.changed(&mut a, Some(Command::Use));
    assert!(a.journal.has(Goal::Iron));
    assert!(!a.journal.has(Goal::Diamonds));
    assert!(!a.journal.has(Goal::IronArmor));
    a.station = Station::Closed;
    let before = a.holdings();
    a.gear.armor[0].as_mut().unwrap().set_damage(1);
    before.changed(&mut a, None);
    assert!(a.journal.has(Goal::IronArmor));
    assert!(!a.journal.has(Goal::Diamonds));
    let before = a.holdings();
    a.pack.items.belt[0] = a.gear.offhand.take();
    before.changed(&mut a, None);
    assert!(
        a.journal.has(Goal::Diamonds),
        "moving the diamond kept its total unchanged"
    );
}

#[test]
fn a_chest_delays_offhand_changes_but_the_pack_still_sees_complete_sets() {
    use crate::life::{AchievementEdit, AchievementSelection::Only};
    for undo in [false, true] {
        let mut a = Explorer::default();
        a.gear.offhand = Some(Stack::one(264));
        a.recover_inventory_progress();
        let edit = AchievementEdit {
            grant: false,
            selection: Only(Goal::Diamonds, None),
        };
        assert_eq!(edit.apply(&mut a), Ok(1));
        let before = a.holdings();
        a.station = Station::Chest(SITE);
        before.changed(&mut a, Some(Command::Use));
        a.gear.offhand.as_mut().unwrap().count += 1;
        a.finish_inventory_changes();
        assert!(!a.journal.has(Goal::Diamonds));
        for (slot, id) in a.pack.items.bag.iter_mut().zip(668..=670) {
            *slot = Some(Stack::one(id));
        }
        a.gear.armor[3] = Some(Stack::one(671));
        a.finish_inventory_changes();
        assert!(a.journal.has(Goal::NetheriteArmor));
        assert!(!a.journal.has(Goal::Diamonds));
        a = reload(&a);
        a.recover_inventory_progress();
        assert!(!a.journal.has(Goal::Diamonds));
        if undo {
            a.gear.offhand = Some(Stack::one(264));
        }
        Life::default().close(&mut a, [0., 116., 0.]);
        assert_eq!(a.journal.has(Goal::Diamonds), !undo);
    }
}

#[test]
fn a_drop_merges_into_selected_then_offhand_and_reports_only_visible_changes() {
    for (main, offhand, count, immediate) in [
        (0, 1, 1, false),
        (0, 63, 2, true),
        (63, 1, 2, true),
        (64, 1, 1, false),
    ] {
        let mut w = World::with_generator(11, Generator::End);
        let mut l = Life::default();
        w.set(0, 116, -2, Block::Chest);
        assert!(l.open_storage(&mut w, SITE));
        let mut a = Explorer::default();
        a.select_hand(3);
        a.pack.items.belt[0] = Some(Stack::one(264));
        a.pack.items.belt[3] = Stack::checked(264, 0, main);
        a.gear.offhand = Stack::checked(264, 0, offhand);
        a.recover_inventory_progress();
        let before = a.holdings();
        a.station = Station::Chest(SITE);
        before.changed(&mut a, Some(Command::Use));
        assert!(a.journal.revoke(Goal::Diamonds, None));
        l.drop_stack(AIM.feet, Stack::checked(264, 0, count).unwrap());
        l.entities.last_mut().unwrap().age = 10;
        l.tick_actor(&mut w, &mut a, AIM.feet, false);
        assert_eq!(a.station, Station::Chest(SITE));
        assert_eq!(a.journal.has(Goal::Diamonds), immediate);
        let selected = if main == 0 { 0 } else { count.min(64 - main) };
        let tucked = (count - selected).min(64 - offhand);
        assert_eq!(
            a.pack.items.belt[3],
            Stack::checked(264, 0, main + selected)
        );
        assert_eq!(a.gear.offhand.unwrap().count, offhand + tucked);
        assert_eq!(
            a.pack.items.belt[0].unwrap().count,
            1 + count - selected - tucked
        );
        l.close(&mut a, AIM.feet);
        assert!(a.journal.has(Goal::Diamonds));
    }
}

#[test]
fn a_death_screen_correction_preserves_unrelated_recovery_until_respawn() {
    use crate::life::{AchievementEdit, AchievementSelection::Only};
    for reconnect in [false, true] {
        let mut life = Life::default();
        let mut world = World::new(11);
        let mut a = Explorer::default();
        a.vitals.health = 0;
        a.journal.award(Goal::Bench);
        a.journal.made.insert(58, 1);
        a.journal.made.insert(667, 1);
        restore_legacy_craft_log(&mut a);
        let change = AchievementEdit {
            grant: false,
            selection: Only(Goal::Bench, None),
        };
        assert_eq!(change.apply(&mut a), Ok(1));
        assert!(
            AchievementEdit {
                grant: true,
                ..change
            }
            .apply(&mut a)
            .is_err()
        );
        if reconnect {
            a = reload(&a);
        }
        act(&mut life, &mut world, &mut a, Command::Respawn);
        assert!(a.journal.has(Goal::NetheriteHoe));
        assert!(!a.journal.has(Goal::Bench));
        assert!(!a.public_achievements().has(Goal::NetheriteHoe));
        let mut reference = Explorer::default();
        reference.gear.gain(100);
        assert_eq!(
            (a.gear.levels, a.gear.progress),
            (reference.gear.levels, reference.gear.progress)
        );
    }
}

#[test]
fn old_death_saves_pay_only_after_respawn_and_never_announce_history() {
    let mut life = Life::default();
    let mut w = World::new(7);
    let mut a = Explorer::default();
    a.vitals.health = 0;
    a.pack.items.belt[0] = Some(Stack::one(264)); // A pending death drop.
    a.journal.made.insert(667, 1);
    restore_legacy_craft_log(&mut a);
    a.recover_inventory_progress();
    assert!(!a.journal.has(Goal::NetheriteHoe));
    assert!(!a.journal.has(Goal::Diamonds));
    act(&mut life, &mut w, &mut a, Command::Respawn);
    assert!(a.vitals.health > 0);
    assert!(a.journal.has(Goal::NetheriteHoe));
    assert!(!a.journal.has(Goal::Diamonds));
    assert!(!a.public_achievements().has(Goal::NetheriteHoe));
    a.received_item(Stack::one(265));
    assert!(a.public_achievements().has(Goal::Iron));
    let mut expected = Explorer::default();
    expected.gear.gain(100);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
    let mut reopened = reload(&a);
    reopened.recover_inventory_progress();
    assert_eq!(
        (reopened.gear.levels, reopened.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
}

#[test]
fn old_smithing_and_craft_counters_prove_receipts_but_cannot_prove_a_set() {
    let mut life = Life::default();
    let mut a = Explorer::default();
    for id in [667, 668, 669, 670, 671, 265, 257, 306, 313, 167, 174] {
        a.journal.made.insert(id, 1);
    }
    a.journal.made.insert(369, 0);
    restore_legacy_craft_log(&mut a);
    let mut expected = Explorer::default();
    expected.gear.gain(100);
    for _ in 0..2 {
        a = reload(&a);
        life.record_progress(&mut a, AIM.feet);
        for g in [
            Goal::NetheriteHoe,
            Goal::Iron,
            Goal::IronPick,
            Goal::IronArmor,
            Goal::DiamondArmor,
        ] {
            assert!(a.journal.has(g), "{g:?}");
        }
        for g in [Goal::Rod, Goal::Stone, Goal::NetheriteArmor] {
            assert!(!a.journal.has(g), "{g:?}");
        }
        assert_eq!(
            (a.gear.levels, a.gear.progress),
            (expected.gear.levels, expected.gear.progress)
        );
    }
}

#[test]
fn a_legacy_output_still_on_the_cursor_waits_for_its_first_deposit() {
    let mut w = World::with_generator(7, Generator::End);
    for (id, goal) in [
        (58, Goal::Bench),
        (274, Goal::BetterPick),
        (257, Goal::IronPick),
        (667, Goal::NetheriteHoe),
    ] {
        let mut life = Life::default();
        let mut a = Explorer {
            station: Station::Pack,
            ..Default::default()
        };
        a.pack.cursor = Some(Stack::one(id));
        a.journal.made.insert(id, 1);
        restore_legacy_craft_log(&mut a);
        for _ in 0..2 {
            a.recover_inventory_progress();
            assert!(!a.journal.has(goal), "{goal:?}");
            assert_eq!(a.journal.made[&id], 1);
            a.gear.assert_xp(0);
            a = reload(&a);
        }
        a.recover_inventory_progress();
        let welcome = a.journal.completed();
        let click = a.pack.guarded_click(Slot::Belt(0), false).unwrap();
        act(&mut life, &mut w, &mut a, click);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(id)));
        assert_eq!(
            a.public_achievements().since(welcome).collect::<Vec<_>>(),
            [goal]
        );
        a = reload(&a);
        a.recover_inventory_progress();
        assert!(a.journal.has(goal));
        a.gear.assert_xp(goal.xp());
    }
}

#[test]
fn legacy_counters_distinguish_pending_stacks_from_prior_receipts_and_recipes() {
    for (made, equipped, earned, expected) in [
        (9, false, false, false),
        (9, true, false, true),
        (9, false, true, true),
        (18, false, false, true),
    ] {
        let mut a = Explorer {
            station: Station::Pack,
            ..Default::default()
        };
        a.pack.cursor = Some(Stack {
            count: 4,
            ..Stack::one(264)
        });
        a.pack.grid.slots[0] = Some(Stack {
            count: 5,
            ..Stack::one(264)
        });
        a.gear.offhand = equipped.then(|| Stack::one(264));
        if earned {
            assert!(a.journal.award(Goal::Diamonds));
        }
        a.journal.made.insert(264, made);
        for (i, id) in [(1, 270), (3, 61), (4, 334)] {
            a.pack.grid.slots[i] = Some(Stack::one(id));
            a.journal.made.insert(id, 1);
        }
        restore_legacy_craft_log(&mut a);
        let before = a.journal.made.clone();
        a.recover_inventory_progress();
        assert_eq!(a.journal.has(Goal::Diamonds), expected);
        assert_eq!(a.public_achievements().has(Goal::Diamonds), earned);
        for goal in [Goal::Pick, Goal::Furnace, Goal::Leather] {
            assert!(a.journal.has(goal), "{goal:?}");
        }
        assert_eq!(a.journal.made, before);
    }
}

#[test]
fn a_cursor_only_recipe_does_not_become_an_inventory_receipt_on_reload() {
    for migrated in [false, true] {
        let mut life = Life::default();
        let mut w = World::with_generator(7, Generator::End);
        w.set(0, 116, -2, Block::CraftingTable);
        let mut a = Explorer::default();
        if migrated {
            restore_legacy_craft_log(&mut a);
        }
        life.record_progress(&mut a, AIM.feet);
        a.station = Station::Table(SITE);
        a.pack.grid.slots.fill(Some(Stack::one(452)));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::TakeOutput(Slot::CraftResult),
        );
        assert_eq!(a.pack.cursor, Some(Stack::one(265)));
        assert_eq!(a.journal.made[&265], 1);
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Grid(0), false),
        );
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::QuickMove(Slot::CraftResult),
        );
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                count: 9,
                ..Stack::one(452)
            })
        );
        act(&mut life, &mut w, &mut a, Command::Close);
        assert!(!a.journal.has(Goal::Iron));
        let mut a = reload(&a);
        life.record_progress(&mut a, AIM.feet);
        assert!(!a.journal.has(Goal::Iron));
        a.received_item(Stack::one(265));
        assert!(a.journal.has(Goal::Iron));
    }
}

#[test]
fn old_saves_recover_proven_crafts_and_live_inventory_without_replaying_statistics() {
    for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
        let mut life = Life::default();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        a.pack.items.bag[3] = Some(Stack::one(667));
        a.gear.armor[0] = Some(Stack::one(310));
        a.gear.offhand = Some(Stack::one(257));
        a.pack.items.belt[5] = Some(Stack::one(369));
        a.pack.cursor = Some(Stack::one(17));
        a.pack.grid.slots[0] = Some(Stack::one(334));
        a.journal = serde_json::from_value(json!({
            "earned": 1, "ticks": 88, "jumps": 3, "deaths": 1, "kills": 5,
            "travel_cm": 123, "mined": {"56": 10},
            "made": {"58": 0, "274": 1, "297": 4, "116": 1}, "used": {"260": 12}
        }))
        .unwrap();
        for _ in 0..2 {
            a = reload(&a);
            life.record_progress(&mut a, AIM.feet);
            for g in [Goal::Pack, Goal::BetterPick, Goal::Bread, Goal::Table] {
                assert!(a.journal.has(g));
            }
            for g in [
                Goal::NetheriteHoe,
                Goal::DiamondArmor,
                Goal::IronPick,
                Goal::Rod,
            ] {
                assert!(a.journal.has(g), "{mode:?} {g:?}");
            }
            for g in [
                Goal::Bench,
                Goal::Wood,
                Goal::Leather,
                Goal::Diamonds,
                Goal::Enemy,
                Goal::Eat,
            ] {
                assert!(!a.journal.has(g), "{g:?}");
            }
            let mut expected = Explorer::default();
            expected.gear.gain(100);
            assert_eq!(
                (a.gear.levels, a.gear.progress),
                (expected.gear.levels, expected.gear.progress)
            );
            assert_eq!(a.journal.made[&297], 4);
            assert_eq!(a.journal.used[&260], 12);
            assert_eq!(a.journal.diet_count().0, 0);
        }
    }
}

#[test]
fn only_the_collector_earns_credit_even_before_the_parent() {
    for (id, meta, goal) in [
        (17, 0, Goal::Wood),
        (17, 1, Goal::Wood),
        (17, 2, Goal::Wood),
        (264, 0, Goal::Diamonds),
        (334, 0, Goal::Leather),
        (369, 0, Goal::Rod),
    ] {
        let mut w = World::with_generator(11, Generator::End);
        let mut l = Life::default();
        w.set(0, 116, -2, Block::Chest);
        assert!(l.open_storage(&mut w, SITE));
        let goods = Stack { id, meta, count: 4 };
        *l.storage_slot(SITE, 0).unwrap() = Some(goods);
        let mut a = Explorer {
            owner: 1,
            station: Station::Chest(SITE),
            ..Default::default()
        };
        let mut b = Explorer {
            owner: 2,
            station: Station::Chest(SITE),
            ..Default::default()
        };
        prepare(&mut b, goal);
        act(&mut l, &mut w, &mut a, Command::Click(Slot::Chest(0), true));
        assert_eq!(a.pack.cursor, Some(Stack { count: 2, ..goods }));
        assert_eq!(
            a.journal.has(goal),
            matches!(goal, Goal::Wood | Goal::Leather)
        );
        assert!(!a.journal.has(Goal::Pack));
        act(&mut l, &mut w, &mut a, Command::Click(Slot::Bag(0), false));
        assert!(a.journal.has(goal));
        assert!(!a.journal.has(Goal::Pack));
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::MoveStack(Slot::Chest(0), Slot::Chest(1)),
        );
        act(&mut l, &mut w, &mut b, Command::QuickMove(Slot::Chest(0)));
        assert!(!b.journal.has(goal));
        b.pack.items.belt.fill(Some(Stack {
            count: 64,
            ..Stack::one(4)
        }));
        b.pack.items.bag.fill(b.pack.items.belt[0]);
        let take = Command::QuickMove(Slot::Chest(1));
        act(&mut l, &mut w, &mut b, take);
        assert!(!b.journal.has(goal));
        b.pack.items.bag[5] = Some(Stack { count: 63, ..goods });
        act(&mut l, &mut w, &mut b, take);
        assert_eq!(b.pack.items.bag[5], Some(Stack { count: 64, ..goods }));
        for player in [&mut a, &mut b] {
            act(&mut l, &mut w, player, Command::Close);
        }
        (l, a, b) = reload(&(l, a, b));
        let saved = [a.journal.has(goal), b.journal.has(goal)];
        assert_eq!(saved, [true, true]);
        let remaining = *l.storage_slot(SITE, 1).unwrap();
        assert_eq!(remaining, Some(Stack { count: 1, ..goods }));
        assert_eq!(a.pack.items.bag[0], Some(Stack { count: 2, ..goods }));
        a.station = Station::Chest(SITE);
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::Click(Slot::Chest(1), false),
        );
        assert_eq!(a.pack.cursor, remaining);
        assert!(a.journal.has(goal));
        assert_eq!(*l.storage_slot(SITE, 1).unwrap(), None);
        record(
            "journal_receipt",
            format!("chest/{id}:{meta}"),
            json!({"goal":goal.key(),"saved":saved,"remaining":remaining.unwrap().count,"cursor":a.pack.cursor.unwrap().count,"fresh":a.journal.has(goal)}),
        );
    }
}

#[test]
fn cooked_fish_needs_a_successful_furnace_withdrawal() {
    for id in [350, crate::fish::COOKED_SALMON, 366] {
        let mut w = World::with_generator(1, Generator::End);
        w.set(0, 116, -2, Block::Furnace);
        let mut l = Life::default();
        let mut a = Explorer {
            station: Station::Furnace(SITE),
            ..Default::default()
        };
        let food = Stack::one(id);
        a.received_item(food);
        assert!(!a.journal.has(Goal::Fish));
        l.forge(SITE).output = Some(food);
        let take = Command::TakeOutput(Slot::SmeltResult);
        a.pack.cursor = Some(Stack::one(4));
        act(&mut l, &mut w, &mut a, take);
        assert!(!a.journal.has(Goal::Fish));
        assert_eq!(l.forge(SITE).output, Some(food));
        a.pack.cursor = None;
        act(&mut l, &mut w, &mut a, take);
        assert_eq!(a.pack.cursor, Some(food));
        assert_eq!(a.journal.has(Goal::Fish), id != 366);
        assert!(!a.journal.has(Goal::Furnace));
    }
}

#[test]
fn smelted_ingots_and_gems_count_when_the_cursor_reaches_an_inventory_slot() {
    for (id, goal) in [(265, Goal::Iron), (264, Goal::Diamonds)] {
        let mut w = World::with_generator(1, Generator::End);
        w.set(0, 116, -2, Block::Furnace);
        let mut life = Life::default();
        let mut a = Explorer {
            station: Station::Furnace(SITE),
            ..Default::default()
        };
        life.forge(SITE).output = Some(Stack::one(id));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::TakeOutput(Slot::SmeltResult),
        );
        assert_eq!(a.pack.cursor, Some(Stack::one(id)));
        assert!(!a.journal.has(goal));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Belt(1), false),
        );
        assert_eq!(a.pack.items.belt[1], Some(Stack::one(id)));
        assert!(a.journal.has(goal));
    }
}

#[test]
fn furnace_swaps_count_only_inbound_goods() {
    let mut w = World::with_generator(1, Generator::End);
    w.set(0, 116, -2, Block::Furnace);
    let mut l = Life::default();
    let mut a = Explorer {
        station: Station::Furnace(SITE),
        ..Default::default()
    };
    l.forge(SITE);
    prepare(&mut a, Goal::Rod);
    let rod = Some(Stack::one(369));
    a.pack.cursor = rod;
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::Click(Slot::SmeltInput, false),
    );
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::MoveStack(Slot::SmeltInput, Slot::Fuel),
    );
    assert_eq!(l.forge(SITE).fuel, rod);
    assert!(!a.journal.has(Goal::Rod));
    for slot in [Slot::Fuel, Slot::SmeltInput] {
        for cmd in [
            Command::Click(slot, false),
            Command::SwapBelt(slot, 0),
            Command::MoveStack(Slot::Belt(0), slot),
            Command::QuickMove(slot),
        ] {
            let mut actor = reload(&a);
            let mut life = reload(&l);
            if slot == Slot::SmeltInput {
                act(
                    &mut life,
                    &mut w,
                    &mut actor,
                    Command::MoveStack(Slot::Fuel, slot),
                );
            }
            assert!(!actor.journal.has(Goal::Rod));
            actor.pack.items.belt[0] = Some(Stack::one(263));
            act(&mut life, &mut w, &mut actor, cmd);
            assert!(actor.pack.items.belt.contains(&rod) || actor.pack.cursor == rod);
            assert_eq!(
                actor.journal.has(Goal::Rod),
                actor.pack.items.belt.contains(&rod)
            );
            act(&mut life, &mut w, &mut actor, Command::Close);
            assert!(actor.journal.has(Goal::Rod));
        }
    }
}

#[test]
fn only_committed_unpacking_counts() {
    let mut w = World::new(1);
    let mut l = Life::default();
    for cmd in [
        Command::QuickMove(Slot::CraftResult),
        Command::TakeOutput(Slot::CraftResult),
        Command::Click(Slot::CraftResult, false),
        Command::SwapBelt(Slot::CraftResult, 0),
        Command::MoveStack(Slot::CraftResult, Slot::Bag(0)),
    ] {
        let mut a = Explorer {
            station: Station::Pack,
            ..Default::default()
        };
        prepare(&mut a, Goal::Diamonds);
        let block = Some(Stack::one(57));
        let mut from_grid = a.clone();
        from_grid.pack.grid.slots[0] = Some(Stack::one(264));
        act(
            &mut l,
            &mut w,
            &mut from_grid,
            Command::QuickMove(Slot::Grid(0)),
        );
        assert_eq!(from_grid.pack.items.belt[0], Some(Stack::one(264)));
        assert!(from_grid.journal.has(Goal::Diamonds));
        a.pack.grid.slots[0] = block;
        let eight_free = Some(Stack {
            count: 56,
            ..Stack::one(264)
        });
        // All but one destination must be completely blocked for quick move.
        let stone = Some(Stack {
            count: 64,
            ..Stack::one(4)
        });
        a.pack.items.belt.fill(stone);
        a.pack.items.bag.fill(stone);
        let dest = |a: &mut Explorer, s| match cmd {
            Command::TakeOutput(_) => a.pack.cursor = s,
            Command::MoveStack(..) => a.pack.items.bag[0] = s,
            _ => a.pack.items.belt[0] = s,
        };
        dest(&mut a, eight_free);
        act(&mut l, &mut w, &mut a, cmd);
        assert_eq!(a.pack.grid.slots[0], block);
        assert!(!a.journal.has(Goal::Diamonds));
        assert!(a.journal.made.is_empty());
        dest(&mut a, None);
        act(&mut l, &mut w, &mut a, cmd);
        let on_cursor = matches!(cmd, Command::TakeOutput(_));
        assert_eq!(a.journal.has(Goal::Diamonds), !on_cursor, "{cmd:?}");
        assert_eq!(a.pack.grid.slots[0], None);
        assert_eq!(a.journal.made[&264], 9);
        let count = a
            .pack
            .cursor
            .iter()
            .chain(a.pack.items.belt.iter().chain(&a.pack.items.bag).flatten())
            .filter(|s| s.id == 264)
            .map(|s| s.count)
            .sum::<u8>();
        assert_eq!(count, 9);
        if on_cursor {
            let before = a.journal.has(Goal::Diamonds);
            let cursor = a.pack.cursor.unwrap().count;
            a = reload(&a);
            l.record_progress(&mut a, AIM.feet);
            assert!(!a.journal.has(Goal::Diamonds));
            act(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(3), false));
            assert_eq!(
                a.pack.items.belt[3],
                Some(Stack {
                    count: 9,
                    ..Stack::one(264)
                })
            );
            assert!(a.journal.has(Goal::Diamonds));
            record(
                "journal_receipt",
                "unpack/57:0",
                json!({"made":a.journal.made[&264],"cursor":cursor,"before":before,"earned":a.journal.has(Goal::Diamonds)}),
            );
        }
    }
}

#[test]
fn delayed_catalog_actions_only_touch_the_displayed_stack() {
    let mut w = World::new(1);
    let mut life = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        station: Station::Pack,
        ..Default::default()
    };
    let cursor = Stack::one(4);
    a.pack.cursor = Some(cursor);
    let expected = Stack::one(17);
    let variants = [
        ("item", Some(Stack::one(264))),
        (
            "variant",
            Some(Stack {
                meta: 2,
                ..expected
            }),
        ),
        (
            "count",
            Some(Stack {
                count: 2,
                ..expected
            }),
        ),
        ("empty", None),
    ];
    let index = crate::creative::search("1")
        .find(|(_, s, _)| s.id == 1)
        .unwrap()
        .0;
    for slot in 0..9u8 {
        let pos = usize::from(slot);
        for (kind, live) in variants {
            for (what, index) in [("return", None), ("assign", Some(index))] {
                a.pack.items.belt[pos] = live;
                let command = |expected| Command::CatalogSlot {
                    slot: Slot::Belt(slot),
                    expected,
                    index,
                };
                let original = a.pack.clone();
                act(&mut life, &mut w, &mut a, command(Some(expected)));
                assert_eq!(a.pack.items, original.items);
                assert_eq!(a.pack.cursor, Some(cursor));
                let kept = a.pack.items.belt[pos];
                act(&mut life, &mut w, &mut a, command(live));
                let result = a.pack.items.belt[pos];
                assert_eq!(
                    result,
                    index.and_then(|i| crate::creative::stack(i as usize))
                );
                assert_eq!(a.pack.cursor, Some(cursor));
                record(
                    "catalog_edit",
                    format!("{slot}/{what}/{kind}"),
                    json!({
                        "kept":kept,"result":result,"cursor":a.pack.cursor
                    }),
                );
            }
        }
    }
    // A late catalog command cannot make a stack after closing or
    // entering the survival pack, even when the expected slot is empty.
    a.pack.items.belt[0] = None;
    for (station, mode) in [
        (Station::Closed, Mode::Creative),
        (Station::Pack, Mode::Survival),
        (Station::Pack, Mode::Hardcore),
    ] {
        a.station = station;
        a.mode = mode;
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::CatalogSlot {
                slot: Slot::Belt(0),
                expected: None,
                index: Some(index),
            },
        );
        assert!(a.pack.items.belt[0].is_none());
    }
}

#[test]
fn catalog_creation_is_not_a_receipt() {
    let mut a = Explorer {
        station: Station::Pack,
        mode: Mode::Creative,
        ..Default::default()
    };
    let mut w = World::new(1);
    let mut l = Life::default();
    prepare(&mut a, Goal::Wood);
    let i = crate::creative::search("17")
        .find(|(_, s, _)| s.id == 17)
        .unwrap()
        .0;
    act(&mut l, &mut w, &mut a, Command::CreativePick(i, false));
    act(&mut l, &mut w, &mut a, Command::CreativeAssign(i, 1));
    assert_eq!(a.pack.cursor.unwrap().id, 17);
    assert_eq!(a.pack.items.belt[1].unwrap().id, 17);
    let mut paint = crate::life::Spread::CREATIVE_FILL;
    assert!(paint.visit(Slot::Belt(2), a.pack.cursor.unwrap(), None));
    assert!(paint.visit(Slot::Belt(3), a.pack.cursor.unwrap(), None));
    act(&mut l, &mut w, &mut a, Command::Spread(paint));
    assert_eq!(a.pack.items.belt[3].unwrap().id, 17);
    act(&mut l, &mut w, &mut a, Command::Close);
    assert!(!a.journal.has(Goal::Wood));
}

#[test]
fn creative_inventory_goals_check_real_slots_and_exclude_the_palette_cursor() {
    use crate::life::Spread;
    let mut w = World::new(1);
    let mut l = Life::default();
    let index = |id: u16| {
        crate::creative::search(&id.to_string())
            .find(|(_, stack, _)| stack.id == id)
            .unwrap()
            .0
    };
    let creative = || Explorer {
        mode: Mode::Creative,
        station: Station::Pack,
        ..Default::default()
    };
    for mut paint in [Spread::CREATIVE_ONE, Spread::CREATIVE_FILL] {
        let mut a = creative();
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::CreativePick(index(667), false),
        );
        let held = a.pack.cursor.unwrap();
        assert_eq!(held.id, 667);
        assert!(!a.journal.has(Goal::NetheriteHoe));
        assert!(paint.visit(Slot::Offhand, held, None));
        assert!(paint.visit(Slot::Belt(1), held, None));
        act(&mut l, &mut w, &mut a, Command::Spread(paint));
        assert_eq!(a.gear.offhand, Some(held));
        assert!(a.journal.has(Goal::NetheriteHoe));
        let xp = (a.gear.levels, a.gear.progress);
        assert_ne!(xp, (0, 0));
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::CreativeAssign(index(667), 2),
        );
        assert_eq!((a.gear.levels, a.gear.progress), xp);
    }
    let mut a = creative();
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::CreativeAssign(index(264), 4),
    );
    assert!(a.journal.has(Goal::Diamonds));
    for (slot, id) in [(0, 668), (1, 669), (2, 670)] {
        act(
            &mut l,
            &mut w,
            &mut a,
            Command::CreativeAssign(index(id), slot),
        );
    }
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::CreativePick(index(671), false),
    );
    assert!(!a.journal.has(Goal::NetheriteArmor));
    act(&mut l, &mut w, &mut a, Command::Close);
    assert!(a.journal.has(Goal::NetheriteArmor));
    assert!(a.gear.levels > 0);
}

#[test]
fn moving_a_stack_from_a_cart_earns_the_receipt() {
    let mut w = World::with_generator(11, Generator::End);
    w.set(8, 115, 8, Block::Stone);
    w.set(8, 116, 8, Block::Rail);
    let aim = Aim {
        feet: [8.5, 114.84, 5.5],
        direction: [0., 0., 1.],
        ..AIM
    };
    let mut l = Life::default();
    let mut a = Explorer::default();
    prepare(&mut a, Goal::Leather);
    let cart = l
        .fleet
        .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], [1., 0., 0.])
        .unwrap();
    for _ in 0..2 {
        assert!(l.fleet.store(cart, 334, 0, 64));
    }
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    l.act(
        &mut w,
        &mut a,
        aim,
        false,
        Some(Command::MoveStack(Slot::Chest(0), Slot::Belt(0))),
    );
    assert_eq!(
        a.pack.items.belt[0],
        Some(Stack {
            count: 2,
            ..Stack::one(334)
        })
    );
    assert!(a.journal.has(Goal::Leather));
    assert!(drops(&l).is_empty());
    record(
        "journal_receipt",
        "cart/334:0",
        json!({"belt":a.pack.items.belt[0].unwrap().count,"earned":a.journal.has(Goal::Leather),"drops":drops(&l)}),
    );
}

#[test]
fn diamond_credit_follows_the_split_payout_after_rejoining() {
    let mut w = World::with_generator(11, Generator::End);
    let mut l = Life::default();
    assert!(l.change(&mut w, SITE, Block::Furnace));
    l.forge(SITE);
    let mut a = Explorer {
        owner: 1,
        station: Station::Furnace(SITE),
        ..Default::default()
    };
    let mut b = Explorer {
        owner: 2,
        station: Station::Furnace(SITE),
        ..Default::default()
    };
    for player in [&mut a, &mut b] {
        prepare(player, Goal::Diamonds);
    }
    a.pack.cursor = Some(Stack {
        count: 3,
        ..Stack::one(56)
    });
    b.pack.cursor = Some(Stack::one(263));
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::Click(Slot::SmeltInput, false),
    );
    act(&mut l, &mut w, &mut b, Command::Click(Slot::Fuel, false));
    for _ in 0..600 {
        l.tick(&mut w, &[]);
        l.take_changes();
    }
    assert_eq!(
        l.forge(SITE).output,
        Some(Stack {
            count: 3,
            ..Stack::one(264)
        })
    );
    assert!(!a.journal.has(Goal::Diamonds));
    a.pack.cursor = Some(Stack {
        count: 63,
        ..Stack::one(264)
    });
    act(
        &mut l,
        &mut w,
        &mut a,
        Command::TakeOutput(Slot::SmeltResult),
    );
    assert_eq!(
        a.pack.cursor,
        Some(Stack {
            count: 64,
            ..Stack::one(264)
        })
    );
    for player in [&mut a, &mut b] {
        act(&mut l, &mut w, player, Command::Close);
    }
    (l, a, b) = reload(&(l, a, b));
    let saved = [a.journal.has(Goal::Diamonds), b.journal.has(Goal::Diamonds)];
    assert_eq!(saved, [true, false]);
    assert_eq!(
        l.forge(SITE).output,
        Some(Stack {
            count: 2,
            ..Stack::one(264)
        })
    );
    b.station = Station::Furnace(SITE);
    act(
        &mut l,
        &mut w,
        &mut b,
        Command::QuickMove(Slot::SmeltResult),
    );
    assert_eq!(
        b.pack.items.belt[0],
        Some(Stack {
            count: 2,
            ..Stack::one(264)
        })
    );
    assert!(l.forge(SITE).output.is_none());
    assert!(b.journal.has(Goal::Diamonds));
    let xp = [a.gear.progress, b.gear.progress];
    assert_eq!(xp, [1, 2]);
    record(
        "journal_receipt",
        "furnace/264:0",
        json!({"saved":saved,"xp":xp,"second":b.journal.has(Goal::Diamonds)}),
    );
}

#[test]
fn every_inventory_criterion_checks_the_actual_inbound_item() {
    let mut w = World::with_generator(11, Generator::End);
    let mut life = Life::default();
    w.set(0, 116, -2, Block::Chest);
    assert!(life.open_storage(&mut w, SITE));
    for (id, meta, goal) in [
        (4, 0, Goal::Stone),
        (167, 1, Goal::Stone),
        (174, 3, Goal::Stone),
        (151, 0, Goal::Wood),
        (152, 0, Goal::Wood),
        (153, 0, Goal::Wood),
        (58, 0, Goal::Bench),
        (274, 0, Goal::BetterPick),
        (265, 0, Goal::Iron),
        (257, 0, Goal::IronPick),
        (327, 0, Goal::LavaBucket),
        (49, 0, Goal::Obsidian),
        (4325, 0, Goal::WitherSkull),
        (4103, 0, Goal::AncientDebris),
        (4223, 0, Goal::CryingObsidian),
        (667, 0, Goal::NetheriteHoe),
        (4375, 0, Goal::SnifferEgg),
        (583, 0, Goal::DragonBreath),
        (122, 0, Goal::DragonEgg),
        (842, 0, Goal::Elytra),
    ]
    .into_iter()
    .chain((306..=309).map(|id| (id, 0, Goal::IronArmor)))
    .chain((310..=313).map(|id| (id, 0, Goal::DiamondArmor)))
    {
        let goods = Stack { id, meta, count: 1 };
        assert!(goods.valid(), "{goods:?}");
        let mut a = Explorer {
            station: Station::Chest(SITE),
            ..Default::default()
        };
        *life.storage_slot(SITE, 0).unwrap() = Some(goods);
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::MoveStack(Slot::Chest(0), Slot::Chest(1)),
        );
        assert!(!a.journal.has(goal));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::QuickMove(Slot::Chest(1)),
        );
        assert!(a.journal.has(goal), "{goods:?}");
        let xp = (a.gear.levels, a.gear.progress);
        a.received_item(goods);
        assert_eq!(xp, (a.gear.levels, a.gear.progress));
        assert_eq!(xp != (0, 0), goal.xp() > 0);
        let mut pickup = Explorer::default();
        pickup.received_item(Stack { count: 0, ..goods });
        assert!(!pickup.journal.has(goal));
        pickup.received_item(goods);
        assert!(pickup.journal.has(goal));
    }
    let mut a = Explorer::default();
    for (id, meta) in [(167, 0), (167, 2), (174, 0), (174, 4)] {
        a.received_item(Stack { id, meta, count: 1 });
    }
    assert!(!a.journal.has(Goal::Stone));
    for id in (680..=681).chain(693..=699).chain(730..=743) {
        let mut a = Explorer::default();
        a.received_item(Stack::one(id));
        assert_eq!(a.journal.count(Goal::SalvageSherd), 1);
        assert!(a.criterion(Goal::SalvageSherd, 0));
    }
}

#[test]
fn invalidated_storage_only_completes_sets_when_the_cursor_fits() {
    for (goal, first, middle, last) in [
        (Goal::NetheriteArmor, 668, 669, 671),
        (Goal::Froglights, 4224, 4225, 4228),
    ] {
        for full in [false, true] {
            let mut w = World::with_generator(11, Generator::End);
            let mut life = Life::default();
            w.set(0, 116, -2, Block::Chest);
            assert!(life.open_storage(&mut w, SITE));
            let mut a = Explorer {
                station: Station::Chest(SITE),
                ..Default::default()
            };
            if full {
                a.pack.items.belt.fill(Some(Stack::one(257)));
                a.pack.items.bag.fill(Some(Stack::one(257)));
            }
            a.pack.items.bag[0] = Some(Stack::one(first));
            a.gear.offhand = Some(Stack::one(middle));
            if goal == Goal::NetheriteArmor {
                a.pack.items.bag[1] = Some(Stack::one(670));
            }
            life.record_progress(&mut a, AIM.feet);
            *life.storage_slot(SITE, 0).unwrap() = Some(Stack::one(last));
            act(
                &mut life,
                &mut w,
                &mut a,
                Command::Click(Slot::Chest(0), false),
            );
            assert_eq!(a.pack.cursor, Some(Stack::one(last)));
            assert!(!a.journal.has(goal));
            life.change(&mut w, SITE, Block::Air);
            assert!(!life.validate_station(&mut w, &mut a, AIM.feet));
            assert_eq!(a.pack.cursor, None);
            assert_eq!(a.journal.has(goal), !full, "{goal:?}");
            assert_eq!(a.gear.levels > 0, !full && goal == Goal::NetheriteArmor);
        }
    }
}

#[test]
fn sets_require_simultaneous_possession_and_include_equipped_items() {
    let mut w = World::with_generator(11, Generator::End);
    let mut life = Life::default();
    w.set(0, 116, -2, Block::Chest);
    assert!(life.open_storage(&mut w, SITE));
    for (goal, first, middle, last) in [
        (Goal::NetheriteArmor, 668, 669, 671),
        (Goal::Froglights, 4224, 4225, 4228),
    ] {
        let mut a = Explorer {
            station: Station::Chest(SITE),
            ..Default::default()
        };
        if goal == Goal::NetheriteArmor {
            a.gear.armor[0] = Some(Stack::one(first));
            a.pack.items.bag[7] = Some(Stack::one(670));
        } else {
            a.pack.items.bag[0] = Some(Stack::one(first));
        }
        a.gear.offhand = Some(Stack::one(middle));
        *life.storage_slot(SITE, 0).unwrap() = Some(Stack::one(last));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Chest(0), false),
        );
        assert!(!a.journal.has(goal));
        assert_eq!(a.pack.cursor, Some(Stack::one(last)));
        a.gear.offhand = None;
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::Click(Slot::Belt(0), false),
        );
        assert!(!a.journal.has(goal));
        *life.storage_slot(SITE, 0).unwrap() = Some(Stack::one(middle));
        act(
            &mut life,
            &mut w,
            &mut a,
            Command::QuickMove(Slot::Chest(0)),
        );
        assert!(a.journal.has(goal));
        let xp = (a.gear.levels, a.gear.progress);
        assert_eq!(xp != (0, 0), goal == Goal::NetheriteArmor);
        a.received_item(Stack::one(last));
        assert_eq!(xp, (a.gear.levels, a.gear.progress));
    }
}
