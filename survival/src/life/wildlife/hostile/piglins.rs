//! Piglins hunt in groups. Undead scatter them even mid-fight, whereas
//! soul fire only steers their idle movement.
use super::*;
use Creature::{Hoglin, Piglin, PiglinBrute, Pigman, Wither, WitherSkeleton, Zoglin};

mod gold;
pub(in crate::life::wildlife) use gold::GoldHolders;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Instinct {
    wait: Option<u16>,
    pub(in crate::life::wildlife) retreat: Option<(u64, u16)>,
    avoid: Option<Cell>,
    check: u8,
}

fn delay(seed: u64, id: u64, now: u64) -> u16 {
    600 + (mix(seed ^ id.rotate_left(32) ^ now ^ 0x4855_4e54) % 1801) as u16
}

fn seen(w: &mut World, me: Mob, other: Mob) -> bool {
    terrain::loaded_sight(
        w,
        above(me.at, me.eye_height()),
        above(other.at, other.eye_height()),
    )
}

// Counts include the observer. Only adults contribute on either side.
fn outnumbered(w: &mut World, me: Mob, group: impl Iterator<Item = Mob>) -> bool {
    let mut balance = 1;
    for m in group {
        if m.id != me.id
            && !m.young
            && matches!(m.kind, Hoglin | Piglin | PiglinBrute)
            && dist(me.at, m.at) < 256.
            && seen(w, me, m)
        {
            balance += if m.kind == Hoglin { -1 } else { 1 };
        }
    }
    balance < 0
}

impl Senses<'_> {
    pub(super) fn piglin_nemesis(&self, w: &mut World, range: f32) -> Option<attention::Mark> {
        self.closest(range, |m| {
            matches!(m.kind, Wither | WitherSkeleton) && seen(w, self.me, *m)
        })
        .map(attention::Mark::creature)
    }
}

fn retreat(me: Mob, threat: Mob) -> Plan {
    if dist(me.at, threat.at) < 144. {
        Plan::escape(me, threat.at, 0.2)
    } else {
        Plan::wait(Goal::Rest, me.at)
    }
}

impl Brain {
    pub(in crate::life::wildlife) fn free_to_hunt(&self, now: u64) -> bool {
        self.alarm.is_none_or(|a| a.until <= now)
            && self.defend.is_none_or(|(_, end)| end <= now)
            && self.pursuit.is_none()
            && self.plan.focus.is_none()
            && !self.inspecting_gold()
            && self.piglin.as_ref().is_none_or(|p| p.retreat.is_none())
    }

    pub(in crate::life::wildlife) fn piglin_flight(
        &mut self,
        w: &mut World,
        s: &Senses,
    ) -> Option<Plan> {
        let me = s.me;
        if let Some((id, end)) = self.defend
            && end <= s.now
        {
            self.defend = None;
            if self.plan.focus == Some(Focus::Creature(id)) {
                self.pursuit = None;
                self.barrage = None;
            }
        }
        let state = self.piglin.get_or_insert_with(Default::default);
        let previous = state.retreat.take();
        let undead = s.closest(16., |m| {
            (matches!(m.kind, Pigman | Zoglin)
                || me.young && matches!(m.kind, Wither | WitherSkeleton))
                && seen(w, me, *m)
        });
        if let Some(threat) = undead {
            let remaining = previous
                .filter(|&(id, _)| id == threat.id)
                .map_or(0, |(_, n)| n);
            if remaining > 0
                || dist(me.at, threat.at) < 36.
                || matches!(threat.kind, Wither | WitherSkeleton)
            {
                let ticks = if remaining > 0 {
                    remaining
                } else {
                    100 + (s.draw(w) % 41) as u16
                };
                state.retreat = Some((threat.id, ticks - 1));
                return Some(retreat(me, threat));
            }
        }
        if let Some((id, ticks)) = previous
            && ticks > 0
            && let Some(enemy) = s.neighbors().find(|m| m.id == id && m.kind == Hoglin)
            && outnumbered(w, me, s.neighbors())
        {
            state.retreat = Some((id, ticks - 1));
            return Some(retreat(me, enemy));
        }
        None
    }

