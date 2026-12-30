//! Effects whose source can be far from the actor. Absolute end ticks keep
//! logout and unloaded regions from extending a curse or transferring it.
use super::*;
use std::collections::BTreeMap;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Afflictions(BTreeMap<u64, Curses>);

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Curses {
    #[serde(
        default,
        deserialize_with = "read_warning",
        skip_serializing_if = "Option::is_none"
    )]
    warning: Option<Warning>,
    dim: u64,
    blind: u64,
    tired: u64,
    shield: u64,
    // A second read from an already drained layer carries no timers.
    // Distinguish that immediate retry from a parked save.
    #[serde(skip)]
    arrived: bool,
}

impl Curses {
    fn active(&self, now: u64) -> bool {
        self.warning.is_some()
            || [self.dim, self.blind, self.tired, self.shield]
                .into_iter()
                .any(|end| end > now)
    }
}

impl Afflictions {
    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(super) fn after_death(&mut self, owner: u64) {
        if let Some(c) = self.0.get_mut(&owner) {
            *c = Curses {
                warning: c.warning,
                ..Default::default()
            };
        }
    }
    pub(super) fn expire(&mut self, now: u64, players: &[Listener]) {
        self.0.retain(|owner, c| {
            if let Some(w) = &mut c.warning
                && players.iter().any(|p| p.owner == *owner)
            {
                w.cooldown = w.cooldown.saturating_sub(1);
                if w.quiet >= 12000 {
                    w.rank = w.rank.saturating_sub(1);
                    w.quiet = 0;
                    if w.rank == 0 {
                        c.warning = None;
                    }
                } else {
                    w.quiet += 1;
                }
            }
            c.arrived = false;
            c.active(now)
        });
    }
    pub(super) fn take(&mut self, owner: u64) -> Option<Curses> {
        self.0.remove(&owner)
    }
    pub(super) fn assign_solo_owner(&mut self, owner: u64) {
        // No travel occurred. Keep the exact expiry and arrival tick.
        if let Some(timers) = self.take(0) {
            self.0.insert(owner, timers);
        }
    }
    pub(super) fn bring(&mut self, owner: u64, carry: Option<Curses>, from: u64, now: u64) {
        if let Some(mut timers) = carry.filter(|c| c.active(from)) {
            // Old layers store absolute clocks. Limit each imported duration
            // to what the host can issue and the arriving frame can display.
            for (end, limit) in [
                (&mut timers.dim, 260),
                (&mut timers.blind, 400),
                (&mut timers.tired, 6000),
                (&mut timers.shield, 100),
            ] {
                *end = now.saturating_add(end.saturating_sub(from).min(limit));
            }
            timers.arrived = true;
            self.0.insert(owner, timers);
        } else if !self.0.get(&owner).is_some_and(|c| c.arrived) {
            // Older saves could leave a curse behind when the player left.
            self.remove(owner);
        }
    }
    pub(super) fn clear(&mut self, id: u64) {
        if let Some(c) = self.0.get_mut(&id) {
            c.dim = 0;
            c.blind = 0;
            c.tired = 0;
        }
    }
    pub(super) fn lift_fatigue(&mut self, id: u64) {
        if let Some(c) = self.0.get_mut(&id) {
            c.tired = 0;
        }
    }
    pub(super) fn remove(&mut self, id: u64) {
        self.0.remove(&id);
    }
    pub(super) fn blind(&mut self, owner: u64, now: u64) {
        self.0.entry(owner).or_default().blind = now + 400;
    }
    pub(super) fn disable(&mut self, id: u64, now: u64) {
        self.0.entry(id).or_default().shield = now + 100;
    }
    pub(super) fn disabled(&self, id: u64, now: u64) -> bool {
        self.0.get(&id).is_some_and(|c| c.shield > now)
    }
    pub(super) fn aura(&mut self, e: &Entity, now: u64, players: &[wildlife::Observer]) {
        let (period, range) = match e.body {
            Body::Creature(Creature::Warden) => (120, 20.),
            Body::Creature(Creature::ElderGuardian) => (1200, 50.),
            _ => return,
        };
        if e.health == 0 || !now.wrapping_add(e.id).is_multiple_of(period) {
            return;
        }
        for p in players.iter().filter(|p| {
            p.active && p.vulnerable && !p.position_only && dist(p.feet, e.at) < range * range
        }) {
            let c = self.0.entry(p.owner).or_default();
            if period == 120 {
                c.dim = now + 260;
            } else if c.tired < now + 1200 {
                c.tired = now + 6000;
            }
        }
    }
}

