//! Inventory evidence for actions that can change several slots in one turn.
//! Inventory goals check the belt, bag, armor and offhand. The two original
//! collection goals also track receipts into private slots, but exclude copies.
use super::{Explorer, Goal};
use crate::{
    Inventory, Pack, Stack,
    life::{Command, Station},
    progress::GOALS,
};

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

// A save can interrupt a transfer between taking a result and putting
// it away. The cursor and private grid can still hold the whole output.
fn pending_output(pack: &Pack, id: u16) -> u32 {
    pack.grid
        .slots
        .iter()
        .flatten()
        .chain(&pack.cursor)
        .filter(|s| s.id == id)
        .map(|s| u32::from(s.count))
        .sum()
}

// A checkpoint can resume an external menu after a hit or a dispenser
// changed a hidden slot. Store only comparison values, never extra items.
pub(super) type MenuEquipment = [Option<(u16, u64, u8)>; 5];

fn signature(slot: Option<Stack>) -> Option<(u16, u64, u8)> {
    slot.map(|s| (s.id, s.meta, s.count))
}

// Aggregate counts lose equal-count swaps and changes to the same stack.
// Keep an observation across actions only for an open external menu
// or an edit that left an existing item eligible again.
#[derive(Clone, Debug)]
pub(in crate::life) struct Holdings {
    items: Inventory,
    equipment: [Option<Stack>; 5],
    collected: [u16; 2],
    container: bool,
}

