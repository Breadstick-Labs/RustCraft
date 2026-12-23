//! Read-only views of the shared crafting and furnace registries.
use rustcraft_survival::{Ingredient, ItemSet, RECIPES, Recipe, SMELTING, Stack, creative, labels};

pub(super) struct Plan {
    pub output: Stack,
    pub cells: [Option<Ingredient>; 9],
    pub side: usize,
    pub shapeless: bool,
}

impl Plan {
    fn craft(r: &Recipe) -> Self {
        let shapeless = r.width == 0;
        let table = r.width.max(r.height) > 2 || shapeless && r.inputs.len() > 4;
        let side = if table { 3 } else { 2 };
        let stride = if shapeless {
            side
        } else {
            usize::from(r.width)
        };
        let mut cells = [None; 9];
        for (i, &(id, _)) in r.inputs.iter().enumerate() {
            if id != 0 {
                cells[i / stride * 3 + i % stride] = Some(r.example(i));
            }
        }
        Self {
            output: r.output,
            cells,
            side,
            shapeless,
        }
    }

    fn smelt(&(input, output): &(Ingredient, Stack)) -> Self {
        let mut cells = [None; 9];
        cells[0] = Some(input);
        Self {
            output,
            cells,
            side: 1,
            shapeless: false,
        }
    }

    pub fn requires_fire(&self) -> bool {
        self.cells.iter().flatten().any(|i| i.stack.id == 51)
    }

    pub fn station(&self) -> &'static str {
        match self.side {
            1 => "Furnace",
            2 => "Inventory · 2×2",
            _ => "Crafting table · 3×3",
        }
    }

    pub fn ingredients(&self) -> Vec<(Ingredient, usize)> {
        let mut list: Vec<(Ingredient, usize)> = Vec::new();
        for input in self.cells.iter().flatten().map(|i| i.requirement()) {
            if let Some((_, count)) = list.iter_mut().find(|(i, _)| *i == input) {
                *count += 1;
            } else {
                list.push((input, 1));
            }
        }
        list
    }
}

pub(super) struct Entry {
    pub stack: Stack,
    pub label: String,
    pub recipes: Vec<usize>,
    pub uses: Vec<usize>,
}

pub(super) struct Catalog {
    pub plans: Vec<Plan>,
    pub items: Vec<Entry>,
}

