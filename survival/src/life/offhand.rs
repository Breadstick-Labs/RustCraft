//! The public view describes one visible piece, never an inventory count,
//! wear, enchantments or a storage ticket.
use super::{Body, Creature, Explorer, Life, Stack, combat};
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

    pub(super) const fn other(self) -> Self {
        match self {
            Self::Main => Self::Off,
            Self::Off => Self::Main,
        }
    }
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
        stack = stack.public_cargo();
        if stack.id == 403 || crate::item(stack.id).is_some_and(|d| d.wear > 0) {
            let loaded = stack.loaded_arrow().is_some();
            let tint = stack.leather_tint().or_else(|| stack.wolf_tint());
            stack.meta = stack.trim_bits() | stack.shield_bits();
            if let Some(rgb) = tint {
                stack = stack.with_armor_tint(rgb).unwrap_or(stack);
            }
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
                    _ if self.stack.id == combat::SPYGLASS => self.active && pose == 0,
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

impl Life {
    // An empty press normally stops at a parrot, mount or stand. Give a
    // matching offer to the existing hand dispatcher before that happens.
    // A player who can ride, issue a pet order or take an equipped piece
    // still gets that action first. At a market the stance selects a row.
    pub(super) fn secondary_offer(
        &self,
        world: &super::World,
        actor: &Explorer,
        aim: super::Aim,
        index: usize,
        player: Option<&super::Player>,
    ) -> bool {
        let Some(item) = actor.gear.offhand.filter(|s| s.valid()) else {
            return false;
        };
        let target = &self.entities[index];
        if target.health == 0 || actor.weapon.is_some() {
            return false;
        }
        match target.body {
            Body::Creature(Creature::Villager) => {
                self.villager_payment(world, actor, aim, index, item, player)
            }
            Body::Creature(Creature::WanderingTrader) => {
                self.trader_payment(actor, aim.slot, target.id, item)
            }
            _ if player.is_some_and(|p| p.sneaking) => false,
            Body::Creature(Creature::Parrot) => {
                !self.environment.owner.contains_key(&target.id)
                    && Creature::Parrot.accepts_food_stack(item)
            }
            Body::Young(kind) if kind.horse_mount() => kind.accepts_food_stack(item),
            Body::Creature(Creature::Strider) => {
                (item == Stack::one(329) || Creature::Strider.accepts_food_stack(item))
                    && self
                        .horse_tack(target.id)
                        .is_none_or(|t| t.saddle.is_none())
            }
            Body::Creature(Creature::ArmorStand) => {
                item.armor_slot().is_some()
                    && self
                        .displays
                        .get(&target.id)
                        .is_none_or(|d| d.stacks().next().is_none())
            }
            _ => false,
        }
    }
}

impl Explorer {
    /// Feedback and held actions belong to the hand that took the press.
    /// A pickup into the other hand cannot move a meal or weapon between them.
    pub fn interaction_stack(&self, slot: usize) -> Option<Stack> {
        self.stack_in(self.interaction.hand, slot)
    }

    /// An offhand repeat keeps its own shape even if a pickup fills the
    /// selected slot. A fresh click always evaluates main-hand priority.
    pub fn targeting_for_use(&self, slot: usize, repeat: bool) -> Option<Stack> {
        if repeat && self.interaction.hand == Hand::Off {
            self.interaction_stack(slot)
        } else {
            self.targeting_stack(slot)
        }
    }

    /// Client and host must agree on the placement shape and liquid ray.
    /// Main-hand blocks, vessels and special surface targets retain priority.
    /// Plantable foods can still use the block ray when the player is full.
    pub fn targeting_stack(&self, slot: usize) -> Option<Stack> {
        let main = *self.pack.items.belt.get(slot)?;
        if main.is_some_and(|s| {
            !s.valid()
                || crate::placement::block(s).is_some()
                || matches!(s.id, 325 | 326 | 327 | 333 | 374 | 383 | 621..=641 | 679 | 780..=796 | 800..=816 | 820..=842 | 844..=846 | 4374)
                || combat::holdable(s.id)
                || super::consumable_stack(s) && self.hunger_allows_meal(s.id)
        }) {
            return main;
        }
        self.gear.offhand.filter(|s| s.valid()).or(main)
    }

    pub fn main_pose(&self) -> Option<u8> {
        self.weapon_pose.filter(|pose| pose & LEFT == 0)
    }

    /// A stationary guard shares the pose byte. Match it to the actual hand.
    pub fn using_spyglass(&self, slot: usize) -> bool {
        let hand = match self.weapon_pose {
            Some(0) => Hand::Main,
            Some(LEFT) => Hand::Off,
            _ => return false,
        };
        self.stack_in(hand, slot)
            .is_some_and(|s| s.id == combat::SPYGLASS)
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

    /// Secondary use depends on both hands. An empty main hand must not
    /// open a menu before the offhand can act against the selected face.
    pub(super) fn sneaking_with_item(&self, slot: usize, player: Option<&super::Player>) -> bool {
        player.is_some_and(|p| p.sneaking)
            && Hand::BOTH
                .into_iter()
                .any(|hand| self.stack_in(hand, slot).is_some())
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