impl Holdings {
    fn slots(&self) -> impl Iterator<Item = (Option<Stack>, bool)> + '_ {
        self.items
            .belt
            .iter()
            .chain(&self.items.bag)
            .map(|&s| (s, true))
            .chain(self.equipment.iter().map(|&s| (s, false)))
    }

    pub(in crate::life) fn changed(self, player: &mut Explorer, command: Option<Command>) {
        let after = player.visible_holdings(Some(&self));
        // An external menu starts listening to the belt and bag anew.
        // Armor and the offhand are not part of that initial inventory.
        let opened = after.container && !self.container;
        let mut changed = false;
        for ((old, _), (new, in_pack)) in self.slots().zip(after.slots()) {
            if old == new && !(opened && in_pack && new.is_some()) {
                continue;
            }
            changed = true;
            if let Some(stack) = new
                && stack.count != 0
                && let Some(goal) = receipt(stack)
                && !matches!(goal, Goal::Wood | Goal::Leather)
            {
                player.record_receipt(goal);
            }
        }
        if changed {
            player.check_sets();
        }

        // The original collection goals need a new receipt. Moving a copy
        // between slots, the cursor and the grid does not prove collection.
        if after.collected != self.collected {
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
            if !copied {
                for (i, goal) in [Goal::Wood, Goal::Leather].into_iter().enumerate() {
                    if after.collected[i] > self.collected[i] {
                        player.record_receipt(goal);
                    }
                }
            }
        }
        player.remember_holdings(after);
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
        // A change behind an open menu is still pending. Do not turn it
        // into recovered history and suppress the live award on close.
        let mut counts = self.inventory_counts(self.marks.menu_equipment.as_deref());
        if self.mode == crate::progress::Mode::Creative {
            counts[Goal::Wood as usize] = 0;
            counts[Goal::Leather as usize] = 0;
        }
        if let Some(crafts) = self.journal.recover_crafts() {
            for (&id, &made) in crafts {
                if made > 0
                    && let Some(goal) = item_receipt(id)
                    // Collection already counts in private slots. Inventory
                    // goals need evidence beyond this unfinished transfer.
                    && (matches!(goal, Goal::Wood | Goal::Leather)
                        || made > pending_output(&self.pack, id))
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
        self.start_slot_watch();
    }

    /// Keep recovered history out of chat even if recovery had to wait
    /// for a respawn. Live receipts in the same turn are still public.
    pub fn public_achievements(&self) -> crate::progress::Completed {
        self.journal
            .completed()
            .without(self.marks.recovered.unwrap_or_default())
    }

    pub(in crate::life) fn external_menu(&self) -> bool {
        !matches!(
            self.station,
            Station::Pack | Station::Closed | Station::Sign(_)
        )
    }

    fn remember_holdings(&mut self, after: Holdings) {
        if after.container && after.equipment != self.equipment_slots() {
            self.marks
                .menu_equipment
                .get_or_insert_with(|| Box::new(after.equipment.map(signature)));
        } else {
            self.marks.menu_equipment = None;
        }
        if !after.container && !self.journal.has_unfinished_edits() {
            self.marks.slots = None;
        } else if let Some(slots) = &mut self.marks.slots {
            **slots = after;
        } else {
            self.marks.slots = Some(Box::new(after));
        }
    }

    /// Loading or editing a journal establishes a baseline. A later hit
    /// or a glide can then change a slot before the next avatar turn.
    pub(super) fn start_slot_watch(&mut self) {
        if self.external_menu() || self.journal.has_unfinished_edits() {
            self.remember_holdings(self.visible_holdings(self.marks.slots.as_deref()));
        } else {
            self.marks.slots = None;
        }
    }

    /// Peer actions can also change equipment after this player's turn.
    /// Settle their effects before the host publishes the next frame.
    pub fn finish_inventory_changes(&mut self) {
        if let Some(before) = self.marks.slots.as_deref().cloned() {
            before.changed(self, None);
        }
    }

    pub(in crate::life) fn passive_holdings(&self) -> Option<Holdings> {
        (self.marks.slots.is_some() || self.external_menu()).then(|| self.holdings())
    }

    pub(in crate::life) fn holdings(&self) -> Holdings {
        self.marks
            .slots
            .as_deref()
            .cloned()
            .unwrap_or_else(|| self.visible_holdings(None))
    }

    fn equipment_slots(&self) -> [Option<Stack>; 5] {
        let [head, chest, legs, feet] = self.gear.armor;
        [head, chest, legs, feet, self.gear.offhand]
    }

    fn visible_holdings(&self, previous: Option<&Holdings>) -> Holdings {
        let mut result = Holdings {
            items: self.pack.items.clone(),
            equipment: self.equipment_slots(),
            collected: [0; 2],
            container: self.external_menu(),
        };
        let mut collected = [0; 2];
        for stack in result
            .slots()
            .filter_map(|(s, _)| s)
            .chain(self.pack.grid.slots.iter().copied().flatten())
            .chain(self.pack.cursor)
        {
            match item_receipt(stack.id) {
                Some(Goal::Wood) => collected[0] += u16::from(stack.count),
                Some(Goal::Leather) => collected[1] += u16::from(stack.count),
                _ => (),
            }
        }
        result.collected = collected;
        // The external menu can report the pack, but the equipment
        // listener resumes only when the player inventory is visible.
        // A change undone before closing has no net effect.
        if result.container {
            if let Some(old) = previous {
                result.equipment = old.equipment;
            } else if let Some(saved) = self.marks.menu_equipment.as_deref() {
                result.equipment =
                    saved.map(|slot| slot.map(|(id, meta, count)| Stack { id, meta, count }));
            }
        }
        result
    }

    fn inventory_counts(&self, menu: Option<&MenuEquipment>) -> [u16; GOALS.len()] {
        let mut counts = [0; GOALS.len()];
        let mut armor = 0u8;
        let mut lights = 0u8;
        let mut equipment = self.equipment_slots();
        if let Some(saved) = menu {
            for (slot, old) in equipment.iter_mut().zip(saved) {
                if signature(*slot) != *old {
                    *slot = None;
                }
            }
        }
        let slots = self
            .pack
            .items
            .belt
            .iter()
            .chain(&self.pack.items.bag)
            .chain(&equipment)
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

    /// A set tests the entire carried inventory after a slot changes.
    /// A single-item goal only tests the particular stack that changed.
    fn check_sets(&mut self) {
        let sets = [Goal::NetheriteArmor, Goal::Froglights];
        if sets.iter().all(|&g| self.journal.has(g)) {
            return;
        }
        let counts = self.inventory_counts(None);
        for goal in sets {
            if counts[goal as usize] != 0 {
                self.achieve(goal);
            }
        }
    }

    /// A pickup or grant can deliver an item outside an action.
    pub fn received_item(&mut self, stack: Stack) {
        if stack.count == 0 {
            return;
        }
        if let Some(goal) = receipt(stack) {
            self.record_receipt(goal);
        }
        self.check_sets();
    }
}
