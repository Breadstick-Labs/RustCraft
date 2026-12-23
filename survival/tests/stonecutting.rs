use rustcraft_survival::{
    CraftGrid, Furnace, Slot, Stack, creative, harvest, labels,
    life::{Aim, Body, Command, Explorer, Life, Station},
    placement,
    stonecutting::{Cut, INPUT, Target, choices},
};
use rustcraft_voxel::{Block, World, machines::Instrument, shape};

const SITE: [i32; 3] = [0, 116, -2];
const HIT: Aim = Aim {
    feet: [0.5, 115., 0.5],
    direction: [0., 0., -1.],
    hit: Some((SITE, [0, 116, -1])),
    slot: 0,
    can_place: false,
};

fn pile(id: u16, meta: u64, count: u8) -> Stack {
    Stack { id, meta, count }
}

fn open() -> (World, Life, Explorer) {
    let mut w = World::new(15);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(0, 116, -2, Block::Stonecutter);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(a.station, Station::Stonecutter(SITE));
    (w, l, a)
}

fn take(input: Stack, result: Stack, target: Target) -> Command {
    Command::Cut(Cut {
        station: SITE,
        input,
        result,
        target,
    })
}

#[test]
fn bench_needs_plain_stone_and_an_ingot_and_makes_one_portable_machine() {
    let cutter = Stack::one(149);
    assert_eq!(labels::name(Some(cutter)), "Stonecutter");
    assert_eq!(creative::search("Stonecutter").count(), 1);
    assert_eq!(placement::block(cutter), Some(Block::Stonecutter));
    assert_eq!(cutter.fuel_ticks(), 0);
    assert_eq!(Furnace::result_for(cutter), None);
    for meta in [1, 2, 3, 16, u64::MAX] {
        let bad = Stack { meta, ..cutter };
        assert!(!bad.valid());
        assert_eq!(placement::block(bad), None);
    }
    for start in [0, 3] {
        let mut grid = CraftGrid::default();
        grid.slots[start + 1] = Some(Stack::one(265));
        grid.slots[start + 3..start + 6].fill(Some(Stack::one(1)));
        assert!(grid.result(false).is_none());
        assert_eq!(grid.result(true), Some(cutter));
        for i in start..start + 6 {
            let mut invalid = grid.clone();
            invalid.slots[i] = Some(Stack::one(4));
            assert!(invalid.result(true).is_none());
        }
    }
}

#[test]
fn all_four_placed_forms_have_the_same_material_drop_and_low_harmless_body() {
    for (tool, ticks) in [
        (0, 350),
        (270, 53),
        (274, 27),
        (257, 18),
        (278, 14),
        (285, 9),
    ] {
        let got = harvest(149, tool, false, true).unwrap();
        assert_eq!(got.ticks, ticks, "tool {tool}");
        assert_eq!(got.drop, (tool != 0).then_some(Stack::one(149)));
    }
    for (direction, expected) in [
        ([0., 0., 1.], Block::Stonecutter),
        ([-1., 0., 0.], Block::StonecutterEast),
        ([0., 0., -1.], Block::StonecutterSouth),
        ([1., 0., 0.], Block::StonecutterWest),
    ] {
        let (mut w, mut l, mut a) = open();
        l.close(&mut a, HIT.feet);
        l.change(&mut w, SITE, Block::Air);
        w.set(0, 115, -2, Block::Stone);
        a.pack.items.belt[0] = Some(Stack::one(149));
        let place = Aim {
            direction,
            hit: Some(([0, 115, -2], SITE)),
            can_place: true,
            ..HIT
        };
        l.act(&mut w, &mut a, place, false, Some(Command::Use));
        assert_eq!(w.get(0, 116, -2), expected);
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(expected.launch_id(), 149);
        assert_eq!(expected.variant(), 0);
        assert_eq!(Instrument::above(expected), Instrument::Drum);
        for collision in [false, true] {
            let bounds = shape::at(expected, [Block::Air; 4], collision)
                .bounds()
                .unwrap();
            assert_eq!(bounds.min, [0; 3]);
            assert_eq!(bounds.max, [16, 9, 16]);
        }
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        assert_eq!(World::from_bytes(&bytes).unwrap().get(0, 116, -2), expected);
        a.mode = rustcraft_survival::progress::Mode::Creative;
        l.act(&mut w, &mut a, HIT, false, Some(Command::PickBlock));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(149)));
    }
}

