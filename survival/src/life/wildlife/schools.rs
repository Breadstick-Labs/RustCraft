//! A fish's two colors (or size or inflation) fit the existing appearance
//! byte. The pattern and simulation clocks stay attached to its stable ID.
use super::*;
use crate::fish::{Fish, Pattern, Puff, Size};
use std::collections::BTreeMap;

mod defense;
mod habitat;
mod swim;
#[cfg(test)]
mod tests;
mod view;
pub(in crate::life) use defense::touch;
pub use view::FishView;

pub(in crate::life) fn dimensions(kind: Creature, appearance: u8) -> (f32, f32) {
    match kind {
        Creature::TropicalFish => (0.25, 0.4),
        Creature::Salmon => {
            let scale = Size::ALL
                .get(appearance as usize)
                .copied()
                .unwrap_or_default()
                .scale();
            (0.35 * scale, 0.4 * scale)
        }
        Creature::Pufferfish => {
            let width = Puff::ALL
                .get(appearance as usize)
                .copied()
                .unwrap_or_default()
                .width();
            (width * 0.5, width)
        }
        _ => (0.25, 0.3),
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::life) struct Swimmer {
    pattern: Option<Pattern>,
    released: bool,
    dry: u16,
    tension: u8,
    // Consecutive ticks with a threat (+) or since it left (-).
    #[serde(default, skip_serializing_if = "no_alarm")]
    alarm: i8,
}

fn no_alarm(alarm: &i8) -> bool {
    *alarm == 0
}

impl Swimmer {
    fn puff(self) -> Puff {
        match self.tension {
            0 => Puff::Calm,
            1..=39 => Puff::Warning,
            _ => Puff::Full,
        }
    }
}

// One record per body. Cap reads before allocation, including malformed
// inputs that repeat the same entity key.
pub(in crate::life) fn load<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<BTreeMap<u64, Swimmer>, D::Error> {
    load_records(de, |record: &Swimmer| {
        record.dry < terrain::DRY_LIMIT
            && record.tension <= 100
            && (-102..=41).contains(&record.alarm)
    })
}

pub(super) fn load_records<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    de: D,
    valid: fn(&T) -> bool,
) -> Result<BTreeMap<u64, T>, D::Error> {
    use serde::de::{Error, MapAccess, Visitor};
    struct Load<T>(fn(&T) -> bool);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Load<T> {
        type Value = BTreeMap<u64, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("aquatic records keyed by unique nonzero IDs")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut records = BTreeMap::new();
            while let Some((id, record)) = map.next_entry::<u64, T>()? {
                if id == 0
                    || records.len() >= Life::VIEW_LIMIT
                    || !(self.0)(&record)
                    || records.insert(id, record).is_some()
                {
                    return Err(A::Error::custom("invalid aquatic record"));
                }
            }
            Ok(records)
        }
    }
    de.deserialize_map(Load(valid))
}

impl Life {
    pub(in crate::life) fn fish_arrival(&mut self, at: Point, fish: Fish, hp: u8, released: bool) {
        self.append_entity(at, Body::Creature(fish.kind()), hp.into());
        let e = self.entities.last_mut().unwrap();
        e.fleece = fish.appearance();
        self.swimmers.insert(
            e.id,
            Swimmer {
                pattern: match fish {
                    Fish::Tropical(t) => Some(t.pattern),
                    _ => None,
                },
                tension: match fish {
                    Fish::Pufferfish(Puff::Full) => 100,
                    Fish::Pufferfish(Puff::Warning) => 1,
                    _ => 0,
                },
                released,
                ..Default::default()
            },
        );
    }

    pub fn fish_at(&self, e: &Entity) -> Option<Fish> {
        let Body::Creature(kind) = e.body else {
            return None;
        };
        let record = self.swimmers.get(&e.id)?;
        if record.pattern.is_some() != (kind == Creature::TropicalFish)
            || kind != Creature::Pufferfish && (record.tension != 0 || record.alarm != 0)
            || kind == Creature::Pufferfish && e.fleece != record.puff() as u8
        {
            return None;
        }
        Fish::from_parts(kind, e.fleece, record.pattern.unwrap_or_default())
    }

