use rustcraft_survival::{
    Slot::*,
    Stack, creative,
    life::{Aim, Command, Explorer, Life, Station},
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

#[test]
fn an_empty_stack_cannot_give_or_take_an_item() {
    let empty = Some(Stack {
        count: 0,
        ..Stack::one(4)
    });
    for secondary in [false, true] {
        for (hand, slot) in [(empty, None), (None, empty), (Some(Stack::one(4)), empty)] {
            let (mut cursor, mut target) = (hand, slot);
            assert!(!rustcraft_survival::Pack::transfer(
                &mut cursor,
                &mut target,
                secondary
            ));
            assert_eq!((cursor, target), (hand, slot));
        }
    }
}

struct Session {
    world: World,
    life: Life,
    actor: Explorer,
    aim: Aim,
}
impl Session {
    fn open(station: Option<Block>) -> Self {
        let mut game = Self {
            world: World::new(64),
            life: Life::default(),
            actor: Explorer::default(),
            aim: Aim {
                feet: [0.5, 110., 2.5],
                direction: [0., 0., -1.],
                slot: 0,
                hit: Some(([0, 110, 0], [0, 110, 1])),
                can_place: true,
            },
        };
        if let Some(b) = station {
            game.world.set(0, 110, 0, b);
            game.world.set(0, 111, 0, Block::Air);
            game.run(Command::Use);
        } else {
            game.run(Command::Inventory);
        }
        game
    }
    fn run(&mut self, cmd: Command) {
        self.life
            .act(&mut self.world, &mut self.actor, self.aim, false, Some(cmd));
    }
}
#[test]
fn offhand_is_private_to_the_pack_and_survives_reload() {
    let mut g = Session::open(None);
    let shield = Some(Stack::one(700));
    g.actor.pack.items.belt[3] = shield;
    g.run(Command::SwapBelt(Offhand, 3));
    assert_eq!(g.actor.pack.items.belt[3], None);
    assert_eq!(g.actor.gear.offhand, shield);
    let mut saved = serde_json::to_value(&g.actor).unwrap();
    g.actor = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(g.actor.gear.offhand, shield);
    saved["gear"]["offhand"]["count"] = 2.into();
    assert!(serde_json::from_value::<Explorer>(saved.clone()).is_err());
    saved["gear"].as_object_mut().unwrap().remove("offhand");
    let legacy: Explorer = serde_json::from_value(saved).unwrap();
    assert_eq!(legacy.gear.offhand, None);

    g.run(Command::Click(Offhand, false));
    assert_eq!(g.actor.pack.cursor, shield);
    g.run(Command::Click(Belt(2), false));
    g.actor.pack.cursor = stack(4, 3);
    g.run(Command::Click(Offhand, true));
    assert_eq!(g.actor.gear.offhand, Some(Stack::one(4)));
    assert_eq!(g.actor.pack.cursor, stack(4, 2));
    g.run(Command::Click(Offhand, false));
    assert_eq!(g.actor.gear.offhand, stack(4, 3));
    g.run(Command::QuickMove(Offhand));
    assert_eq!(g.actor.gear.offhand, None);

    let mut chest = Session::open(Some(Block::Chest));
    chest.actor.gear.offhand = shield;
    for cmd in [
        Command::Click(Offhand, false),
        Command::SwapBelt(Offhand, 0),
        Command::MoveStack(Offhand, Chest(0)),
        Command::QuickMove(Offhand),
    ] {
        chest.run(cmd);
        assert_eq!(chest.actor.gear.offhand, shield);
        assert_eq!(chest.actor.pack.cursor, None);
        assert_eq!(chest.actor.pack.items.belt[0], None);
    }
}

#[test]
fn legacy_pack_entries_cannot_make_the_offhand_unreadable() {
    for bad in [
        Stack {
            meta: 999,
            ..Stack::one(258)
        },
        Stack {
            count: 0,
            ..Stack::one(4)
        },
        Stack {
            count: 65,
            ..Stack::one(4)
        },
    ] {
        assert!(!bad.valid());
        for original in [None, Some(Stack::one(700))] {
            let mut g = Session::open(None);
            g.actor.gear.offhand = original;
            g.actor.pack.items.belt[2] = Some(bad);
            let encoded = serde_json::to_value(&g.actor).unwrap();
            assert!(serde_json::from_value::<Explorer>(encoded).is_err());
            // Also exercise a bad in-memory stack at each action boundary.
            for cmd in [
                Command::SwapBelt(Offhand, 2),
                Command::MoveStack(Belt(2), Offhand),
                Command::MoveStack(Offhand, Belt(2)),
            ] {
                g.run(cmd);
                assert_eq!(g.actor.gear.offhand, original);
                assert_eq!(g.actor.pack.items.belt[2], Some(bad));
            }
            g.actor.pack.cursor = g.actor.pack.items.belt[2].take();
            for right in [true, false] {
                g.run(Command::Click(Offhand, right));
                assert_eq!(g.actor.gear.offhand, original);
                assert_eq!(g.actor.pack.cursor, Some(bad));
            }
            let encoded = serde_json::to_value(&g.actor).unwrap();
            assert!(serde_json::from_value::<Explorer>(encoded).is_err());
            g.actor.pack.cursor = None;
            g.actor = serde_json::from_value(serde_json::to_value(&g.actor).unwrap()).unwrap();
            assert_eq!(g.actor.gear.offhand, original);
        }
    }
}

fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

#[test]
fn guarded_clicks_split_and_deposit_once_in_both_survival_modes() {
    for mode in [Mode::Survival, Mode::Hardcore] {
        let mut g = Session::open(None);
        g.actor.mode = mode;
        g.actor.pack.items.bag[3] = stack(3, 5);
        let mut preview = g.actor.pack.clone();
        let split = preview.guarded_click(Bag(3), true).unwrap();
        assert!(preview.apply_guarded_click(split));
        assert!(!preview.apply_guarded_click(split));
        let deposit = preview.guarded_click(Belt(4), true).unwrap();
        assert!(preview.apply_guarded_click(deposit));
        assert!(!preview.apply_guarded_click(deposit));

        for cmd in [split, split, deposit, deposit] {
            g.run(cmd);
        }
        let pack = &g.actor.pack;
        assert_eq!(pack.items.bag[3], stack(3, 2));
        assert_eq!(pack.items.belt[4], stack(3, 1));
        assert_eq!(pack.cursor, stack(3, 2));
        assert_eq!(pack.items.bag, preview.items.bag);
        assert_eq!(pack.items.belt, preview.items.belt);
        assert_eq!(pack.cursor, preview.cursor);
    }
}

#[test]
fn guarded_clicks_reject_changed_stacks_and_non_personal_slots() {
    let mut g = Session::open(None);
    g.actor.pack.items.bag[3] = stack(3, 5);
    let click = g.actor.pack.guarded_click(Bag(3), false).unwrap();
    for (target, cursor) in [(stack(3, 4), None), (stack(3, 5), stack(1, 1))] {
        g.actor.pack.items.bag[3] = target;
        g.actor.pack.cursor = cursor;
        assert!(!g.actor.pack.apply_guarded_click(click));
        g.run(click);
        assert_eq!(g.actor.pack.items.bag[3], target);
        assert_eq!(g.actor.pack.cursor, cursor);
    }

    for slot in [
        Belt(9),
        Bag(27),
        Grid(0),
        CraftResult,
        Chest(0),
        Armor(0),
        Offhand,
    ] {
        assert!(g.actor.pack.guarded_click(slot, false).is_none());
    }
    let forged = Command::PackClick {
        slot: Grid(0),
        right: false,
        expected: None,
        cursor: g.actor.pack.cursor,
    };
    assert!(!g.actor.pack.apply_guarded_click(forged));
    g.run(forged);
    assert_eq!(g.actor.pack.grid.slots[0], None);
    assert_eq!(g.actor.pack.cursor, stack(1, 1));
}

#[test]
fn a_guarded_personal_click_cannot_follow_the_player_into_another_window() {
    let mut g = Session::open(None);
    g.actor.pack.items.belt[2] = stack(3, 2);
    let click = g.actor.pack.guarded_click(Belt(2), false).unwrap();
    g.run(Command::Close);
    g.run(click);
    assert_eq!(g.actor.station, Station::Closed);
    assert_eq!(g.actor.pack.items.belt[2], stack(3, 2));
    assert_eq!(g.actor.pack.cursor, None);

    let mut shared = Session::open(Some(Block::Chest));
    shared.actor.pack.items.belt[2] = stack(3, 2);
    shared.run(click);
    assert_eq!(shared.actor.station, Station::Chest([0, 110, 0]));
    assert_eq!(shared.actor.pack.items.belt[2], stack(3, 2));
    assert_eq!(shared.actor.pack.cursor, None);

    let mut creative = Session::open(None);
    creative.actor.mode = Mode::Creative;
    creative.actor.pack.items.belt[2] = stack(3, 2);
    creative.run(click);
    assert_eq!(creative.actor.pack.items.belt[2], stack(3, 2));
    assert_eq!(creative.actor.pack.cursor, None);
}

#[test]
fn full_pack_conserves_every_stack_across_chest_swaps_close_and_reload() {
    use rustcraft_survival::life::Body;
    let mut g = Session::open(Some(Block::Chest));
    let inventory = &mut g.actor.pack.items;
    inventory.belt.fill(stack(4, 64));
    inventory.bag.fill(stack(4, 64));
    inventory.belt[0] = stack(5, 27);
    inventory.bag[0] = stack(5, 62);
    let totals = |g: &Session| {
        let pack = &g.actor.pack;
        let mut counts = std::collections::BTreeMap::new();
        let mut add = |s: Stack| {
            assert!(s.valid());
            *counts.entry((s.id, s.meta)).or_insert(0u32) += u32::from(s.count);
        };
        for s in pack
            .items
            .belt
            .iter()
            .chain(&pack.items.bag)
            .chain(&pack.grid.slots)
            .chain(&g.actor.gear.armor)
            .chain([&pack.cursor])
            .chain(&g.life.chest_view([0, 110, 0]).unwrap())
            .flatten()
        {
            add(*s);
        }
        for entity in g.life.visible(g.aim.feet) {
            if let Body::Drop(s) = entity.body {
                add(s)
            }
        }
        counts
    };
    let before = totals(&g);
    for (cmd, cursor) in [
        (Command::Click(Belt(0), true), stack(5, 14)),
        (Command::Click(Chest(12), true), stack(5, 13)),
        (Command::Click(Bag(0), false), stack(5, 11)),
        (Command::Click(Bag(1), false), stack(4, 64)),
        (Command::Close, None),
    ] {
        g.run(cmd);
        assert_eq!(g.actor.pack.cursor, cursor);
        assert_eq!(totals(&g), before);
    }
    let mut terrain = Vec::new();
    g.world.snapshot().write_to(&mut terrain).unwrap();
    g.world = World::from_bytes(&terrain).unwrap();
    (g.actor, g.life) =
        serde_json::from_slice(&serde_json::to_vec(&(&g.actor, &g.life)).unwrap()).unwrap();
    assert_eq!(totals(&g), before);
    assert_eq!(g.life.chest_view([0, 110, 0]).unwrap()[12], stack(5, 1));
    assert!(
        g.life
            .visible(g.aim.feet)
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if Some(s) == stack(4,64)))
    );
    g.run(Command::Inventory);
    g.run(Command::Click(Bag(1), false));
    g.run(Command::Click(Armor(1), false));
    assert_eq!(g.actor.gear.armor[1], None);
    assert_eq!(g.actor.pack.cursor, stack(5, 11));
    assert_eq!(totals(&g), before);
}