#[test]
fn every_choice_spends_exactly_one_and_preserves_result_color_and_quantity() {
    let (mut w, mut l, mut a) = open();
    let mut cuts = 0;
    let mut sources = 0;
    for &(id, meta) in creative::PALETTE {
        let input = pile(id, u64::from(meta), 3);
        let mut results = Vec::new();
        for result in choices(input) {
            assert!(result.valid());
            assert!(!results.contains(&result));
            results.push(result);
            assert_eq!(
                result.count,
                if input.id == 219 && result.id == 224 {
                    8
                } else if input.id == 219 && matches!(result.id, 220 | 225 | 227) {
                    4
                } else if matches!(
                    result.id,
                    44 | 137 | 145 | 164 | 169 | 175 | 224 | 244 | 4115..=4117 | 4126..=4128 | 4139..=4141 | 4150 | 4156 | 4219
                ) {
                    2
                } else {
                    1
                }
            );
            a.pack.items.belt[0] = Some(input);
            l.act(
                &mut w,
                &mut a,
                HIT,
                false,
                Some(Command::QuickMove(Slot::Belt(0))),
            );
            assert_eq!(a.pack.grid.slots[0], Some(input));
            assert_eq!(a.pack.items.belt[0], None);
            let made = a.journal.made.get(&result.id).copied().unwrap_or(0);
            let cmd = take(input, result, Target::Cursor);
            l.act(&mut w, &mut a, HIT, false, Some(cmd));
            assert_eq!(a.pack.cursor.take(), Some(result));
            assert_eq!(a.pack.grid.slots[0], Some(Stack { count: 2, ..input }));
            assert_eq!(a.journal.made[&result.id], made + u32::from(result.count));
            // A delayed duplicate is bound to the old quantity.
            l.act(&mut w, &mut a, HIT, false, Some(cmd));
            assert_eq!(a.pack.cursor, None);
            assert_eq!(
                a.pack.grid.slots[0].take(),
                Some(Stack { count: 2, ..input })
            );
            cuts += 1;
        }
        sources += usize::from(!results.is_empty());
        if id == 251 {
            assert_eq!(
                results,
                [pile(146, input.meta, 1), pile(145, input.meta, 2)]
            );
        }
    }
    assert_eq!((sources, cuts), (86, 382));
    assert_eq!(choices(Stack::one(1)).count(), 11);
    for bad in [
        pile(251, 16, 1),
        pile(251, 0, 0),
        pile(251, 1, 65),
        pile(1, 1, 1),
        pile(98, 2, 1),
        Stack::one(35),
        Stack::one(132),
        Stack::one(405),
    ] {
        assert!(choices(bad).next().is_none());
    }
    assert_eq!(
        choices(Stack::one(4)).collect::<Vec<_>>(),
        [Stack::one(67), pile(44, 3, 2), pile(150, 1, 1)]
    );
    assert_eq!(
        choices(Stack::one(130)).collect::<Vec<_>>(),
        [pile(137, 7, 2)]
    );
}

