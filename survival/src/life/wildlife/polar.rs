//! A cub can alarm adults but cannot inherit their attack plan. Keep the
//! warning on the host clock so two observers hear the same encounter.
use super::*;
use Creature::{Fox, PolarBear};
use attention::Mark;
use brain::{Alarm, Focus};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Rearing {
    height: u8,
    warning: Option<u64>,
}

fn nearby(a: Point, b: Point, horizontal: f32, vertical: f32) -> bool {
    (a[0] - b[0]).abs() <= horizontal
        && (a[2] - b[2]).abs() <= horizontal
        && (a[1] - b[1]).abs() <= vertical
}

// The cub only needs to overlap the adult's expanded body. Testing the
// two feet instead loses a strip of a little over a block on each side.
fn in_nursery(adult: Point, cub: Point) -> bool {
    let [width, height, _] = PolarBear.species().dimensions(false);
    let [small_width, small_height, _] = PolarBear.species().dimensions(true);
    let reach = 8. + (width + small_width) * 0.5;
    (adult[0] - cub[0]).abs() < reach
        && (adult[2] - cub[2]).abs() < reach
        && cub[1] - adult[1] < 4. + height
        && adult[1] - cub[1] < 4. + small_height
}

impl Life {
    pub(super) fn warn_bears(&mut self, struck: Mob, focus: Focus, from: Point) {
        if !self
            .entities
            .iter()
            .any(|e| e.id == struck.id && e.health > 0)
        {
            return;
        }
        let family = struck.young
            || self.entities.iter().any(|e| {
                e.health > 0
                    && matches!(e.body, Body::Young(PolarBear))
                    && in_nursery(struck.at, e.at)
            });
        for e in &self.entities {
            if e.health == 0
                || focus == Focus::Creature(e.id)
                || e.id != struck.id
                    && (!family
                        || !matches!(e.body, Body::Creature(PolarBear))
                        || !nearby(struck.at, e.at, if struck.young { 20. } else { 10. }, 10.))
            {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, false, self.time) else {
                continue;
            };
            let now = self.time;
            let b = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            let until = now
                + if me.young {
                    100
                } else {
                    400 + 20 * (mix(e.id ^ now) % 20)
                };
            b.alarm = None;
            b.defend = None;
            match focus {
                Focus::Player(owner) => {
                    b.alarm = Some(Alarm {
                        owner,
                        origin: from,
                        until,
                    })
                }
                Focus::Creature(id) => b.defend = Some((id, until)),
            }
        }
    }
}

impl Brain {
    pub(in crate::life) fn bear_pose(&self, now: u64) -> (u8, bool) {
        self.rearing.as_ref().map_or((0, false), |p| {
            let warning = p
                .warning
                .is_some_and(|t| now.checked_sub(t).is_some_and(|dt| dt < 6));
            (p.height.min(6), warning)
        })
    }

    fn rear(&mut self, now: u64, lift: bool) {
        if lift {
            let p = self.rearing.get_or_insert_with(Rearing::default);
            p.height = p.height.min(5) + 1;
            if p.warning.is_none_or(|t| now.saturating_sub(t) >= 40) {
                p.warning = Some(now);
            }
        } else if let Some(p) = &mut self.rearing {
            p.height = p.height.min(6).saturating_sub(1);
            if p.height == 0 && p.warning.is_none_or(|t| now.saturating_sub(t) >= 40) {
                self.rearing = None;
            }
        }
    }

