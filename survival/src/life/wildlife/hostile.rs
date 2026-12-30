//! Target selection, pursuit, ranged tactics and conditional aggression.
use super::*;
mod archery;
mod barrage;
pub(super) use barrage::Barrage;
mod chase;
mod grove;
mod piglins;
pub(super) use piglins::{GoldHolders, Instinct};
mod swoop;
pub(super) use swoop::Swoop;
mod tusks;
pub(super) use grove::Grove;
pub(super) use tusks::Herd;
mod ritual;
mod wither;
pub(super) use wither::Crown;
mod spells;
pub(super) use archery::{ArcherWalk, Bow};
use brain::{Alarm, Focus};
pub(super) use chase::Pursuit;
pub(super) use ritual::Ritual;
pub(super) use spells::Magic;
use std::collections::BTreeMap;
use terrain::{exposed, landing, water};

impl Brain {
    pub(super) fn skitter(&mut self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        let player = attention::nearest(s, 16., |p| {
            p.vulnerable && attention::Mark::player(p).visible(w, me)
        });
        let Some(player) = player else {
            if let Some((last, until)) = self.last_seen
                && until > s.now
                && dist(last, me.at) > 1.
            {
                return Plan::go(Goal::Investigate, last, 0.075)
                    .within(0.5)
                    .until(until);
            }
            if let Some(alarm) = self.alarm {
                return Plan::go(Goal::Investigate, alarm.origin, 0.095).within(1.);
            }
            if let Some(group) = self.group(s, 5.) {
                return group;
            }
            return self.roam(w, s, 0.048, 15.);
        };
        self.last_seen = Some((player.feet, s.now + 60));
        // The group approaches from several angles but bites the same
        // visible target. The host refreshes that permission each tick.
        let mut aim = player.feet;
        if s.closest(3., |m| m.kind == me.kind).is_some() {
            let angle = (mix(me.id) % 360) as f32 * std::f32::consts::PI / 180.;
            aim[0] += angle.cos() * 0.8;
            aim[2] += angle.sin() * 0.8;
        }
        Plan::go(Goal::Follow, aim, 0.135)
            .within(0.35)
            .target(Focus::Player(player.owner))
            .until(s.now + 1)
    }

    pub(super) fn cube_plan(&mut self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        self.cube_contacts.retain(|&(_, until)| s.now < until);
        let speed = 0.047 + 0.026 * f32::from(me.cube_size().unwrap());
        let eye = above(me.at, me.eye_height());
        let player = s
            .players
            .iter()
            .filter(|p| {
                p.active
                    && p.vulnerable
                    && dist(me.at, p.feet) <= (16. * p.target_visibility).clamp(2., 16.).powi(2)
                    && terrain::archer_sight(w, eye, p.eye)
            })
            .min_by(|a, b| {
                dist(a.feet, me.at)
                    .total_cmp(&dist(b.feet, me.at))
                    .then(a.owner.cmp(&b.owner))
            });
        if let Some(p) = player {
            return Plan::go(Goal::Follow, p.feet, speed)
                .target(Focus::Player(p.owner))
                .until(s.now + 1);
        }
        if let Some(m) = s.visible_kind(w, 16., Creature::IronGolem) {
            return Plan::go(Goal::Follow, m.at, speed)
                .target(Focus::Creature(m.id))
                .until(s.now + 1);
        }
        if self.plan.goal == Goal::Roam && self.plan.until > s.now && !self.plan.reached(me.at) {
            return self.plan;
        }
        let draw = s.draw(w);
        let angle = (draw % 360) as f32 * std::f32::consts::PI / 180.;
        let [x, y, z] = me.at;
        Plan::go(
            Goal::Roam,
            [x + angle.sin() * 8., y, z + angle.cos() * 8.],
            speed,
        )
        .until(s.now + 40 + (draw >> 9) % 61)
    }

