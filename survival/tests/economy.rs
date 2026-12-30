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
    assert_eq!(RECIPES.len(), 1413);
    for (id, count) in [
        (78, 1), // Layered snow.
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
        (533, 1),
        (534, 3),
        (535, 1),
        (536, 1),
        (537, 1),
        (538, 1),
        (600, 13),
        (334, 1),  // Leather from rabbit hides.
        (385, 1),  // Fire charges from coal or charcoal.
        (413, 3),  // Rabbit stew with each mushroom.
        (421, 3),  // Name tag with each nugget.
        (700, 1),  // Shield.
        (703, 1),  // Wolf armor.
        (721, 2),  // White dye from bone meal or lily of the valley.
        (708, 32), // One shaped recipe and one dye recipe per harness color.
        (723, 1),  // Four wind charges per breeze rod.
        (724, 1),  // End crystal.
        (725, 1),  // Copper helmet.
        (726, 1),  // Copper chestplate.
        (727, 1),  // Copper leggings.
        (728, 1),  // Copper boots.
        (729, 1),  // Tide template duplication.
        (780, 1),  // Bundle.
        (816, 1),  // Armor stand.
        (819, 1),  // Recovery compass.
        (838, 1),  // Item frame.
        (839, 1),  // Glow item frame.
        (840, 1),  // Spyglass.
        (844, 3),  // One to three charges of powder.
        (2270, 1), // Assemble the disc fragments.
    ] {
        assert_eq!(
            RECIPES.iter().filter(|r| r.output.id == id).count(),
            count,
            "recipe output {id}"
        );
    }
    for id in (744..=767).chain([769, 772, 774, 775]).chain(800..=815) {
        assert_eq!(
            RECIPES.iter().filter(|r| r.output.id == id).count(),
            1,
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
    assert_eq!(SMELTING.len(), 116);
    for id in (725..=728).chain(761..=764) {
        let mut outputs = SMELTING
            .iter()
            .filter(|(input, _)| input.stack.id == id)
            .map(|(_, out)| *out);
        assert_eq!(outputs.next(), Some(Stack::one(606)), "copper armor {id}");
        assert_eq!(outputs.next(), None, "duplicate conversion for {id}");
    }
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
    assert_eq!(grid.result(true), None, "three papers alone lack leather");
    grid.slots[1] = Some(Stack::one(334));
    let ingredients = grid.slots;
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(340)));
    let mut pack = Inventory {
        belt: [Some(stack(4, 0, 64)); 9],
        bag: [Some(stack(4, 0, 64)); 27],
    };
    assert!(grid.collect(true, &mut pack).is_none());
    assert_eq!(grid.slots, ingredients);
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
    // The original layouts minus Tideglass and Mill Counter, plus boats, hook,
    // barrel, five workstations, chiseled bookshelf, shield and wooden spear.
    assert_eq!(uses, 152 - 2 + 10 + 1 + 1 + 5 + 1 + 1 + 1);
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

