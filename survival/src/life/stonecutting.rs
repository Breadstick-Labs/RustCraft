//! Only the player who inserted the material owns it. The existing grid
//! cleanup returns it on close or disconnect and drains it once on death.
use super::{Explorer, Slot, Stack, Station};
use crate::stonecutting::{Cut, INPUT, Target, choices};

impl Explorer {
    pub(super) fn cutter_click(&mut self, slot: Slot, right: bool) {
        if matches!(slot, Slot::Belt(_) | Slot::Bag(_) | INPUT) {
            self.pack.click_for(self.item_set, slot, right, false, None);
        }
    }

    /// Called after live window, reach and health checks. A result exists
    /// only after an entire batch fits. Never swap into the preview slot.
    pub(super) fn cut_stone(&mut self, cut: Cut) -> bool {
        if self.station != Station::Stonecutter(cut.station)
            || self.pack.grid.slots[0] != Some(cut.input)
            || !cut.result.valid()
            || !self.item_set.allows(cut.input)
            || !self.item_set.allows(cut.result)
            || !choices(cut.input).any(|output| output == cut.result)
        {
            return false;
        }
        let result = cut.result;
        let mut remaining = cut.input.count;
        match cut.target {
            Target::Inventory => {
                while remaining > 0 {
                    let mut next = self.pack.items.clone();
                    if next.insert(result).is_some() {
                        break;
                    }
                    self.pack.items = next;
                    remaining -= 1;
                }
            }
            target => {
                let dest = match target {
                    Target::Cursor => Some(&mut self.pack.cursor),
                    Target::Slot(Slot::Bag(i)) => self.pack.items.bag.get_mut(usize::from(i)),
                    Target::Slot(Slot::Belt(i)) => self.pack.items.belt.get_mut(usize::from(i)),
                    _ => None,
                };
                let Some(dest) = dest else { return false };
                let mut stack = result;
                if let Some(held) = *dest {
                    if !held.matches(result) || !held.valid() {
                        return false;
                    }
                    stack.count += held.count;
                }
                if !stack.valid() {
                    return false;
                }
                *dest = Some(stack);
                remaining -= 1;
            }
        }
        let used = cut.input.count - remaining;
        if used == 0 {
            return false;
        }
        self.pack.grid.slots[0] = (remaining > 0).then_some(Stack {
            count: remaining,
            ..cut.input
        });
        // A stack of 64 copper blocks yields 256 cuts. Keep complete
        // yields together while respecting the journal's one-byte count.
        let mut batches = used;
        while batches > 0 {
            let n = batches.min(u8::MAX / result.count);
            self.journal.crafted(result.id, n * result.count);
            batches -= n;
        }
        true
    }
}