#[test]
fn invalid_targets_stale_material_and_incomplete_yields_do_not_consume_anything() {
    let (mut w, mut l, mut a) = open();
    let stone = pile(1, 0, 64);
    let slabs = pile(44, 0, 2);
    a.pack.grid.slots[0] = Some(stone);
    a.pack.cursor = Some(pile(44, 0, 63));
    let full = Some(pile(3, 0, 64));
    a.pack.items.belt.fill(full);
    a.pack.items.bag.fill(full);
    a.pack.items.bag[3] = Some(pile(44, 0, 63));
    let before = a.pack.items.clone();
    for cmd in [
        take(stone, slabs, Target::Cursor),
        take(stone, slabs, Target::Inventory),
        take(stone, slabs, Target::Slot(INPUT)),
        take(stone, slabs, Target::Slot(Slot::Bag(3))),
        take(stone, slabs, Target::Slot(Slot::Bag(255))),
        take(stone, slabs, Target::Slot(Slot::Belt(0))),
        take(stone, slabs, Target::Slot(Slot::Belt(9))),
        take(stone, slabs, Target::Slot(Slot::CraftResult)),
        take(stone, pile(44, 0, 64), Target::Inventory),
        take(stone, pile(145, 0, 2), Target::Inventory),
        take(pile(4, 0, 64), slabs, Target::Inventory),
        Command::Cut(Cut {
            station: [0, 116, -1],
            input: stone,
            result: slabs,
            target: Target::Cursor,
        }),
        Command::Click(Slot::Grid(1), false),
        Command::Click(Slot::Grid(4), true),
        Command::TakeOutput(Slot::CraftResult),
    ] {
        l.act(&mut w, &mut a, HIT, false, Some(cmd));
        assert_eq!(a.pack.items, before);
        assert_eq!(a.pack.cursor, Some(pile(44, 0, 63)));
        assert_eq!(a.pack.grid.slots[0], Some(stone));
        assert!(a.pack.grid.slots[1..].iter().all(Option::is_none));
        assert!(a.journal.made.is_empty());
    }
    a.pack.items.belt[4] = None;
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(take(stone, slabs, Target::Inventory)),
    );
    // 65 free slots for individual slabs. One must remain unused.
    assert_eq!(a.pack.grid.slots[0], Some(pile(1, 0, 32)));
    assert_eq!(a.pack.items.bag[3], Some(pile(44, 0, 64)));
    assert_eq!(a.pack.items.belt[4], Some(pile(44, 0, 63)));
    assert_eq!(a.journal.made[&44], 64);
    a.pack.items.belt[8] = None;
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(take(pile(1, 0, 32), slabs, Target::Slot(Slot::Belt(8)))),
    );
    assert_eq!(a.pack.items.belt[8], Some(slabs));
    assert_eq!(a.pack.grid.slots[0], Some(pile(1, 0, 31)));
}

#[test]
fn ordinary_crafting_and_spoofed_choices_cannot_consume_a_cutter_input() {
    let (mut w, mut l, mut a) = open();
    // Log is valid in a crafting grid, never in the stonecutter.
    a.pack.cursor = Some(Stack::one(17));
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(Command::Click(INPUT, false)),
    );
    assert_eq!(a.pack.grid.result(false), Some(pile(5, 0, 4)));
    for cmd in [
        Command::TakeOutput(Slot::CraftResult),
        Command::Click(Slot::CraftResult, false),
        Command::QuickMove(Slot::CraftResult),
        Command::SwapBelt(Slot::CraftResult, 0),
        Command::MoveStack(Slot::CraftResult, Slot::Bag(1)),
        take(Stack::one(17), pile(5, 0, 4), Target::Cursor),
    ] {
        l.act(&mut w, &mut a, HIT, false, Some(cmd));
        assert_eq!(a.pack.grid.slots[0], Some(Stack::one(17)));
        assert!(a.pack.cursor.is_none());
        assert!(a.journal.made.is_empty());
    }
    l.act(&mut w, &mut a, HIT, false, Some(Command::Inventory));
    assert_eq!(a.station, Station::Pack);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(17)));
    assert_eq!(a.pack.grid.result(false), None);
}

