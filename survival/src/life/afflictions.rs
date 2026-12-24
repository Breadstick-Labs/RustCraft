//! Effects whose source can be far from the actor. Absolute end ticks keep
//! logout and unloaded regions from extending a curse or transferring it.
use super::*;
use std::collections::BTreeMap;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Afflictions(BTreeMap<u64, Curses>);

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
struct Curses {
    dim: u64,
    blind: u64,
    tired: u64,
    shield: u64,
}
impl Afflictions {
    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(super) fn expire(&mut self, now: u64) {
        self.0.retain(|_, c| {
            [c.dim, c.blind, c.tired, c.shield]
                .into_iter()
                .any(|end| end > now)
        });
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
