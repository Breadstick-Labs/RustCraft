//! Target selection, pursuit, ranged tactics and conditional aggression.
use super::*;
use brain::{Alarm, Focus};
use std::collections::BTreeMap;
use terrain::{exposed, landing, water};

impl Brain {
    pub(super) fn monster(&mut self, w: &mut World, s: &Senses) -> Plan {
        use Creature::*;
        let me = s.me;
        match me.kind {
            Pigman | Enderman if self.alarm.is_some() || me.threat => {
                return self.retaliate(w, s, if me.kind == Enderman { 0.15 } else { 0.112 });
            }
            Pigman => {
                if let Some(egg) = s.work {
                    return Plan::go(Goal::Forage, egg, 0.078).within(0.1);
                }
                return self
                    .group(s, 5.)
                    .unwrap_or_else(|| self.roam(w, s, 0.058, 14.));
            }
            Enderman => return self.roam(w, s, 0.06, 14.),
            Spider | CaveSpider | Zombie if self.alarm.is_some() => {
                return self.retaliate(w, s, 0.115);
            }
            Spider | CaveSpider if !me.threat => {
                return self
                    .shelter(w, s)
                    .unwrap_or_else(|| self.roam(w, s, 0.04, 9.));
            }
            _ => {}
        }
        let range = match me.kind {
            Ghast | Blaze => 32.,
            Silverfish => 9.,
            _ => 18.,
        };
        let disguise = me.kind.head_item();
        let player = s.visible_player(w, range, |p| {
            let range = if disguise == Some(p.helmet) {
                range * 0.5
            } else {
                range
            };
            p.vulnerable
                && (matches!(self.plan.focus,Some(Focus::Player(id)) if id==p.owner)
                    || dist(me.at, p.feet) <= (range * p.visibility).max(2.).powi(2))
        });
        // Shelter changes where a skeleton stands, not whom it can shoot.
        if matches!(me.kind, Skeleton | Stray | Bogged)
            && s.sunny
            && let Some(mut plan) = self.refuge(w, s)
        {
            if let Some(p) = player {
                self.last_seen = Some((p.feet, s.now + 70));
                plan.focus = Some(Focus::Player(p.owner));
            }
            return plan;
        }
        if me.kind == Zombie
            && player.is_none()
            && let Some(villager) = s.visible_kind(w, 14., Villager)
        {
            return herd::chase(villager, 0.078);
        }
        let Some(player) = player else {
            if let Some((point, until)) = self.last_seen
                && until > s.now
                && dist(point, me.at) > 1.
            {
                // A creeper already in priming range waits for sight to return.
                let stop = if me.kind == Creeper { 3. } else { 0.5 };
                return Plan::go(Goal::Investigate, point, 0.075)
                    .within(stop)
                    .until(until);
            }
            if let Some(alarm) = self.alarm {
                return Plan::go(Goal::Investigate, alarm.origin, 0.095).within(1.);
            }
            if matches!(me.kind, Zombie | Husk)
                && let Some(egg) = s.work
            {
                return Plan::go(Goal::Forage, egg, 0.078).within(0.1);
            }
            if matches!(me.kind, Silverfish | Zombie)
                && let Some(group) = self.group(s, 5.)
            {
                return group;
            }
            return self.roam(w, s, if me.kind == Ghast { 0.095 } else { 0.048 }, 15.);
        };
        self.last_seen = Some((player.feet, s.now + 70));
        let focus = Focus::Player(player.owner);
        match me.kind {
            Skeleton | Stray | Bogged => skirmish(s, player.feet, 6., 11., 0.073, 0.),
            Ghast => skirmish(s, player.feet, 14., 24., 0.105, 5.),
            Blaze => skirmish(s, player.feet, 5., 10., 0.091, 2.6),
            _ => {
                let (speed, stop) = match me.kind {
                    Spider => (0.115, 0.8),
                    CaveSpider => (0.134, 0.7),
                    Silverfish => (0.109, 0.6),
                    Slime => (0.121, 0.7),
                    MagmaCube => (0.142, 0.8),
                    Creeper => (0.078, 2.4),
                    _ => (0.076, 0.9),
                };
                // Nearby pursuers fan out around their quarry instead of all
                // converging on one point. Leave room for melee reach.
                if matches!(me.kind, Zombie | Silverfish | Spider | CaveSpider)
                    && s.closest(3., |m| m.kind == me.kind).is_some()
                {
                    let angle = (mix(me.id) % 360) as f32 * std::f32::consts::PI / 180.;
                    let [x, y, z] = player.feet;
                    let flank = [x + angle.cos() * 0.8, y, z + angle.sin() * 0.8];
                    Plan::go(Goal::Pursue, flank, speed).within(0.35)
                } else {
                    Plan::go(Goal::Pursue, player.feet, speed).within(stop)
                }
            }
        }
        .target(focus)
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

    pub(super) fn watch_gaze(&mut self, w: &mut World, s: &Senses, angry: &mut BTreeMap<u64, u64>) {
        let head = above(s.me.at, 2.5);
        for player in s
            .players
            .iter()
            .filter(|p| p.vulnerable && p.helmet != 4256)
        {
            let len = dist(player.eye, head).sqrt();
            if !(0.1..(24. * player.visibility).max(2.)).contains(&len) {
                continue;
            }
            let dot = (0..3)
                .map(|i| (head[i] - player.eye[i]) * player.gaze[i])
                .sum::<f32>();
            if dot > len * 0.998 && clear_line(w, player.eye, head) {
                let until = s.now + 800;
                self.alarm = Some(Alarm {
                    owner: player.owner,
                    origin: player.feet,
                    until,
                });
                angry.insert(s.me.id, until);
                self.next_thought = s.now;
                break;
            }
        }
    }

    pub(super) fn relocate(&mut self, w: &mut World, s: &Senses) -> Option<Point> {
        if s.now < self.next_blink {
            return None;
        }
        let me = s.me;
        let (around, radius) = match self.kind {
            Creature::Wolf if !s.sitting => {
                let owner = s.player(me.owner?)?;
                if dist(owner.feet, me.at) < 20. * 20. {
                    return None;
                }
                (owner.feet, 2.)
            }
            Creature::Enderman => {
                let wet = water(at(w, cell(me.at)));
                let pursuing =
                    self.plan.goal == Goal::Pursue && dist(me.at, self.plan.destination) > 8. * 8.;
                if !std::mem::take(&mut self.evade)
                    && !wet
                    && !pursuing
                    && !s.now.wrapping_add(me.id).is_multiple_of(240)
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
        self.next_blink = s.now + if self.kind == Creature::Wolf { 10 } else { 50 };
        for i in 0..12 {
            let angle = (s.draw(w) % 36) as f32 * 0.175 + i as f32 * std::f32::consts::TAU / 12.;
            let (dx, dz) = angle.sin_cos();
            let x = (around[0] + dx * radius).floor() + 0.5;
            let z = (around[2] + dz * radius).floor() + 0.5;
            if let Some(dest) = landing(w, me, [x, around[1], z], 3., 2.)
                && s.players.iter().all(|p| dist(dest, p.feet) > 1.)
                && s.neighbors().all(|m| dist(dest, m.at) > 0.75)
                && (self.kind != Creature::Wolf
                    || s.moved_pets.iter().all(|&p| dist(dest, p) > 0.75))
            {
                return Some(dest);
            }
        }
        None
    }

    pub(super) fn prime(&self, w: &mut World, e: &Entity, s: &Senses, fuse: &mut u8) -> bool {
        let range = if *fuse == 0 { 3. } else { 7. };
        let visible = s.players.iter().any(|p| {
            p.vulnerable
                && dist(e.at, p.feet) < range * range
                && clear_line(w, above(e.at, 1.), above(p.feet, 1.))
        });
        if visible || self.ignited {
            *fuse = fuse.saturating_add(1);
        } else {
            *fuse = fuse.saturating_sub(1);
        }
        *fuse >= 30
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
