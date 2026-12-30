//! A courier has two distinct forms of custody. The single reference item
//! stays in its hand until reclaimed. Only its one inventory slot is delivered.
use super::*;
use crate::progress::Mode;
mod delivery;
mod resonance;
pub(super) use delivery::fly;

// The neighborhood index is the start of the tick. Also reserve destinations
// already reached this tick, so two couriers cannot move into the same gap.
// In older saves allow already intersecting bodies to separate.
pub(super) fn room_to_fly(s: &Senses<'_>, to: Point, flown: &[Point]) -> bool {
    let next = Mob { at: to, ..s.me };
    let blocks = |at| {
        let other = Mob { at, ..s.me };
        next.overlaps(other) && (!s.me.overlaps(other) || dist(to, at) <= dist(s.me.at, at))
    };
    !flown.iter().copied().any(blocks)
        && s.closest_matching(1.25, Some(Creature::Allay), |m| blocks(m.at))
            .is_none()
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Courier {
    hand: Option<(u64, Stack)>,
    cargo: Option<Stack>,
    // Spending the sample saves the Allay without revoking its bond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    remembered: Option<u64>,
    #[serde(default)]
    pickup_delay: u8,
    #[serde(default)]
    panic: u8,
    #[serde(default)]
    last_health: u16,
    #[serde(default)]
    rhythm: resonance::Rhythm,
    #[serde(default)]
    idle: u8,
}

impl Courier {
    pub(super) fn assign_solo(&mut self, owner: u64) {
        if self.remembered == Some(0) {
            self.remembered = Some(owner);
        }
        if let Some((liked, _)) = &mut self.hand
            && *liked == 0
        {
            *liked = owner;
        }
    }

    pub(super) fn items(&self) -> impl Iterator<Item = Stack> {
        self.hand.map(|h| h.1).into_iter().chain(self.cargo)
    }

    fn valid(&self) -> bool {
        self.pickup_delay <= 60
            && self.panic <= 60
            && self.last_health <= 20
            && self.rhythm.valid()
            && self.idle <= 60
            && (self.remembered.is_none() || self.hand.is_none())
            && self.hand.is_none_or(|(_, s)| s.count == 1 && s.valid())
            && self.cargo.is_none_or(|s| {
                s.valid()
                    && (self
                        .hand
                        .is_some_and(|(_, h)| delivery::matches_sample(h, s))
                        || (self.remembered.is_some() || self.hand.is_some())
                            && s == Stack::one(rescue::TOTEM))
            })
    }
}

impl Families {
    pub(in crate::life) fn liked_by(&self, id: u64, player: u64) -> bool {
        self.allays
            .get(&id)
            .and_then(|c| c.hand.map(|h| h.0).or(c.remembered))
            == Some(player)
    }

    pub(in crate::life) fn spend_sample(&mut self, id: u64) -> bool {
        let Some(c) = self.allays.get_mut(&id) else {
            return false;
        };
        let Some((owner, item)) = c.hand else {
            return false;
        };
        if item != Stack::one(rescue::TOTEM) {
            return false;
        }
        c.hand = None;
        c.remembered = Some(owner);
        true
    }
}

impl Life {
    pub(in crate::life) fn exchange_sample(
        &mut self,
        a: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        let e = &self.entities[index];
        if e.health == 0 || !matches!(e.body, Body::Creature(Creature::Allay)) {
            return false;
        }
        let (id, at) = (e.id, e.at);
        if let Some(item) = a.held(slot) {
            if self.allay_sample(id).is_some() || !item.valid() || !self.exact_home(item) {
                return false;
            }
            let sample = Stack { count: 1, ..item };
            // A packed hive, box or book is a unique custody claim. Even an
            // unrestricted player must move that claim rather than clone it.
            if a.mode != Mode::Creative
                || !sample.creative_copyable()
                || matches!(sample.id, 386 | 845) && sample.meta != 0
            {
                consume(a.held_mut(slot));
            }
            let courier = self.families.allays.entry(id).or_default();
            courier.remembered = None;
            courier.hand = Some((a.owner, sample));
            self.wild_since.remove(&id);
            a.journal.use_item(item.id);
            true
        } else {
            let Some(c) = self.families.allays.get_mut(&id) else {
                return false;
            };
            let Some((_, sample)) = c.hand.take() else {
                return false;
            };
            // Any player with an empty hand can recover a reference item.
            *a.held_mut(slot) = Some(sample);
            if let Some(cargo) = c.cargo.take() {
                self.drop_stack(at, cargo);
                self.pickups.allay_delivery(self.next_id, id, [0.; 3]);
            }
            true
        }
    }

    pub(super) fn allay_sample(&self, id: u64) -> Option<Stack> {
        self.families.allays.get(&id)?.hand.map(|h| h.1)
    }

    pub(in crate::life) fn allay_pose(&self, id: u64) -> crate::life::AllayPose {
        use crate::life::AllayPose;
        self.families.allays.get(&id).map_or(
            AllayPose {
                ready: true,
                ..Default::default()
            },
            |c| AllayPose {
                holding: c.hand.is_some(),
                delivering: c.cargo.is_some(),
                dancing: c.rhythm.dancing(),
                ready: c.rhythm.ready(),
            },
        )
    }

    pub(super) fn spill_allay(&mut self, e: &Entity) {
        if let Some(c) = self.families.allays.remove(&e.id) {
            for item in c.items() {
                self.drop_stack(e.at, item);
            }
        }
    }

    pub(in crate::life) fn allay_stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.families.allays.values().flat_map(Courier::items)
    }

    pub(in crate::life) fn valid_allays(&self) -> bool {
        let saved = &self.families.allays;
        if saved.is_empty() {
            return true;
        }
        let mut found = BTreeSet::new();
        for e in &self.entities {
            if let Some(c) = saved.get(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || !matches!(e.body, Body::Creature(Creature::Allay))
                    || !c.valid()
                    || !found.insert(e.id))
            {
                return false;
            }
        }
        found.len() == saved.len()
    }
}

#[cfg(test)]
mod tests;
