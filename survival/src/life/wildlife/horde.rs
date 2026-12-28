//! Zombie reinforcements, leader traits, door breaking and village sieges.
//! Damage can call one additional member of the same zombie population.
//! Defer admission until all damage, removals and player pushes are known.
//! In particular, the caller need not survive until the next world tick.
use super::*;
use crate::rules::ServerRules;
use brain::Focus;
use std::collections::BTreeMap;

mod doors;
#[cfg(test)]
mod leaders;
mod placement;
mod siege;
pub(super) use siege::{claimed_sites, dormant_claims, in_village, near_village, section};
#[cfg(test)]
mod tests;

const MILLION: u64 = 1_000_000;
const CHARGE: u32 = 50_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Horde {
    members: BTreeMap<u64, Member>,
    // Health brought across a gate without a roll. This can be spent but
    // never increases a healing cap or grants reinforcement or door rolls.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    carried_hp: BTreeMap<u64, u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Call>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    siege: Option<siege::Siege>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Member {
    kind: Creature,
    // Parts per million keep repeated five-point charges exact.
    chance: u32,
    draw: u64,
    health: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    leader_hp: Option<u16>,
    #[serde(default)]
    doors: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    breach: Option<doors::Breach>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Call {
    caller: u64,
    at: Cell,
    infected: bool,
    focus: Focus,
    last: Point,
    draw: u64,
}

fn family(e: &crate::life::Actor) -> Option<Creature> {
    match e.body {
        Body::Creature(k) | Body::Young(k) if k.zombie_family() || k == Creature::Pigman => Some(k),
        _ => None,
    }
}

impl crate::life::Actor {
    pub(in crate::life) fn leader_range(&self) -> Option<std::ops::RangeInclusive<u16>> {
        family(self).map(|kind| kind.max_hp() * 2..=kind.max_hp() * 5)
    }
}

impl Horde {
    pub(in crate::life) fn handles(&self) -> impl Iterator<Item = &u64> {
        self.members
            .keys()
            .chain(self.carried_hp.keys())
            .chain(self.pending.iter().map(|call| &call.caller))
    }

    pub(in crate::life) fn empty(&self) -> bool {
        self.members.is_empty()
            && self.carried_hp.is_empty()
            && self.pending.is_empty()
            && self.siege.is_none()
    }

    pub(super) fn cross(&mut self, id: u64, destination: &mut Self, new: u64) {
        // Door progress and calls aimed at a position in this world cannot
        // follow the traveler. Keep the roll, draw and accumulated charges.
        if let Some(mut member) = self.members.remove(&id) {
            member.breach = None;
            self.pending.retain(|call| call.caller != id);
            destination.members.insert(new, member);
        }
        if let Some(hp) = self.carried_hp.remove(&id) {
            destination.carried_hp.insert(new, hp);
        }
    }

    pub(in crate::life) fn preserve_arrivals(&mut self, actors: &[Entity]) {
        for e in actors {
            if family(e) == Some(Creature::Pigman)
                && e.health > Creature::Pigman.max_hp()
                && !self.members.contains_key(&e.id)
            {
                self.carried_hp.insert(e.id, e.health);
            }
        }
    }

    fn leader_health(&self, e: &Entity) -> Option<u16> {
        family(e)
            .and_then(|kind| self.members.get(&e.id).filter(|m| m.kind == kind))
            .and_then(|m| m.leader_hp)
    }

    pub(in crate::life) fn cap(&self, e: &Entity, base: u16) -> u16 {
        self.leader_health(e).unwrap_or(base)
    }

    pub(in crate::life) fn fits_health(&self, e: &Entity, base: u16) -> bool {
        if let Some(&limit) = self.carried_hp.get(&e.id) {
            return family(e) == Some(Creature::Pigman)
                && !self.members.contains_key(&e.id)
                && limit > base
                && e.leader_range().is_some_and(|range| limit <= *range.end())
                && e.health <= limit;
        }
        // Zombie records can survive a cure until the next observation.
        // A Pigman never changes back into another species.
        if self
            .members
            .get(&e.id)
            .is_some_and(|m| m.kind == Creature::Pigman)
            && family(e) != Some(Creature::Pigman)
        {
            return false;
        }
        match self.leader_health(e) {
            Some(rolled) => {
                e.leader_range()
                    .is_some_and(|range| range.contains(&rolled))
                    && e.health <= rolled
            }
            None => e.health <= base,
        }
    }

    fn arrival(&mut self, e: &mut Entity, seed: u64, difficulty: f32, converted: bool) {
        let Some(kind) = family(e) else { return };
        self.members.entry(e.id).or_insert_with(|| {
            let regional = ((difficulty - 2.) * 0.5).clamp(0., 1.);
            let mut chance = if kind == Creature::Pigman {
                0
            } else {
                (mix(seed ^ 0x7c14_16b9) % 100_000) as u32
            };
            // Attribute rolls are independent of one another and of the kit.
            let leader = mix(seed ^ 0x9551_39ff) % MILLION < (50_000. * regional) as u64;
            let doors = leader || mix(seed ^ 0x4fc4_dba2) % MILLION < (100_000. * regional) as u64;
            let leader_hp = leader.then(|| {
                chance += 500_000 + (mix(seed ^ 0xa5e3_09f7) % 250_000) as u32;
                let scale = 2. + (mix(seed ^ 0xb42e_3130) % MILLION) as f32 * 0.000003;
                let cap = (f32::from(kind.max_hp()) * scale).round() as u16;
                if !converted {
                    e.health = cap;
                }
                cap
            });
            Member {
                kind,
                chance,
                draw: mix(seed ^ e.id.rotate_left(33) ^ 0xec4f_7fad),
                health: e.health,
                leader_hp,
                doors,
                breach: None,
            }
        });
    }

    pub(super) fn convert(&mut self, e: &mut Entity, seed: u64, difficulty: f32) {
        self.members.remove(&e.id);
        self.pending.retain(|call| call.caller != e.id);
        self.arrival(e, seed, difficulty, true);
    }

    pub(in crate::life) fn struck(
        &mut self,
        e: &Entity,
        brain: Option<&Brain>,
        owner: u64,
        origin: Point,
        rules: ServerRules,
    ) {
        self.hit(e, brain, Some((Focus::Player(owner), origin)), rules);
    }

    pub(super) fn bitten(
        &mut self,
        e: &Entity,
        brain: Option<&Brain>,
        source: Mob,
        rules: ServerRules,
    ) {
        self.hit(
            e,
            brain,
            Some((Focus::Creature(source.id), source.at)),
            rules,
        );
    }

    fn hit(
        &mut self,
        e: &Entity,
        brain: Option<&Brain>,
        source: Option<(Focus, Point)>,
        rules: ServerRules,
    ) {
        let Some(member) = self.members.get_mut(&e.id) else {
            return;
        };
        member.health = e.health;
        if rules.difficulty != Difficulty::Hard
            || !rules.spawn_monsters
            || member.chance == 0
            || family(e) != Some(member.kind)
        {
            return;
        }
        let Some((focus, last)) = brain.and_then(Brain::quarry_report).or(source) else {
            return;
        };
        member.draw = mix(member.draw.wrapping_add(0x9e37_79b9_7f4a_7c15));
        if member.draw % MILLION < u64::from(member.chance) && self.pending.len() < 256 {
            self.pending.push(Call {
                caller: e.id,
                at: cell(e.at),
                infected: e.zombie_villager().is_some(),
                focus,
                last,
                draw: member.draw,
            });
        }
    }

    // Fire, poison and similar damage without a living attacker only count
    // during an active pursuit. Direct hits have already moved the baseline.
    pub(super) fn observe(
        &mut self,
        e: &Entity,
        brains: &BTreeMap<u64, Brain>,
        rules: ServerRules,
    ) {
        if !self.carried_hp.is_empty() && e.health <= Creature::Pigman.max_hp() {
            self.carried_hp.remove(&e.id);
        }
        let Some(member) = self.members.get_mut(&e.id) else {
            return;
        };
        if family(e) != Some(member.kind) {
            self.members.remove(&e.id);
        } else if e.health < member.health {
            self.hit(e, brains.get(&e.id), None, rules);
        } else {
            member.health = e.health;
        }
    }

    pub(super) fn prune(&mut self, living: &BTreeSet<u64>) {
        self.members.retain(|id, _| living.contains(id));
        self.carried_hp.retain(|id, _| living.contains(id));
    }
}

impl Life {
    pub(super) fn roll_horde(&mut self, seed: u64) {
        let Some(e) = self.entities.last().filter(|e| family(e).is_some()) else {
            return;
        };
        let difficulty = self.local_difficulty(cell(e.at));
        self.horde
            .arrival(self.entities.last_mut().unwrap(), seed, difficulty, false);
    }

    pub(super) fn reinforcements(&mut self, w: &mut World, players: &[Observer]) {
        for call in std::mem::take(&mut self.horde.pending) {
            let Some(member) = self.horde.members.get(&call.caller) else {
                continue;
            };
            let kind = member.kind;
            // An earlier successful request from the same caller may have
            // reduced its odds since the hit was recorded.
            if call.draw % MILLION >= u64::from(member.chance)
                || self.rules.difficulty != Difficulty::Hard
                || !self.may_spawn(kind)
            {
                continue;
            }
            let Some((at, draw)) = self.find_reinforcement(w, &call, kind, players) else {
                continue;
            };
            if call.infected {
                self.spawn_hatchling(w, recovery::infected(at, draw), draw);
                self.wild_since.insert(self.next_id, self.time);
            } else {
                self.admit_natural(w, at, kind, draw);
            }
            let child = self.entities.last().unwrap();
            for who in [call.caller, child.id] {
                if let Some(m) = self.horde.members.get_mut(&who) {
                    m.chance = m.chance.saturating_sub(CHARGE);
                }
            }
            // Transfer one report. No second alarm or sight through cover.
            let valid = match call.focus {
                Focus::Player(owner) => players.iter().any(|p| p.owner == owner && p.vulnerable),
                Focus::Creature(id) => self
                    .entities
                    .iter()
                    .any(|e| e.id == id && e.health > 0 && e.collision_body().is_some()),
            };
            if valid
                && let Some(me) = Mob::snapshot(child, &self.environment, self.night(), self.time)
            {
                let mut brain = Brain::new(me, self.time);
                brain.answer_call(call.focus, call.last, self.time, child.weapon());
                self.brains.insert(child.id, brain);
            }
            self.try_chicken_jockey(w, draw);
        }
    }
}
