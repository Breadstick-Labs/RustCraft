//! Read-only views of the shared crafting and furnace registries.
use rustcraft_survival::{RECIPES, Recipe, SMELTING, Stack, creative, item, labels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ingredient {
    pub stack: Stack,
    any: bool,
}

impl Ingredient {
    pub fn label(self) -> String {
        if self.any && matches!(self.stack.id, 6 | 17 | 18 | 35 | 44 | 98 | 263 | 351) {
            format!("Any {}", item(self.stack.id).unwrap().name)
        } else {
            labels::name(Some(self.stack))
        }
    }

    pub fn accepts(self, stack: Stack) -> bool {
        self.stack.id == stack.id && (self.any || self.stack.meta == stack.meta)
    }
}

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
        for (i, &(id, meta)) in r.inputs.iter().enumerate() {
            if id != 0 {
                cells[i / stride * 3 + i % stride] = Some(Ingredient {
                    stack: Stack {
                        id,
                        count: 1,
                        meta: meta.max(0) as u64,
                    },
                    any: meta < 0,
                });
            }
        }
        Self {
            output: r.output,
            cells,
            side,
            shapeless,
        }
    }

    fn smelt(&(id, output): &(u16, Stack)) -> Self {
        let mut cells = [None; 9];
        cells[0] = Some(Ingredient {
            stack: Stack::one(id),
            any: true,
        });
        Self {
            output,
            cells,
            side: 1,
            shapeless: false,
        }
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
        for &input in self.cells.iter().flatten() {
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
    pub fn new() -> Self {
        let plans: Vec<_> = RECIPES
            .iter()
            .map(Plan::craft)
            .chain(SMELTING.iter().map(Plan::smelt))
            .collect();
        let mut stacks: Vec<_> = creative::PALETTE
            .iter()
            .map(|&(id, meta)| (id, u64::from(meta)))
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
    fn every_displayed_layout_produces_its_advertised_stack() {
        let book = Catalog::new();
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
    fn wildcard_ingredients_alternatives_and_uses_are_navigable() {
        let book = Catalog::new();
        let entry = |id, meta| {
            book.items
                .iter()
                .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
                .unwrap()
        };
        assert_eq!(entry(50, 0).recipes.len(), 2);
        let planks = entry(5, 0).recipes[0];
        for tree in 0..=2 {
            assert!(entry(17, tree).uses.contains(&planks));
        }
        assert_eq!(book.plans[planks].cells[0].unwrap().label(), "Any Log");
        let pick = &book.plans[entry(270, 0).recipes[0]];
        assert_eq!(pick.side, 3);
        assert_eq!(
            pick.ingredients()
                .iter()
                .map(|(i, n)| (i.stack.id, *n))
                .collect::<Vec<_>>(),
            [(5, 3), (280, 2)]
        );
        assert!(book.items.iter().all(|e| !e.label.contains('?')));
    }
}