#[test]
fn wind_charges_use_one_breeze_rod_in_either_grid_and_keep_plain_stacks() {
    use rustcraft_survival::{alchemy::BREEZE_ROD, creative};

    let full = stack(723, 0, 64);
    let mut rows = creative::search("wind_charge");
    let (slot, stack_in_menu, title) = rows.next().unwrap();
    assert_eq!(stack_in_menu, full);
    assert_eq!(creative::key(slot.into()), Some("wind_charge"));
    assert_eq!(title, "Wind Charge");
    assert!(rows.next().is_none());
    assert!(full.requires_block_palette() && full.valid_for_transfer());
    for bad in [stack(723, 1, 1), stack(723, 0, 65), stack(723, 0, 0)] {
        assert!(!bad.valid_for_transfer());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    for (table, cell) in [(false, 4), (true, 8)] {
        let mut grid = CraftGrid::default();
        grid.slots[cell] = Some(Stack::one(369));
        assert_eq!(grid.result(table), Some(stack(377, 0, 2)));
        grid.slots[cell] = Some(stack(BREEZE_ROD, 0, 2));
        grid.slots[0] = Some(Stack::one(289));
        assert!(grid.result(table).is_none());
        grid.slots[0] = None;
        let mut inv = Inventory::default();
        assert_eq!(grid.collect(table, &mut inv), Some(stack(723, 0, 4)));
        assert_eq!(grid.slots[cell], Some(Stack::one(BREEZE_ROD)));
        assert!(inv.belt.contains(&Some(stack(723, 0, 4))));
    }
}

#[test]
fn end_crystals_need_the_full_glass_frame_and_a_tear_below_the_eye() {
    use rustcraft_survival::creative;

    let crystal = stack(724, 0, 64);
    let menu = creative::search("end_crystal").collect::<Vec<_>>();
    assert_eq!(menu.len(), 1);
    assert_eq!(menu[0].1, crystal);
    assert_eq!(menu[0].2, "End Crystal");
    assert_eq!(creative::key(menu[0].0.into()), Some("end_crystal"));
    assert!(crystal.requires_block_palette() && crystal.valid_for_transfer());
    for bad in [stack(724, 1, 1), stack(724, 0, 65), stack(724, 0, 0)] {
        assert!(!bad.valid_for_transfer());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    let mut grid = CraftGrid::default();
    grid.slots.fill(Some(Stack::one(20)));
    grid.slots[4] = Some(Stack::one(381));
    grid.slots[1] = Some(Stack::one(370));
    assert!(grid.result(true).is_none());
    grid.slots.swap(1, 7);
    assert!(grid.result(false).is_none());
    grid.slots[8] = None;
    assert!(grid.result(true).is_none());
    grid.slots[8] = Some(Stack::one(20));
    let mut inv = Inventory::default();
    assert_eq!(grid.collect(true, &mut inv), Some(Stack::one(724)));
    assert!(grid.slots.iter().all(Option::is_none));
    assert!(inv.belt.contains(&Some(Stack::one(724))));
}

#[test]
fn seven_sticks_make_three_ladders_and_all_cushions_burn_at_both_rates() {
    use rustcraft_voxel::Block;

    let mut grid = CraftGrid::default();
    for i in [0, 2, 3, 4, 5, 6, 8] {
        grid.slots[i] = Some(Stack::one(280));
    }
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(stack(65, 0, 3)));

    for id in std::iter::once(65).chain(800..=815) {
        let ticks = if id == 65 { 300 } else { 50 };
        let fuel = Stack::one(id);
        assert_eq!(fuel.fuel_ticks(), ticks, "{id}");
        for (block, raw, speed) in [
            (Block::Furnace, 4, 1),
            (Block::BlastFurnace, 15, 2),
            (Block::Smoker, 363, 2),
        ] {
            let mut furnace = Furnace {
                input: Some(Stack::one(raw)),
                fuel: Some(stack(id, 0, 2)),
                ..Default::default()
            };
            furnace.tick_at(block);
            assert_eq!(furnace.fuel, Some(fuel));
            assert_eq!(
                (furnace.burn_left, furnace.cook_ticks),
                (ticks / speed, 1),
                "{id} {block:?}"
            );
        }
    }
}

#[test]
fn pocket_recipes_accept_permutations_and_spend_the_right_ingredients() {
    for (components, output) in [
        (vec![265, 318], Stack::one(259)),
        (vec![339, 339, 339, 334], Stack::one(340)),
        (vec![1], Stack::one(77)),
        (vec![37], stack(351, 11, 1)),
        (vec![4, 186], Stack::one(48)),
        (vec![98, 186], stack(98, 1, 1)),
        (vec![4, 106], Stack::one(48)),
        (vec![98, 106], stack(98, 1, 1)),
    ] {
        for positions in [[0, 1, 3, 4], [3, 0, 4, 1], [1, 4, 0, 3], [4, 3, 1, 0]] {
            let mut grid = CraftGrid::default();
            for (&id, i) in components.iter().zip(positions) {
                grid.slots[i] = Some(Stack::one(id));
            }
            assert_eq!(grid.result(false), Some(output));
            assert_eq!(grid.result(true), Some(output));
            let mut pack = Inventory::default();
            assert_eq!(grid.collect(false, &mut pack), Some(output));
            assert!(grid.slots.iter().all(Option::is_none));
        }
    }
    let mut grid = CraftGrid::default();
    for i in [0, 3, 6] {
        grid.slots[i] = Some(Stack::one(339));
    }
    assert_eq!(grid.result(true), None, "a book needs leather");
}

#[test]
fn white_harness_uses_white_dye_and_not_bone_meal() {
    let mut grid = CraftGrid::default();
    for meta in 0..16 {
        grid.slots[1] = Some(stack(708, meta, 1));
        grid.slots[3] = Some(stack(351, 15, 1));
        assert_eq!(grid.result(false), None);
        grid.slots[3] = Some(Stack::one(721));
        assert_eq!(grid.result(false), (meta != 0).then_some(Stack::one(708)));
    }
}
