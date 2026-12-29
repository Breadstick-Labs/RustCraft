//! The public view describes one visible piece, never an inventory count,
//! wear, enchantments or a storage ticket.
use super::{Explorer, Stack, combat};
use crate::EquipmentKind;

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
            active: self.interaction.offhand,
        })
    }

    // Existing actions operate on the selected physical slot. Exchange the
    // two owners only around one action, including its Creative restoration
    // and container returns. Never advance the world or send a frame here.
    pub(super) fn with_offhand<T>(
        &mut self,
        slot: usize,
        action: impl FnOnce(&mut Self) -> T,
    ) -> T {
        std::mem::swap(&mut self.pack.items.belt[slot], &mut self.gear.offhand);
        if let Some(weapon) = &mut self.weapon {
            weapon.offhand = !weapon.offhand;
        }
        let result = action(self);
        if let Some(weapon) = &mut self.weapon {
            weapon.offhand = !weapon.offhand;
        }
        std::mem::swap(&mut self.pack.items.belt[slot], &mut self.gear.offhand);
        result
    }
}

#[cfg(test)]
mod tests;
