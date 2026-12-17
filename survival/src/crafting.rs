use crate::{Inventory, RECIPES, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};

pub struct Recipe {
    pub width: u8,
    pub height: u8,
    pub inputs: &'static [(u16, i16)],
    pub output: Stack,
}

/// The guide shows a valid example of the very same ingredient that the
/// crafting grid matches, including recipes that need a different color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ingredient {
    pub stack: Stack,
    kind: Match,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Match {
    Exact,
    Any,
    OtherColor(u64),
    Sandstone,
    MixedPlanks,
}

impl Ingredient {
    pub(crate) const fn new(id: u16, meta: i16) -> Self {
        let mut input = Self::any(id);
        if meta >= 0 {
            input.stack.meta = meta as u64;
            input.kind = Match::Exact;
        }
        input
    }

    pub const fn any(id: u16) -> Self {
        Self {
            stack: Stack::one(id),
            kind: Match::Any,
        }
    }

    pub fn accepts(self, stack: Stack) -> bool {
        if self.kind == Match::Sandstone {
            return matches!(stack.id, 24 | 132) && stack.count > 0 && stack.meta == 0;
        }
        self.stack.id == stack.id
            && stack.count > 0
            && match self.kind {
                Match::Exact => stack.meta == self.stack.meta,
                Match::Any => true,
                Match::MixedPlanks => stack.meta < 3,
                Match::Sandstone => unreachable!(),
                Match::OtherColor(color) => stack.meta < 16 && stack.meta != color,
            }
    }

    pub fn label(self) -> String {
        match self.kind {
            Match::Sandstone => "Sandstone or Chiseled Sandstone".into(),
            Match::MixedPlanks => "Planks of at least two kinds".into(),
            Match::OtherColor(_) => {
                format!("{} of another color", item(self.stack.id).unwrap().name)
            }
            Match::Any if matches!(self.stack.id, 5 | 6 | 17 | 18 | 35 | 44 | 98 | 263 | 351) => {
                format!("Any {}", item(self.stack.id).unwrap().name)
            }
            Match::Exact if self.stack.id == 261 && self.stack.meta == 0 => {
                "Bow (undamaged, unenchanted)".into()
            }
            _ => crate::labels::name(Some(self.stack)),
        }
    }
}

impl Recipe {
    pub fn ingredient(&self, (id, meta): (u16, i16)) -> Ingredient {
        let mut input = Ingredient::new(id, meta);
        match (self.output.id, self.output.meta, id) {
            (44, 1, 24) => input.kind = Match::Sandstone,
            (44, 2, 5) => input.kind = Match::MixedPlanks,
            _ => {}
        }
        if meta < 0 && matches!(id, 171 | 355) && self.output.id == id {
            // Recoloring consumes a different shade. The guide needs a
            // valid example even when the result is the default color.
            input.kind = Match::OtherColor(self.output.meta);
            input.stack.meta = if self.output.meta == 0 { 14 } else { 0 };
        }
        input
    }

    /// A valid guide layout for recipes whose inputs depend on one another.
    pub fn example(&self, index: usize) -> Ingredient {
        let mut input = self.ingredient(self.inputs[index]);
        if input.kind == Match::MixedPlanks && index == 1 {
            input.stack.meta = 1;
        }
        input
    }

    fn fits(&self, slots: &[Option<Stack>; 9]) -> bool {
        // Uniform boards always make a species-specific slab. Mixed
        // boards retain the existing RustCraft wood slab and saved stacks.
        if self.output.id == 44 && self.output.meta == 2 {
            let mut filled = slots.iter().flatten();
            if let Some(first) = filled.next()
                && filled.all(|s| s.meta == first.meta)
            {
                return false;
            }
        }
        let w = self.width as usize;
        let h = self.height as usize;
        if w == 0 {
            let mut used = [false; 9];
            for s in slots.iter().flatten() {
                let Some(i) = self
                    .inputs
                    .iter()
                    .enumerate()
                    .position(|(i, &v)| !used[i] && self.ingredient(v).accepts(*s))
                else {
                    return false;
                };
                used[i] = true;
            }
            return used[..self.inputs.len()].iter().all(|v| *v);
        }
        for oy in 0..=3 - h {
            for ox in 0..=3 - w {
                for mirror in [false, true] {
                    if slots.iter().enumerate().all(|(i, &s)| {
                        let (x, y) = (i % 3, i / 3);
                        let ing = if (ox..ox + w).contains(&x) && (oy..oy + h).contains(&y) {
                            let col = if mirror { w - 1 - (x - ox) } else { x - ox };
                            self.inputs[(y - oy) * w + col]
                        } else {
                            (0, 0)
                        };
                        s.map_or(ing.0 == 0, |stack| self.ingredient(ing).accepts(stack))
                    }) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct CraftGrid {
    pub slots: [Option<Stack>; 9],
}

impl CraftGrid {
    pub fn result(&self, table: bool) -> Option<Stack> {
        if !table && [2, 5, 6, 7, 8].iter().any(|&i| self.slots[i].is_some()) {
            return None;
        }
        let mut it = self.slots.iter().flatten();
        if let (Some(a), Some(b), None) = (it.next(), it.next(), it.next())
            && a.id == b.id
            && a.count == 1
            && b.count == 1
        {
            let limit = item(a.id)?.wear;
            if limit > 0 && item(a.id)?.limit == 1 {
                let remaining = limit.saturating_sub(a.damage())
                    + limit.saturating_sub(b.damage())
                    + limit / 10;
                return Some(Stack {
                    id: a.id,
                    meta: u64::from(limit.saturating_sub(remaining)),
                    count: 1,
                });
            }
        }
        RECIPES
            .iter()
            .find(|r| r.fits(&self.slots))
            .map(|r| r.output)
    }

    /// Moves one recipe result into the player inventory as an indivisible action.
    pub fn collect(&mut self, table: bool, inv: &mut Inventory) -> Option<Stack> {
        let out = self.result(table)?;
        let mut after = inv.clone();
        if after.insert(out).is_some() {
            return None;
        }
        self.consume_ingredients();
        *inv = after;
        Some(out)
    }

    /// Leave the recipe intact unless the entire result fits on the cursor.
    pub(crate) fn take_result(&mut self, table: bool, cursor: &mut Option<Stack>) -> Option<Stack> {
        let out = self.result(table)?;
        let mut stack = out;
        if let Some(held) = *cursor {
            if !held.matches(out) {
                return None;
            }
            stack.count = held.count.checked_add(out.count)?;
        }
        if !stack.valid() {
            return None;
        }
        self.consume_ingredients();
        *cursor = Some(stack);
        Some(out)
    }

    fn consume_ingredients(&mut self) {
        for slot in &mut self.slots {
            if let Some(ingredient) = take_one(slot)
                && ingredient.id == 335
            {
                *slot = Some(Stack::one(325));
            }
        }
    }
}
