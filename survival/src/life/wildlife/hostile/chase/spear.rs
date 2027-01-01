//! Spear motion is sampled between complete world steps. Using the
//! passenger's commanded speed would let a blocked mount deal damage.
use super::*;
mod history;
use crate::life::combat::spear::{Impact, Tier, mob_reaches, profile};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Contact {
    victim: Focus,
    feet: Point,
    sampled: u64,
    next: u64,
    #[serde(skip)]
    impact: Option<Impact>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Charge {
    tier: u16,
    root: u64,
    at: Point,
    since: Option<u64>,
    started: u64,
    away: Option<(Point, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    contacts: Vec<Contact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coasting: Option<f32>,
}

impl Charge {
    fn new(weapon: Weapon, root: u64, at: Point, started: u64) -> Self {
        Self {
            tier: Self::tier(weapon),
            root,
            at,
            since: None,
            started,
            away: None,
            contacts: Vec::new(),
            coasting: None,
        }
    }

    fn tier(weapon: Weapon) -> u16 {
        // Weapon's contiguous spear variants are in item tier order.
        533 + (weapon as u16 - Weapon::WoodenSpear as u16)
    }

    pub(super) fn held(&self, now: u64) -> Option<u16> {
        Some(now.checked_sub(self.since?)?.min(u64::from(u16::MAX)) as u16)
    }

    // The quarry determines aim, not eligibility. Clip each body against
    // that same ray and charge its own ten-tick contact interval.
    fn thrust(&mut self, w: &mut World, s: &Senses, root: Mob, aim: Point, tier: Tier, held: u16) {
        let me = s.me;
        let eye = above(me.at, me.eye_height());
        let d = dist(eye, aim).sqrt();
        // One frame before activation is enough to sample a closing body.
        if d < 0.001 || self.away.is_some() || !tier.mob_active(held.saturating_add(1)) {
            return;
        }
        let dir = std::array::from_fn(|i| (aim[i] - eye[i]) / d);
        let project = |v: Point| 20. * (v[0] * dir[0] + v[1] * dir[1] + v[2] * dir[2]);
        let speed = project(travel(self.at, root.at));
        let mut probe = |target: Mark, radius: f32, motion: Option<Point>| {
            if dist(eye, target.feet) > 10. * 10. {
                return;
            }
            let i = self
                .contacts
                .binary_search_by_key(&target.focus, |c| c.victim)
                .unwrap_or_else(|i| {
                    self.contacts.insert(
                        i,
                        Contact {
                            victim: target.focus,
                            feet: target.feet,
                            sampled: s.now,
                            next: 0,
                            impact: None,
                        },
                    );
                    i
                });
            let c = &mut self.contacts[i];
            let motion = motion.unwrap_or_else(|| {
                if c.sampled == s.now.saturating_sub(1) {
                    travel(c.feet, target.feet)
                } else {
                    [0.; 3]
                }
            });
            c.feet = target.feet;
            c.sampled = s.now;
            if tier.mob_active(held)
                && s.now >= c.next
                && mob_reaches(w, eye, dir, target.feet, radius, target.height)
            {
                c.next = s.now.saturating_add(10);
                c.impact =
                    tier.mob_hit(held, me.kind.species().hit, speed, speed - project(motion));
            }
        };
        // Skip passengers before updating contact cooldowns. A player can
        // board or leave between consecutive snapshots of the same charge.
        for &p in s
            .players
            .iter()
            .filter(|p| p.active && p.vulnerable && p.animal_mount != Some(root.id))
        {
            // Mounted feet already include their vehicle's movement.
            probe(
                Mark::player(p),
                0.3,
                (!p.ride_or_flight).then_some(p.motion),
            );
        }
        for m in s
            .neighbors()
            .filter(|m| m.id != me.id && m.id != root.id && s.seats.get(&m.id) != Some(&root.id))
        {
            probe(Mark::creature(m), m.radius(), None);
        }
    }
}

fn travel(prev: Point, now: Point) -> Point {
    let v = std::array::from_fn(|i| now[i] - prev[i]);
    if v.iter().all(|x| x.abs() <= 3.) {
        v
    } else {
        [0.; 3]
    }
}

// Search to either side before settling for a straight retreat. A
// candidate must have support and clearance in already loaded terrain.
fn retreat(w: &mut World, root: Mob, from: Point, distance: f32, left: bool) -> Option<Point> {
    let read = terrain::TerrainRead::Loaded;
    let direction = Plan::escape(root, from, 1.).destination;
    let x = (direction[0] - root.at[0]) / 6.;
    let z = (direction[2] - root.at[2]) / 6.;
    let side = if left { 0.65 } else { -0.65 };
    for offset in [side, -side, 0.] {
        let mut p = root.at;
        p[0] += distance * (x - z * offset);
        p[2] += distance * (z + x * offset);
        if let Some((y, _)) = terrain::surface_contact_read(w, p, 0.001, p[1] - 2., p[1] + 1., read)
        {
            p[1] = y;
            if terrain::fits_read(w, root, p, read) {
                return Some(p);
            }
        }
    }
    None
}

impl Pursuit {
    // A charge can still remember the mount and earlier victims after
    // the original quarry leaves the scene.
    pub(in crate::life::wildlife) fn targets(&self) -> impl Iterator<Item = Focus> + '_ {
        std::iter::once(self.focus).chain(self.spear.iter().flat_map(|charge| {
            std::iter::once(Focus::Creature(charge.root))
                .chain(charge.contacts.iter().map(|hit| hit.victim))
        }))
    }

    pub(super) fn charge(
        &mut self,
        w: &mut World,
        s: &Senses,
        weapon: Weapon,
        ride: Option<Mob>,
    ) -> Plan {
        let now = s.now;
        let root = ride.unwrap_or(s.me);
        let id = Charge::tier(weapon);
        let tier = profile(id).expect("spear tier");
        let mut c = self
            .spear
            .take()
            .filter(|c| c.tier == id && c.root == root.id)
            .unwrap_or_else(|| Charge::new(weapon, root.id, root.at, now));
        let mounted = ride.is_some();
        let top = match root.kind {
            Creature::ZombieHorse => 0.21855,
            Creature::CamelHusk => 0.28546,
            Creature::Piglin => 0.26982,
            Creature::Pigman => 0.17269,
            _ if root.young => 0.2622,
            _ => 0.11652,
        };
        let seen = self.seen == now;
        let close = dist(s.me.at, self.last) <= 10. * 10.;
        let stop = if mounted { 1.55 } else { 1.4 };
        let mut plan = Plan::go(
            if seen {
                Goal::Pursue
            } else {
                Goal::Investigate
            },
            self.last,
            top,
        )
        .within(stop);
        c.contacts.retain_mut(|hit| {
            hit.impact = None;
            hit.next > now || hit.sampled == now.saturating_sub(1)
        });
        if let Some((place, until)) = c.away
            && (now >= until || dist(root.at, place) <= 0.5 * 0.5)
        {
            c.away = None;
            c.started = now;
        }
        if seen && close && c.since.is_none() && c.away.is_none() {
            c.since = Some(now);
        }
        if let Some(held) = c.held(now) {
            let expired = held >= tier.mob_duration() - 2;
            if expired {
                c.since = None;
            } else if seen && close {
                c.thrust(w, s, root, self.eye, tier, held);
            }
            // Pick one destination for the whole turnaround. The amount
            // of room needed depends on body size, not on previous hits.
            let [dx, _, dz] = travel(c.at, root.at);
            // The mount already has one steering step queued. Start braking
            // on that step, and let residual velocity decay through the turn.
            let mut end = root.at;
            if mounted {
                end[0] += dx;
                end[2] += dz;
            }
            let stopped = seen && c.away.is_none() && (plan.reached(root.at) || plan.reached(end));
            let speed = dx.hypot(dz);
            let coast = c.coasting.take().map_or(speed, |v| v.min(speed)) * 0.546;
            if !expired && stopped && coast > 0.05 {
                plan.stop = 1.;
                plan.speed = coast.min(top);
                c.coasting = mounted.then_some(plan.speed);
            } else if expired || (stopped && tier.mob_active(held) && held % 2 == 1) {
                let radius = if expired {
                    10.
                } else if mounted {
                    9.
                } else {
                    5.5
                };
                if let Some(place) = retreat(w, root, self.last, radius, s.draw(w) & 1 != 0) {
                    c.away = Some((place, now.saturating_add(100)));
                    // A walking attacker can turn without a fresh
                    // approach delay. Riders must steer through the mount.
                    c.started = if mounted { now } else { now.saturating_sub(2) };
                }
            }
        }
        if let Some((place, _)) = c.away {
            plan = Plan::go(Goal::Skirmish, place, top).within(0.5);
        }
        // Ground drag acts again after each change of direction. Mounted
        // steering reaches the vehicle on the following world step.
        let stride = now.saturating_sub(c.started.saturating_add(1)).min(20);
        plan.speed *= 1. - 0.546f32.powi(stride as i32);
        if !mounted
            && c.contacts
                .iter()
                .any(|c| c.impact.is_some_and(|hit| hit.damage > 0))
        {
            plan.speed *= 1. - 0.4 * 0.546;
        }
        c.at = root.at;
        self.spear = Some(c);
        plan
    }
}

impl Brain {
    pub(in crate::life::wildlife) fn spear_strikes(
        &mut self,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> bool {
        let Some(h) = self.pursuit.as_ref().filter(|h| h.style == Style::Charge) else {
            return false;
        };
        if let Some(c) = h.spear.as_ref()
            && h.updated == s.now
            && h.seen == s.now
            && !h.frozen
        {
            for hit in &c.contacts {
                if let Focus::Creature(id) = hit.victim
                    && hit.impact.is_some()
                {
                    actions.push(Action::Strike(id, s.me));
                    self.release = Some((s.now, h.last));
                }
            }
        }
        true
    }

    fn spear_contact(&self, victim: Focus, now: u64) -> Option<&Contact> {
        let h = self.pursuit.as_ref()?;
        if h.updated != now || h.seen != now || h.frozen {
            return None;
        }
        let contacts = &h.spear.as_ref()?.contacts;
        let c = &contacts[contacts.binary_search_by_key(&victim, |c| c.victim).ok()?];
        (c.sampled == now).then_some(c)
    }

    pub(in crate::life) fn player_spear(
        &self,
        owner: u64,
        feet: Point,
        now: u64,
    ) -> Option<Impact> {
        self.spear_contact(Focus::Player(owner), now)
            .filter(|c| c.feet == feet)?
            .impact
    }

    pub(in crate::life::wildlife) fn creature_spear(&self, id: u64, now: u64) -> Option<Impact> {
        self.spear_contact(Focus::Creature(id), now)?.impact
    }

    pub(in crate::life::wildlife) fn take_player_spear(
        &mut self,
        owner: u64,
        feet: Point,
        now: u64,
    ) -> Option<Impact> {
        let victim = Focus::Player(owner);
        self.player_spear(owner, feet, now)?;
        let contacts = &mut self.pursuit.as_mut()?.spear.as_mut()?.contacts;
        let i = contacts.binary_search_by_key(&victim, |c| c.victim).ok()?;
        contacts[i].impact.take()
    }
}
