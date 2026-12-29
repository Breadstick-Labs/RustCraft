//! Only an actual receipt is a collection event. In particular, opening
//! the pack after collecting a log must not award Wood retroactively.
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

#[test]
fn only_the_collector_earns_credit_and_the_parent_requires_a_new_event() {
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
        prepare(&mut a, goal);
        act(&mut l, &mut w, &mut a, Command::Click(Slot::Bag(0), false));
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
        assert_eq!(saved, [false, true]);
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
            assert!(actor.journal.has(Goal::Rod));
            assert!(actor.pack.items.belt.contains(&rod) || actor.pack.cursor == rod);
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
        a.pack.grid.slots[0] = Some(Stack::one(264));
        act(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Grid(0)));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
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
        assert!(a.journal.has(Goal::Diamonds));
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
        if matches!(cmd, Command::TakeOutput(_)) {
            record(
                "journal_receipt",
                "unpack/57:0",
                json!({"made":a.journal.made[&264],"cursor":a.pack.cursor.unwrap().count,"earned":a.journal.has(Goal::Diamonds)}),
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
    assert!(!a.journal.has(Goal::Wood));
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
