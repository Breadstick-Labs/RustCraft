//! Read-only views of the shared crafting and furnace registries.
use rustcraft_survival::{Ingredient, RECIPES, Recipe, SMELTING, Stack, creative, labels};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    All,
    Food,
    Cooking,
    Blasting,
}

pub(super) struct Plan {
    pub output: Stack,
    pub cells: [Option<Ingredient>; 9],
    pub side: usize,
    pub shapeless: bool,
}

impl Plan {
    // Dynamic recipes keep the exact colors in their results. Generate
    // the illustrated example with the same grid used by the player.
    fn sample(inputs: &[Ingredient]) -> Self {
        let mut cells = [None; 9];
        for (i, &input) in inputs.iter().enumerate() {
            cells[i / 2 * 3 + i % 2] = Some(input);
        }
        let grid = rustcraft_survival::CraftGrid {
            slots: cells.map(|i| i.map(|input| input.stack)),
        };
        Self {
            output: grid.result(false).expect("valid crafting example"),
            cells,
            side: 2,
            shapeless: true,
        }
    }

    fn fireworks() -> [Self; 3] {
        use rustcraft_survival::fireworks;
        let powder = Ingredient::any(289);
        let paper = Ingredient::any(339);
        let red = Self::sample(&[powder, Ingredient::any_dye(1).unwrap()]);
        let mut star = Ingredient::any(fireworks::STAR);
        star.stack = red.output;
        let fade = Self::sample(&[star, Ingredient::any_dye(15).unwrap()]);
        star.stack = fade.output;
        let rocket = Self::sample(&[paper, powder, star]);
        [red, fade, rocket]
    }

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
        // Some original recycling rows show undamaged equipment, but
        // the furnace also takes the same item after wear or enchanting.
        cells[0] = Some(if matches!(output.id, 371 | 452 | 606) {
            Ingredient::any(input.stack.id)
        } else {
            input
        });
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

    fn works_in(&self, block: rustcraft_voxel::Block) -> bool {
        self.side == 1
            && self.cells[0].is_some_and(|i| {
                rustcraft_survival::Furnace::result_at(block, i.stack) == Some(self.output)
            })
    }

    pub fn cooking(&self) -> bool {
        self.works_in(rustcraft_voxel::Block::Smoker)
    }

    pub fn blasting(&self) -> bool {
        self.works_in(rustcraft_voxel::Block::BlastFurnace)
    }

