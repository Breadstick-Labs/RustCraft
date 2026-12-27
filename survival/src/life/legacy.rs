//! Positional save records for older worlds. Decode their frozen layouts before
//! filling in the fields that were added to the live simulation.
use super::{Body, Cell, Entity, Explorer, Life, Point, Station};
use crate::{Furnace, Pack, Vitals};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct LegacyExplorer {
    pack: Pack,
    vitals: Vitals,
    station: Station,
    bed: Option<Cell>,
    progress: f32,
}
impl From<LegacyExplorer> for Explorer {
    fn from(v: LegacyExplorer) -> Self {
        Self {
            attack_clock: super::AttackClock::Rejoining,
            pack: v.pack,
            vitals: v.vitals,
            station: v.station,
            bed: v.bed,
            progress: v.progress,
            ..Default::default()
        }
    }
}
// Version 2 checkpoints use positional Postcard records. Keep the original entity
// layout here so fields added to the current network and JSON formats cannot shift it.
#[derive(Deserialize)]
struct LegacyEntity {
    id: u64,
    at: Point,
    body: Body,
    health: u8,
    age: u32,
}

impl From<LegacyEntity> for Entity {
    fn from(old: LegacyEntity) -> Self {
        Self {
            id: old.id,
            at: old.at,
            body: old.body,
            health: old.health.into(),
            age: old.age,
            kit: Default::default(),
            fleece: 0,
        }
    }
}

#[derive(Deserialize)]
pub struct LegacyLife {
    time: u64,
    entities: Vec<LegacyEntity>,
    furnaces: Vec<(Cell, Furnace)>,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
}
impl From<LegacyLife> for Life {
    fn from(v: LegacyLife) -> Self {
        Self {
            time: v.time,
            entities: v.entities.into_iter().map(Entity::from).collect(),
            furnaces: v.furnaces,
            torches: v.torches,
            next_id: v.next_id,
            ..Self::legacy()
        }
    }
}

impl Life {
    pub fn legacy() -> Self {
        Self {
            environment: crate::environment::Environment::legacy(),
            ..Self::default()
        }
    }
}
