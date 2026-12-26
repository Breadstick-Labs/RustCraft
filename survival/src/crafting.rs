use crate::{Inventory, Pack, RECIPES, Slot, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod harness;
pub(crate) mod horse_dye;
mod pottery;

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
    Sandstone { cut: bool },
    RedSandstone { cut: bool },
    Quartz,
    Purpur,
    Sand,
    Cobble,
    MixedPlanks,
    Charcoal,
    CampfireWood,
    CoalOrCharcoal,
    SoulFuel,
    Logs,
    PotSide,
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

    pub(crate) const fn smelting(id: u16, meta: i16) -> Self {
        let mut input = Self::new(id, meta);
        if matches!(id, 17 | 151..=153) && meta < 0 {
            input.kind = Match::Charcoal;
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
        if self.kind == Match::PotSide {
            return pottery::accepts(stack);
        }
        if self.kind == Match::Logs {
            return stack.count > 0 && matches!(stack.id, 17 | 151..=153) && stack.meta < 12;
        }
        if self.kind == Match::CampfireWood {
            return matches!(stack.id, 17 | 151..=153) && stack.meta < 12 && stack.count > 0;
        }
        if self.kind == Match::SoulFuel {
            return matches!(stack.id, 88 | 4231) && stack.meta == 0 && stack.count > 0;
        }
        if let Match::Sandstone { cut } = self.kind {
            return (matches!(stack.id, 24 | 132) || (cut && stack.id == 130))
                && stack.count > 0
                && stack.meta == 0;
        }
        if let Match::Sand | Match::Cobble | Match::Purpur = self.kind {
            return stack.count > 0
                && match self.kind {
                    Match::Purpur => matches!((stack.id, stack.meta), (4148 | 4149, 0)),
                    Match::Sand => matches!((stack.id, stack.meta), (12 | 163, 0)),
                    Match::Cobble => matches!((stack.id, stack.meta), (4, 0) | (167, 1) | (174, 3)),
                    _ => unreachable!(),
                };
        }
        self.stack.id == stack.id
            && stack.count > 0
            && match self.kind {
                Match::Exact => stack.meta == self.stack.meta,
                Match::Any if matches!(self.stack.id, 5 | 138) => {
                    rustcraft_voxel::wood::get(stack.meta).is_some()
                }
                Match::Any if matches!(self.stack.id, 344 | 346 | 722) => stack.valid(),
                Match::Any => true,
                Match::CoalOrCharcoal => stack.meta <= 1,
                Match::Charcoal => stack.meta < 10,
                Match::MixedPlanks => rustcraft_voxel::wood::get(stack.meta).is_some(),
                Match::RedSandstone { cut } => {
                    matches!(stack.meta, 1 | 2) || (cut && stack.meta == 3)
                }
                Match::Quartz => stack.meta <= 2,
                Match::CampfireWood
                | Match::SoulFuel
                | Match::Sandstone { .. }
                | Match::Logs
                | Match::PotSide
                | Match::Sand
                | Match::Cobble
                | Match::Purpur => {
                    unreachable!()
                }
                Match::OtherColor(color) => stack.meta < 16 && stack.meta != color,
            }
    }

    /// Distinct example boards in a diagram belong to one mixed requirement.
    pub fn requirement(mut self) -> Self {
        if self.kind == Match::MixedPlanks {
            self.stack.meta = 0;
        }
        self
    }

    /// A single species can fill only part of a mixed recipe, even when
    /// the boards are split across several slots or carried on the cursor.
    pub fn available(self, needed: usize, stacks: impl Iterator<Item = Stack>) -> usize {
        let mut first = None;
        let mut mixed = false;
        let mut total = 0;
        for stack in stacks.filter(|&s| self.accepts(s)) {
            total += usize::from(stack.count);
            mixed |= *first.get_or_insert(stack.meta) != stack.meta;
        }
        if self.kind == Match::MixedPlanks && !mixed {
            total.min(needed.saturating_sub(1))
        } else {
            total
        }
    }

    pub fn label(self) -> String {
        match self.kind {
            Match::Sandstone { cut: false } => "Sandstone or Chiseled Sandstone".into(),
            Match::Sandstone { cut: true } => {
                "Sandstone, Cut Sandstone or Chiseled Sandstone".into()
            }
            Match::CoalOrCharcoal => "Coal or Charcoal".into(),
            Match::CampfireWood => "Any log, stem, wood or hyphae, including stripped".into(),
            Match::SoulFuel => "Soul Sand or Soul Soil".into(),
            Match::Charcoal => format!("Any Overworld {}", item(self.stack.id).unwrap().name),
            Match::PotSide => "Brick or Pottery Sherd".into(),
            Match::Logs => "Any log, stem, wood or hyphae (including stripped)".into(),
            Match::Purpur => "Purpur Block or Purpur Pillar".into(),
            Match::Quartz => "Block of Quartz, Chiseled Quartz Block or Quartz Pillar".into(),
            Match::RedSandstone { cut: false } => "Red Sandstone or Chiseled Red Sandstone".into(),
            Match::RedSandstone { cut: true } => {
                "Red Sandstone, Cut Red Sandstone or Chiseled Red Sandstone".into()
            }
            Match::Sand => "Sand or Red Sand".into(),
            Match::Cobble => "Cobblestone, Cobbled Deepslate or Blackstone".into(),
            Match::Any if self.stack.id == 138 => "Any Wooden Slab".into(),
            Match::MixedPlanks => "Planks of at least two kinds".into(),
            Match::OtherColor(_) => {
                format!("{} of another color", item(self.stack.id).unwrap().name)
            }
            Match::Any if self.stack.id == 138 => "Any Wooden Slab".into(),
            Match::Any
                if matches!(
                    self.stack.id,
                    5 | 6 | 17 | 18 | 35 | 44 | 98 | 263 | 344 | 351
                ) =>
            {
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
            // A carrot on a stick consumes even a worn or enchanted rod.
            (643, 0, 346) => input.kind = Match::Any,
            (4246 | 4247, 0, 17) => input.kind = Match::CampfireWood,
            (385 | 4246, 0, 263) => input.kind = Match::CoalOrCharcoal,
            (4247, 0, 88) => input.kind = Match::SoulFuel,
            (44, 1, 24) => input.kind = Match::Sandstone { cut: false },
            (140, 3, 24) => input.kind = Match::Sandstone { cut: true },
            (164 | 165, 6, 162) => input.kind = Match::Quartz,
            (164, 9, 163) => input.kind = Match::RedSandstone { cut: false },
            (165, 8, 163) => input.kind = Match::RedSandstone { cut: true },
            (4150 | 4151, 0, 4148) => input.kind = Match::Purpur,
            (4328, 0, 336) => input.kind = Match::PotSide,
            (4295, 0, 17) => input.kind = Match::Logs,
            (46, 0, 12) => input.kind = Match::Sand,
            (61 | 272..=275 | 291 | 379, 0, 4) => input.kind = Match::Cobble,
            (44, 2, 5) | (53, 0, 5) => input.kind = Match::MixedPlanks,
            _ => {}
        }
        if meta < 0 && matches!(id, 35 | 147 | 148 | 171 | 355 | 708) && self.output.id == id {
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
        if input.kind == Match::MixedPlanks && matches!((self.output.id, index), (44, 1) | (53, 0))
        {
            input.stack.meta = 1;
        }
        input
    }

    fn fits(&self, slots: &[Option<Stack>; 9]) -> bool {
        // Preserve the historical wood slab and stair outputs for mixed
        // boards only. Uniform boards always use the matching species.
        if matches!((self.output.id, self.output.meta), (44, 2) | (53, 0)) {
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

pub(crate) fn container_item(ingredient: Stack) -> Option<Stack> {
    match ingredient.id {
        335 => Some(Stack::one(325)),
        620 => Some(Stack::one(374)),
        // A crafter ejects the template as well as the new copy.
        4257..=4272 if ingredient.banner_layers().next().is_some() => Some(Stack {
            count: 1,
            ..ingredient
        }),
        _ => None,
    }
}

impl CraftGrid {
    pub fn result(&self, table: bool) -> Option<Stack> {
        if !table && [2, 5, 6, 7, 8].iter().any(|&i| self.slots[i].is_some()) {
            return None;
        }
        if self
            .slots
            .iter()
            .flatten()
            .any(|s| s.id == crate::life::horses::Armor::Leather as u16)
            || (self.slots.iter().flatten().any(|s| s.id == 703)
                && self.slots.iter().flatten().any(|s| s.dye_color().is_some()))
        {
            return horse_dye::mix(&self.slots);
        }
        if let Some(&shell) = self.slots.iter().flatten().find(|s| s.is_shulker_box()) {
            let dye = self
                .slots
                .iter()
                .flatten()
                .find(|s| !s.is_shulker_box())?
                .dye_color()?;
            return (self.slots.iter().flatten().count() == 2 && shell.valid()).then(|| Stack {
                id: 4353 - u16::from(dye),
                ..shell
            });
        }
        let mut it = self.slots.iter().flatten();
        if let (Some(&a), Some(&b), None) = (it.next(), it.next(), it.next())
            && a.id == b.id
        {
            if a.is_banner() && a.valid() && b.valid() {
                return match (a.banner_layers().count(), b.banner_layers().count()) {
                    (1..=6, 0) => Some(Stack { count: 1, ..a }),
                    (0, 1..=6) => Some(Stack { count: 1, ..b }),
                    _ => None,
                };
            }
            if a.count == 1
                && b.count == 1
                && let (Some(first), Some(second)) = (a.durability(), b.durability())
                && first.remaining != 0
                && second.remaining != 0
            {
                let remaining = first.remaining + second.remaining + first.total / 20;
                return Some(Stack {
                    id: a.id,
                    meta: u64::from(first.total.saturating_sub(remaining)),
                    count: 1,
                });
            }
        }
        let recipe = RECIPES.iter().find(|r| r.fits(&self.slots))?;
        if recipe.output.id == 4328 {
            pottery::craft(&self.slots)
        } else {
            Some(recipe.output)
        }
    }

    /// Moves one recipe result into the player inventory as an indivisible action.
    pub fn collect(&mut self, table: bool, inv: &mut Inventory) -> Option<Stack> {
        let out = self.result(table)?;
        let mut after = inv.clone();
        if after.insert(out).is_some() {
            return None;
        }
        self.consume_ingredients(&mut after)?;
        *inv = after;
        Some(out)
    }

    /// The result already has its destination in the candidate inventory.
    /// An emptied ingredient cell holds its own container. For stacked bottles,
    /// reserve room in the pack before committing any changes to the grid.
    fn consume_ingredients(&mut self, after: &mut Inventory) -> Option<()> {
        let mut slots = self.slots;
        let mut glass = 0;
        for slot in &mut slots {
            // A banner copy leaves the patterned stack in its own grid cell.
            if slot.is_some_and(|s| s.is_banner() && s.banner_layers().next().is_some()) {
                continue;
            }
            if let Some(empty) = take_one(slot).and_then(container_item) {
                if slot.is_none() {
                    *slot = Some(empty);
                } else {
                    // Milk buckets are unstackable.
                    glass += 1;
                }
            }
        }
        if glass > 0
            && after
                .insert(Stack {
                    count: glass,
                    ..Stack::one(374)
                })
                .is_some()
        {
            return None;
        }
        self.slots = slots;
        Some(())
    }
}

impl Pack {
    /// A drag or a number key chooses exactly one result slot. Include
    /// returned containers in the same transaction as a cursor pickup.
    pub(crate) fn take_result(&mut self, table: bool, target: Option<Slot>) -> Option<Stack> {
        let out = self.grid.result(table)?;
        let mut after = self.items.clone();
        let mut cursor = self.cursor;
        let dest = match target {
            None => &mut cursor,
            Some(Slot::Belt(i)) => after.belt.get_mut(usize::from(i))?,
            Some(Slot::Bag(i)) => after.bag.get_mut(usize::from(i))?,
            _ => return None,
        };
        let mut stack = out;
        if let Some(held) = *dest {
            if !held.matches(out) {
                return None;
            }
            stack.count = held.count.checked_add(out.count)?;
        }
        if !stack.valid() {
            return None;
        }
        *dest = Some(stack);
        self.grid.consume_ingredients(&mut after)?;
        self.cursor = cursor;
        self.items = after;
        Some(out)
    }
}