#[test]
fn input_is_private_and_a_replaced_station_cannot_complete_an_old_cut() {
    let (mut w, mut l, mut a) = open();
    let mut b = Explorer::default();
    l.act(&mut w, &mut b, HIT, false, Some(Command::Use));
    let stone = pile(1, 0, 2);
    a.pack.grid.slots[0] = Some(stone);
    b.pack.grid.slots[0] = Some(Stack::one(24));
    let cmd = take(stone, Stack::one(4), Target::Cursor);
    l.act(&mut w, &mut a, HIT, false, Some(cmd));
    assert_eq!(a.pack.cursor, Some(Stack::one(4)));
    assert_eq!(b.pack.grid.slots[0], Some(Stack::one(24)));
    l.change(&mut w, SITE, Block::Air);
    l.change(&mut w, SITE, Block::Stonecutter);
    for actor in [&mut a, &mut b] {
        let input = actor.pack.grid.slots[0].unwrap();
        let result = choices(input).next().unwrap();
        l.act(
            &mut w,
            actor,
            HIT,
            false,
            Some(take(input, result, Target::Cursor)),
        );
        assert_eq!(actor.station, Station::Closed);
        assert_eq!(actor.pack.items.belt[0], Some(input));
        assert!(actor.pack.grid.slots[0].is_none() && actor.pack.cursor.is_none());
    }
    assert_eq!(a.pack.items.belt[1], Some(Stack::one(4)));
    assert_eq!(b.pack.items.belt[1], None);
}

#[test]
fn saved_inputs_return_once_on_range_loss_overflow_and_death() {
    let (mut w, mut l, mut a) = open();
    let input = pile(98, 1, 12);
    a.pack.grid.slots[0] = Some(input);
    let mut loaded: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert_eq!(loaded.pack.grid.slots[0], Some(input));
    l.act(
        &mut w,
        &mut loaded,
        Aim {
            feet: [0., 116., 8.],
            ..HIT
        },
        false,
        Some(take(input, pile(137, 1, 2), Target::Cursor)),
    );
    assert_eq!(loaded.station, Station::Closed);
    assert_eq!(loaded.pack.items.belt[0], Some(input));
    assert_eq!(loaded.pack.items.belt[1], None);
    a.pack.items.belt.fill(Some(pile(3, 0, 64)));
    a.pack.items.bag.fill(Some(pile(3, 0, 64)));
    l.close(&mut a, HIT.feet);
    l.close(&mut a, HIT.feet);
    let count = |life: &Life| {
        life.visible(HIT.feet)
            .into_iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==input))
            .count()
    };
    assert_eq!(count(&l), 1);
    let mut other = Explorer::default();
    l.act(&mut w, &mut other, HIT, false, Some(Command::Use));
    other.pack.grid.slots[0] = Some(input);
    l.hit_player(&mut other, HIT.feet, 100, false);
    l.close(&mut other, HIT.feet);
    assert_eq!(count(&l), 2);
}

#[test]
fn a_standing_pick_passes_over_the_blade_but_a_crouched_pick_hits_the_base() {
    use rustcraft_voxel::player::Player;
    let (mut w, _, _) = open();
    let mut p = Player::new(w.seed());
    p.feet = HIT.feet;
    p.yaw = 0.;
    w.set(0, 116, -3, Block::Stone);
    for b in [
        Block::Stonecutter,
        Block::StonecutterEast,
        Block::StonecutterSouth,
        Block::StonecutterWest,
    ] {
        w.set(0, 116, -2, b);
        p.sneaking = false;
        assert_eq!(p.target(&mut w).unwrap().cell.to_array(), [0, 116, -3]);
        p.sneaking = true;
        let (hit, height) = p.target_height(&mut w).unwrap();
        assert_eq!(hit.cell.to_array(), SITE);
        assert_eq!(hit.previous.to_array(), [0, 116, -1]);
        assert_eq!(height, 0.5);
    }
}

