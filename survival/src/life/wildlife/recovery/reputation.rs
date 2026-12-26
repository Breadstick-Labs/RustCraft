//! A resident remembers individual customers across changes of profession
//! and infection. Their impressions expire independently of shop restocks.
use super::*;

mod gossip;

const GRATITUDE: i32 = 100;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Opinion {
    since: u64,
    #[serde(deserialize_with = "bounded::<25, _>")]
    trade: u8,
    #[serde(deserialize_with = "bounded::<200, _>")]
    hurt: u8,
    #[serde(deserialize_with = "bounded::<100, _>")]
    killing: u8,
    #[serde(
        default,
        skip_serializing_if = "zero",
        deserialize_with = "bounded::<25, _>"
    )]
    thanks: u8,
}

fn zero(n: &u8) -> bool {
    *n == 0
}

fn bounded<'de, const MAX: u8, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let n = u8::deserialize(d)?;
    if n > MAX {
        return Err(serde::de::Error::custom("invalid merchant reputation"));
    }
    Ok(n)
}

impl Opinion {
    fn aged(mut self, now: u64) -> Self {
        let elapsed = now.saturating_sub(self.since);
        let days = (elapsed / DAY).min(255) as u8;
        self.since = now - elapsed % DAY;
        // Memories weaker than two points disappear altogether.
        let decay = |n: u8, rate| match n.saturating_sub(days.saturating_mul(rate)) {
            0 | 1 => 0,
            rest => rest,
        };
        self.trade = decay(self.trade, 2);
        self.hurt = decay(self.hurt, 20);
        self.killing = decay(self.killing, 10);
        self.thanks = decay(self.thanks, 1);
        self
    }

    fn empty(self) -> bool {
        self.trade == 0 && self.hurt == 0 && self.killing == 0 && self.thanks == 0
    }

    fn value(self) -> i32 {
        i32::from(self.trade) + i32::from(self.thanks)
            - i32::from(self.hurt)
            - 5 * i32::from(self.killing)
    }
}

impl Recovery {
    pub(super) fn prune_opinions(
        &mut self,
        entities: &[Entity],
        now: u64,
        living: Option<&BTreeSet<u64>>,
    ) {
        self.opinions.retain(|&id, customers| {
            if !living.map_or_else(
                || {
                    entities.iter().any(|e| {
                        e.id == id && (e.villager().is_some() || e.zombie_villager().is_some())
                    })
                },
                |set| set.contains(&id),
            ) {
                return false;
            }
            if now.is_multiple_of(1200) {
                customers.retain(|_, opinion| !opinion.aged(now).empty());
            }
            !customers.is_empty()
        });
    }

    fn remember(&mut self, id: u64, owner: u64, now: u64) -> &mut Opinion {
        let opinion = self
            .opinions
            .entry(id)
            .or_default()
            .entry(owner)
            .or_default();
        *opinion = opinion.aged(now);
        if opinion.empty() {
            opinion.since = now;
        }
        opinion
    }

    pub(in crate::life::wildlife) fn reputation(&self, id: u64, owner: u64, now: u64) -> i32 {
        let permanent = if self.grateful(id, owner) {
            GRATITUDE
        } else {
            0
        };
        permanent
            + self
                .opinions
                .get(&id)
                .and_then(|c| c.get(&owner))
                .map_or(0, |o| o.aged(now).value())
    }

    pub(super) fn thank(&mut self, id: u64, owner: u64, now: u64) {
        // Existing saves know the rescuer but not the time of the cure.
        // Preserve that permanent memory. Only a fresh cure starts the bonus.
        self.grateful.entry(id).or_default().insert(owner);
        self.remember(id, owner, now).thanks = 25;
    }

    pub(in crate::life::wildlife) fn traded(&mut self, id: u64, owner: u64, now: u64) {
        let o = self.remember(id, owner, now);
        o.trade = (o.trade + 2).min(25);
    }

    pub(in crate::life) fn forget_customer_history(&mut self, id: u64) {
        self.opinions.remove(&id);
        self.grateful.remove(&id);
    }
}