impl Catalog {
    pub fn new(supported: ItemSet) -> Self {
        let plans: Vec<_> = RECIPES
            .iter()
            .map(Plan::craft)
            .chain(SMELTING.iter().map(Plan::smelt))
            .filter(|plan| {
                supported.allows(plan.output)
                    && plan
                        .cells
                        .iter()
                        .flatten()
                        .all(|cell| supported.allows(cell.stack))
            })
            .collect();
        let mut stacks: Vec<_> = (0..creative::PALETTE.len())
            .filter_map(creative::stack)
            .map(|stack| (stack.id, stack.meta))
            .collect();
        for plan in &plans {
            stacks.push((plan.output.id, plan.output.meta));
            stacks.extend(
                plan.cells
                    .iter()
                    .flatten()
                    .map(|i| (i.stack.id, i.stack.meta)),
            );
        }
        stacks.sort_unstable();
        stacks.dedup();
        let mut items = Vec::with_capacity(stacks.len());
        for (id, meta) in stacks {
            let stack = Stack { id, meta, count: 1 };
            if rustcraft_voxel::Block::is_legacy_item(id) || !supported.allows(stack) {
                continue;
            }
            let mut entry = Entry {
                stack,
                label: labels::name(Some(stack)),
                recipes: vec![],
                uses: vec![],
            };
            for (index, plan) in plans.iter().enumerate() {
                if (plan.output.id, plan.output.meta) == (id, meta) {
                    entry.recipes.push(index);
                }
                if plan.cells.iter().flatten().any(|i| i.accepts(stack)) {
                    entry.uses.push(index);
                }
            }
            items.push(entry);
        }
        // Put first-day recipes within reach without knowing their names.
        let basics = [5, 280, 58, 50, 270, 54, 61, 355];
        items.sort_by_cached_key(|e| {
            (
                e.recipes.is_empty(),
                basics
                    .iter()
                    .position(|&id| id == e.stack.id)
                    .unwrap_or(basics.len()),
                e.label.to_lowercase(),
            )
        });
        Self { plans, items }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{CraftGrid, Furnace};

    #[test]
    fn guide_keeps_the_outpost_banner_distinct_from_every_plain_dye() {
        let guide = Catalog::new(ItemSet::Current);
        let banners = guide
            .items
            .iter()
            .filter(|e| matches!(e.stack.id, 4257..=4272))
            .collect::<Vec<_>>();
        assert_eq!(banners.len(), 17);
        for id in 4257..=4272 {
            assert!(banners.iter().any(|e| e.stack == Stack::one(id)));
        }
        assert!(
            banners
                .iter()
                .any(|e| e.stack == Stack::ominous_banner() && e.label == "Ominous Banner")
        );
    }

    #[test]
    fn recipe_pages_and_ingredient_links_respect_the_session() {
        for items in [
            ItemSet::Original,
            ItemSet::Emeralds,
            ItemSet::Shapes,
            ItemSet::Horses,
            ItemSet::Cutters,
            ItemSet::Walls,
            ItemSet::Joinery,
            ItemSet::Stillroom,
            ItemSet::Switches,
            ItemSet::Garden,
            ItemSet::Hoppers,
            ItemSet::Current,
        ] {
            let book = Catalog::new(items);
            assert_eq!(
                book.items.iter().any(|e| e.stack.id == 601),
                items.supports_inscriptions()
            );
            assert_eq!(
                book.items.iter().filter(|e| e.stack.id == 323).count(),
                if items.supports_inscriptions() { 13 } else { 1 }
            );
            for entry in &book.items {
                assert!(items.allows(entry.stack));
                for &index in entry.recipes.iter().chain(&entry.uses) {
                    let plan = &book.plans[index];
                    assert!(items.allows(plan.output));
                    assert!(plan.cells.iter().flatten().all(|c| items.allows(c.stack)));
                }
            }
            for id in [
                145, 149, 150, 161, 162, 164, 165, 166, 167, 169, 170, 173, 174, 175, 176, 177,
                178, 179, 206, 207, 208, 214, 452, 560, 600,
            ] {
                let expected = items.allows(Stack::one(id));
                assert_eq!(book.items.iter().any(|e| e.stack.id == id), expected);
                assert_eq!(book.plans.iter().any(|p| p.output.id == id), expected);
            }
        }
    }

    #[test]
    fn every_displayed_layout_produces_its_advertised_stack() {
        let book = Catalog::new(ItemSet::Current);
        assert_eq!(book.plans.len(), RECIPES.len() + SMELTING.len());
        for plan in book.plans {
            if plan.side == 1 {
                let mut furnace = Furnace {
                    input: Some(plan.cells[0].unwrap().stack),
                    fuel: Some(Stack::one(263)),
                    ..Default::default()
                };
                for _ in 0..200 {
                    furnace.tick();
                }
                assert_eq!(furnace.output, Some(plan.output));
            } else {
                let grid = CraftGrid {
                    slots: plan.cells.map(|cell| cell.map(|i| i.stack)),
                };
                assert_eq!(grid.result(plan.side == 3), Some(plan.output), "{grid:?}");
                if plan.side == 3 {
                    assert_eq!(grid.result(false), None);
                }
            }
        }
    }

    #[test]
    fn mixed_boards_share_one_tally_and_reserve_a_second_species() {
        let book = Catalog::new(ItemSet::Current);
        let boards = |meta, count| Stack { id: 5, meta, count };
        for (id, meta, need) in [(44, 2, 3), (53, 0, 6)] {
            let plan = book
                .plans
                .iter()
                .find(|p| (p.output.id, p.output.meta) == (id, meta))
                .unwrap();
            let ingredients = plan.ingredients();
            let &[(input, count)] = ingredients.as_slice() else {
                panic!("duplicate requirement")
            };
            assert_eq!(count, need);
            assert_eq!(input.label(), "Planks of at least two kinds");
            for species in 0..3 {
                let single = [boards(species, 3), boards(species, 8), Stack::one(17)];
                assert_eq!(input.available(count, single.into_iter()), need - 1);
                let mixed = single.into_iter().chain([boards((species + 1) % 3, 1)]);
                assert_eq!(input.available(count, mixed), 12);
                assert_eq!(input.available(count, [boards(species, 1)].into_iter()), 1);
            }
        }
        let normal = Ingredient::any(5);
        assert_eq!(
            normal.available(2, [boards(0, 8), boards(1, 3), Stack::one(1)].into_iter()),
            11
        );
        let spruce = book
            .plans
            .iter()
            .find(|p| p.output.id == 141 && p.output.meta == 1)
            .unwrap();
        let (exact, count) = spruce.ingredients()[0];
        assert_eq!(count, 6);
        assert_eq!(
            exact.available(count, [boards(0, 50), boards(1, 7)].into_iter()),
            7
        );
    }

    #[test]
    fn wildcard_ingredients_alternatives_and_uses_are_navigable() {
        let book = Catalog::new(ItemSet::Current);
        let entry = |id, meta| {
            book.items
                .iter()
                .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
                .unwrap()
        };
        assert_eq!(entry(50, 0).recipes.len(), 2);
        let matching_planks = [72, 85, 96, 107, 138, 141, 206, 323, 324];
        for (tree, species) in [
            "Oak", "Spruce", "Birch", "Jungle", "Acacia", "Dark Oak", "Mangrove", "Cherry",
            "Pale Oak", "Poplar", "Crimson", "Warped",
        ]
        .into_iter()
        .enumerate()
        {
            let tree = tree as u64;
            let planks = entry(5, tree);
            assert_eq!(planks.label, format!("{species} Planks"));
            assert_eq!(planks.recipes.len(), 4);
            for (&recipe, id) in planks.recipes.iter().zip([17, 151, 152, 153]) {
                let log = book.plans[recipe].cells[0].unwrap();
                let prefix = if matches!(id, 151 | 153) {
                    "Stripped "
                } else {
                    ""
                };
                let kind = match (id, tree) {
                    (17 | 151, 0..=9) => "Log",
                    (17 | 151, _) => "Stem",
                    (_, 0..=9) => "Wood",
                    _ => "Hyphae",
                };
                assert_eq!(log.label(), format!("{prefix}{species} {kind}"));
                for other in 0..12 {
                    assert_eq!(entry(id, other).uses.contains(&recipe), other == tree);
                }
                assert_eq!(
                    entry(id, tree)
                        .uses
                        .iter()
                        .any(|&i| book.plans[i].station() == "Furnace"
                            && book.plans[i].output
                                == Stack {
                                    id: 263,
                                    meta: 1,
                                    count: 1
                                }),
                    tree < 10
                );
            }
            let shared = |entry: &Entry| {
                entry
                    .uses
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let id = book.plans[i].output.id;
                        !matching_planks.contains(&id) && !matches!(id, 333 | 632..=641)
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(shared(planks), shared(entry(5, 0)));
            for other in 0..13 {
                for id in matching_planks {
                    let shaped = entry(id, other);
                    assert_eq!(shaped.recipes.len(), 1);
                    assert_eq!(planks.uses.contains(&shaped.recipes[0]), other == tree);
                }
            }
            assert!(planks.uses.contains(&entry(44, 2).recipes[0]));
            assert!(planks.uses.contains(&entry(53, 0).recipes[0]));
        }
        let bamboo = entry(5, 12);
        assert_eq!(bamboo.label, "Bamboo Planks");
        assert_eq!(bamboo.recipes.len(), 2);
        for id in matching_planks {
            for species in 0..13 {
                let recipe = entry(id, species).recipes[0];
                assert_eq!(bamboo.uses.contains(&recipe), species == 12);
            }
        }
        // Boats use distinct item IDs. Neither Nether stem makes a boat.
        for (species, boat) in (0..10).chain([12]).zip([333].into_iter().chain(632..=641)) {
            let recipe = entry(boat, 0).recipes[0];
            for other in 0..13 {
                assert_eq!(entry(5, other).uses.contains(&recipe), other == species);
            }
        }
        let pick = &book.plans[entry(270, 0).recipes[0]];
        assert_eq!(pick.side, 3);
        assert_eq!(pick.cells[0].unwrap().label(), "Any Wooden Planks");
        assert_eq!(
            pick.ingredients()
                .iter()
                .map(|(i, n)| (i.stack.id, *n))
                .collect::<Vec<_>>(),
            [(5, 3), (280, 2)]
        );
        assert!(book.items.iter().all(|e| !e.label.contains('?')));
    }

    #[test]
    fn boards_link_to_the_matching_timber_and_a_shared_chain_recipe() {
        let book = Catalog::new(ItemSet::Current);
        let entry = |id, meta| {
            book.items
                .iter()
                .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
                .unwrap()
        };
        let ink = entry(601, 0);
        assert_eq!(ink.label, "Ink Sac");
        assert!(ink.recipes.is_empty());
        assert_eq!(ink.uses.len(), 2);
        let ink_recipe = |id| {
            ink.uses
                .iter()
                .copied()
                .find(|&i| book.plans[i].output == Stack::one(id))
                .unwrap()
        };
        let quill = ink_recipe(386);
        assert!(entry(386, 0).recipes.contains(&quill));
        let black = ink_recipe(351);
        let dye = &book.plans[black];
        assert_eq!(dye.side, 2);
        assert_eq!(dye.output, Stack::one(351));
        assert_eq!(dye.cells[0].unwrap().stack, Stack::one(601));
        assert!(entry(351, 0).recipes.contains(&black));
        let chain = entry(214, 0);
        assert_eq!(chain.recipes.len(), 1);
        let forged = &book.plans[chain.recipes[0]];
        assert_eq!(
            forged
                .ingredients()
                .into_iter()
                .map(|(i, n)| (i.stack.id, n))
                .collect::<Vec<_>>(),
            [(452, 2), (265, 1)]
        );
        let nugget = entry(452, 0);
        assert!(nugget.uses.contains(&chain.recipes[0]));
        assert_eq!(book.plans[nugget.recipes[0]].output.count, 9);
        for kind in rustcraft_voxel::wood::ALL {
            let m = u64::from(kind.meta);
            let standard = entry(323, m);
            let hanging = entry(600, m);
            assert_eq!(standard.label, format!("{} Sign", kind.name));
            assert_eq!(hanging.label, format!("{} Hanging Sign", kind.name));
            assert_eq!(book.plans[standard.recipes[0]].output.count, 3);
            assert_eq!(hanging.recipes.len(), 1);
            let recipe = hanging.recipes[0];
            assert_eq!(book.plans[recipe].output.count, 6);
            assert!(chain.uses.contains(&recipe));
            for v in 0..13 {
                let timber = if v == 12 {
                    entry(204, 1)
                } else {
                    entry(151, v)
                };
                assert_eq!(timber.uses.contains(&recipe), v == m);
            }
        }
    }

    #[test]
    fn guide_distinguishes_exact_inputs_from_examples() {
        let book = Catalog::new(ItemSet::Current);
        let input = |output, id| {
            book.plans
                .iter()
                .find(|p| p.output.id == output)
                .unwrap()
                .cells
                .iter()
                .flatten()
                .find(|i| i.stack.id == id)
                .copied()
                .unwrap()
        };
        let bow = input(23, 261);
        assert_eq!(bow.label(), "Bow (undamaged, unenchanted)");
        for meta in [0, 1, 384, 1 << 13] {
            assert_eq!(
                bow.accepts(Stack {
                    meta,
                    ..Stack::one(261)
                }),
                meta == 0
            );
        }
        let bed = input(355, 35);
        let fleece: Vec<_> = book.items.iter().filter(|e| e.stack.id == 35).collect();
        assert_eq!(fleece.len(), 16);
        assert_eq!(bed.label(), "Red Wool");
        for entry in &fleece {
            let target = entry.stack.meta;
            assert_eq!(bed.accepts(entry.stack), target == 14);
            let &recipe = entry
                .recipes
                .iter()
                .find(|&&i| book.plans[i].shapeless)
                .unwrap();
            let plan = &book.plans[recipe];
            let input = plan.cells[1].unwrap();
            assert_eq!(plan.side, 2);
            assert_eq!(plan.cells[0].unwrap().stack.meta, 15 - target);
            assert_eq!(input.label(), "Wool of another color");
            assert!(input.accepts(input.stack));
            for other in &fleece {
                let valid = other.stack.meta != target;
                assert_eq!(input.accepts(other.stack), valid);
                assert_eq!(other.uses.contains(&recipe), valid);
            }
        }
    }

    #[test]
    fn bed_guide_distinguishes_weaving_from_dyeing_and_lists_only_valid_uses() {
        let book = Catalog::new(ItemSet::Current);
        let beds: Vec<_> = book.items.iter().filter(|e| e.stack.id == 355).collect();
        assert_eq!(beds.len(), 16);
        for bed in &beds {
            assert_eq!(bed.recipes.len(), 2);
            assert_eq!(bed.uses.len(), 15);
            let [weave, dye] = [0, 1].map(|i| &book.plans[bed.recipes[i]]);
            assert_eq!((weave.side, dye.side), (3, 2));
            assert_eq!(
                weave.cells[0].unwrap().label(),
                bed.label.replace("Bed", "Wool")
            );
            assert_eq!(
                dye.cells[1].unwrap().label(),
                bed.label.replace("Bed", "Dye")
            );
            let input = dye.cells[0].unwrap();
            assert_eq!(input.label(), "Bed of another color");
            for candidate in &beds {
                let valid = candidate.stack != bed.stack;
                assert_eq!(input.accepts(candidate.stack), valid);
                assert_eq!(candidate.uses.contains(&bed.recipes[1]), valid);
                let mut grid = CraftGrid {
                    slots: dye.cells.map(|slot| slot.map(|i| i.stack)),
                };
                grid.slots[0] = Some(candidate.stack);
                assert_eq!(grid.result(false), valid.then_some(bed.stack));
            }
        }
    }

    #[test]
    fn guide_keeps_both_emerald_ores_and_the_portable_reverse_recipe() {
        let book = Catalog::new(ItemSet::Current);
        let entry = |id| {
            book.items
                .iter()
                .find(|e| e.stack == Stack::one(id))
                .unwrap()
        };
        let gem = entry(388);
        assert_eq!(gem.recipes.len(), 3);
        for (input, station, count) in [
            (142, "Furnace", 1),
            (143, "Furnace", 1),
            (144, "Inventory · 2×2", 9),
        ] {
            let uses = &entry(input).uses;
            assert_eq!(uses.len(), 1);
            assert!(gem.recipes.contains(&uses[0]));
            let recipe = &book.plans[uses[0]];
            assert_eq!(recipe.station(), station);
            assert_eq!(recipe.cells[0].unwrap().stack, Stack::one(input));
            assert_eq!(recipe.output, Stack { count, ..gem.stack });
        }
        assert_eq!(entry(144).recipes, gem.uses);
        let compact = &book.plans[gem.uses[0]];
        assert_eq!(compact.station(), "Crafting table · 3×3");
        assert_eq!(compact.output, Stack::one(144));
        let ingredients = compact.ingredients();
        assert_eq!(ingredients.len(), 1);
        assert_eq!((ingredients[0].0.stack, ingredients[0].1), (gem.stack, 9));
    }

    #[test]
    fn guide_separates_loose_bricks_from_blocks_and_lists_the_exact_fence() {
        let book = Catalog::new(ItemSet::Current);
        let entry = |id| {
            book.items
                .iter()
                .find(|e| e.stack == Stack::one(id))
                .unwrap()
        };
        assert_eq!(entry(67).label, "Cobblestone Stairs");
        assert_eq!(entry(112).label, "Nether Bricks");
        assert_eq!(entry(405).label, "Nether Brick");
        let fire = &book.plans[entry(405).recipes[0]];
        assert_eq!(fire.station(), "Furnace");
        assert_eq!(fire.cells[0].unwrap().stack, Stack::one(87));
        let fence = entry(113).recipes[0];
        assert!(entry(405).uses.contains(&fence));
        assert!(entry(112).uses.contains(&fence));
        let plan = &book.plans[fence];
        assert_eq!(
            plan.output,
            Stack {
                count: 6,
                ..Stack::one(113)
            }
        );
        assert_eq!(
            plan.cells.map(|c| c.map_or(0, |i| i.stack.id)),
            [112, 405, 112, 112, 405, 112, 0, 0, 0]
        );
        for id in [128, 129, 130, 131, 132, 133, 134, 135, 405] {
            assert_eq!(entry(id).recipes.len(), 1);
        }
    }

    #[test]
    fn carpet_guide_matches_portable_weaving_and_each_valid_dye_input() {
        let book = Catalog::new(ItemSet::Current);
        let carpets: Vec<_> = book.items.iter().filter(|e| e.stack.id == 171).collect();
        assert_eq!(carpets.len(), 16);
        for rug in &carpets {
            assert_eq!(rug.recipes.len(), 2);
            assert_eq!(rug.uses.len(), 15);
            let [weave, dye] = [0, 1].map(|i| &book.plans[rug.recipes[i]]);
            assert_eq!((weave.side, dye.side), (2, 2));
            assert_eq!(weave.cells[0], weave.cells[1]);
            assert_eq!(
                weave.cells[0].unwrap().label(),
                rug.label.replace("Carpet", "Wool")
            );
            assert_eq!(
                weave.output,
                Stack {
                    count: 3,
                    ..rug.stack
                }
            );
            let input = dye.cells[0].unwrap();
            assert_eq!(input.label(), "Carpet of another color");
            assert_eq!(
                dye.cells[1].unwrap().label(),
                rug.label.replace("Carpet", "Dye")
            );
            for candidate in &carpets {
                let valid = candidate.stack != rug.stack;
                assert_eq!(input.accepts(candidate.stack), valid);
                assert_eq!(candidate.uses.contains(&rug.recipes[1]), valid);
                let mut grid = CraftGrid {
                    slots: dye.cells.map(|slot| slot.map(|i| i.stack)),
                };
                grid.slots[0] = Some(candidate.stack);
                assert_eq!(grid.result(false), valid.then_some(rug.stack));
            }
        }
    }

    #[test]
    fn wool_shape_guides_use_the_matching_material_and_exclude_the_current_color() {
        let book = Catalog::new(ItemSet::Current);
        for id in [147, 148] {
            let shapes: Vec<_> = book.items.iter().filter(|e| e.stack.id == id).collect();
            assert_eq!(shapes.len(), 16);
            for shape in &shapes {
                assert_eq!(shape.recipes.len(), 2);
                let [build, dye] = [0, 1].map(|i| &book.plans[shape.recipes[i]]);
                assert_eq!((build.side, dye.side), (3, 2));
                let color = shape.stack.meta;
                assert!(
                    build
                        .cells
                        .iter()
                        .flatten()
                        .all(|c| (c.stack.id, c.stack.meta) == (35, color))
                );
                assert_eq!(build.output.count, if id == 147 { 6 } else { 4 });
                let display = dye.cells[0].unwrap();
                assert_eq!(
                    display.label(),
                    if id == 147 {
                        "Wool Slab of another color"
                    } else {
                        "Wool Stairs of another color"
                    }
                );
                assert_eq!(dye.cells[1].unwrap().stack.meta, 15 - color);
                for other in &shapes {
                    let valid = other.stack != shape.stack;
                    assert_eq!(display.accepts(other.stack), valid);
                    assert_eq!(other.uses.contains(&shape.recipes[1]), valid);
                }
            }
        }
    }

    #[test]
    fn fire_recipes_have_creative_armor_and_no_mined_ingredient() {
        let mut ids: Vec<_> = Catalog::new(ItemSet::Current)
            .plans
            .iter()
            .filter(|p| p.requires_fire())
            .map(|p| p.output.id)
            .collect();
        ids.sort();
        assert_eq!(ids, [302, 303, 304, 305]);
        for id in ids {
            assert!(creative::PALETTE.contains(&(id, 0)));
        }
        assert!(!creative::PALETTE.contains(&(51, 0)));
        assert!(
            rustcraft_survival::harvest(51, 0, false, true)
                .unwrap()
                .drop
                .is_none()
        );
    }
}
