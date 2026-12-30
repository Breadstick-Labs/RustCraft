use super::*;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Victim {
    Mob(u64),
    Peer(u64),
}

/// A single use can contact the same body every half second, even when
/// the first contact was too slow. This is separate from hurt immunity.
#[derive(Clone, Debug, Default)]
pub(in crate::life) struct Contacts {
    last: BTreeMap<(u64, u64, Victim), u64>,
    mobs: Vec<(u64, Point)>,
    craft: Vec<(u64, Point)>,
}

fn displacement(snapshot: &[(u64, Point)], id: u64, at: Point) -> Point {
    let Some((_, start)) = snapshot.iter().find(|(key, _)| *key == id) else {
        return [0.; 3];
    };
    let delta = std::array::from_fn(|i| at[i] - start[i]);
    // Teleports are not movement along a charge.
    if delta.iter().all(|v| v.abs() <= 3.) {
        delta
    } else {
        [0.; 3]
    }
}

impl Life {
    pub(in crate::life) fn track_spears(&mut self, active: bool) {
        let contacts = &mut self.spear_contacts;
        contacts.mobs.clear();
        contacts.craft.clear();
        if active {
            contacts
                .last
                .retain(|_, t| self.time.saturating_sub(*t) < 9);
            contacts
                .mobs
                .extend(self.entities.iter().map(|e| (e.id, e.at)));
            contacts
                .craft
                .extend(self.fleet.views().map(|v| (v.id, v.at)));
        } else {
            contacts.last.clear();
        }
    }

    pub(super) fn spear_motion(&self, actor: &Explorer, player: Option<&Player>) -> Point {
        match actor.mount {
            Some(Ride::Horse(id) | Ride::Pig(id)) => self
                .entities
                .iter()
                .find(|e| e.id == id)
                .map_or([0.; 3], |e| self.spear_contacts.mob(e)),
            Some(Ride::Craft(t)) => self.fleet.rider_view(t).map_or([0.; 3], |v| {
                displacement(&self.spear_contacts.craft, v.id, v.at)
            }),
            Some(Ride::Cushion(_)) => [0.; 3],
            None => player.map_or([0.; 3], Player::throw_motion),
        }
    }

    pub(in crate::life) fn unseat_creature(&mut self, id: u64) {
        if let Some(ticket) = self.passengers.remove(&id) {
            self.fleet.dismount(ticket);
            self.cart_ejections.insert(id, self.time);
        }
        // Being hit as a mount does not eject the riders above it.
        if self.jockeys.iter().any(|pair| pair.rider == id) {
            self.release_passenger_mob(id);
        }
        if self.horses.values().any(|horse| horse.jockey == Some(id)) {
            self.release_jockey(id);
        }
    }
}

impl Contacts {
    pub(super) fn mob(&self, e: &Entity) -> Point {
        displacement(&self.mobs, e.id, e.at)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::life) struct Impact {
    pub damage: u8,
    pub push: bool,
    pub unseat: bool,
}

impl Impact {
    pub(in crate::life) fn damage_with(self, bonus: u8) -> u8 {
        if self.damage == 0 {
            0
        } else {
            self.damage.saturating_add(bonus)
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Drive {
    owner: u64,
    since: u64,
    age: u16,
    tier: Tier,
    speed: f32,
    direction: Point,
    strength: i16,
}

fn projected(velocity: Point, direction: Point) -> f32 {
    20. * (velocity[0] * direction[0] + velocity[1] * direction[1] + velocity[2] * direction[2])
}

impl Drive {
    pub(super) fn start(
        life: &Life,
        actor: &Explorer,
        aim: Aim,
        player: Option<&Player>,
        tier: Tier,
    ) -> Option<Self> {
        let since = actor.weapon?.since;
        let elapsed = life
            .time
            .checked_sub(since)?
            .checked_sub(u64::from(tier.delay))?;
        if elapsed > u64::from(tier.damage_until) {
            return None;
        }
        Some(Self {
            owner: actor.owner,
            since,
            age: elapsed as u16,
            tier,
            speed: projected(life.spear_motion(actor, player), aim.direction),
            direction: aim.direction,
            strength: i16::from(actor.gear.strength()) - i16::from(actor.gear.weakness()),
        })
    }

    pub(super) fn contact(self, life: &mut Life, victim: Victim, motion: Point) -> Option<Impact> {
        let key = (self.owner, self.since, victim);
        let last = &mut life.spear_contacts.last;
        if last
            .get(&key)
            .is_some_and(|&tick| life.time.saturating_sub(tick) < 10)
        {
            return None;
        }
        last.insert(key, life.time);
        let relative = self.speed - projected(motion, self.direction);
        let push = self.age <= self.tier.push_until && self.speed >= 5.1;
        let unseat = self.age <= self.tier.unseat_until && self.speed >= self.tier.unseat_speed;
        let damage = if self.speed >= 0. && relative >= 4.6 {
            (1 + self.strength + (relative * self.tier.multiplier) as i16).clamp(0, 255) as u8
        } else {
            0
        };
        (damage > 0 || push || unseat).then_some(Impact {
            damage,
            push,
            unseat,
        })
    }
}