#[test]
fn only_the_input_accepts_a_sweep_or_a_number_key_and_cutting_respects_the_ending() {
    use rustcraft_survival::{encounter::Ending, life::Spread};
    let (mut w, mut l, mut a) = open();
    let held = pile(251, 11, 10);
    a.pack.cursor = Some(held);
    let mut sweep = Spread::default();
    for i in 0..9 {
        assert!(sweep.visit(Slot::Grid(i), held, None));
    }
    l.act(&mut w, &mut a, HIT, false, Some(Command::Spread(sweep)));
    let mut input = pile(251, 11, 1);
    assert_eq!(a.pack.grid.slots[0], Some(input));
    assert_eq!(a.pack.cursor.take(), Some(pile(251, 11, 9)));
    assert!(a.pack.grid.slots[1..].iter().all(Option::is_none));
    for i in 1..9 {
        a.pack.items.belt[1] = Some(held);
        l.act(
            &mut w,
            &mut a,
            HIT,
            false,
            Some(Command::SwapBelt(Slot::Grid(i), 1)),
        );
        assert_eq!(a.pack.items.belt[1], Some(held));
    }
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(Command::SwapBelt(INPUT, 1)),
    );
    assert_eq!(a.pack.items.belt[1], Some(input));
    input = held;
    let result = pile(145, 11, 2);
    let cmd = take(input, result, Target::Slot(Slot::Bag(0)));
    a.journey.ending = Ending::Reading;
    l.act(&mut w, &mut a, HIT, false, Some(cmd));
    assert_eq!(a.pack.grid.slots[0], Some(input));
    assert!(a.pack.items.bag[0].is_none());
    a.journey.ending = Ending::Seen;
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(take(input, pile(145, 10, 2), Target::Cursor)),
    );
    assert!(a.pack.cursor.is_none());
    l.act(&mut w, &mut a, HIT, false, Some(cmd));
    assert_eq!(a.pack.grid.slots[0], Some(pile(251, 11, 9)));
    assert_eq!(a.pack.items.bag[0], Some(result));
}

#[test]
fn older_item_sets_cannot_open_a_cutter_or_reuse_a_saved_window() {
    use rustcraft_survival::ItemSet;
    for level in [ItemSet::Original, ItemSet::Emeralds] {
        let (mut w, mut l, mut a) = open();
        let stone = Stack::one(1);
        a.pack.grid.slots[0] = Some(stone);
        a.item_set = level;
        l.act(
            &mut w,
            &mut a,
            HIT,
            false,
            Some(take(stone, Stack::one(4), Target::Cursor)),
        );
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], Some(stone));
        assert!(a.pack.cursor.is_none());
        l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], Some(stone));
    }
}

#[test]
fn a_piston_replacing_a_bench_in_one_stroke_releases_each_private_input_once() {
    for (block, station) in [
        (Block::CraftingTable, Station::Table(SITE)),
        (Block::Stonecutter, Station::Stonecutter(SITE)),
    ] {
        let mut w = World::new(15);
        let mut l = Life::default();
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = false;
        for (x, part) in [
            (-3, Block::Lever),
            (-2, Block::Piston),
            (-1, block),
            (0, block),
            (2, block),
        ] {
            w.set(x, 115, -2, Block::Stone);
            w.set(x, 116, -2, part);
            l.machines
                .edit(&mut w, [x, 116, -2], [1., 0., 0.], [0, -1, 0]);
        }
        let mut users = [Explorer::default(), Explorer::default()];
        for (i, e) in users.iter_mut().enumerate() {
            l.act(&mut w, e, HIT, false, Some(Command::Use));
            assert_eq!(e.station, station);
            e.pack.grid.slots[0] = Some(pile(1, 0, 10 + i as u8));
        }
        let mut bystander = Explorer::default();
        let other = Aim {
            hit: Some(([2, 116, -2], [2, 116, -1])),
            ..HIT
        };
        l.act(&mut w, &mut bystander, other, false, Some(Command::Use));
        let clay = Stack::one(82);
        bystander.pack.grid.slots[0] = Some(clay);
        l.machines.interact(&mut w, [-3, 116, -2], 0);
        l.tick(&mut w, &[]);
        assert_eq!(w.get(-1, 116, -2), Block::PistonHeadEast);
        assert_eq!(w.get(0, 116, -2), block);
        assert_eq!(w.get(1, 116, -2), block);
        assert!(l.validate_station(&mut w, &mut bystander, other.feet));
        assert_eq!(bystander.pack.grid.slots[0], Some(clay));
        for (i, e) in users.iter_mut().enumerate() {
            assert!(
                !l.validate_station(&mut w, e, HIT.feet),
                "{block:?} window survived relocation"
            );
            assert_eq!(e.station, Station::Closed);
            l.close(e, HIT.feet);
            assert_eq!(e.pack.items.belt[0], Some(pile(1, 0, 10 + i as u8)));
            assert!(e.pack.items.belt[1].is_none());
            assert!(e.pack.grid.slots[0].is_none());
        }
    }
}