#[test]
fn drag_merge_swaps_and_quick_move_respect_limits_metadata_and_armor() {
    let mut g = Session::open(None);
    g.actor.pack.items.bag[0] = stack(35, 27);
    g.actor.pack.items.belt[2] = stack(35, 60);
    g.actor.pack.items.belt[3] = Some(Stack {
        meta: 14,
        ..Stack::one(35)
    });
    g.run(Command::MoveStack(Bag(0), Belt(2)));
    assert_eq!(g.actor.pack.items.belt[2], stack(35, 64));
    assert_eq!(g.actor.pack.items.bag[0], stack(35, 23));
    g.run(Command::SwapBelt(Bag(0), 3));
    assert_eq!(g.actor.pack.items.bag[0].unwrap().meta, 14);
    assert_eq!(g.actor.pack.items.belt[3], stack(35, 23));
    g.run(Command::QuickMove(Belt(3)));
    assert_eq!(g.actor.pack.items.bag[0].unwrap().meta, 14);
    assert_eq!(g.actor.pack.items.bag[1], stack(35, 23));
    g.actor.pack.items.bag[8] = stack(306, 1);
    g.run(Command::QuickMove(Bag(8)));
    assert_eq!(g.actor.gear.armor[0], stack(306, 1));
    let before = g.actor.pack.items.clone();
    for cmd in [
        Command::MoveStack(Bag(1), Armor(0)),
        Command::SwapBelt(Armor(0), 2),
        Command::MoveStack(Belt(2), Grid(2)),
        Command::MoveStack(Belt(2), Belt(2)),
        Command::SwapBelt(Bag(0), u8::MAX),
        Command::QuickMove(Bag(27)),
        Command::MoveStack(Bag(1), Chest(0)),
        Command::CreativeAssign(0, 0),
        Command::CreativePick(0, false),
    ] {
        g.run(cmd);
    }
    assert_eq!(g.actor.pack.items, before);
    assert_eq!(g.actor.pack.cursor, None);
    assert_eq!(g.actor.gear.armor[0], stack(306, 1));
}

