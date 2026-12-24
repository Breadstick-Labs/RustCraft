//! Old saves and modern recipes share the same 16 full wool stacks.
use rustcraft_survival::{CraftGrid, Furnace, Inventory, Stack};

fn wool(meta: u64, count: u8) -> Stack {
    Stack {
        id: 35,
        meta,
        count,
    }
}

#[test]
fn one_dye_replaces_a_different_fleece_in_any_grid_order() {
    for table in [false, true] {
        for from in 0..16 {
            for to in 0..16 {
                for (source, dye) in if table {
                    [(8, 0), (0, 8)]
                } else {
                    [(1, 0), (0, 1)]
                } {
                    let mut grid = CraftGrid::default();
                    grid.slots[source] = Some(wool(from, 2));
                    grid.slots[dye] = Some(Stack {
                        id: 351,
                        meta: 15 - to,
                        count: 1,
                    });
                    let before = grid.slots;
                    let expected = (from != to).then_some(wool(to, 1));
                    assert_eq!(grid.result(table), expected, "from {from} to {to}");
                    let mut inventory = Inventory::default();
                    assert_eq!(grid.collect(table, &mut inventory), expected);
                    if expected.is_some() {
                        assert_eq!(grid.slots[source], Some(wool(from, 1)));
                        assert_eq!(grid.slots[dye], None);
                    } else {
                        assert_eq!(grid.slots, before);
                    }
                }
            }
        }
    }
}

#[test]
fn four_string_still_make_white_wool_and_invalid_dyes_do_nothing() {
    let mut grid = CraftGrid::default();
    for slot in [0, 1, 3, 4] {
        grid.slots[slot] = Some(Stack::one(287));
    }
    assert_eq!(grid.result(false), Some(wool(0, 1)));
    for (dye, color) in [(0, 16), (16, 0), (0, u64::MAX), (u64::MAX, 0)] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack {
            meta: dye,
            ..Stack::one(351)
        });
        grid.slots[1] = Some(wool(color, 1));
        assert_eq!(grid.result(false), None);
    }
}

#[test]
fn two_wool_blocks_smelt_one_item_across_a_reload() {
    for meta in 0..16 {
        let mut stove = Furnace {
            input: Some(Stack::one(4)),
            fuel: Some(wool(meta, 2)),
            ..Furnace::default()
        };
        assert_eq!(wool(meta, 1).fuel_ticks(), 100);
        for _ in 0..100 {
            stove.tick();
        }
        assert_eq!(stove.fuel, Some(wool(meta, 1)));
        assert_eq!((stove.burn_left, stove.cook_ticks), (1, 100));
        let save = serde_json::to_vec(&stove).unwrap();
        let mut stove: Furnace = serde_json::from_slice(&save).unwrap();
        for _ in 0..99 {
            stove.tick();
        }
        assert_eq!((stove.fuel, stove.output), (None, None));
        stove.tick();
        assert_eq!((stove.input, stove.output), (None, Some(Stack::one(1))));
    }
}

#[test]
fn textiles_only_burn_in_known_colors() {
    for (id, duration) in [(35, 100), (171, 67), (147, 50), (148, 100)] {
        for meta in [0, 1, 15, 16, 256, u64::MAX] {
            let stack = Stack { id, meta, count: 1 };
            assert_eq!(stack.fuel_ticks(), if meta < 16 { duration } else { 0 });
        }
    }
}