    pub(in crate::life::wildlife) fn avoid_souls(&mut self, w: &World, me: Mob) -> Option<Plan> {
        let repels = |p| {
            w.loaded_block(p).is_some_and(|b| {
                b == Block::SoulFire
                    || b.launch_id() == Block::SoulTorch.launch_id()
                    || b.launch_id() == Block::SoulLantern.launch_id()
                    || b.launch_id() == Block::SoulCampfire.launch_id() && b.campfire_lit()
            })
        };
        let state = self.piglin.get_or_insert_with(Default::default);
        if state.check == 0 || state.avoid.is_some_and(|p| !repels(p)) {
            state.check = 19;
            let [x, y, z] = cell(me.at);
            state.avoid = (-8..=8)
                .flat_map(|dx| (-8..=8).map(move |dz| (dx, dz)))
                .flat_map(|(dx, dz)| (-4..=4).map(move |dy| [x + dx, y + dy, z + dz]))
                .filter(|&p| repels(p))
                .min_by_key(|&[a, b, c]| x.abs_diff(a) + y.abs_diff(b) + z.abs_diff(c));
        } else {
            state.check -= 1;
        }
        state
            .avoid
            .map(center)
            .filter(|&p| dist(me.at, p) < 64.)
            .map(|p| Plan::escape(me, p, 0.17))
    }
}

impl Life {
    // Decide after everyone's ordinary targeting for this frame, using the
    // same positions and advancing all clocks before any group votes.
    pub(in crate::life::wildlife) fn piglin_hunts(&mut self, w: &mut World, mobs: &[(usize, Mob)]) {
        let now = self.time;
        let mut ready = Vec::new();
        let adults = mobs
            .iter()
            .map(|&(_, m)| m)
            .filter(|m| !m.young && m.kind == Piglin);
        for me in adults.clone() {
            let Some(b) = self.brains.get_mut(&me.id) else {
                continue;
            };
            let p = b.piglin.get_or_insert_with(Default::default);
            let clock = p.wait.get_or_insert_with(|| delay(w.seed(), me.id, now));
            *clock = (*clock).min(2400).saturating_sub(1);
            if *clock == 0 && b.free_to_hunt(now) && !self.sentries.residents.contains(&me.id) {
                ready.push(me);
            }
        }
        if ready.is_empty() || !mobs.iter().any(|(_, m)| m.kind == Hoglin && !m.young) {
            return;
        }
        ready.sort_unstable_by_key(|m| m.id);
        for me in ready {
            let nearby = adults.clone().filter(|m| dist(m.at, me.at) < 256.);
            if nearby.clone().any(|m| {
                self.brains
                    .get(&m.id)
                    .and_then(|b| b.piglin.as_ref())
                    .is_some_and(|p| p.wait != Some(0))
                    && (me.id == m.id || seen(w, me, m))
            }) {
                continue;
            }
            let Some(prey) = mobs
                .iter()
                .map(|&(_, m)| m)
                .filter(|m| {
                    m.kind == Hoglin
                        && !m.young
                        && !self.sentries.residents.contains(&m.id)
                        && dist(me.at, m.at) < 256.
                        && seen(w, me, *m)
                })
                .min_by(|a, b| {
                    dist(me.at, a.at)
                        .total_cmp(&dist(me.at, b.at))
                        .then(a.id.cmp(&b.id))
                })
            else {
                continue;
            };
            for ally in nearby {
                if !self.sentries.residents.contains(&ally.id)
                    && let Some(b) = self.brains.get_mut(&ally.id)
                    && b.free_to_hunt(now)
                {
                    b.defend = Some((prey.id, now.saturating_add(600)));
                    b.piglin.get_or_insert_with(Default::default).wait =
                        Some(delay(w.seed(), ally.id, now));
                }
            }
        }
    }

    pub(in crate::life::wildlife) fn scatter_piglins(
        &mut self,
        w: &mut World,
        id: u64,
        source: Mob,
    ) {
        let group = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| Mob::snapshot(e, &self.environment, false, self.time));
        let Some(me) = group.clone().find(|m| m.id == id) else {
            return;
        };
        if !outnumbered(w, me, group.clone()) {
            return;
        }
        for ally in group.filter(|m| !m.young && m.kind == Piglin && dist(m.at, me.at) < 256.) {
            if (ally.id == me.id || seen(w, me, ally))
                && let Some(b) = self.brains.get_mut(&ally.id)
            {
                b.alarm = None;
                b.defend = None;
                let p = b.piglin.get_or_insert_with(Default::default);
                p.retreat = Some((source.id, 100 + (mix(ally.id ^ self.time) % 301) as u16));
                p.wait = Some(delay(w.seed(), ally.id, self.time));
            }
        }
    }
}

#[cfg(test)]
mod tests;