#[test]
fn shift_click_merges_across_a_double_chest_and_rechecks_the_real_station() {
    let mut g = Session::open(Some(Block::Chest));
    g.world.set(1, 110, 0, Block::Chest);
    g.world.set(1, 111, 0, Block::Air);
    g.run(Command::Close);
    g.run(Command::Use);
    g.actor.pack.items.belt[0] = stack(1, 17);
    g.actor.pack.items.bag[8] = stack(1, 55);
    g.run(Command::MoveStack(Bag(8), Chest(53)));
    g.run(Command::QuickMove(Belt(0)));
    let chest = g.life.chest_view([0, 110, 0]).unwrap();
    assert_eq!(chest[53], stack(1, 64));
    assert_eq!(chest[0], stack(1, 8));
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.actor.pack.items.belt.fill(stack(4, 64));
    g.actor.pack.items.bag.fill(stack(4, 64));
    g.actor.pack.items.bag[4] = stack(1, 63);
    g.run(Command::QuickMove(Chest(0)));
    assert_eq!(g.actor.pack.items.bag[4], stack(1, 64));
    assert_eq!(g.life.chest_view([0, 110, 0]).unwrap()[0], stack(1, 7));
    g.run(Command::QuickMove(Chest(0)));
    assert_eq!(g.life.chest_view([0, 110, 0]).unwrap()[0], stack(1, 7));
    g.aim.feet = [0., 110., 20.];
    g.run(Command::SwapBelt(Chest(0), 0));
    assert!(matches!(g.actor.station, Station::Closed));
    assert_eq!(g.life.chest_view([0, 110, 0]).unwrap()[0], stack(1, 7));
}