    fn refuge(&mut self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        let safe = |w: &mut World, p| water(at(w, cell(p))) || !exposed(w, p);
        if safe(w, me.at) {
            return Some(Plan::wait(Goal::Shelter, me.at).until(s.now + 10));
        }
        let previous = self.plan.destination;
        if self.plan.goal == Goal::Shelter
            && self.plan.until > s.now
            && safe(w, previous)
            && terrain::fits(w, me, previous)
            && (water(at(w, cell(previous))) || landing(w, me, previous, 0., 0.).is_some())
        {
            return Some(
                Plan::go(Goal::Shelter, previous, 0.105)
                    .within(0.1)
                    .until(self.plan.until),
            );
        }
        if self.next_refuge > s.now {
            return None;
        }
        // Check nearby rings first. Prefer dry shade,
        // with water as a second escape route. Reject unreachable ledges.
        let [x, y, z] = cell(me.at);
        let mut pool = None;
        for r in 1_i32..=10 {
            let mut shade = None;
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let p = [(x + dx) as f32 + 0.5, me.at[1], (z + dz) as f32 + 0.5];
                    if !safe(w, p) || !clear_line(w, above(me.at, 1.), above(p, 1.)) {
                        continue;
                    }
                    if water(w.get(x + dx, y, z + dz)) {
                        if pool.is_none() && terrain::fits(w, me, p) {
                            pool = Some(p);
                        }
                    } else if let Some(dest) = landing(w, me, p, 1.25, 1.)
                        && !exposed(w, dest)
                        && shade.is_none_or(|old| dist(me.at, dest) < dist(me.at, old))
                    {
                        shade = Some(dest);
                    }
                }
            }
            if let Some(dest) = shade {
                return Some(
                    Plan::go(Goal::Shelter, dest, 0.105)
                        .within(0.1)
                        .until(s.now + 120),
                );
            }
        }
        if pool.is_none() {
            self.next_refuge = s.now + 20;
        }
        pool.map(|p| {
            Plan::go(Goal::Shelter, p, 0.105)
                .within(0.1)
                .until(s.now + 120)
        })
    }

    pub(super) fn retaliate(&self, w: &mut World, s: &Senses, speed: f32) -> Plan {
        if let Some(player) = s.visible_player(w, 24., |p| {
            p.vulnerable && self.alarm.is_none_or(|alarm| p.owner == alarm.owner)
        }) {
            return Plan::go(Goal::Pursue, player.feet, speed)
                .within(1.)
                .target(Focus::Player(player.owner));
        }
        if let Some(alarm) = self.alarm
            && dist(s.me.at, alarm.origin) > 2.
        {
            return Plan::go(Goal::Investigate, alarm.origin, speed).within(1.);
        }
        self.roam(w, s, 0.065, 12.)
    }

    pub(super) fn relocate(&mut self, w: &mut World, s: &Senses) -> Option<Point> {
        if s.now < self.next_blink {
            return None;
        }
        let me = s.me;
        let (around, radius) = match self.kind {
            k if k.companion() && !s.sitting => {
                if self.plan.goal == Goal::Pursue || self.resting_on_bed() {
                    return None;
                }
                let owner = s.player(me.owner?)?;
                if dist(owner.feet, me.at) < 12. * 12. {
                    return None;
                }
                (owner.feet, 2.)
            }
            Creature::Enderman => {
                let wet = water(at(w, cell(me.at)));
                let pursuing = self.pursuit.as_ref().is_some_and(|h| h.blink(s.now, me.at));
                if !std::mem::take(&mut self.evade)
                    && !wet
                    && !pursuing
                    && (self.pursuit.is_some()
                        || self.stare.is_some()
                        || !s.now.wrapping_add(me.id).is_multiple_of(240))
                {
                    return None;
                }
                (
                    if pursuing {
                        self.plan.destination
                    } else {
                        me.at
                    },
                    if pursuing { 3. } else { 5. },
                )
            }
            _ => return None,
        };
        self.next_blink = s.now + if self.kind.companion() { 10 } else { 50 };
        for i in 0..12 {
            let angle = (s.draw(w) % 36) as f32 * 0.175 + i as f32 * std::f32::consts::TAU / 12.;
            let (dx, dz) = angle.sin_cos();
            let x = (around[0] + dx * radius).floor() + 0.5;
            let z = (around[2] + dz * radius).floor() + 0.5;
            if w.loaded_block(cell([x, around[1], z])).is_none() {
                continue;
            }
            if let Some(dest) = landing(w, me, [x, around[1], z], 3., 2.)
                && (self.kind != Creature::Enderman || !water(at(w, cell(dest))))
                && s.players.iter().all(|p| dist(dest, p.feet) > 1.)
                && s.neighbors().all(|m| dist(dest, m.at) > 0.75)
                && (!self.kind.companion() || s.moved_pets.iter().all(|&p| dist(dest, p) > 0.75))
            {
                return Some(dest);
            }
        }
        None
    }
}

/// Approach distant targets, back away at close range and strafe within the band.
/// Flyers also adjust their altitude independently of their horizontal range.
fn skirmish(s: &Senses, target: Point, near: f32, far: f32, speed: f32, height: f32) -> Plan {
    let me = s.me;
    let dx = me.at[0] - target[0];
    let dz = me.at[2] - target[2];
    let distance = dx.hypot(dz);
    let mut destination = if distance < near {
        Plan::escape(me, target, speed).destination
    } else if distance > far {
        target
    } else {
        let sign = if mix(me.id ^ (s.now / 80)).is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        [me.at[0] + dz * sign, me.at[1], me.at[2] - dx * sign]
    };
    if height > 0. {
        let bob = (s.now.wrapping_add(me.id) % 120) as f32 * std::f32::consts::TAU / 120.;
        destination[1] = target[1] + height + bob.sin();
    }
    Plan::go(Goal::Skirmish, destination, speed)
}