impl Life {
    fn remaining(&self, id: u64, end: impl FnOnce(&Curses) -> u64) -> u16 {
        self.afflictions
            .0
            .get(&id)
            .map_or(0, |c| end(c).saturating_sub(self.time).min(65535) as u16)
    }
    /// Active darkness in host ticks.
    pub fn darkness(&self, owner: u64) -> u16 {
        self.remaining(owner, |c| c.dim)
    }
    /// Active blindness in host ticks.
    pub fn blindness(&self, owner: u64) -> u16 {
        self.remaining(owner, |c| c.blind)
    }
    /// Remaining duration of level III fatigue in host ticks.
    pub fn mining_fatigue(&self, owner: u64) -> u16 {
        self.remaining(owner, |c| c.tired)
    }
}

// Warning progress counts online turns. Unlike a potion it survives milk,
// death and the journey between dimensions, and is shared only on activation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Warning {
    rank: u8,
    cooldown: u8,
    quiet: u16,
}

fn read_warning<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Warning>, D::Error> {
    let state = Option::<Warning>::deserialize(d)?;
    if state.is_some_and(|w| !(1..=4).contains(&w.rank) || w.cooldown > 200 || w.quiet > 12000) {
        return Err(serde::de::Error::custom("invalid warning progress"));
    }
    Ok(state)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Listener {
    pub(super) owner: u64,
    feet: Point,
    vulnerable: bool,
}
impl Listener {
    pub(super) fn from_observer(o: &wildlife::Observer) -> Option<Self> {
        (o.active && !o.position_only).then_some(Self {
            owner: o.owner,
            feet: o.feet,
            vulnerable: o.vulnerable,
        })
    }
}

impl Afflictions {
    pub(super) fn warn(&mut self, owner: u64, center: Point, players: &[Listener]) -> Option<u8> {
        let group = std::iter::once(owner).chain(
            players
                .iter()
                .filter(|p| p.owner != owner && dist(p.feet, center) < 16. * 16.)
                .map(|p| p.owner),
        );
        let mut rank = 1;
        for id in group.clone() {
            if let Some(w) = self.0.get(&id).and_then(|c| c.warning) {
                if w.cooldown > 0 {
                    return None;
                }
                rank = rank.max(w.rank.min(3) + 1);
            }
        }
        let warning = Warning {
            rank,
            cooldown: 200,
            quiet: 0,
        };
        for id in group {
            self.0.entry(id).or_default().warning = Some(warning);
        }
        Some(rank)
    }

    pub(super) fn darken(&mut self, now: u64, center: Point, players: &[Listener]) {
        for p in players
            .iter()
            .filter(|p| p.vulnerable && dist(p.feet, center) < 40. * 40.)
        {
            self.0.entry(p.owner).or_default().dim = now.saturating_add(260);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(owner: u64, distance: f32) -> Listener {
        Listener {
            owner,
            feet: [distance, 0., 0.],
            vulnerable: true,
        }
    }

    #[test]
    fn warnings_share_the_largest_rank_and_gate_the_entire_group() {
        let mut a = Afflictions::default();
        let near = player(1, 15.99);
        let far = player(2, 16.);
        let origin = [0.; 3];
        assert_eq!(a.warn(1, origin, &[near]), Some(1));
        for time in 1..=199 {
            a.expire(time, &[near, near]);
        }
        assert_eq!(a.warn(0, origin, &[near, far]), None);
        a.expire(200, &[near]);
        assert_eq!(a.warn(0, origin, &[far, near]), Some(2));
        assert_eq!(a.warn(1, origin, &[near]), None);
        assert_eq!(a.warn(2, origin, &[far]), Some(1));
        a.darken(200, origin, &[player(1, 39.99), player(2, 40.)]);
        assert_eq!((a.0[&1].dim, a.0[&2].dim), (460, 0));
    }

    #[test]
    fn warnings_decay_only_online_and_survive_a_transfer() {
        let mut a = Afflictions::default();
        let players = [player(7, 0.)];
        assert_eq!(a.warn(7, [0.; 3], &players), Some(1));
        a.clear(7);
        a.after_death(7);
        for time in 1..=12000 {
            a.expire(time, &players);
        }
        a.expire(12001, &[]);
        let data = serde_json::to_value(a.take(7)).unwrap();
        a.bring(7, serde_json::from_value(data.clone()).unwrap(), 12001, 0);
        assert_eq!(a.0[&7].warning.unwrap().quiet, 12000);
        a.expire(1, &players);
        assert!(a.empty());
        for (key, bad) in [
            ("rank", 0),
            ("rank", 5),
            ("cooldown", 201),
            ("quiet", 12001),
        ] {
            let mut value = data.clone();
            value["warning"][key] = bad.into();
            assert!(serde_json::from_value::<Curses>(value).is_err());
        }
    }
}