#[test]
fn crafting_can_pick_up_one_recipe_or_bulk_craft_without_losing_remainders() {
    let mut g = Session::open(None);
    g.actor.pack.grid.slots[0] = stack(17, 5);
    g.actor.pack.cursor = stack(5, 61);
    g.run(Command::TakeOutput(CraftResult));
    assert_eq!(g.actor.pack.grid.slots[0], stack(17, 5));
    assert_eq!(g.actor.pack.cursor, stack(5, 61));
    g.run(Command::Click(Belt(1), false));
    g.run(Command::TakeOutput(CraftResult));
    assert_eq!(g.actor.pack.cursor, stack(5, 4));
    assert_eq!(g.actor.pack.grid.slots[0], stack(17, 4));
    g.run(Command::QuickMove(CraftResult));
    assert_eq!(g.actor.pack.items.belt[1], stack(5, 64));
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 13));
    assert_eq!(g.actor.pack.grid.slots[0], None);
    g.run(Command::Close);
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 17));
}

#[test]
fn furnace_routes_fuel_and_ore_and_protects_the_output() {
    let mut g = Session::open(Some(Block::Furnace));
    g.actor.pack.items.bag[0] = stack(15, 1);
    g.actor.pack.items.belt[1] = stack(263, 2);
    g.run(Command::QuickMove(Bag(0)));
    g.run(Command::QuickMove(Belt(1)));
    let f = g.life.furnace_at([0, 110, 0]).unwrap();
    assert_eq!(f.input, stack(15, 1));
    assert_eq!(f.fuel, stack(263, 2));
    for _ in 0..201 {
        g.life.tick(&mut g.world, &[g.aim.feet]);
    }
    g.actor.pack.cursor = stack(4, 1);
    g.run(Command::TakeOutput(SmeltResult));
    assert_eq!(g.actor.pack.cursor, stack(4, 1));
    g.run(Command::Click(Bag(7), false));
    g.run(Command::TakeOutput(SmeltResult));
    assert_eq!(g.actor.pack.cursor, stack(265, 1));
    assert_eq!(g.life.furnace_at([0, 110, 0]).unwrap().output, None);
}