    pub fn valid_fish(&self) -> bool {
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            if e.glow_squid() {
                if !e.valid_glow()
                    || e.health == 0
                    || e.id > self.next_id
                    || !seen.insert(e.id)
                    || self.swimmers.contains_key(&e.id)
                    || !self
                        .glow_squids
                        .get(&e.id)
                        .is_some_and(glow::Swimmer::valid)
                {
                    return false;
                }
                continue;
            }
            if self.glow_squids.contains_key(&e.id) {
                return false;
            }
            match e.body {
                Body::Young(kind) if kind.fish() => return false,
                Body::Creature(kind) if kind.fish() => (),
                _ if self.swimmers.contains_key(&e.id) => return false,
                _ => continue,
            }
            if e.id == 0
                || e.id > self.next_id
                || !seen.insert(e.id)
                || !(1..=3).contains(&e.health)
                || !e.at.into_iter().all(f32::is_finite)
                || self.fish_at(e).is_none()
            {
                return false;
            }
        }
        seen.len() == self.swimmers.len() + self.glow_squids.len()
            && self.swimmers.len() <= Self::VIEW_LIMIT
            && self.glow_squids.len() <= Self::VIEW_LIMIT
            && self.spawner_ticks.iter().all(|(p, count)| {
                !matches!(count, Countdown::Fish { .. } | Countdown::Assigned { .. })
                    || crate::life::saved_cell(p[1])
            })
    }

    pub(in crate::life) fn capture_fish(
        &mut self,
        w: &World,
        actor: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        if actor.pack.items.belt.get(slot) != Some(&Some(Stack::one(326))) {
            return false;
        }
        let e = &self.entities[index];
        let Some(mut bucket) = self
            .fish_at(e)
            .and_then(|fish| fish.bucket(u8::try_from(e.health).ok()?))
        else {
            return false;
        };
        if let Some(name) = self.names.get(&e.id) {
            if !actor.can_store_named_bucket() {
                return true;
            }
            let Some(name) = TagName::new(name) else {
                return true;
            };
            let Some(named) = self.library.seal_pond(w, bucket, name) else {
                return true;
            };
            bucket = named;
            self.names.remove(&e.id);
        }
        self.swimmers.remove(&e.id);
        self.brains.remove(&e.id);
        self.burning.remove(&e.id);
        self.creature_recovery.remove(&e.id);
        self.alchemy.clear_creature(e.id);
        let at = self.entities.remove(index).at;
        self.fill_container(actor, slot, at, bucket);
        actor.journal.use_item(326);
        actor.interaction.tell(Feedback::DrewWater, self.time);
        true
    }

    pub(in crate::life) fn release_fish(
        &mut self,
        w: &mut World,
        p: Cell,
        bucket: Stack,
    ) -> Option<u16> {
        if self.entities.len() >= 256 || !w.contains_y(p[1]) {
            return None;
        }
        let stored = if bucket.is_named_pond() {
            w.loaded_block(p)?;
            self.library.pond(bucket)?.bucket
        } else {
            bucket
        };
        let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
        let (fish, hp) = Fish::release(stored, roll)?;
        let feet = [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5];
        let mob = Mob {
            appearance: fish.appearance(),
            ..Mob::unowned(fish.kind(), feet, false)
        };
        // Check the actual size before changing the fluid. A large salmon
        // must not consume the bucket and disappear into a narrow channel.
        if !self.spawn_room(w, mob) {
            return None;
        }
        if at(w, p) != Block::Water {
            self.use_bucket(w, p, 326)?;
        }
        self.fish_arrival(feet, fish, hp, true);
        if let Some(packed) = self.library.take_pond(bucket) {
            self.names.insert(self.next_id, packed.name.to_string());
        }
        Some(325)
    }
}
