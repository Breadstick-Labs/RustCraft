//! The item registry contains one compiled profile for every durable item.
//! Items without a profile behave like an empty hand when used for digging.
use crate::{Stack, item};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EquipmentKind {
    None,
    Pick,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Shield,
    Shears,
    Bow,
    Rod,
    Igniter,
    Helmet,
    Chestplate,
    Wings,
    Leggings,
    Boots,
    Mace,
    Brush,
    WolfArmor,
    Trident,
    Crossbow,
    Spear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Equipment {
    pub kind: EquipmentKind,
    pub tier: u8,
    pub speed: u8,
    pub block_cost: u8,
    pub hit_cost: u8,
    pub use_cost: u8,
    pub armor: u8,
}

impl Equipment {
    pub const NONE: Self = Self {
        kind: EquipmentKind::None,
        tier: 0,
        speed: 1,
        block_cost: 0,
        hit_cost: 0,
        use_cost: 0,
        armor: 0,
    };

    pub fn armor_slot(self) -> Option<u8> {
        match self.kind {
            EquipmentKind::Helmet => Some(0),
            EquipmentKind::Chestplate => Some(1),
            EquipmentKind::Leggings => Some(2),
            EquipmentKind::Boots => Some(3),
            _ => None,
        }
    }
}

pub fn equipment(id: u16) -> Equipment {
    item(id).map_or(Equipment::NONE, |def| def.equipment)
}

/// Points available for wear. Some actions spend more than one point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Durability {
    pub remaining: u16,
    pub total: u16,
}

impl Stack {
    /// Decorative heads occupy the helmet slot without a durability profile.
    pub fn armor_slot(self) -> Option<u8> {
        if matches!(self.id, 4256 | 4320..=4326) {
            self.valid().then_some(0)
        } else if self.id == 842 {
            self.valid().then_some(1)
        } else {
            equipment(self.id).armor_slot()
        }
    }

    pub fn durability(self) -> Option<Durability> {
        let total = item(self.id)?.wear;
        (total != 0).then(|| Durability {
            remaining: total.saturating_sub(self.damage()),
            total,
        })
    }
}

/// The caller determines whether the action actually consumed a use.
pub fn contact_wear(id: u16, mining: bool) -> u16 {
    let profile = equipment(id);
    u16::from(if mining {
        profile.block_cost
    } else {
        profile.hit_cost
    })
}

/// Spend the cost of a successful tool action, such as stripping a log.
pub(crate) fn use_tool(slot: &mut Option<Stack>, tick: u64) {
    if let Some(stack) = *slot {
        spend_tool_points(slot, equipment(stack.id).use_cost, tick);
    }
}

/// The broken lure leaves a fresh fishing rod in the same hand. Both
/// steering items use the rod's layout for prior work and enchantments.
pub(crate) fn use_steering_rod(hand: &mut Option<Stack>, tick: u64) {
    let Some(stick) = *hand else { return };
    let points = match stick.id {
        643 => 7,
        707 => 1,
        _ => return,
    };
    spend_tool_points(hand, points, tick);
    if hand.is_none() {
        *hand = Some(Stack {
            meta: stick.meta - u64::from(stick.damage()),
            ..Stack::one(346)
        });
    }
}

/// Charge a landed melee hit. The host and solo game use the same rule.
pub fn wear_on_hit(slot: &mut Option<Stack>, tick: u64) {
    if let Some(stack) = *slot {
        spend_tool_points(slot, equipment(stack.id).hit_cost, tick);
    }
}

/// Unbreaking rolls separately for each point, including a two-point hit.
/// Use the simulation clock so mining keeps its existing replay sequence.
pub(crate) fn spend_tool_points(slot: &mut Option<Stack>, cost: u8, tick: u64) {
    if cost == 0 {
        return;
    }
    let level = slot.map_or(0, |s| s.spells().level(34));
    let mut damage = u16::from(cost);
    if level != 0 {
        let divisor = 1 + u64::from(level);
        for point in 0..cost {
            if !crate::environment::mix(tick.wrapping_add(u64::from(point))).is_multiple_of(divisor)
            {
                damage -= 1;
            }
        }
    }
    wear_tool(slot, damage);
}

pub fn wear_tool(slot: &mut Option<Stack>, amount: u16) {
    if amount != 0
        && let Some(stack) = slot
        && let Some(points) = stack.durability()
    {
        // Compare first. Carry from the low 13 bits would alter enchantments.
        if amount >= points.remaining {
            *slot = None;
        } else {
            stack.set_damage(points.total - points.remaining + amount);
        }
    }
}

impl Stack {
    pub(crate) fn resists_fire(self) -> bool {
        matches!(
            self.id,
            514 | 530 | 539 | 644 | 647 | 663..=671 | 4100 | 4103
        )
    }

    pub fn armor_toughness(self) -> u8 {
        match self.id {
            310..=313 => 2,
            668..=671 => 3,
            _ => 0,
        }
    }

    /// One displayed point resists a tenth of the incoming impulse.
    pub fn knockback_resistance(self) -> u8 {
        u8::from(matches!(self.id, 668..=671))
    }
}