#[test]
fn output_drags_and_number_keys_only_consume_what_the_destination_accepts() {
    let mut g = Session::open(None);
    g.actor.pack.grid.slots[0] = stack(17, 2);
    g.actor.pack.items.belt[0] = stack(5, 61);
    g.actor.pack.items.belt[1] = stack(4, 12);
    for cmd in [
        Command::SwapBelt(CraftResult, 0),
        Command::SwapBelt(CraftResult, 1),
        Command::SwapBelt(CraftResult, 255),
        Command::MoveStack(CraftResult, Grid(1)),
    ] {
        g.run(cmd);
    }
    assert_eq!(g.actor.pack.grid.slots[0], stack(17, 2));
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 61));
    assert_eq!(g.actor.pack.items.belt[1], stack(4, 12));
    g.run(Command::SwapBelt(CraftResult, 2));
    g.run(Command::MoveStack(CraftResult, Bag(5)));
    assert_eq!(g.actor.pack.items.belt[2], stack(5, 4));
    assert_eq!(g.actor.pack.items.bag[5], stack(5, 4));
    assert_eq!(g.actor.pack.grid.slots[0], None);
    assert_eq!(g.actor.pack.cursor, None);
    let mut f = Session::open(Some(Block::Furnace));
    f.actor.pack.items.bag[3] = stack(15, 2);
    f.actor.pack.items.belt[1] = stack(263, 1);
    f.actor.pack.items.belt[3] = stack(265, 63);
    f.actor.pack.items.belt[4] = stack(4, 3);
    f.run(Command::QuickMove(Bag(3)));
    f.run(Command::QuickMove(Belt(1)));
    for _ in 0..401 {
        f.life.tick(&mut f.world, &[f.aim.feet]);
    }
    f.run(Command::SwapBelt(SmeltResult, 4));
    assert_eq!(f.actor.pack.items.belt[4], stack(4, 3));
    f.run(Command::MoveStack(SmeltResult, Belt(3)));
    assert_eq!(f.actor.pack.items.belt[3], stack(265, 64));
    assert_eq!(
        f.life.furnace_at([0, 110, 0]).unwrap().output,
        stack(265, 1)
    );
    f.run(Command::SwapBelt(SmeltResult, 8));
    assert_eq!(f.actor.pack.items.belt[8], stack(265, 1));
    assert_eq!(f.life.furnace_at([0, 110, 0]).unwrap().output, None);
}

#[test]
fn creative_cursor_and_direct_assignment_have_independent_destinations() {
    let mut g = Session::open(None);
    g.actor.mode = Mode::Creative;
    let wool = creative::search("red wool").next().unwrap().0;
    g.run(Command::CreativePick(wool, false));
    g.run(Command::CreativePick(wool, false));
    assert_eq!(g.actor.pack.cursor.unwrap().count, 2);
    g.run(Command::CreativePick(wool, true));
    g.run(Command::Click(Belt(2), false));
    assert_eq!(g.actor.pack.items.belt[2].unwrap().count, 1);
    assert_eq!(g.actor.pack.items.belt[2].unwrap().meta, 14);
    g.run(Command::CreativeAssign(wool, 8));
    assert_eq!(g.actor.pack.items.belt[8], creative::stack(wool as usize));
    g.run(Command::CreativeAssign(u16::MAX, 8));
    g.run(Command::CreativeAssign(wool, u8::MAX));
    assert_eq!(g.actor.pack.items.belt[8], creative::stack(wool as usize));
    g.run(Command::QuickMove(Belt(8)));
    assert_eq!(g.actor.pack.items.belt[8], None);
    assert!(g.actor.pack.items.bag.iter().all(Option::is_none));
    g.run(Command::Close);
    g.run(Command::CreativeAssign(wool, 0));
    assert_eq!(g.actor.pack.items.belt[0], None);
}

#[test]
fn a_sweep_rechecks_the_live_cursor_slots_and_station_once() {
    use rustcraft_survival::life::Spread;
    let mut g = Session::open(None);
    let held = stack(5, 8).unwrap();
    g.actor.pack.cursor = Some(held);
    let mut sweep = Spread::default();
    for slot in [Belt(8), Bag(0), Bag(26), Grid(4), Grid(8), Chest(53)] {
        assert!(sweep.visit(slot, held, None));
        assert!(!sweep.visit(slot, held, None));
    }
    for slot in [
        CraftResult,
        SmeltResult,
        Armor(0),
        Belt(9),
        Bag(27),
        Grid(9),
    ] {
        assert!(!sweep.visit(slot, held, None));
    }
    assert!(!sweep.visit(Belt(1), held, stack(4, 2)));
    assert!(!sweep.visit(Belt(1), held, stack(5, 64)));
    g.actor.pack.items.bag[0] = stack(4, 2);
    g.actor.pack.items.bag[26] = stack(5, 64);
    g.actor.pack.items.belt[8] = stack(5, 63);
    g.run(Command::Spread(sweep));
    assert_eq!(g.actor.pack.cursor, stack(5, 6));
    assert_eq!(g.actor.pack.grid.slots[4], stack(5, 1));
    assert_eq!(g.actor.pack.grid.slots[8], None);
    assert_eq!(g.actor.pack.items.bag[0], stack(4, 2));
    assert_eq!(g.actor.pack.items.bag[26], stack(5, 64));
    assert_eq!(g.actor.pack.items.belt[8], stack(5, 64));

    let mut g = Session::open(Some(Block::CraftingTable));
    let mut sweep = Spread::default();
    for i in [8, 4, 0] {
        assert_eq!(sweep.visit(Grid(i), stack(5, 2).unwrap(), None), i != 0);
    }
    g.actor.pack.cursor = stack(5, 2);
    g.run(Command::Spread(sweep));
    assert_eq!(g.actor.pack.cursor, None);
    assert_eq!(g.actor.pack.grid.slots[4], stack(5, 1));
    assert_eq!(g.actor.pack.grid.slots[8], stack(5, 1));
    g.run(Command::Spread(sweep));
    assert_eq!(g.actor.pack.cursor, None);
    g.run(Command::Close);
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 2));
}

