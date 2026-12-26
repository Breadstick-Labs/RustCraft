use rustcraft_survival::{
    Furnace, Slot, Stack, item,
    life::{Aim, Command, Explorer, Life, Station},
};
use rustcraft_voxel::{Block, World};

fn rod(damage: u64) -> Stack {
    Stack {
        meta: damage,
        ..Stack::one(346)
    }
}

fn loaded(fuel: Stack) -> Furnace {
    Furnace {
        input: Some(Stack {
            count: 4,
            ..Stack::one(4)
        }),
        fuel: Some(fuel),
        ..Default::default()
    }
}

#[test]
fn every_remaining_durability_burns_for_three_hundred_ticks() {
    let def = item(346).unwrap();
    assert_eq!((def.limit, def.wear, def.fuel), (1, 64, 300));
    for damage in 0..64 {
        let s = rod(damage);
        assert!(s.valid());
        assert_eq!(s.fuel_ticks(), 300, "{s:?}");
        let mut f = loaded(s);
        for tick in 1..=300 {
            f.tick();
            assert_eq!(f.fuel, None);
            assert_eq!(
                (f.burn_left, f.cook_ticks),
                (301 - tick, tick % 200),
                "{s:?}"
            );
        }
        assert_eq!(f.output, Some(Stack::one(1)));
        f.tick();
        assert_eq!((f.burn_left, f.cook_ticks), (0, 98));
        assert_eq!(f.input.unwrap().count, 3);
    }
    assert!(!rod(64).valid());
}

#[test]
fn a_pickaxe_or_blocked_output_cannot_start_a_fire() {
    let pick = Stack::one(257);
    assert_eq!(pick.fuel_ticks(), 0);
    for (fuel, output) in [
        (pick, None),
        (rod(0), Some(Stack::one(5))),
        (
            rod(63),
            Some(Stack {
                count: 64,
                ..Stack::one(1)
            }),
        ),
    ] {
        let mut f = loaded(fuel);
        f.output = output;
        let input = f.input;
        f.tick();
        assert_eq!((f.input, f.output, f.fuel), (input, output, Some(fuel)));
        assert_eq!((f.burn_left, f.cook_ticks), (0, 0));
        if output.is_some() {
            f.output = None;
            f.tick();
            assert_eq!((f.fuel, f.burn_left, f.cook_ticks), (None, 300, 1));
        }
    }
}

#[test]
fn queued_worn_rod_finishes_three_stones_across_reload() {
    let mut f = loaded(rod(0));
    f.tick();
    assert_eq!(f.fuel, None);
    f.fuel = Some(rod(63));
    for tick in 2..=600 {
        f.tick();
        if tick == 300 || tick == 301 {
            f = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        }
        assert_eq!(f.fuel, (tick <= 300).then_some(rod(63)));
        assert_eq!(f.burn_left, 300 - (tick - 1) % 300);
        assert_eq!(f.cook_ticks, tick % 200);
        let count = (tick / 200) as u8;
        assert_eq!(
            f.output,
            (count > 0).then_some(Stack {
                count,
                ..Stack::one(1)
            })
        );
    }
    f.tick();
    assert_eq!((f.burn_left, f.cook_ticks), (0, 0));
    assert_eq!(f.input, Some(Stack::one(4)));
    assert_eq!(f.output.unwrap().count, 3);
}

#[test]
fn quick_move_routes_the_worn_rod_to_fuel() {
    let mut world = World::new(64);
    world.set(0, 110, 0, Block::Furnace);
    world.set(0, 111, 0, Block::Air);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.bag[0] = Some(rod(63));
    actor.pack.items.bag[1] = Some(Stack::one(257));
    let p = [0, 110, 0];
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((p, [0, 110, 1])),
        can_place: true,
    };
    for cmd in [
        Command::Use,
        Command::MoveStack(Slot::Bag(1), Slot::Fuel),
        Command::QuickMove(Slot::Bag(0)),
    ] {
        life.act(&mut world, &mut actor, aim, false, Some(cmd));
    }
    assert_eq!(actor.station, Station::Furnace(p));
    let f = life.furnace_at(p).unwrap();
    assert_eq!((f.input, f.fuel), (None, Some(rod(63))));
    assert_eq!(actor.pack.items.bag[0], None);
    assert_eq!(actor.pack.items.bag[1], Some(Stack::one(257)));
    assert!(actor.pack.items.belt.iter().all(Option::is_none));
}

#[test]
fn the_carrot_on_a_stick_guide_and_both_grids_accept_worn_fishing_rods() {
    use rustcraft_survival::{CraftGrid, Inventory, RECIPES, enchant};

    let output = Stack::one(643);
    let recipe = RECIPES.iter().find(|r| r.output == output).unwrap();
    let ingredient = recipe.example(0).requirement();
    assert_eq!(ingredient.stack, rod(0));

    for damage in 0..64 {
        let plain = rod(damage);
        let mut magic = plain;
        magic.enchant(enchant::roll(346, 30, damage).unwrap());
        for fishing_rod in [plain, magic] {
            assert!(fishing_rod.valid());
            assert_eq!(ingredient.available(1, [fishing_rod].into_iter()), 1);
            for (table, top, bottom) in [(false, 0, 4), (true, 5, 7)] {
                let mut grid = CraftGrid::default();
                grid.slots[top] = Some(fishing_rod);
                grid.slots[bottom] = Some(Stack::one(585));
                let mut pack = Inventory::default();
                assert_eq!(grid.collect(table, &mut pack), Some(output));
                assert_eq!(pack.belt[0], Some(output));
                assert!(grid.slots.iter().all(Option::is_none));
            }
        }
    }

    let mut grid = CraftGrid::default();
    grid.slots[4] = Some(Stack::one(585));
    for wrong in [rod(64), Stack { count: 2, ..rod(0) }, Stack::one(261)] {
        assert!(!ingredient.accepts(wrong));
        grid.slots[0] = Some(wrong);
        assert_eq!(grid.result(false), None);
    }
    grid.slots[0] = Some(rod(60));
    grid.slots[4] = Some(rod(63));
    assert_eq!(grid.result(false), Some(rod(56)));
}
