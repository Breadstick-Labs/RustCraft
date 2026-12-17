use crate::{
    item,
    life::horses::{Armor, TackSlot},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stack {
    pub id: u16,
    pub meta: u64,
    pub count: u8,
}

// A pre-horse world reader would otherwise accept a numeric stack of
// unsupported tack, then lose the piece the next time it saves. Tag only
// horse-specific JSON. Binary peers still use the original three fields.
#[derive(Serialize, Deserialize)]
struct StoredStack<M> {
    id: u16,
    meta: M,
    count: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HorseData {
    horse_item: u64,
}

impl Serialize for Stack {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self { id, meta, count } = *self;
        if serializer.is_human_readable() && self.horse_item() {
            StoredStack {
                id,
                meta: HorseData { horse_item: meta },
                count,
            }
            .serialize(serializer)
        } else {
            StoredStack { id, meta, count }.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for Stack {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Data {
            Value(u64),
            Horse(HorseData),
        }
        let (id, meta, count, horse) = if de.is_human_readable() {
            let StoredStack { id, meta, count } = StoredStack::<Data>::deserialize(de)?;
            match meta {
                Data::Value(meta) => (id, meta, count, false),
                Data::Horse(data) => (id, data.horse_item, count, true),
            }
        } else {
            let StoredStack { id, meta, count } = StoredStack::<u64>::deserialize(de)?;
            (id, meta, count, false)
        };
        let stack = Self { id, meta, count };
        if (horse && !stack.horse_item()) || (stack.horse_item() && !stack.valid()) {
            return Err(D::Error::custom("Invalid horse item"));
        }
        Ok(stack)
    }
}

/// Item support negotiated at login. The value belongs to a connection,
/// so solo players and restored accounts always start with the full set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemSet {
    Original,
    Emeralds,
    Shapes,
    #[default]
    Current,
}

impl ItemSet {
    pub fn supports_horses(self) -> bool {
        matches!(self, Self::Current)
    }

    pub fn allows(self, stack: Stack) -> bool {
        match self {
            Self::Current => true,
            _ if stack.horse_item() => false,
            Self::Shapes => true,
            Self::Original if stack.is_emerald() => false,
            _ => !matches!(stack.id, 145..=148),
        }
    }
}

impl Stack {
    fn horse_item(self) -> bool {
        self.id == 383 && self.meta == 100 || Armor::from_item(self.id).is_some()
    }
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
        if self.id == 358 || Armor::from_item(self.id).is_some() {
            return Default::default();
        }
        crate::enchant::Enchantments(self.meta >> 13)
    }
    pub fn damage(self) -> u16 {
        if Armor::from_item(self.id).is_some() {
            return 0;
        }
        (self.meta & 8191) as u16
    }
    pub fn enchant(&mut self, spells: crate::enchant::Enchantments) {
        if Armor::from_item(self.id).is_some() {
            return;
        }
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
            && (Armor::from_item(self.id).is_none()
                || TackSlot::accepts(self) == Some(TackSlot::Armor))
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
