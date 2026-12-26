use rustcraft_survival::{CraftGrid, Furnace, Inventory, RECIPES, SMELTING, Stack, item};

fn stack(id: u16, meta: u16, count: u8) -> Stack {
    Stack {
        id,
        meta: meta.into(),
        count,
    }
}

#[test]
fn recipe_book_matches_player_actions() {
    assert_eq!(RECIPES.len(), 1306);
    for (id, count) in [
        (145, 16),
        (146, 16),
        (147, 32),
        (148, 32),
        (149, 1),
        (150, 9),
        (161, 6),
        (162, 4),
        (163, 3),
        (164, 11),
        (165, 10),
        (166, 4),
        (167, 4),
        (168, 7),
        (169, 10),
        (170, 10),
        (173, 10),
        (174, 4),
        (175, 3),
        (176, 3),
        (177, 3),
        (178, 1),
        (179, 1),
        (181, 1),
        (183, 1),
        (188, 1),
        (189, 1),
        (210, 1),
        (211, 1),
        (218, 1),
        (219, 5),
        (220, 24),
        (221, 5),
        (222, 1),
        (223, 2),
        (224, 12),
        (225, 12),
        (226, 5),
        (227, 12),
        (228, 5),
        (229, 5),
        (239, 1),
        (240, 1),
        (241, 5),
        (242, 1),
        (243, 1),
        (244, 1),
        (245, 1),
        (246, 1),
        (249, 1),
        (250, 1),
        (4096, 1),
        (4294, 1),
        (4295, 1),
        (263, 1),
        (254, 5),
        (642, 1),
        (643, 1),
        (604, 1),
        (605, 3),
        (606, 1),
        (407, 1),
        (408, 1),
        (262, 1),
        (341, 1),
        (581, 49),
        (582, 1),
        (584, 1),
        (588, 1),
        (85, 13),
        (107, 13),
        (96, 13),
        (324, 13),
        (204, 1),
        (205, 1),
        (72, 13),
        (206, 13),
        (207, 1),
        (208, 1),
        (214, 1),
        (323, 13),
        (351, 43),
        (357, 1),
        (452, 1),
        (600, 13),
        (334, 1), // Leather from rabbit hides.
        (413, 3), // Rabbit stew with each mushroom.
        (421, 3), // Name tag with each nugget.
        (700, 1), // Shield.
        (703, 1), // Wolf armor.
        (721, 2), // White dye from bone meal or lily of the valley.
    ] {
        assert_eq!(
            RECIPES.iter().filter(|r| r.output.id == id).count(),
            count,
            "recipe output {id}"
        );
    }
    for recipe in RECIPES {
        let mut grid = CraftGrid::default();
        let width = usize::from(recipe.width);
        for (i, &(id, _)) in recipe.inputs.iter().enumerate() {
            let pos = i
                .checked_div(width)
                .map_or(8 - i, |row| row * 3 + width - 1 - i % width);
            if id != 0 {
                grid.slots[pos] = Some(recipe.example(i).stack);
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
fn fuel_produces_all_conversions_after_two_hundred_ticks() {
    assert_eq!(SMELTING.len(), 79);
    for &(input, out) in SMELTING {
        let mut furnace = Furnace {
            input: Some(input.stack),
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
fn repair_uses_five_percent_bonus_and_block_crafting_consumes_one_per_slot() {
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(stack(257, 200, 1));
    grid.slots[1] = Some(stack(257, 220, 1));
    assert_eq!(grid.result(false), Some(stack(257, 158, 1)));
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

#[test]
fn each_log_makes_four_matching_planks_without_mixing_inventory_stacks() {
    let mut pack = Inventory::default();
    for meta in 0..3 {
        let mut grid = CraftGrid::default();
        grid.slots[4] = Some(stack(17, meta, 2));
        for table in [false, true] {
            assert_eq!(grid.collect(table, &mut pack), Some(stack(5, meta, 4)));
        }
        assert!(grid.slots[4].is_none());
        assert_eq!(pack.belt[usize::from(meta)], Some(stack(5, meta, 8)));

        let mut furnace = Furnace {
            input: Some(stack(17, meta, 1)),
            fuel: Some(stack(5, meta, 1)),
            ..Default::default()
        };
        for _ in 0..200 {
            furnace.tick();
        }
        assert_eq!(furnace.output, Some(stack(263, 1, 1)));
        assert!(furnace.fuel.is_none());
    }
    let saved = serde_json::to_vec(&pack).unwrap();
    assert_eq!(serde_json::from_slice::<Inventory>(&saved).unwrap(), pack);
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(stack(17, 12, 1));
    assert_eq!(grid.result(true), None);
}

#[test]
fn every_plank_layout_accepts_each_species_and_mixed_boards_with_the_right_output() {
    // Boat species use separate item IDs. Bamboo makes a raft and
    // neither nether wood has a boat. Mixed boards must stay in the grid.
    fn boat_for(species: u16) -> Option<Stack> {
        let id = match species {
            0 => 333,
            1..=9 => 631 + species,
            12 => 641,
            _ => return None,
        };
        Some(Stack::one(id))
    }
    let mut uses = 0;
    let mut hives = 0;
    for recipe in RECIPES {
        let boards = recipe.inputs.iter().filter(|&&(id, _)| id == 5).count();
        if boards == 0 {
            continue;
        }
        uses += 1;
        if recipe.output.id == 237 {
            hives += 1;
            let planks = [(5, -1); 3];
            let honeycomb = [(603, 0); 3];
            assert_eq!(recipe.output, stack(237, 0, 1));
            assert_eq!((recipe.width, recipe.height), (3, 3));
            assert_eq!(recipe.inputs, [planks, honeycomb, planks].as_flattened());
        }
        let boat = matches!(recipe.output.id, 333 | 632..=641);
        if boat {
            assert_eq!((recipe.width, recipe.height, boards), (3, 2, 5));
        }
        // Exhaust the original three-species combinations and cover every
        // added species both on its own and mixed with each other species.
        let original = (0..3u16.pow(boards as u32)).map(|n| (n, None));
        let added = (3..13).flat_map(|a| (0..13).map(move |b| (0, Some([a, b]))));
        for (mut species, pair) in original.chain(added) {
            let mut n = 0;
            let mut grid = CraftGrid::default();
            let width = usize::from(recipe.width);
            for (i, &(id, meta)) in recipe.inputs.iter().enumerate() {
                if id == 0 {
                    continue;
                }
                let slot = i.checked_div(width).map_or(i, |row| row * 3 + i % width);
                let material = if id == 5 {
                    if boat {
                        assert_eq!(boat_for(meta as u16), Some(recipe.output));
                    } else if matches!(
                        recipe.output.id,
                        138 | 141 | 85 | 107 | 96 | 323 | 324 | 72 | 206
                    ) {
                        assert_eq!(meta, recipe.output.meta as i16);
                    } else {
                        assert_eq!(meta, -1);
                    }
                    let tree = pair.map_or(species % 3, |paired| paired[n % 2]);
                    n += 1;
                    species /= 3;
                    tree
                } else {
                    meta.max(0) as u16
                };
                grid.slots[slot] = Some(stack(id, material, 1));
            }
            if boat || matches!(recipe.output.id, 85 | 107 | 96 | 323 | 324 | 72 | 206) {
                let mut materials = grid.slots.iter().flatten().filter(|s| s.id == 5);
                let first = materials.next().unwrap().meta;
                let expected = if !materials.all(|s| s.meta == first) {
                    None
                } else if boat {
                    boat_for(first as u16)
                } else {
                    Some(Stack {
                        meta: first,
                        ..recipe.output
                    })
                };
                let original = grid.slots;
                assert_eq!(grid.collect(true, &mut Inventory::default()), expected);
                assert_eq!(
                    grid.slots,
                    if expected.is_some() {
                        [None; 9]
                    } else {
                        original
                    }
                );
                continue;
            }
            let expected = if matches!(recipe.output.id, 44 | 53 | 138 | 141) {
                let stairs = matches!(recipe.output.id, 53 | 141);
                assert_eq!(boards, if stairs { 6 } else { 3 });
                let first = grid.slots[0].unwrap().meta;
                if grid.slots.iter().flatten().all(|s| s.meta == first) {
                    if stairs {
                        stack(141, first as u16, 4)
                    } else {
                        stack(138, first as u16, 6)
                    }
                } else if stairs {
                    stack(53, 0, 4)
                } else {
                    stack(44, 2, 6)
                }
            } else {
                recipe.output
            };
            assert_eq!(
                grid.collect(true, &mut Inventory::default()),
                Some(expected)
            );
            assert_eq!(grid.slots, [None; 9]);
        }
    }
    assert_eq!(hives, 1);
    // The original layouts minus Tideglass and Mill Counter, plus boats, hook, barrel, five workstations, a chiseled bookshelf and a shield.
    assert_eq!(uses, 152 - 2 + 10 + 1 + 1 + 5 + 1 + 1);
}

#[test]
fn cookies_require_beans_and_reject_the_dye_made_from_them() {
    let mut grid = CraftGrid::default();
    let beans = Stack::one(658);
    let dye = stack(351, 3, 1);
    grid.slots[4] = Some(beans);
    assert_eq!(grid.result(false), Some(dye));
    grid.slots[3] = Some(Stack::one(296));
    grid.slots[5] = Some(Stack::one(296));
    let cookies = Some(stack(357, 0, 8));
    assert_eq!(grid.result(true), cookies);
    assert_eq!(
        rustcraft_survival::life::crafter_result(&grid.slots),
        cookies
    );
    grid.slots[4] = Some(dye);
    assert_eq!(grid.result(true), None);
    assert_eq!(rustcraft_survival::life::crafter_result(&grid.slots), None);
}

#[test]
fn every_pair_of_mushrooms_makes_one_plain_stew_in_a_pocket_or_crafter() {
    for first in [39, 40, 4304] {
        for second in [39, 40, 4304] {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(Stack::one(first));
            grid.slots[3] = Some(Stack::one(281));
            grid.slots[4] = Some(Stack::one(second));
            let result = Some(Stack::one(282));
            assert_eq!(grid.result(false), result, "{first} + {second}");
            assert_eq!(
                rustcraft_survival::life::crafter_result(&grid.slots),
                result
            );
            grid.slots[0] = None;
            assert_eq!(grid.result(true), None);
        }
    }
}
