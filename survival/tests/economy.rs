use rustcraft_survival::{CraftGrid, Furnace, Inventory, RECIPES, SMELTING, Stack, item};

fn stack(id: u16, meta: u16, count: u8) -> Stack {
    Stack {
        id,
        meta: meta.into(),
        count,
    }
}

#[test]
fn launch_recipe_book_matches_player_actions() {
    assert_eq!(RECIPES.len(), 174);
    for recipe in RECIPES {
        let mut grid = CraftGrid::default();
        let width = usize::from(recipe.width);
        for (i, &(id, meta)) in recipe.inputs.iter().enumerate() {
            let pos = i
                .checked_div(width)
                .map_or(8 - i, |row| row * 3 + width - 1 - i % width);
            if id != 0 {
                grid.slots[pos] = Some(stack(id, meta.max(0) as u16, 1));
            }
        }
        let mut pack = Inventory::default();
        assert_eq!(
            grid.collect(true, &mut pack),
            Some(recipe.output),
            "{}",
            item(recipe.output.id).unwrap().name
        );
        assert_eq!(pack.belt[0], Some(recipe.output));
    }
}

#[test]
fn fuel_produces_all_fifteen_launch_conversions_after_two_hundred_ticks() {
    assert_eq!(SMELTING.len(), 15);
    for &(id, out) in SMELTING {
        let mut furnace = Furnace {
            input: Some(Stack::one(id)),
            fuel: Some(Stack::one(263)),
            ..Default::default()
        };
        for _ in 0..199 {
            furnace.tick();
        }
        assert_eq!(furnace.output, None);
        furnace.tick();
        assert_eq!(furnace.output, Some(out));
        assert_eq!(furnace.input, None);
    }
}

#[test]
fn personal_grid_and_full_inventory_do_not_consume_ingredients() {
    let mut grid = CraftGrid::default();
    for idx in [0, 3, 6] {
        grid.slots[idx] = Some(Stack::one(339));
    }
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(340)));
    let mut pack = Inventory {
        belt: [Some(stack(4, 0, 64)); 9],
        bag: [Some(stack(4, 0, 64)); 27],
    };
    assert!(grid.collect(true, &mut pack).is_none());
    assert_eq!(grid.slots[3], Some(Stack::one(339)));
}

#[test]
fn repair_uses_ten_percent_launch_bonus_and_block_crafting_consumes_one_per_slot() {
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(stack(257, 200, 1));
    grid.slots[1] = Some(stack(257, 220, 1));
    assert_eq!(grid.result(false), Some(stack(257, 145, 1)));
    grid.slots = [Some(Stack::one(265)); 9];
    assert_eq!(
        grid.collect(true, &mut Inventory::default()),
        Some(Stack::one(42))
    );
    assert_eq!(grid.slots, [None; 9]);
}

#[test]
fn output_capacity_prevents_fuel_and_input_loss() {
    let mut furnace = Furnace {
        input: Some(Stack::one(15)),
        fuel: Some(Stack::one(263)),
        output: Some(stack(265, 0, 64)),
        ..Default::default()
    };
    furnace.tick();
    assert_eq!(furnace.fuel, Some(Stack::one(263)));
    assert_eq!(furnace.input, Some(Stack::one(15)));
}

#[test]
fn stack_overflow_is_retained() {
    let mut pack = Inventory {
        belt: [Some(stack(4, 0, 64)); 9],
        bag: [Some(stack(4, 0, 64)); 27],
    };
    pack.belt[5] = Some(stack(4, 0, 63));
    assert_eq!(pack.insert(stack(4, 0, 3)), Some(stack(4, 0, 2)));
    assert_eq!(pack.belt[5], Some(stack(4, 0, 64)));
}
