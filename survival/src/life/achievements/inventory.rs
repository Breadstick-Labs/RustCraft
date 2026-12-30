//! Inventory evidence for actions that can change several slots in one turn.
//! Inventory goals check the belt, bag, armor and offhand. The two original
//! collection goals also track receipts into private slots, but exclude copies.
use super::{Explorer, Goal};
use crate::{Stack, life::Command, progress::GOALS};

fn receipt(stack: Stack) -> Option<Goal> {
    match (stack.id, stack.meta) {
        (4, 0) | (167, 1) | (174, 3) => Some(Goal::Stone),
        _ => item_receipt(stack.id),
    }
}

// Old craft counters retain the output ID but no variant, time or slot.
fn item_receipt(id: u16) -> Option<Goal> {
    Some(match id {
        17 | 151..=153 => Goal::Wood,
        58 => Goal::Bench,
        274 => Goal::BetterPick,
        265 => Goal::Iron,
        257 => Goal::IronPick,
        306..=309 => Goal::IronArmor,
        327 => Goal::LavaBucket,
        49 => Goal::Obsidian,
        264 => Goal::Diamonds,
        310..=313 => Goal::DiamondArmor,
        334 => Goal::Leather,
        369 => Goal::Rod,
        4325 => Goal::WitherSkull,
        4103 => Goal::AncientDebris,
        4223 => Goal::CryingObsidian,
        667 => Goal::NetheriteHoe,
        4375 => Goal::SnifferEgg,
        583 => Goal::DragonBreath,
        122 => Goal::DragonEgg,
        842 => Goal::Elytra,
        680 | 681 | 693..=699 | 730..=743 => Goal::SalvageSherd,
        _ => return None,
    })
}

pub(in crate::life) struct Holdings([u16; GOALS.len()]);

impl Holdings {
    pub(in crate::life) fn changed(self, player: &mut Explorer, command: Option<Command>) {
        let after = player.holdings();
        if after.0 != self.0 {
            let copied = matches!(
                command,
                Some(
                    Command::CreativeSlot(_)
                        | Command::CreativePick(..)
                        | Command::CreativeAssign(..)
                        | Command::CatalogSlot { .. }
                        | Command::PickBlock
                )
            ) || matches!(command, Some(Command::Spread(targets)) if targets.is_creative());
            for &goal in GOALS {
                if after.0[goal as usize] > self.0[goal as usize]
                    && !(copied && matches!(goal, Goal::Wood | Goal::Leather))
                {
                    player.record_receipt(goal);
                }
            }
        }
    }
}

impl Explorer {
    /// Reconcile a loaded character before taking a welcome snapshot.
    /// A save from before these goals can already contain the relevant items.
    /// Ignore menu inputs and shared storage. Only wood and leather need an
    /// actual collection event in Creative, where slots can start with copies.
    pub fn recover_inventory_progress(&mut self) {
        // A death-screen save can still hold drops. Respawn must clear
        // these and reset XP before paying any historic crafting reward.
        if self.marks.recovered.is_some() || self.vitals.health == 0 {
            return;
        }
        let before = self.journal.completed();
        let mut counts = self.inventory_counts();
        if self.mode == crate::progress::Mode::Creative {
            counts[Goal::Wood as usize] = 0;
            counts[Goal::Leather as usize] = 0;
        }
        if let Some(crafts) = self.journal.recover_crafts() {
            for (&id, &made) in crafts {
                if made > 0
                    && let Some(goal) = item_receipt(id)
                {
                    counts[goal as usize] = 1;
                }
            }
        }
        for &goal in GOALS {
            if counts[goal as usize] > 0 && self.journal.can_recover(goal) {
                self.record_receipt(goal);
            }
        }
        self.marks.recovered = Some(self.journal.completed().without(before));
    }

    /// Keep recovered history out of chat even if recovery had to wait
    /// for a respawn. Live receipts in the same turn are still public.
    pub fn public_achievements(&self) -> crate::progress::Completed {
        self.journal
            .completed()
            .without(self.marks.recovered.unwrap_or_default())
    }

    pub(in crate::life) fn holdings(&self) -> Holdings {
        let mut counts = self.inventory_counts();
        // Moving logs or leather out of the grid or off the cursor does
        // not prove collection. A catalog copy can also start there.
        for &s in self
            .pack
            .grid
            .slots
            .iter()
            .chain([&self.pack.cursor])
            .flatten()
        {
            if let Some(goal @ (Goal::Wood | Goal::Leather)) = receipt(s) {
                counts[goal as usize] += u16::from(s.count);
            }
        }
        Holdings(counts)
    }

    fn inventory_counts(&self) -> [u16; GOALS.len()] {
        let mut counts = [0; GOALS.len()];
        let mut armor = 0u8;
        let mut lights = 0u8;
        let slots = self
            .pack
            .items
            .belt
            .iter()
            .chain(&self.pack.items.bag)
            .chain(&self.gear.armor)
            .chain([&self.gear.offhand])
            .flatten();
        for &s in slots.filter(|s| s.count != 0) {
            match s.id {
                668..=671 => armor |= 1 << (s.id - 668),
                4224 | 4225 | 4228 => lights |= 1 << (s.id - 4224),
                _ => (),
            }
            if let Some(goal) = receipt(s) {
                counts[goal as usize] += u16::from(s.count);
            }
        }
        counts[Goal::NetheriteArmor as usize] = u16::from(armor == 0b1111);
        counts[Goal::Froglights as usize] = u16::from(lights == 0b10011);
        counts
    }

    fn record_receipt(&mut self, goal: Goal) {
        if goal == Goal::SalvageSherd {
            self.criterion(goal, 1);
        } else {
            self.achieve(goal);
        }
    }

    /// A pickup or grant can enter any slot outside the command handler.
    /// Check the item that actually fit and recheck simultaneous sets only
    /// when one of their members arrived.
    pub fn received_item(&mut self, stack: Stack) {
        if stack.count == 0 {
            return;
        }
        if let Some(goal) = receipt(stack) {
            self.record_receipt(goal);
        }
        let set = match stack.id {
            668..=671 => Goal::NetheriteArmor,
            4224 | 4225 | 4228 => Goal::Froglights,
            _ => return,
        };
        if !self.journal.has(set) && self.inventory_counts()[set as usize] != 0 {
            self.achieve(set);
        }
    }
}