#[test]
fn a_blast_and_rebuild_between_commands_cannot_cut_or_duplicate_a_stack() {
    let (mut w, mut l, mut a) = open();
    let stack = pile(24, 0, 23);
    a.pack.grid.slots[0] = Some(stack);
    let tnt = [1, 116, -2];
    l.change(&mut w, tnt, Block::Tnt);
    assert!(l.machines.prime(&mut w, tnt, 0));
    for _ in 0..80 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(w.get(0, 116, -2), Block::Air);
    w.set(0, 116, -2, Block::Stonecutter);
    let command = take(stack, Stack::one(132), Target::Cursor);
    for _ in 0..2 {
        l.act(&mut w, &mut a, HIT, false, Some(command));
    }
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.items.belt[0], Some(stack));
    assert!(a.pack.cursor.is_none());
    assert!(a.pack.grid.slots[0].is_none());
}

#[test]
fn a_reload_invalidates_the_window_even_when_the_same_saw_is_in_reach() {
    let (mut w, mut l, mut owner) = open();
    let input = pile(1, 0, 8);
    let result = pile(44, 0, 2);
    owner.pack.grid.slots[0] = Some(input);
    owner.pack.cursor = Some(result);
    let saved = serde_json::to_vec(&owner).unwrap();
    let delayed = take(input, result, Target::Cursor);
    for replacement in [false, true] {
        if replacement {
            l.change(&mut w, SITE, Block::Air);
            l.change(&mut w, SITE, Block::Stonecutter);
        }
        let mut a: Explorer = serde_json::from_slice(&saved).unwrap();
        for _ in 0..2 {
            l.act(&mut w, &mut a, HIT, false, Some(delayed));
        }
        assert_eq!(a.station, Station::Closed);
        assert!(a.pack.cursor.is_none());
        assert!(a.pack.grid.slots.iter().all(Option::is_none));
        let mut items = a
            .pack
            .items
            .belt
            .iter()
            .chain(&a.pack.items.bag)
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        items.sort_by_key(|s| s.id);
        assert_eq!(items, [input, result]);
    }
}

#[test]
fn old_numeric_materials_still_load_and_new_saves_guard_cursor_stacks() {
    use serde_json::{from_value, json, to_value};
    let stack = pile(149, 0, 6);
    let legacy = json!({"id":149, "meta":0,"count":6});
    let tagged = json!({"id":149, "meta":{"material":0},"count":6});
    assert_eq!(from_value::<Stack>(legacy).unwrap(), stack);
    assert_eq!(to_value(stack).unwrap(), tagged);
    assert_eq!(from_value::<Stack>(tagged).unwrap(), stack);
    assert_eq!(to_value(pile(148, 15, 1)).unwrap()["meta"], 15);
    assert_eq!(
        to_value(pile(383, 100, 1)).unwrap()["meta"],
        json!({"horse_item":100})
    );
    for bad in [
        json!({"id":148,"meta":{"material":0},"count":6}),
        json!({"id":149,"meta":{"material":1},"count":6}),
        json!({"id":149,"meta":{"material":0},"count":0}),
        json!({"id":149,"meta":1,"count":6}),
        json!({"id":149,"meta":{"horse_item":0},"count":1}),
        json!({"id":149,"meta":{"material":0,"horse_item":0},"count":6}),
        json!({"id":383,"meta":{"material":100},"count":1}),
    ] {
        assert!(from_value::<Stack>(bad).is_err());
    }
}
