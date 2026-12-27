//! Nearby raiders can interrupt a countdown before a wave arrives.
use super::*;
use rustcraft_voxel::ChunkPos;

fn loaded(w: &World, [x, _, z]: Cell) -> bool {
    w.loaded(ChunkPos::at(x, z)).is_some()
}

impl Life {
    pub(in crate::life::wildlife) fn recruit_raiders(&mut self, w: &World, observers: &[Observer]) {
        if self.raids.empty() || !self.time.is_multiple_of(20) {
            return;
        }
        for e in &self.entities {
            let p = cell(e.at);
            if !wave::eligible(e)
                || !loaded(w, p)
                || self.raids.contains(e.id)
                || self.relics.trial_member(e.id)
            {
                continue;
            }
            // Natural witches do not enlist. Use the wild inactivity stamp
            // for the idle limit, including a player returning this tick.
            if let Some(since) = self.wild_since.get(&e.id)
                && (matches!(e.body, Body::Creature(Creature::Witch))
                    || self.time.saturating_sub(*since) > 1200
                        && !observers
                            .iter()
                            .any(|o| o.active && dist(o.feet, e.at) <= 32. * 32.))
            {
                continue;
            }
            let Some(i) = self.raids.nearby(p) else {
                continue;
            };
            let event = &mut self.raids.0[i];
            if event.outcome != Outcome::Ongoing
                || event.waiting_for_resident
                || !loaded(w, event.center)
                || event.members.len() >= 256
            {
                continue;
            }
            event.members.insert(e.id);
            event.volunteers.insert(e.id);
            event.total_health = event.total_health.saturating_add(u32::from(e.health));
            if let Some(brain) = self.brains.get_mut(&e.id) {
                brain.patrol = None;
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::life::wildlife) struct Duty {
    pub(in crate::life::wildlife) center: Cell,
}

impl Raids {
    pub(in crate::life::wildlife) fn duty(&self, w: &World, e: &Entity) -> Option<Duty> {
        if self.empty() || !wave::eligible(e) {
            return None;
        }
        let event = self
            .0
            .iter()
            .find(|r| r.outcome == Outcome::Ongoing && r.members.contains(&e.id))?;
        (!event.waiting_for_resident && loaded(w, event.center)).then_some(Duty {
            center: event.center,
        })
    }
}

impl Mob {
    // Outer rings can land beyond sight. Advance on an already loaded
    // approach while someone is defending the village.
    pub(in crate::life::wildlife) fn approaching(self, w: &World, players: &[Observer]) -> bool {
        let Some(duty) = self.raid else {
            return false;
        };
        let [x, _, z] = cell(self.at);
        players
            .iter()
            .any(|p| p.active && distance_sq(cell(p.feet), duty.center) < 96 * 96)
            && spawn::ready(w, x, z)
    }

    pub(in crate::life::wildlife) fn raid_approach(self, plan: Plan) -> Plan {
        use Creature::*;
        let Some(duty) = self.raid else {
            return plan;
        };
        if !matches!(plan.goal, Goal::Rest | Goal::Roam) || plan.focus.is_some() {
            return plan;
        }
        let speed = match self.kind {
            Pillager | Vindicator => 0.35,
            Evoker | Illusioner => 0.5,
            Ravager => 0.3,
            Witch => 0.25,
            _ => return plan,
        };
        let approach = Plan::go(Goal::Investigate, center(duty.center), speed).within(2.);
        if approach.reached(self.at) {
            plan
        } else {
            approach
        }
    }
}
