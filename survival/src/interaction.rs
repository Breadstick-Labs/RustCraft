use crate::{CraftGrid, Furnace, Inventory, Stack, life::Command};
use serde::{Deserialize, Serialize};

/// The host applies one click against the player's live inventory and the open station.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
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
    Offhand,
}

impl Slot {
    pub(crate) fn single_item(self, stack: Stack) -> bool {
        matches!(self, Self::Brew(0..=2) | Self::Armor(_)) || self == Self::Fuel && stack.id == 325
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pack {
    pub items: Inventory,
    pub grid: CraftGrid,
    // The first named packs already distinguished an empty hand (null)
    // from a missing cursor record. A stack can be mid-transfer here.
    #[serde(deserialize_with = "Option::deserialize")]
    pub cursor: Option<Stack>,
}

impl Pack {
    fn personal_slot(&self, slot: Slot) -> Option<&Option<Stack>> {
        match slot {
            Slot::Belt(i) => self.items.belt.get(usize::from(i)),
            Slot::Bag(i) => self.items.bag.get(usize::from(i)),
            _ => None,
        }
    }

    /// Bind a personal pack click to the two stacks visible to its sender.
    pub fn guarded_click(&self, slot: Slot, right: bool) -> Option<Command> {
        Some(Command::PackClick {
            slot,
            right,
            expected: *self.personal_slot(slot)?,
            cursor: self.cursor,
        })
    }

    pub(crate) fn matches_click(&self, cmd: Command) -> bool {
        matches!(cmd, Command::PackClick { slot, expected, cursor, .. }
            if self.cursor == cursor && self.personal_slot(slot) == Some(&expected))
    }

    /// Only the host has the private contents needed to resolve this click.
    pub(crate) fn bundle_gesture(cursor: Option<Stack>, slot: Option<Stack>, right: bool) -> bool {
        cursor.is_some_and(Stack::is_bundle) && slot.is_some() != right
            || slot.is_some_and(Stack::is_bundle) && cursor.is_some() != right
    }

    /// Apply the ordinary transfer to live stacks only. A delayed or
    /// rejected gesture cannot supply either of the transferred stacks.
    pub fn apply_guarded_click(&mut self, cmd: Command) -> bool {
        let Command::PackClick {
            slot,
            right,
            expected,
            cursor,
        } = cmd
        else {
            return false;
        };
        self.matches_click(cmd)
            && !Self::bundle_gesture(cursor, expected, right)
            && self.click(slot, right, false, None)
    }

    pub(crate) fn craft_click(
        &mut self,
        slot: Slot,
        right: bool,
        table: bool,
        journal: &mut crate::progress::Progress,
    ) {
        if matches!(slot, Slot::CraftResult) {
            if let Some(output) = self.grid.collect(table, &mut self.items) {
                journal.crafted(output.id, output.count);
            }
        } else {
            self.click(slot, right, table, None);
        }
    }
    pub fn click(
        &mut self,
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
            Slot::Fuel => {
                let Some(f) = furnace else { return false };
                return Self::deposit(slot, &mut self.cursor, &mut f.fuel, secondary);
            }
            Slot::SmeltInput => {
                let Some(f) = furnace else { return false };
                let previous = f.input;
                let moved = Self::transfer(&mut self.cursor, &mut f.input, secondary);
                f.input_changed(previous);
                return moved;
            }
            Slot::SmeltResult => {
                let Some(f) = furnace else { return false };
                let Some(out) = f.output else { return false };
                f.output = self.items.insert(out);
                return f.output != Some(out);
            }
            _ => None,
        };
        let Some(dest) = dest else { return false };
        if matches!(slot, Slot::Belt(_) | Slot::Bag(_))
            && Self::recover_bottle(&mut self.cursor, dest)
        {
            return true;
        }
        Self::transfer(&mut self.cursor, dest, secondary)
    }

    /// A pre-alchemy bottle has no modern recipe. Move the one original
    /// between an empty hand and personal storage, or out of a stand.
    fn recover_bottle(hand: &mut Option<Stack>, cell: &mut Option<Stack>) -> bool {
        if hand.xor(*cell).is_some_and(Stack::opaque_legacy_bottle) {
            std::mem::swap(hand, cell);
            return true;
        }
        false
    }

    /// Deposit at most one item in an equipment, bottle or furnace bucket slot.
    /// A partial hand cannot take a different stack back onto the cursor.
    pub(crate) fn deposit(
        slot: Slot,
        source: &mut Option<Stack>,
        target: &mut Option<Stack>,
        secondary: bool,
    ) -> bool {
        if source.is_none()
            && matches!(slot, Slot::Brew(0..=2))
            && Self::recover_bottle(source, target)
        {
            return true;
        }
        if let Some(hand) = source
            && slot.single_item(*hand)
        {
            if target.is_some_and(|other| hand.matches(other) || hand.count > 1) {
                return false;
            }
            if hand.count > 1 {
                return Self::transfer(source, target, true);
            }
        }
        Self::transfer(source, target, secondary)
    }

    /// Both slots must be physical stacks. Recolouring a box or changing
    /// the display of a named catch does not give it another identity.
    pub(crate) fn valid_pair(left: Option<Stack>, right: Option<Stack>) -> bool {
        let mut seen = None;
        for stack in left.into_iter().chain(right) {
            let Some(data) = stack.components() else {
                return false;
            };
            if let Some(id) = data.payload()
                && seen.replace(id) == Some(id)
            {
                return false;
            }
        }
        true
    }

    pub fn transfer(cursor: &mut Option<Stack>, dest: &mut Option<Stack>, secondary: bool) -> bool {
        if !Self::valid_pair(*cursor, *dest) {
            return false;
        }
        if let Some(hand) = *cursor {
            if let Some(target) = *dest {
                if !hand.matches(target) {
                    if secondary {
                        return false;
                    }
                    std::mem::swap(dest, cursor);
                    return true;
                }
                if !target.can_merge(hand) {
                    return false;
                }
            }
            let target_count = dest.map_or(0, |s| s.count);
            let room = hand.stack_limit().unwrap_or(0).saturating_sub(target_count);
            let amount = room.min(if secondary { 1 } else { hand.count });
            let Some((taken, rest)) = hand.split(amount) else {
                return false;
            };
            *dest = Some(Stack {
                count: target_count + taken.count,
                ..taken
            });
            *cursor = rest;
        } else if let Some(target) = *dest {
            let n = if secondary {
                target.count.div_ceil(2)
            } else {
                target.count
            };
            let Some((taken, rest)) = target.split(n) else {
                return false;
            };
            *cursor = Some(taken);
            *dest = rest;
        } else {
            return false;
        }
        true
    }

    /// Return carried crafting ingredients on close. Any overflow becomes a world drop.
    pub fn close(&mut self) -> Vec<Stack> {
        self.grid
            .slots
            .iter_mut()
            .chain(std::iter::once(&mut self.cursor))
            .filter_map(Option::take)
            .filter_map(|s| self.items.reclaim(s))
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
