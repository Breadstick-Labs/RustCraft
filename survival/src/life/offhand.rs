//! The public view describes one visible piece, never an inventory count,
//! wear, enchantments or a storage ticket.
use super::{Explorer, Stack, combat};
use crate::EquipmentKind;

/// An action addresses a hand. The selected hotbar index always stays a
/// hotbar index, including while the offhand is using an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hand {
    #[default]
    Main,
    Off,
}

impl Hand {
    pub const BOTH: [Self; 2] = [Self::Main, Self::Off];
}

pub(super) const LEFT: u8 = 0x80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Offhand {
    pub stack: Stack,
    pub pose: Option<u8>,
    pub active: bool,
}

impl Offhand {
    fn appearance(mut stack: Stack) -> Stack {
        stack.count = 1;
        if stack.is_named_pond() {
            return stack.pond_display();
        }
        if stack.has_payload()
            || stack.id == 358
            || crate::item(stack.id).is_some_and(|d| d.wear > 0)
        {
            let loaded = stack.loaded_arrow().is_some();
            stack.meta = 0;
            if loaded {
                stack.load_arrow(Stack::one(262));
            }
        }
        stack
    }

    pub fn valid(self) -> bool {
        use combat::spear::{EXPIRED, FIRST_TIRED};
        self.stack.valid()
            && self.stack == Self::appearance(self.stack)
            && self
                .pose
                .is_none_or(|pose| match crate::equipment(self.stack.id).kind {
                    EquipmentKind::Spear => matches!(pose, 1..=21 | FIRST_TIRED..=EXPIRED),
                    EquipmentKind::Shield => {
                        matches!(pose, 0 | combat::FIRST_GUARD_POSE..=combat::LAST_GUARD_POSE)
                    }
                    EquipmentKind::Sword => pose == 0,
                    EquipmentKind::Bow | EquipmentKind::Crossbow | EquipmentKind::Trident => {
                        (1..=21).contains(&pose)
                    }
                    _ => false,
                })
    }
}

impl Explorer {
    /// Client and host must agree on the placement shape and liquid ray.
    /// Main-hand blocks, vessels and special surface targets retain priority.
    pub fn targeting_stack(&self, slot: usize) -> Option<Stack> {
        let main = *self.pack.items.belt.get(slot)?;
        if main.is_some_and(|s| {
            !s.valid()
                || crate::placement::block(s).is_some()
                || matches!(s.id, 325 | 326 | 327 | 333 | 374 | 383 | 621..=641 | 4374)
                || combat::holdable(s.id)
                || super::consumable_stack(s)
        }) {
            return main;
        }
        self.gear.offhand.filter(|s| s.valid()).or(main)
    }

    pub fn main_pose(&self) -> Option<u8> {
        self.weapon_pose.filter(|pose| pose & LEFT == 0)
    }

    pub fn offhand_view(&self) -> Option<Offhand> {
        let stack = self.gear.offhand.filter(|s| s.valid())?;
        Some(Offhand {
            stack: Offhand::appearance(stack),
            pose: self
                .weapon_pose
                .filter(|pose| pose & LEFT != 0)
                .map(combat::spear::hand_pose),
            active: self.interaction.hand == Hand::Off,
        })
    }

    pub fn stack_in(&self, hand: Hand, slot: usize) -> Option<Stack> {
        match hand {
            Hand::Main => self.pack.items.belt.get(slot).copied().flatten(),
            Hand::Off => self.gear.offhand,
        }
    }

    pub(crate) fn held(&self, slot: usize) -> Option<Stack> {
        self.stack_in(self.acting, slot)
    }

    pub(crate) fn held_mut(&mut self, slot: usize) -> &mut Option<Stack> {
        self.stack_in_mut(self.acting, slot)
    }

    pub(super) fn stack_in_mut(&mut self, hand: Hand, slot: usize) -> &mut Option<Stack> {
        match hand {
            Hand::Main => &mut self.pack.items.belt[slot],
            Hand::Off => &mut self.gear.offhand,
        }
    }

    /// A trade may free the selected slot, but an empty offhand is not
    /// storage for the output. Commit both changes only if the goods fit.
    pub(super) fn exchange_held(
        &mut self,
        slot: usize,
        count: u8,
        give: impl FnOnce(&mut crate::Inventory) -> bool,
    ) -> bool {
        let Some(payment) = self.held(slot).filter(|s| s.count >= count) else {
            return false;
        };
        let rest = (payment.count > count).then_some(Stack {
            count: payment.count - count,
            ..payment
        });
        let mut items = self.pack.items.clone();
        if self.acting == Hand::Main {
            items.belt[slot] = rest;
        }
        if !give(&mut items) {
            return false;
        }
        self.pack.items = items;
        if self.acting == Hand::Off {
            self.gear.offhand = rest;
        }
        true
    }

    /// Keep inventory order stable while resolving an action. Pickups,
    /// crafting returns, ammunition and rescue can inspect either hand.
    pub(super) fn with_hand<T>(&mut self, hand: Hand, action: impl FnOnce(&mut Self) -> T) -> T {
        let prior = std::mem::replace(&mut self.acting, hand);
        let result = action(self);
        self.acting = prior;
        result
    }
}

#[cfg(test)]
mod tests;
