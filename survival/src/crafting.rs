use crate::{Inventory, RECIPES, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};

pub struct Recipe {
    pub width: u8,
    pub height: u8,
    pub inputs: &'static [(u16, i16)],
    pub output: Stack,
}

fn accepts(ingredient: (u16, i16), slot: Option<Stack>) -> bool {
    match slot {
        Some(s) => {
            s.count > 0
                && s.id == ingredient.0
                && (ingredient.1 < 0 || s.meta == ingredient.1 as u64)
        }
        None => ingredient.0 == 0,
    }
}

impl Recipe {
    fn fits(&self, slots: &[Option<Stack>; 9]) -> bool {
        let w = self.width as usize;
        let h = self.height as usize;
        if w == 0 {
            let mut used = [false; 9];
            for s in slots.iter().flatten() {
                let Some(i) = self
                    .inputs
                    .iter()
                    .enumerate()
                    .position(|(i, &v)| !used[i] && accepts(v, Some(*s)))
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
                        accepts(ing, s)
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