    pub(super) fn defend_cubs(&mut self, w: &mut World, s: &Senses, burning: bool) -> Plan {
        let me = s.me;
        let now = s.now;
        if burning {
            self.rear(now, false);
            if self.plan.goal == Goal::Flee && self.plan.until > now && !self.plan.reached(me.at) {
                return self.plan;
            }
            return Self::cooler(w, me).map_or_else(
                || Self::panic_run(me, now, s.draw(w)),
                |pond| {
                    Plan::go(Goal::Flee, pond, 0.24)
                        .within(0.15)
                        .until(now + 24)
                },
            );
        }
        let provoker = self.alarm.map(|a| Focus::Player(a.owner)).or_else(|| {
            self.defend
                .filter(|&(_, end)| now < end)
                .map(|(id, _)| Focus::Creature(id))
        });
        if me.young {
            self.rearing = None;
            if let Some(a) = self.alarm {
                return Plan::escape(me, a.origin, 0.2);
            }
            if let Some(mark) = provoker.and_then(|p| Mark::within(s, p, 20.)) {
                return Plan::escape(me, mark.feet, 0.2);
            }
            if let Some(parent) = s.closest(16., |m| m.kind == PolarBear && !m.young)
                && dist(me.at, parent.at) > 9.
            {
                return Plan::go(Goal::Follow, parent.at, 0.125)
                    .within(2.)
                    .until(now + 1);
            }
            return self.roam(w, s, 0.075, 10.);
        }
        let retained = self
            .plan
            .focus
            .filter(|_| matches!(self.plan.goal, Goal::Pursue | Goal::Investigate));
        let mut target = provoker
            .and_then(|f| Mark::within(s, f, 20.))
            .filter(|m| m.visible(w, me));
        // Only starting the chase needs a nearby cub. Keep the same player
        // at full follow range, and search the last visible position for
        // three seconds if cover intervenes.
        if target.is_none()
            && let Some(f @ Focus::Player(_)) = retained
            && let Some(mark) = Mark::within(s, f, 20.)
        {
            if terrain::loaded_sight(w, above(me.at, me.eye_height()), mark.eye) {
                target = Some(mark);
            } else if self
                .last_seen
                .is_some_and(|(_, t)| now.checked_sub(t).is_some_and(|age| age <= 60))
            {
                self.rear(now, false);
                return Plan::go(Goal::Investigate, self.plan.destination, self.plan.speed)
                    .target(f)
                    .until(now + 1);
            }
        }
        if target.is_none()
            && s.draw(w).is_multiple_of(10)
            && s.neighbors()
                .any(|m| m.kind == PolarBear && m.young && in_nursery(me.at, m.at))
        {
            target = attention::nearest(s, 10., |p| p.vulnerable && Mark::player(p).visible(w, me))
                .map(Mark::player);
        }
        if target.is_none()
            && (matches!(retained, Some(Focus::Creature(_))) || s.draw(w).is_multiple_of(5))
        {
            target = s.visible_kind(w, 20f32.next_up(), Fox).map(Mark::creature);
        }
        let Some(mark) = target else {
            self.rear(now, false);
            return self.roam(w, s, 0.075, 10.);
        };
        let width = match mark.focus {
            Focus::Player(_) => 0.6,
            Focus::Creature(id) => s
                .neighbors()
                .find(|m| m.id == id)
                .map_or(0., |m| m.radius() * 2.),
        };
        let near = dist(me.at, mark.feet) < (3. + width).powi(2);
        if !near || now >= self.next_attack && !me.bite_reaches(mark.feet, mark.height, 0.5 * width)
        {
            // Start a full warning cycle before a rushing hit. A bear
            // surprised at point blank range can still strike immediately.
            self.next_attack = now + 20;
        }
        self.rear(
            now,
            near && (1..=10).contains(&self.next_attack.saturating_sub(now)),
        );
        self.last_seen = Some((above(mark.eye, -1.62), now));
        // Build up to a steady run over several ticks, slowing on retarget.
        let pace = if retained == Some(mark.focus) {
            (self.plan.speed * 0.7 + 0.0645).min(0.215)
        } else {
            0.0645
        };
        // Keep the rising muzzle clear of a stationary player's eye.
        // At this separation the claw still reaches along either axis.
        let stop = if matches!(mark.focus, Focus::Player(_))
            && me.at[1] < mark.feet[1] + mark.height
            && mark.feet[1] < me.at[1] + me.height()
        {
            1.79
        } else {
            1.2
        };
        Plan::go(Goal::Pursue, mark.feet, pace)
            .within(stop)
            .target(mark.focus)
            .until(now + 1)
    }
}