#[test]
fn place_one_never_exchanges_an_unlike_stack_but_primary_still_swaps() {
    let dirt = Stack::one(3);
    let diamonds = stack(264, 64).unwrap();
    let dyed = Stack {
        meta: 14,
        count: 32,
        ..Stack::one(35)
    };
    for (station, slot, old, new) in [
        (None, Belt(2), dirt, diamonds),
        (None, Bag(0), Stack::one(35), dyed),
        (None, Grid(4), dirt, diamonds),
        (None, Armor(0), Stack::one(298), Stack::one(310)),
        (Some(Block::CraftingTable), Grid(8), dirt, diamonds),
        (Some(Block::Chest), Chest(4), dirt, diamonds),
        (
            Some(Block::Furnace),
            SmeltInput,
            Stack::one(15),
            Stack::one(14),
        ),
        (Some(Block::Furnace), Fuel, Stack::one(263), Stack::one(5)),
        (
            Some(Block::BrewingStand),
            Brew(0),
            Stack::one(373),
            Stack {
                meta: 16,
                ..Stack::one(373)
            },
        ),
        (
            Some(Block::BrewingStand),
            Brew(3),
            Stack::one(353),
            Stack::one(372),
        ),
    ] {
        let mut g = Session::open(station);
        g.actor.pack.cursor = Some(old);
        g.run(Command::Click(slot, false));
        assert_eq!(g.actor.pack.cursor, None, "{slot:?}");
        g.actor.pack.cursor = Some(new);
        g.run(Command::Click(slot, true));
        assert_eq!(g.actor.pack.cursor, Some(new), "{slot:?}");
        g.run(Command::Click(slot, false));
        assert_eq!(g.actor.pack.cursor, Some(old), "{slot:?}");
        g.run(Command::Click(Bag(20), false));
        g.run(Command::Click(slot, false));
        assert_eq!(g.actor.pack.cursor, Some(new), "{slot:?}");
    }
}

#[test]
fn secondary_splits_rounding_up_and_places_at_most_one() {
    let mut g = Session::open(None);
    g.actor.pack.items.belt[0] = stack(5, 9);
    g.actor.pack.items.bag[1] = stack(5, 63);
    g.run(Command::Click(Belt(0), true));
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 4));
    for (slot, left) in [(Bag(0), 4), (Bag(1), 3), (Bag(1), 3), (Belt(0), 2)] {
        g.run(Command::Click(slot, true));
        assert_eq!(g.actor.pack.cursor, stack(5, left));
    }
    assert_eq!(g.actor.pack.items.bag[0], stack(5, 1));
    assert_eq!(g.actor.pack.items.bag[1], stack(5, 64));
    assert_eq!(g.actor.pack.items.belt[0], stack(5, 5));
}

#[test]
fn creative_sweeps_keep_the_template_and_respect_stack_limits_and_variants() {
    use rustcraft_survival::life::Spread;
    for (mut targets, count, portion) in [
        (Spread::CREATIVE_EVEN, 1, 1),
        (Spread::CREATIVE_EVEN, 13, 4),
        (Spread::CREATIVE_EVEN, 64, 21),
        (Spread::CREATIVE_ONE, 64, 1),
        (Spread::CREATIVE_FILL, 1, 64),
    ] {
        let mut game = Session::open(Some(Block::CraftingTable));
        game.actor.mode = Mode::Creative;
        let wool = |count| Stack {
            id: 35,
            meta: 14,
            count,
        };
        let held = wool(count);
        game.actor.pack.cursor = Some(held);
        game.actor.pack.items.bag[0] = Some(wool(63));
        game.actor.pack.items.bag[1] = Some(wool(64));
        game.actor.pack.items.bag[2] = Some(Stack::one(35));
        for (slot, value) in [(Grid(0), None), (Belt(2), None), (Bag(0), Some(wool(63)))] {
            assert!(targets.visit(slot, held, value));
            assert!(!targets.visit(slot, held, value));
        }
        for (slot, value) in [
            (Bag(1), Some(wool(64))),
            (Bag(2), Some(Stack::one(35))),
            (Grid(1), stack(1, 1)),
            (CraftResult, None),
            (SmeltResult, None),
            (Armor(0), None),
            (Fuel, Some(Stack::one(35))),
            (Brew(1), None),
        ] {
            assert!(!targets.visit(slot, held, value));
        }
        assert_eq!(targets.count(), 3);
        let preview = targets.placement(Grid(0), held, None);
        game.run(Command::Spread(targets));
        let pack = &game.actor.pack;
        assert_eq!(pack.cursor, Some(held));
        assert_eq!(pack.grid.slots[0], Some(wool(portion)));
        assert_eq!(pack.items.belt[2], preview);
        assert_eq!(pack.items.bag[0], Some(wool(64)));
        assert_eq!(pack.items.bag[1], Some(wool(64)));
        assert_eq!(pack.items.bag[2], Some(Stack::one(35)));
    }
}