    pub fn station(&self) -> &'static str {
        match self.side {
            1 if self.cooking() => "Furnace or smoker",
            1 if self.blasting() => "Furnace or blast furnace",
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
    pub flower: Option<String>,
    pub recipes: Vec<usize>,
    pub uses: Vec<usize>,
}

pub(super) struct Catalog {
    pub plans: Vec<Plan>,
    pub items: Vec<Entry>,
}

// A pigment is a choice in a recipe, not a separate search result.
// Keep the three different flight durations as separate plans.
fn entry_key(stack: Stack) -> (u16, u64) {
    use rustcraft_survival::fireworks;
    let meta = match stack.id {
        fireworks::STAR | rustcraft_survival::life::combat::SHIELD => 0,
        fireworks::ROCKET => {
            fireworks::Rocket::read(stack.meta).map_or(stack.meta, |r| u64::from(r.flight - 1))
        }
        _ => stack.meta,
    };
    (stack.id, meta)
}

impl Catalog {
    pub fn new() -> Self {
        let plans: Vec<_> = RECIPES
            .iter()
            .map(Plan::craft)
            .chain(SMELTING.iter().map(Plan::smelt))
            .chain([Plan::sample(&Ingredient::shield_materials())])
            .chain(Plan::fireworks())
            .collect();
        let mut stacks: Vec<_> = (0..creative::PALETTE.len())
            .filter_map(creative::stack)
            .map(entry_key)
            .collect();
        for plan in &plans {
            stacks.push(entry_key(plan.output));
            stacks.extend(plan.cells.iter().flatten().map(|i| entry_key(i.stack)));
        }
        stacks.sort_unstable();
        stacks.dedup();
        let mut items = Vec::with_capacity(stacks.len());
        for (id, meta) in stacks {
            let stack = Stack { id, meta, count: 1 };
            if rustcraft_voxel::Block::is_legacy_item(id) {
                continue;
            }
            let mut entry = Entry {
                stack,
                label: if id == rustcraft_survival::fireworks::ROCKET {
                    format!("{} · Flight {}", labels::name(Some(stack)), meta + 1)
                } else {
                    labels::name(Some(stack))
                },
                flower: None,
                recipes: vec![],
                uses: vec![],
            };
            for (index, plan) in plans.iter().enumerate() {
                if entry_key(plan.output) == (id, meta) {
                    entry.recipes.push(index);
                }
                if plan.cells.iter().flatten().any(|i| i.accepts(stack)) {
                    entry.uses.push(index);
                }
            }
            // Open dried kelp on the cooking page, ahead of unpacking a block.
            if let Some(page) = entry.recipes.iter().position(|&i| plans[i].cooking()) {
                entry.recipes.swap(0, page);
            }
            if id != 682 {
                items.push(entry);
                continue;
            }
            // Distinct flowers can yield identical servings. Group the mushroom
            // combinations by flower without advertising the hidden effect.
            let mut flowers = std::collections::BTreeMap::<String, Vec<usize>>::new();
            for index in entry.recipes {
                let flower = plans[index]
                    .cells
                    .iter()
                    .flatten()
                    .find(|i| Stack::stew_from_flower(i.stack) == Some(stack))
                    .expect("suspicious stew recipe needs a matching flower");
                flowers.entry(flower.label()).or_default().push(index);
            }
            for (flower, recipes) in flowers {
                items.push(Entry {
                    stack,
                    label: entry.label.clone(),
                    flower: Some(flower),
                    recipes,
                    uses: entry.uses.clone(),
                });
            }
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
                e.flower.clone(),
            )
        });
        Self { plans, items }
    }

    pub fn results(&self, query: &str, section: Section) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        let exact = creative::selection(&query).map(|(_, stack)| stack);
        let query = query.replace('_', " ");
        // Keep the item and ingredient names shown in the pack. Also accept
        // the recipe names, including on the stew's source-flower caption.
        let matches_name = |label: &str| {
            let name = label.to_lowercase();
            name.contains(&query)
                || match name.as_str() {
                    "yellow flower" => "dandelion".contains(&query),
                    "dandelion" => "yellow flower".contains(&query),
                    "steak" => "cooked beef".contains(&query),
                    _ => false,
                }
        };
        let mut results: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, e)| {
                let id = e.stack.id;
                let food = super::tabs::Tab::Food.accepts(e.stack);
                let included = match section {
                    Section::All => true,
                    Section::Blasting => e.recipes.iter().any(|&i| self.plans[i].blasting()),
                    Section::Food => food,
                    Section::Cooking => e.recipes.first().is_some_and(|&i| self.plans[i].cooking()),
                };
                if !included {
                    return None;
                }
                (query.is_empty()
                    || exact.is_some_and(|stack| e.stack.matches(stack))
                    || food && query == "food"
                    || matches_name(&e.label)
                    || e.flower.as_deref().is_some_and(matches_name)
                    || id.to_string() == query)
                    .then_some(index)
            })
            .collect();
        // A key can also be a generic label. Keep the requested variant
        // first without hiding ingredient names or the other recipe pages.
        if let Some(stack) = exact
            && let Some(pos) = results
                .iter()
                .position(|&i| self.items[i].stack.matches(stack))
        {
            results[..=pos].rotate_right(1);
        }
        results
    }

    // A Uses diagram's output links back to the exact recipe, including
    // the chosen flower and mushroom pair. Inputs still open their first page.
    pub fn target(&self, stack: Stack, source: Option<usize>) -> Option<(usize, usize)> {
        let source = source.filter(|&i| {
            Stack {
                count: 1,
                ..self.plans[i].output
            } == stack
        });
        self.items.iter().enumerate().find_map(|(item, entry)| {
            if entry_key(entry.stack) != entry_key(stack) {
                return None;
            }
            let page = match source {
                Some(i) => entry.recipes.iter().position(|&recipe| recipe == i)?,
                None => 0,
            };
            Some((item, page))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{CraftGrid, Furnace};

    #[test]
    fn food_guide_covers_the_diet_cake_and_drinks_but_cooking_lists_only_real_plans() {
        use rustcraft_survival::{life::Life, progress::Progress};
        use std::collections::BTreeSet;
        let guide = Catalog::new();
        let food = guide.results("", Section::Food);
        assert_eq!(food, guide.results(" FOOD ", Section::All));
        assert_eq!(
            food.iter()
                .map(|&i| guide.items[i].stack.id)
                .collect::<BTreeSet<_>>(),
            Progress::default()
                .missing_foods()
                .chain([335, 354, 677])
                .collect()
        );
        let pie = guide.results("720", Section::Food);
        assert_eq!(pie.len(), 1);
        assert_eq!(guide.items[pie[0]].label, "Pumpkin Pie");
        let cooking = guide.results("", Section::Cooking);
        assert_eq!(cooking.len(), 9);
        for item in cooking {
            assert!(food.contains(&item));
            let entry = &guide.items[item];
            let plan = &guide.plans[entry.recipes[0]];
            assert_eq!(plan.station(), "Furnace or smoker");
            let raw = plan.cells[0].unwrap().stack;
            assert!(Life::valid_campfire_view(&vec![(
                [0, 70, 0],
                [Some(raw), None, None, None]
            )]));
            assert_eq!(Furnace::result_for(raw), Some(entry.stack));
        }
    }

    #[test]
    fn stew_search_matches_every_source_flower_including_both_dandelions() {
        let guide = Catalog::new();
        let sources = [
            ("dandelion", 37, 0),
            ("golden_dandelion", 250, 4),
            ("allium", 250, 0),
            ("azure_bluet", 250, 1),
            ("blue_orchid", 250, 2),
            ("closed_eyeblossom", 4305, 0),
            ("cornflower", 250, 3),
            ("lily_of_the_valley", 250, 5),
            ("open_eyeblossom", 4306, 0),
            ("orange_tulip", 250, 6),
            ("oxeye_daisy", 250, 7),
            ("pink_tulip", 250, 8),
            ("poppy", 250, 9),
            ("red_tulip", 250, 10),
            ("torchflower", 4370, 0),
            ("white_tulip", 250, 11),
            ("wither_rose", 250, 12),
        ];
        for (term, id, meta) in sources {
            let flower = Stack { id, meta, count: 1 };
            for query in [term.replace('_', " "), term.to_owned()] {
                let results = guide.results(&query, Section::Food);
                assert_eq!(results.len(), if id == 37 { 2 } else { 1 }, "{query}");
                assert!(
                    results.iter().any(|&item| {
                        let entry = &guide.items[item];
                        entry.stack.id == 682
                            && entry.recipes.iter().all(|&i| {
                                guide.plans[i]
                                    .cells
                                    .iter()
                                    .flatten()
                                    .any(|input| input.stack == flower)
                            })
                    }),
                    "{query}"
                );
            }
        }
        let ordinary = guide.results("Yellow flower", Section::Food);
        let golden = guide.results("Golden Dandelion", Section::Food);
        assert_eq!((ordinary.len(), golden.len()), (1, 1));
        assert_ne!(ordinary, golden);
        let matches = guide.results(" DANDELION ", Section::Food);
        assert!(matches.contains(&ordinary[0]) && matches.contains(&golden[0]));
        assert!(
            guide
                .results("dandelion", Section::All)
                .iter()
                .any(|&i| guide.items[i].stack.id == 37)
        );
    }

    #[test]
    fn creative_keys_find_their_exact_stack_before_related_guide_entries() {
        use std::collections::BTreeSet;
        let guide = Catalog::new();
        let items: BTreeSet<_> = guide
            .items
            .iter()
            .map(|entry| (entry.stack.id, entry.stack.meta))
            .collect();
        let mut books = 0;
        for (slot, stack, label) in creative::search("") {
            let key = creative::key(slot.into()).unwrap();
            assert_eq!(creative::selection(key), Some((slot, stack)));
            // The stew's Creative stack has no effect. Its guide pages
            // belong to the individual flower recipes instead.
            if stack.id == 682 {
                assert_eq!(guide.results(key, Section::Food).len(), 17);
                continue;
            }
            assert!(items.contains(&(stack.id, stack.meta)), "{key}");
            if stack.id == 403 {
                books += 1;
                let hits = guide.results(key, Section::All);
                let first = &guide.items[hits[0]];
                assert!(first.stack.matches(stack));
                assert_eq!(first.label, label);
                assert!(guide.results(key, Section::Food).is_empty());
            }
        }
        assert_eq!(books, 81);
        for key in [
            "ominous_banner",
            "enchanted_book_sharpness_5",
            "enchanted_book",
            "charcoal",
        ] {
            let (_, stack) = creative::selection(key).unwrap();
            let hits = guide.results(&format!(" {} ", key.to_uppercase()), Section::All);
            assert!(guide.items[hits[0]].stack.matches(stack));
        }
        assert_eq!(guide.results("enchanted book", Section::All).len(), books);
    }

    #[test]
    fn cooking_search_finds_steak_by_recipe_name() {
        let guide = Catalog::new();
        let steak = guide.results("steak", Section::Cooking);
        assert_eq!(steak.len(), 1);
        assert_eq!(guide.items[steak[0]].stack.id, 364);
        assert_eq!(guide.results("cooked beef", Section::Cooking), steak);
        assert_eq!(guide.results("cooked_beef", Section::Cooking), steak);
    }

    #[test]
    fn stew_search_and_uses_keep_the_flower_and_mushroom_pair_without_naming_effects() {
        let guide = Catalog::new();
        let stews = guide.results("682", Section::Food);
        assert_eq!(stews.len(), 17);
        for item in stews {
            let entry = &guide.items[item];
            assert_eq!(entry.label, "Suspicious Stew");
            let flower = entry.flower.as_deref().unwrap();
            assert!(guide.results(flower, Section::Food).contains(&item));
            assert_eq!(entry.recipes.len(), 6);
            for (page, &index) in entry.recipes.iter().enumerate() {
                let plan = &guide.plans[index];
                assert!(plan.cells.iter().flatten().any(|i| i.label() == flower
                    && Stack::stew_from_flower(i.stack) == Some(entry.stack)));
                assert_eq!(guide.target(entry.stack, Some(index)), Some((item, page)));
            }
        }
    }

    #[test]
    fn guide_keeps_the_outpost_banner_distinct_from_every_plain_dye() {
        let guide = Catalog::new();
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
    fn recipe_pages_include_sign_variants_and_link_to_matching_items() {
        let book = Catalog::new();
        assert!(book.items.iter().any(|e| e.stack.id == 601));
        assert_eq!(book.items.iter().filter(|e| e.stack.id == 323).count(), 13);
        for entry in &book.items {
            for &index in &entry.recipes {
                let output = book.plans[index].output;
                // Group dynamic results by item and flight as in the index.
                // The layout test below also compares the complete payload.
                assert_eq!(entry_key(output), (entry.stack.id, entry.stack.meta));
            }
            for &index in &entry.uses {
                assert!(
                    book.plans[index]
                        .cells
                        .iter()
                        .flatten()
                        .any(|c| c.accepts(entry.stack))
                );
            }
        }
        for id in [
            145, 149, 150, 161, 162, 164, 165, 166, 167, 169, 170, 173, 174, 175, 176, 177, 178,
            179, 206, 207, 208, 214, 452, 560, 600,
        ] {
            assert!(
                book.items
                    .iter()
                    .any(|e| e.stack.id == id && !e.recipes.is_empty()),
                "{id}"
            );
        }
    }

    #[test]
    fn shield_guide_links_all_base_colors_to_the_same_checked_decorating_plan() {
        let book = Catalog::new();
        let bare = Stack::one(rustcraft_survival::life::combat::SHIELD);
        let (index, _) = book.target(bare, None).unwrap();
        let entry = &book.items[index];
        assert_eq!(entry.recipes.len(), 2);
        let plan_index = entry.recipes[1];
        let plan = &book.plans[plan_index];
        assert!(plan.shapeless);
        assert_eq!(plan.output.shield_banner(), Some(Stack::ominous_banner()));
        assert_eq!(book.target(plan.output, Some(plan_index)), Some((index, 1)));
        let [base, flag] = [0, 1].map(|i| plan.cells[i].unwrap());
        assert!(base.accepts(Stack { meta: 335, ..bare }));
        assert!(!base.accepts(plan.output));
        for id in 4257..=4272 {
            let banner = Stack::one(id);
            let (page, _) = book.target(banner, None).unwrap();
            assert!(book.items[page].uses.contains(&plan_index));
            assert!(flag.accepts(banner));
        }
        assert!(!flag.accepts(bare));
        let mut too_many = Stack::one(4257);
        for i in [1, 2, 3, 4, 5] {
            too_many = rustcraft_survival::stations::preview([too_many, Stack::dye(i).unwrap()], i)
                .unwrap();
        }
        assert!(!flag.accepts(too_many));
    }

    #[test]
    fn firework_pages_follow_the_chosen_dye_through_the_star_fade_and_rocket() {
        let book = Catalog::new();
        let stars = book.results("Firework Star", Section::All);
        let rockets = book.results("Firework Rocket", Section::All);
        assert_eq!(stars.len(), 1);
        assert_eq!(rockets.len(), 3);
        let entry = &book.items[stars[0]];
        assert_eq!(entry.recipes.len(), 2);
        let [start, fade, launch] = Plan::fireworks();
        let pigment = start.cells[1].unwrap();
        for color in 0..16 {
            assert!(pigment.accepts(Stack::dye(color).unwrap()));
        }
        assert!(!pigment.accepts(Stack {
            meta: 15,
            ..Stack::one(351)
        }));
        assert!(fade.cells[0].unwrap().accepts(start.output));
        assert!(launch.cells[3].unwrap().accepts(fade.output));
        assert_eq!(book.target(start.output, None), Some((stars[0], 0)));
        assert_eq!(
            book.target(fade.output, Some(entry.recipes[1])),
            Some((stars[0], 1))
        );
        let (index, page) = book
            .target(
                Stack {
                    count: 1,
                    ..launch.output
                },
                Some(book.plans.len() - 1),
            )
            .unwrap();
        assert_eq!(book.items[index].recipes[page], book.plans.len() - 1);
        assert!(book.items[index].label.contains("Flight 1"));
    }

    #[test]
    fn recycling_pages_show_both_furnaces_and_accept_damaged_equipment() {
        let book = Catalog::new();
        let mut pieces = std::collections::BTreeSet::new();
        for (page, plan) in book.plans.iter().enumerate() {
            if plan.side != 1 || !matches!(plan.output.id, 371 | 452 | 606) {
                continue;
            }
            assert_eq!(plan.station(), "Furnace or blast furnace");
            assert!(!plan.cooking());
            let input = plan.cells[0].unwrap();
            let id = input.stack.id;
            assert!(pieces.insert(id));
            let (index, _) = book.target(input.stack, None).unwrap();
            assert!(book.items[index].uses.contains(&page));
            let (index, result) = book.target(plan.output, Some(page)).unwrap();
            assert_eq!(book.items[index].recipes[result], page);
            let sample = Stack {
                meta: 1,
                ..input.stack
            };
            assert_eq!(input.accepts(sample), sample.valid());
            assert_eq!(
                Furnace::result_for(sample),
                sample.valid().then_some(plan.output)
            );
        }
        assert_eq!(pieces.len(), 40);
    }

    #[test]
    fn every_displayed_layout_produces_its_advertised_stack() {
        let book = Catalog::new();
        assert_eq!(book.plans.len(), RECIPES.len() + SMELTING.len() + 4);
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
        let book = Catalog::new();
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
        let book = Catalog::new();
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
        let book = Catalog::new();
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
        let book = Catalog::new();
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
            assert_eq!(
                plan.cells[0].unwrap().stack,
                Stack::dye(15 - target as u8).unwrap()
            );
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
        let book = Catalog::new();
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
        let book = Catalog::new();
        let entry = |id| {
            book.items
                .iter()
                .find(|e| e.stack == Stack::one(id))
                .unwrap()
        };
        let gem = entry(388);
        assert_eq!(gem.recipes.len(), 3);
        for (input, station, count) in [
            (142, "Furnace or blast furnace", 1),
            (143, "Furnace or blast furnace", 1),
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
        let book = Catalog::new();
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
        let book = Catalog::new();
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
        let book = Catalog::new();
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
                assert_eq!(
                    dye.cells[1].unwrap().stack,
                    Stack::dye(15 - color as u8).unwrap()
                );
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
        let mut ids: Vec<_> = Catalog::new()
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
