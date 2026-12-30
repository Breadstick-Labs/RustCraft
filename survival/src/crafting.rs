use crate::{Inventory, Pack, RECIPES, Slot, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[cfg(test)]
mod harness;
pub(crate) mod horse_dye;
mod pottery;
pub(crate) use pottery::pot_designs;

/// Compiled from stable variant keys. Its first member is the guide example.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IngredientGroup {
    pub key: &'static str,
    pub(crate) members: &'static [(u16, u16)],
    label: &'static str,
}

impl IngredientGroup {
    /// Exact one-piece inputs, with menu aliases expanded. The first
    /// variant is also the guide's illustrated example.
    pub fn variants(&self) -> impl ExactSizeIterator<Item = Stack> + '_ {
        self.members
            .iter()
            .map(|&(id, token)| crate::creative::resolve(id, token))
    }

    fn accepts(&self, stack: Stack) -> bool {
        stack.count != 0 && self.variants().any(|s| stack.matches(s))
    }

    fn label(&self) -> String {
        if !self.label.is_empty() {
            return self.label.to_owned();
        }
        let mut names = self
            .variants()
            .map(|s| crate::labels::name(Some(s)))
            .collect::<Vec<_>>();
        let last = names.pop().expect("validated ingredient group");
        format!("{} or {last}", names.join(", "))
    }
}

include!(concat!(env!("OUT_DIR"), "/groups.rs"));

pub struct Recipe {
    pub key: RecipeKey,
    pub(crate) groups: &'static [usize],
    pub width: u8,
    pub height: u8,
    pub inputs: &'static [(u16, i16)],
    pub output: Stack,
}