#[test]
fn creative_fuel_sweeps_accept_dyed_wool_only_at_the_furnace() {
    use rustcraft_survival::life::Spread;
    let red = Stack {
        meta: 14,
        ..Stack::one(35)
    };
    let mut targets = Spread::CREATIVE_FILL;
    assert!(!targets.visit(Fuel, Stack::one(1), None));
    assert!(targets.visit(Fuel, red, None));
    let expected = Some(Stack { count: 64, ..red });
    assert_eq!(targets.placement(Fuel, red, None), expected);
    let mut game = Session::open(Some(Block::Furnace));
    game.actor.mode = Mode::Creative;
    game.actor.pack.cursor = Some(red);
    game.run(Command::Spread(targets));
    assert_eq!(game.life.furnace_at([0, 110, 0]).unwrap().fuel, expected);
    assert_eq!(game.actor.pack.cursor, Some(red));

    // Replaying the preview at another station cannot target a hidden furnace.
    let mut table = Session::open(Some(Block::CraftingTable));
    table.actor.mode = Mode::Creative;
    table.actor.pack.cursor = Some(red);
    table.run(Command::Spread(targets));
    assert!(table.life.furnace_at([0, 110, 0]).is_none());
    assert_eq!(table.actor.pack.cursor, Some(red));
}

#[test]
fn creative_sweeps_recheck_the_station_and_live_destinations() {
    use rustcraft_survival::life::Spread;
    for (id, limit) in [(1, 64), (332, 16), (278, 1)] {
        let mut game = Session::open(Some(Block::Chest));
        game.actor.mode = Mode::Creative;
        let held = Stack::one(id);
        game.actor.pack.cursor = Some(held);
        let mut targets = Spread::CREATIVE_FILL;
        for slot in [Chest(0), Chest(1), Bag(0), Belt(0)] {
            assert!(targets.visit(slot, held, None));
        }
        // The bag cell changed since the client rendered the preview.
        game.actor.pack.items.bag[0] = stack(35, 8);
        game.run(Command::Spread(targets));
        assert_eq!(game.actor.pack.cursor, Some(held));
        assert_eq!(game.actor.pack.items.bag[0], stack(35, 8));
        assert_eq!(game.actor.pack.items.belt[0], stack(id, limit));
        let chest = game.life.chest_view([0, 110, 0]).unwrap();
        assert_eq!(chest[..2], [stack(id, limit); 2]);
        game.run(Command::Close);
        game.actor.pack.items.belt[0] = None;
        game.run(Command::Inventory);
        game.actor.pack.cursor = Some(held);
        // A delayed mixed target set cannot touch the hidden bag from the palette.
        game.run(Command::Spread(targets));
        assert_eq!(game.actor.pack.items.belt[0], None);
        assert_eq!(game.actor.pack.cursor, Some(held));
    }
}

#[test]
fn brewing_powder_only_falls_back_to_reagent_when_no_fuel_fits() {
    let mut game = Session::open(Some(Block::BrewingStand));
    for (amount, fuel, ingredient, left) in [
        (63, 63, None, None),
        (4, 64, None, stack(377, 3)),
        (3, 64, stack(377, 3), None),
    ] {
        game.actor.pack.items.belt[1] = stack(377, amount);
        game.run(Command::QuickMove(Belt(1)));
        let stand = &game.life.brewing[0].1;
        assert_eq!(stand.fuel.powder, stack(377, fuel));
        assert_eq!(stand.ingredient, ingredient);
        assert_eq!(game.actor.pack.items.belt[1], left);
    }
}

