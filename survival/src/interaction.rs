use crate::{CraftGrid, Furnace, Inventory, ItemSet, Stack, item};
use serde::{Deserialize, Serialize};

/// The host applies one click against the player's live inventory and the open station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Belt(u8),
    Bag(u8),
    Grid(u8),
    CraftResult,
    Fuel,
    SmeltInput,
    SmeltResult,
    Chest(u8),
    Brew(u8),
    Armor(u8),
}

impl Slot {
    /// An older visitor can own a known item whose smelting result is new.
    /// Check deposits against the recipe, but always allow taking it back.
    pub(crate) fn visible_product(self, items: ItemSet, stack: Stack) -> bool {
        self != Self::SmeltInput
            || items == ItemSet::Current
            || Furnace::result_for(stack).is_none_or(|out| items.allows(out))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pack {
    pub items: Inventory,
    pub grid: CraftGrid,
    pub cursor: Option<Stack>,
}

impl Pack {
    pub(crate) fn craft_click(
        &mut self,
        items: ItemSet,
        slot: Slot,
        right: bool,
        table: bool,
        journal: &mut crate::progress::Progress,
    ) {
        if matches!(slot, Slot::CraftResult) {
            if self.grid.result(table).is_some_and(|s| !items.allows(s)) {
                return;
            }
            if let Some(output) = self.grid.collect(table, &mut self.items) {
                journal.crafted(output.id, output.count);
            }
        } else {
            self.click_for(items, slot, right, table, None);
        }
    }
    pub fn click(
        &mut self,
        slot: Slot,
        secondary: bool,
        table: bool,
        furnace: Option<&mut Furnace>,
    ) -> bool {
        self.click_for(ItemSet::Current, slot, secondary, table, furnace)
    }
    pub(crate) fn click_for(
        &mut self,
        items: ItemSet,
        slot: Slot,
        secondary: bool,
        table: bool,
        furnace: Option<&mut Furnace>,
    ) -> bool {
        let dest = match slot {
            Slot::Belt(i) => self.items.belt.get_mut(i as usize),
            Slot::Bag(i) => self.items.bag.get_mut(i as usize),
            Slot::Grid(i) if table || [0, 1, 3, 4].contains(&i) => {
                self.grid.slots.get_mut(i as usize)
            }
            Slot::CraftResult => return self.grid.collect(table, &mut self.items).is_some(),
            Slot::Fuel => furnace.map(|f| &mut f.fuel),
            Slot::SmeltInput => {
                let Some(f) = furnace else { return false };
                if self
                    .cursor
                    .is_some_and(|hand| !slot.visible_product(items, hand))
                {
                    return false;
                }
                let previous = f.input;
                let moved = Self::transfer_for(items, &mut self.cursor, &mut f.input, secondary);
                f.input_changed(previous);
                return moved;
            }
            Slot::SmeltResult => {
                let Some(f) = furnace else { return false };
                let Some(out) = f.output else { return false };
                f.output = self.items.insert_for(items, out);
                return f.output != Some(out);
            }
            _ => None,
        };
        let Some(dest) = dest else { return false };
        Self::transfer_for(items, &mut self.cursor, dest, secondary)
    }
    pub fn transfer(cursor: &mut Option<Stack>, dest: &mut Option<Stack>, secondary: bool) -> bool {
        Self::transfer_for(ItemSet::Current, cursor, dest, secondary)
    }
    pub(crate) fn transfer_for(
        items: ItemSet,
        cursor: &mut Option<Stack>,
        dest: &mut Option<Stack>,
        secondary: bool,
    ) -> bool {
        if cursor.iter().chain(dest.iter()).any(|&s| !items.allows(s)) {
            return false;
        }
        if let Some(mut hand) = *cursor {
            if let Some(target) = dest
                && !hand.matches(*target)
            {
                // Place one may arrive after a different stack fills the
                // destination. Only a whole-stack gesture can swap it.
                if secondary {
                    return false;
                }
                std::mem::swap(dest, cursor);
                return true;
            }
            let Some(def) = item(hand.id) else {
                return false;
            };
            let target_count = dest.map_or(0, |s| s.count);
            let transfer = items
                .limit(def)
                .saturating_sub(target_count)
                .min(if secondary { 1 } else { hand.count });
            if transfer == 0 {
                return false;
            }
            *dest = Some(Stack {
                count: target_count + transfer,
                ..hand
            });
            hand.count -= transfer;
            *cursor = (hand.count > 0).then_some(hand);
        } else if let Some(mut target) = *dest {
            let transfer = if secondary {
                target.count.div_ceil(2)
            } else {
                target.count
            };
            *cursor = Some(Stack {
                count: transfer,
                ..target
            });
            target.count -= transfer;
            *dest = (target.count > 0).then_some(target);
        } else {
            return false;
        }
        true
    }

    /// Return carried crafting ingredients on close. Any overflow becomes a world drop.
    pub fn close(&mut self) -> Vec<Stack> {
        self.close_for(ItemSet::Current)
    }
    pub(crate) fn close_for(&mut self, items: ItemSet) -> Vec<Stack> {
        self.grid
            .slots
            .iter_mut()
            .chain(std::iter::once(&mut self.cursor))
            .filter_map(Option::take)
            .filter_map(|s| self.items.insert_for(items, s))
            .collect()
    }

    pub fn death_drops(&mut self) -> Vec<Stack> {
        self.items
            .belt
            .iter_mut()
            .chain(&mut self.items.bag)
            .chain(&mut self.grid.slots)
            .chain(std::iter::once(&mut self.cursor))
            .filter_map(Option::take)
            .collect()
    }
}
