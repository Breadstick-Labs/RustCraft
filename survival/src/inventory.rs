use crate::item;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Stack {
    pub id: u16,
    pub meta: u64,
    pub count: u8,
}

/// Item support negotiated at login. The value belongs to a connection,
/// so solo players and restored accounts always start with the full set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemSet {
    Original,
    Emeralds,
    #[default]
    Current,
}

impl ItemSet {
    pub fn allows(self, stack: Stack) -> bool {
        match self {
            Self::Current => true,
            Self::Original if stack.is_emerald() => false,
            _ => !matches!(stack.id, 145..=148),
        }
    }
}

impl Stack {
    pub const fn one(id: u16) -> Self {
        Self {
            id,
            // Default stacks used by registries and inspectors need a real
            // species. Metadata zero does not identify an egg.
            meta: if id == 383 {
                crate::eggs::EGGS[0].meta as u64
            } else {
                0
            },
            count: 1,
        }
    }

    pub fn spells(self) -> crate::enchant::Enchantments {
        if self.id == 358 {
            return Default::default();
        }
        crate::enchant::Enchantments(self.meta >> 13)
    }
    pub fn damage(self) -> u16 {
        (self.meta & 8191) as u16
    }
    pub fn enchant(&mut self, spells: crate::enchant::Enchantments) {
        self.meta = u64::from(self.damage()) | (spells.0 << 13);
    }

    pub(crate) fn matches(self, other: Self) -> bool {
        self.id == other.id && self.meta == other.meta
    }

    /// Historical wood shares its item ID with stone slabs.
    pub fn fuel_ticks(self) -> u16 {
        match (self.id, self.meta) {
            (44, 2) => 150,
            (138 | 141, 3..) | (35 | 147 | 148 | 171, 16..) => 0,
            _ => item(self.id).map_or(0, |i| i.fuel),
        }
    }

    pub fn is_emerald(self) -> bool {
        matches!(self.id, 142..=144 | 388)
    }

    pub fn valid(self) -> bool {
        item(self.id).is_some_and(|d| self.count > 0 && self.count <= d.limit)
            && (self.id != 383 || crate::eggs::from_meta(self.meta).is_some())
            && (self.id != 388 || self.meta == 0)
            && (!matches!(self.id, 43 | 44 | 136..=138 | 140..=148)
                || rustcraft_voxel::Block::from_item(self.id, self.meta).is_some())
    }
}

#[derive(Default, Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub belt: [Option<Stack>; 9],
    pub bag: [Option<Stack>; 27],
}

impl Inventory {
    /// Returns any overflow so callers can leave it as a world pickup.
    pub fn insert(&mut self, mut incoming: Stack) -> Option<Stack> {
        let Some(def) = item(incoming.id) else {
            return Some(incoming);
        };
        if incoming.count == 0 {
            return None;
        }
        for held in self.belt.iter_mut().chain(&mut self.bag).flatten() {
            if held.matches(incoming) {
                let n = incoming.count.min(def.limit.saturating_sub(held.count));
                held.count += n;
                incoming.count -= n;
                if incoming.count == 0 {
                    return None;
                }
            }
        }
        for slot in self
            .belt
            .iter_mut()
            .chain(&mut self.bag)
            .filter(|s| s.is_none())
        {
            let n = incoming.count.min(def.limit);
            *slot = Some(Stack {
                count: n,
                ..incoming
            });
            incoming.count -= n;
            if incoming.count == 0 {
                return None;
            }
        }
        Some(incoming)
    }
}

pub(crate) fn take_one(slot: &mut Option<Stack>) -> Option<Stack> {
    let s = slot.as_mut()?;
    let result = Stack { count: 1, ..*s };
    s.count = s.count.checked_sub(1)?;
    if s.count == 0 {
        *slot = None
    }
    Some(result)
}