#[test]
fn station_item_filters_agree_for_click_drag_hotbar_swap_and_spread() {
    use rustcraft_survival::life::Spread;
    for (block, slot, good, bad) in [
        (Block::BrewingStand, Brew(0), 373, 377),
        (Block::BrewingStand, Brew(1), 374, 372),
        (Block::BrewingStand, Brew(2), 373, 263),
        (Block::BrewingStand, Brew(3), 372, 373),
        (Block::BrewingStand, Brew(4), 377, 263),
        (Block::Furnace, Fuel, 325, 15),
        (Block::Smoker, Fuel, 263, 365),
        (Block::BlastFurnace, Fuel, 263, 265),
        (Block::Grindstone, Grid(0), 276, 4),
        (Block::Grindstone, Grid(1), 278, 5),
        (Block::Anvil, Grid(0), 421, 4),
        (Block::SmithingTable, Grid(0), 662, 276),
        (Block::SmithingTable, Grid(1), 276, 644),
        (Block::SmithingTable, Grid(2), 644, 276),
        (Block::CartographyTable, Grid(1), 339, 4),
        (Block::Loom, Grid(0), 4257, 351),
        (Block::Loom, Grid(1), 351, 4257),
        (Block::Beacon, Grid(0), 265, 331),
    ] {
        let mut g = Session::open(Some(block));
        let item = Stack::one(good);
        let wrong = Stack::one(bad);
        assert_ne!(g.actor.station, Station::Closed, "{block:?}");
        assert!(g.actor.accepts_slot_item(slot, item), "{block:?} {slot:?}");
        assert!(
            !g.actor.accepts_slot_item(slot, wrong),
            "{block:?} {slot:?}"
        );
        g.actor.pack.cursor = Some(wrong);
        for right in [false, true] {
            g.run(Command::Click(slot, right));
            assert_eq!(g.actor.pack.cursor, Some(wrong), "{block:?} {slot:?}");
        }
        let mut sweep = Spread::default();
        sweep.visit(slot, wrong, None);
        g.run(Command::Spread(sweep));
        assert_eq!(g.actor.pack.cursor.take(), Some(wrong));
        g.actor.pack.items.belt[2] = Some(wrong);
        for cmd in [
            Command::MoveStack(Belt(2), slot),
            Command::SwapBelt(slot, 2),
        ] {
            g.run(cmd);
            assert_eq!(g.actor.pack.items.belt[2], Some(wrong));
        }
        g.actor.pack.cursor = Some(item);
        g.run(Command::Click(slot, false));
        assert_eq!(g.actor.pack.cursor, None, "{block:?} {slot:?}");
        g.run(Command::SwapBelt(slot, 2));
        assert_eq!(g.actor.pack.items.belt[2], Some(wrong));
        g.run(Command::MoveStack(slot, Bag(26)));
        assert_eq!(g.actor.pack.items.bag[26], Some(item), "{block:?} {slot:?}");
    }
}

#[test]
fn crafting_previews_and_hidden_cells_never_receive_real_stacks() {
    for (block, slot) in [
        (None, Grid(2)),
        (None, Grid(5)),
        (None, Grid(8)),
        (Some(Block::CraftingTable), Grid(9)),
        (Some(Block::Hopper), Chest(5)),
        (Some(Block::Chest), Chest(27)),
        (Some(Block::Dropper), Chest(9)),
        (Some(Block::Crafter), Chest(9)),
        (Some(Block::Furnace), SmeltResult),
        (Some(Block::BrewingStand), Brew(5)),
        (Some(Block::SmithingTable), Grid(3)),
        (Some(Block::Anvil), Grid(2)),
        (Some(Block::Grindstone), Grid(2)),
        (Some(Block::Stonecutter), Grid(1)),
        (Some(Block::Loom), Grid(2)),
        (Some(Block::CartographyTable), Grid(2)),
        (Some(Block::Beacon), Grid(1)),
        (Some(Block::EnchantingTable), Grid(0)),
    ] {
        let mut g = Session::open(block);
        let item = stack(265, 2);
        g.actor.pack.items.belt[2] = item;
        for to in [slot, CraftResult] {
            g.run(Command::MoveStack(Belt(2), to));
            g.run(Command::SwapBelt(to, 2));
            assert_eq!(g.actor.pack.items.belt[2], item, "{block:?} {to:?}");
            g.actor.pack.cursor = item;
            g.run(Command::Click(to, false));
            assert_eq!(g.actor.pack.cursor.take(), item, "{block:?} {to:?}");
            assert_ne!(g.actor.station, Station::Closed, "{block:?} {to:?}");
        }
    }
}