impl Life {
    // Call after actual player damage, before removing the victim. The
    // witness must see the victim, not necessarily the attacker.
    pub(in crate::life) fn resident_harmed(
        &mut self,
        w: &mut World,
        id: u64,
        owner: u64,
        at: Point,
    ) {
        let Some(victim) = self.entities.iter().find(|e| e.id == id) else {
            return;
        };
        if victim.health != 0 {
            let o = self.recovery.remember(id, owner, self.time);
            o.hurt = (o.hurt + 25).min(200);
            return;
        }
        let eyes = |e: &Entity, feet| {
            above(
                feet,
                Creature::Villager
                    .species()
                    .dimensions(matches!(e.body, Body::Young(_)))[2],
            )
        };
        let origin = eyes(victim, at);
        for e in &self.entities {
            if e.health > 0
                && e.villager().is_some()
                && dist(at, e.at) <= 16. * 16.
                && terrain::loaded_sight(w, origin, eyes(e, e.at))
            {
                let o = self.recovery.remember(e.id, owner, self.time);
                o.killing = (o.killing + 25).min(100);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn customers_survive_owner_binding_and_weak_memories_expire_after_reload() {
        let mut life = Life::default();
        let origin = [0.5, 116., 0.5];
        life.recovery.traded(1, 42, 0);
        life.entity(origin, Body::Creature(Creature::Villager), 20);
        assert_eq!(life.recovery.reputation(1, 42, 0), 0);
        for _ in 0..32 {
            life.recovery.traded(1, 0, 20);
        }
        life.recovery.traded(1, 71, 20);
        life.recovery.assign_solo_owner(42);
        let mut r: Recovery =
            serde_json::from_slice(&serde_json::to_vec(&life.recovery).unwrap()).unwrap();
        assert_eq!(r.reputation(1, 0, 20), 0);
        assert_eq!(r.reputation(1, 42, DAY + 19), 25);
        assert_eq!(r.reputation(1, 42, DAY + 20), 23);
        assert_eq!(r.reputation(1, 71, DAY + 20), 0);
        assert_eq!(r.reputation(1, 42, 11 * DAY + 20), 3);
        assert_eq!(r.reputation(1, 42, 12 * DAY + 20), 0);
        r.prune_opinions(&life.entities, 13 * DAY, None);
        assert!(r.opinions.is_empty());
        r.traded(1, 42, 13 * DAY);
        r.prune_opinions(&[], 13 * DAY, None);
        assert!(r.opinions.is_empty());
    }

    #[test]
    fn witness_uses_loaded_sight_and_exact_distance_before_attributing_a_kill() {
        let mut w = World::new(19);
        for x in 0..=16 {
            for y in 116..120 {
                w.set(x, y, 0, Block::Air);
            }
        }
        let mut life = Life::default();
        let at = [0.5, 116., 0.5];
        let adult = Body::Creature(Creature::Villager);
        life.entity(at, adult, 20);
        life.entity([16.5, 116., 0.5], adult, 20);
        life.entity([16.51, 116., 0.5], adult, 20);
        life.entity([-1.5, 116., 0.5], adult, 20);
        life.entity([7.5, 116., 0.5], Body::Young(Creature::Villager), 20);
        let columns = w.loaded_count();
        assert!(w.loaded_block([-1, 117, 0]).is_none());
        life.resident_harmed(&mut w, 1, 17, at);
        assert_eq!(life.recovery.reputation(1, 17, 0), -25);
        assert_eq!(life.recovery.reputation(1, 17, DAY), -5);
        assert_eq!(life.recovery.reputation(1, 17, 2 * DAY), 0);
        assert_eq!(life.recovery.reputation(2, 17, 0), 0);
        life.entities[0].health = 0;
        life.resident_harmed(&mut w, 1, 17, at);
        assert_eq!(life.recovery.reputation(2, 17, 0), -125);
        assert_eq!(life.recovery.reputation(2, 17, DAY), -75);
        assert_eq!(life.recovery.reputation(2, 17, 2 * DAY), -25);
        assert_eq!(life.recovery.reputation(2, 17, 3 * DAY), 0);
        assert_eq!(life.recovery.reputation(2, 19, 0), 0);
        assert_eq!(life.recovery.reputation(3, 17, 0), 0);
        assert_eq!(life.recovery.reputation(4, 17, 0), 0);
        assert_eq!(life.recovery.reputation(5, 17, 0), -125);
        assert_eq!(w.loaded_count(), columns);
    }

    #[test]
    fn corrupt_customer_values_cannot_overflow_next_exchange() {
        for field in ["trade", "hurt", "killing", "thanks"] {
            let mut raw = serde_json::to_value(Opinion::default()).unwrap();
            raw[field] = 255.into();
            assert!(serde_json::from_value::<Opinion>(raw).is_err());
        }
    }
}
