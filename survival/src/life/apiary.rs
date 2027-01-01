//! Occupants are owned by one home, one portable stack or the live entity list.
//! Only ordinary voxel, inventory and actor data are sent to players.
use super::*;
use crate::travel::Dimension;
use std::collections::{BTreeMap, BTreeSet};

mod carried;
pub use carried::MovingHomes;
pub(super) use carried::possessions;
mod harvest;
pub(super) use harvest::smoked;
mod residents;
#[cfg(test)]
mod tests;

// The exit check observes elapsed ticks from before this update and
// requires more than the minimum stay (600 resting, 2400 with nectar).
pub(super) const REST: u16 = 602;
pub(super) const WORK: u16 = 2402;
pub(super) const CAPACITY: usize = 3;
const MAX_ISSUED: u64 = crate::PayloadId::MAX_HIVE_SERIAL;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Resident {
    pub health: u16,
    pub age: u32,
    pub young: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<flowers::Growth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wither_ticks: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fed_ticks: Option<u8>,
    pub nectar: bool,
    pub remaining: u16,
    pub flower: Option<Cell>,
    pub cooldown: u16,
    pub effects: splash::Suspended,
}

impl Resident {
    fn growing(&self) -> bool {
        self.young && !self.growth.as_ref().is_some_and(|g| g.locked)
    }

    fn exit_feet(&self, outlet: Cell) -> Point {
        let mut feet = center(outlet);
        feet[1] -= if self.young { 0.125 } else { 0.25 };
        feet
    }

    fn valid(&self) -> bool {
        (1..=10).contains(&self.health)
            && self.remaining <= WORK
            && self.cooldown <= 6000
            && (self.young || self.growth.is_none())
            && self.wither_ticks.is_none_or(|t| (1..=40).contains(&t))
            && self.fed_ticks.is_none_or(|t| (1..=40).contains(&t))
            && self.effects.valid()
            && self.flower.is_none_or(in_bounds)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Home {
    pub id: u16,
    pub residents: Vec<Resident>,
    pub flower: Option<Cell>,
}

impl Home {
    fn empty(id: u16) -> Self {
        Self {
            id,
            residents: Vec::new(),
            flower: None,
        }
    }

    fn valid(&self) -> bool {
        matches!(self.id, 236 | 237)
            && self.residents.len() <= CAPACITY
            && self.residents.iter().all(Resident::valid)
            && self.flower.is_none_or(in_bounds)
    }
}

pub(super) fn in_bounds([x, y, z]: Cell) -> bool {
    crate::life::saved_cell(y)
        && x.unsigned_abs() < i32::MAX as u32 - 64
        && z.unsigned_abs() < i32::MAX as u32 - 64
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Parcel {
    home: Home,
    level: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Apiary {
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "distinct"
    )]
    pub homes: BTreeMap<Cell, Home>,
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "distinct"
    )]
    packed: BTreeMap<u64, Parcel>,
    issued: u64,
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "distinct"
    )]
    pub flight: BTreeMap<u64, wildlife::bees::Forager>,
    /// Only hostile arrows launched in the presence of active bees.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "distinct"
    )]
    pub shooters: BTreeMap<u64, u64>,
}

pub(super) fn distinct<
    'de,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
    D: serde::Deserializer<'de>,
>(
    d: D,
) -> Result<BTreeMap<K, V>, D::Error> {
    let mut map = BTreeMap::new();
    for (key, value) in Vec::<(K, V)>::deserialize(d)? {
        if map.insert(key, value).is_some() {
            return Err(serde::de::Error::custom("duplicate storage key"));
        }
    }
    Ok(map)
}

impl Apiary {
    pub(super) fn unused(&self) -> bool {
        self.issued == 0
            && self.homes.is_empty()
            && self.packed.is_empty()
            && self.flight.is_empty()
            && self.shooters.is_empty()
    }
}

impl Life {
    /// A home may have bees in flight in addition to its current occupants.
    pub fn bee_count(&self, p: Cell) -> usize {
        self.apiary
            .homes
            .get(&p)
            .map_or(0, |home| home.residents.len())
    }
}