/// The source row survives reordering, a revised layout and a new output.
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct RecipeKey(pub(crate) &'static str);

impl RecipeKey {
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

pub fn recipe_by_key(key: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|recipe| recipe.key.as_str() == key)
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
    Group(&'static IngredientGroup),
    MixedPlanks,
    Dye,
    BareShield,
    ShieldBanner,
    Charcoal,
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

    /// Choose a sample pigment without making its color a requirement.
    pub fn any_dye(example: u8) -> Option<Self> {
        Some(Self {
            stack: Stack::dye(example)?,
            kind: Match::Dye,
        })
    }

    /// The guide accepts the same bare shield and representable banner
    /// designs as the crafting grid, regardless of wear or enchantments.
    pub fn shield_materials() -> [Self; 2] {
        [
            Self {
                stack: Stack::one(crate::life::combat::SHIELD),
                kind: Match::BareShield,
            },
            Self {
                stack: Stack::ominous_banner(),
                kind: Match::ShieldBanner,
            },
        ]
    }

    pub fn accepts(self, stack: Stack) -> bool {
        self.matches(stack) && stack.valid()
    }

    pub(crate) fn rule(self) -> &'static str {
        match self.kind {
            Match::Exact => "exact",
            Match::Dye => "dye",
            Match::BareShield => "bare_shield",
            Match::ShieldBanner => "shield_banner",
            Match::Any => "any",
            Match::Charcoal => "overworld_wood",
            Match::MixedPlanks => "mixed_planks",
            Match::OtherColor(_) => "other_color",
            Match::Group(_) => "group",
            Match::PotSide => "pot_side",
        }
    }

    fn matches(self, stack: Stack) -> bool {
        if self.kind == Match::ShieldBanner {
            return stack.is_banner()
                && Stack::one(crate::life::combat::SHIELD)
                    .decorate_shield(stack)
                    .is_some();
        }
        if self.kind == Match::Dye {
            return stack.dye_color().is_some();
        }
        if self.kind == Match::PotSide {
            return pottery::accepts(stack);
        }
        if let Match::Group(group) = self.kind {
            return group.accepts(stack);
        }
        self.stack.id == stack.id
            && stack.count > 0
            && match self.kind {
                Match::Exact => stack.meta == self.stack.meta,
                Match::BareShield => stack.shield_bits() == 0,
                Match::Any if matches!(self.stack.id, 5 | 138) => {
                    rustcraft_voxel::wood::get(stack.meta).is_some()
                }
                Match::Any => true,
                Match::Charcoal => stack.meta < 10,
                Match::MixedPlanks => rustcraft_voxel::wood::get(stack.meta).is_some(),
                Match::OtherColor(output) => stack.meta < 16 && stack.meta != output,
                Match::Group(_) | Match::PotSide | Match::Dye | Match::ShieldBanner => {
                    unreachable!()
                }
            }
    }

    /// All choices shown in the guide, in definition order.
    pub fn group(self) -> Option<&'static IngredientGroup> {
        if let Match::Group(group) = self.kind {
            Some(group)
        } else {
            None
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
            Match::Group(group) => group.label(),
            Match::Charcoal => format!("Any Overworld {}", item(self.stack.id).unwrap().name),
            Match::PotSide => "Brick or Pottery Sherd".into(),
            Match::Dye => "Any Dye".into(),
            Match::BareShield => "Undecorated Shield".into(),
            Match::ShieldBanner => "Banner of any base color".into(),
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
        for &index in self.groups {
            let group = &INGREDIENT_GROUPS[index];
            let (example, variant) = group.members[0];
            if id == example {
                input.kind = Match::Group(group);
                input.stack = crate::creative::resolve(example, variant);
                return input;
            }
        }
        // Component-aware recipes and cross-cell constraints need predicates.
        match (self.output.id, self.output.meta, id) {
            (643, 0, 346) => input.kind = Match::Any,
            (4328, 0, 336) => input.kind = Match::PotSide,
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
                    .position(|(i, &v)| !used[i] && self.ingredient(v).matches(*s))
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
                        s.map_or(ing.0 == 0, |stack| self.ingredient(ing).matches(stack))
                    }) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Index the exact same ingredient definitions that drive the guide. The
/// shortest matching list is sufficient because every occupied cell must
/// participate. Lists retain source priority for overlapping recipes.
fn candidates(slots: &[Option<Stack>; 9]) -> impl Iterator<Item = &'static Recipe> {
    type Index = BTreeMap<(usize, u16), Vec<usize>>;
    static INDEX: LazyLock<Index> = LazyLock::new(|| {
        let mut index = Index::new();
        for (i, recipe) in RECIPES.iter().enumerate() {
            let cells = recipe.inputs.iter().filter(|pair| pair.0 != 0).count();
            let mut add = |id| {
                let bucket = index.entry((cells, id)).or_default();
                if bucket.last() != Some(&i) {
                    bucket.push(i);
                }
            };
            for &input in recipe.inputs.iter().filter(|pair| pair.0 != 0) {
                match recipe.ingredient(input).kind {
                    Match::Group(group) => group.members.iter().for_each(|&(id, _)| add(id)),
                    Match::PotSide => pottery::MATERIALS.into_iter().for_each(&mut add),
                    _ => add(input.0),
                }
            }
        }
        index
    });
    let cells = slots.iter().flatten().count();
    slots
        .iter()
        .flatten()
        .map(|s| INDEX.get(&(cells, s.id)).map_or(&[][..], Vec::as_slice))
        .min_by_key(|rows| rows.len())
        .unwrap_or_default()
        .iter()
        .map(|&index| &RECIPES[index])
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct CraftGrid {
    pub slots: [Option<Stack>; 9],
}

pub(crate) fn container_item(ingredient: Stack, output: Stack) -> Option<Stack> {
    match ingredient.id {
        335 => Some(Stack::one(325)),
        620 => Some(Stack::one(374)),
        // A crafter ejects the template as well as the new copy.
        4257..=4272 if output.is_banner() && ingredient.banner_layers().next().is_some() => {
            Some(Stack {
                count: 1,
                ..ingredient
            })
        }
        _ => None,
    }
}

impl CraftGrid {
    fn pair(&self) -> Option<(Stack, Stack)> {
        let mut cells = self.slots.iter().flatten().copied();
        let (a, b) = (cells.next()?, cells.next()?);
        cells.next().is_none().then_some((a, b))
    }

    fn shield_inputs(&self) -> Option<(Stack, Stack)> {
        let (a, b) = self.pair()?;
        match (a.id, b.id) {
            (crate::life::combat::SHIELD, _) if b.is_banner() => Some((a, b)),
            (_, crate::life::combat::SHIELD) if a.is_banner() => Some((b, a)),
            _ => None,
        }
    }

    /// Explain a rejected decoration next to the empty output slot.
    pub fn shield_hint(&self) -> Option<&'static str> {
        if let Some((a, b)) = self.pair()
            && a.shield_bits() != 0
            && b.shield_bits() != 0
            && a.shield_bits() != b.shield_bits()
        {
            return Some(
                "Repair with plain planks at an anvil, or use a shield with the same design.",
            );
        }
        let (shield, banner) = self.shield_inputs()?;
        if shield.shield_bits() != 0 {
            return Some("Use a shield without a banner.");
        }
        shield.decorate_shield(banner).is_none().then_some(
            "Use up to three pattern colors for five layers, or two for six. Wash off a layer at a cauldron.",
        )
    }

    pub fn result(&self, table: bool) -> Option<Stack> {
        if self.slots.iter().flatten().any(|stack| !stack.valid()) {
            return None;
        }
        if !table && [2, 5, 6, 7, 8].iter().any(|&i| self.slots[i].is_some()) {
            return None;
        }
        if self
            .slots
            .iter()
            .flatten()
            .any(|s| s.id == 358 && s.meta != 0 || s.marked_route())
        {
            // One filled map plus one blank per occupied ingredient slot.
            // Consume the original with the blanks, then return all copies
            // with the same sheet or destination. No new chart is allocated.
            let mut source = None;
            let mut blanks = 0;
            for &s in self.slots.iter().flatten() {
                if s.id == 358 && s.meta == 0 {
                    blanks += 1;
                } else if source.is_none() && (s.id == 358 || s.marked_route()) {
                    source = Some(s);
                } else {
                    return None;
                }
            }
            return (blanks > 0).then_some(Stack {
                count: 1 + blanks,
                ..source?
            });
        }
        if self
            .slots
            .iter()
            .flatten()
            .any(|s| s.id == crate::life::horses::Armor::Leather as u16)
            || (self
                .slots
                .iter()
                .flatten()
                .any(|s| matches!(s.id, 298..=301 | 703))
                && self.slots.iter().flatten().any(|s| s.dye_color().is_some()))
        {
            return horse_dye::mix(&self.slots);
        }
        if self
            .slots
            .iter()
            .flatten()
            .any(|s| matches!(s.id, 289 | 843))
            && let Some(out) = crate::fireworks::craft(&self.slots)
        {
            return Some(out);
        }
        // Like the other recipes that carry components forward, changing
        // a color must produce a different stack. Keep storage tickets
        // and bundle weight while rejecting a redundant dye before spending it.
        if let Some(&base) = self
            .slots
            .iter()
            .flatten()
            .find(|s| s.is_cushion() || s.is_bundle() || s.is_shulker_box())
        {
            let dye = self.slots.iter().flatten().find_map(|s| s.dye_color())?;
            let first = if base.is_cushion() {
                815
            } else if base.is_bundle() {
                796
            } else {
                4353
            };
            let id = first - u16::from(dye);
            return (self.slots.iter().flatten().count() == 2 && id != base.id).then_some(Stack {
                id,
                count: 1,
                ..base
            });
        }
        if let Some((shield, banner)) = self.shield_inputs() {
            return shield.decorate_shield(banner);
        }
        if let Some((a, b)) = self.pair()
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
                    meta: u64::from(first.total.saturating_sub(remaining))
                        | a.repair_face(b)?.shield_bits(),
                    count: 1,
                });
            }
        }
        let recipe = candidates(&self.slots).find(|r| r.fits(&self.slots))?;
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
        self.consume_ingredients(&mut after, out)?;
        *inv = after;
        Some(out)
    }

    /// The result already has its destination in the candidate inventory.
    /// An emptied ingredient cell holds its own container. For stacked bottles,
    /// reserve room in the pack before committing any changes to the grid.
    fn consume_ingredients(&mut self, after: &mut Inventory, output: Stack) -> Option<()> {
        let mut slots = self.slots;
        let mut glass = 0;
        for slot in &mut slots {
            // A banner copy leaves the patterned stack in its own grid cell.
            if output.is_banner()
                && slot.is_some_and(|s| s.is_banner() && s.banner_layers().next().is_some())
            {
                continue;
            }
            if let Some(empty) = take_one(slot).and_then(|s| container_item(s, output)) {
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
    /// All player gestures use the same evidence. A pair of tools is
    /// consumed by the transfer, so remember it before taking the output.
    pub(crate) fn craft_to(
        &mut self,
        table: bool,
        target: crate::stonecutting::Target,
        journal: &mut crate::progress::Progress,
    ) -> bool {
        use crate::stonecutting::Target;
        let pair = self.grid.pair();
        let result = match target {
            Target::Inventory => self.grid.collect(table, &mut self.items),
            Target::Cursor => self.take_result(table, None),
            Target::Slot(slot) => self.take_result(table, Some(slot)),
        };
        let Some(out) = result else { return false };
        if let Some((a, b)) = pair
            && a.id == out.id
            && b.id == out.id
            && out.durability().is_some()
        {
            journal.record_output(out.id, out.count);
        } else {
            journal.crafted_stack(out);
        }
        true
    }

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
        self.grid.consume_ingredients(&mut after, out)?;
        self.cursor = cursor;
        self.items = after;
        Some(out)
    }
}
