//! Short-lived targeting for llamas and snow golems. The plan carries
//! the focus identity and the shot deadline survives a save mid-windup.
use super::*;
use Creature::*;
use attention::Mark;
use brain::{Alarm, Focus};

// Pose projection adds a standing player's eye height to a target point.
// Cancel that offset for actual creature eyes and crouching players.
fn gaze_point(target: Mark) -> Point {
    above(target.eye, -1.62)
}

impl Life {
    pub(super) fn protect_caravan(&mut self, struck: Mob, threat: Focus) {
        if self.rules.difficulty == Difficulty::Peaceful {
            return;
        }
        if struck.kind == WanderingTrader {
            let night = self.night();
            for e in &self.entities {
                if e.health == 0
                    || !matches!(e.body, Body::Creature(TraderLlama))
                    || threat == Focus::Creature(e.id)
                    || !self.leads.iter().any(|link| link.held_by(e.id, struck.id))
                {
                    continue;
                }
                if let Some(me) = Mob::snapshot(e, &self.environment, night, self.time) {
                    self.brains
                        .entry(me.id)
                        .or_insert_with(|| Brain::new(me, self.time))
                        .provoke_llama(threat, struck, self.time);
                }
            }
            return;
        }
        let brain = self
            .brains
            .entry(struck.id)
            .or_insert_with(|| Brain::new(struck, self.time));
        brain.provoke_llama(threat, struck, self.time);
    }
}

impl Brain {
    pub(in crate::life) fn leave_caravan(&mut self) {
        // Do not carry an escort's grudge across a broken or cut rope.
        if self.kind == TraderLlama && self.wake_at.is_none() {
            self.alarm = None;
            self.defend = None;
            self.last_seen = None;
        }
    }

    fn provoke_llama(&mut self, threat: Focus, struck: Mob, now: u64) {
        self.defend = None;
        self.alarm = None;
        let until = now + 240;
        match threat {
            Focus::Creature(id) => self.defend = Some((id, until)),
            Focus::Player(owner) => {
                self.alarm = Some(Alarm {
                    owner,
                    origin: struck.at,
                    until,
                })
            }
        }
        // After taking a blow a trader llama bolts before it can answer.
        self.wake_at = (struck.kind == TraderLlama).then(|| now + 102 + mix(now ^ struck.id) % 12);
        self.last_seen = None;
    }

    pub(super) fn thrower(&self) -> bool {
        matches!(self.kind, Llama | TraderLlama | SnowGolem)
    }

    fn regular_target(&self, other: Mob, from: Point) -> bool {
        if other.feigning() {
            return false;
        }
        if self.kind == SnowGolem {
            return other.kind.monster()
                && !matches!(
                    other.kind,
                    Ghast | ZombieHorse | CamelHusk | ZombieNautilus | SulfurCube
                );
        }
        if other.kind == Wolf {
            return other.owner.is_none() && dist(from, other.at) <= 16.;
        }
        self.kind == TraderLlama
            && matches!(
                other.kind,
                Zombie | Drowned | Husk | Frostbite | Pillager | Vindicator | Evoker | Illusioner
            )
    }

    fn opponent(&mut self, w: &mut World, s: &Senses) -> Option<Mark> {
        let in_reach = |target: Mark| s.lead.is_none_or(|holder| dist(holder, target.feet) < 25.);
        let retaliation = self.alarm.map(|a| Focus::Player(a.owner)).or_else(|| {
            self.defend
                .filter(|(_, until)| *until > s.now)
                .map(|(id, _)| Focus::Creature(id))
        });
        if let Some(mark) = retaliation
            .and_then(|focus| Mark::find(s, focus))
            .filter(|m| in_reach(*m))
        {
            return Some(mark);
        }
        self.alarm = None;
        self.defend = None;
        self.wake_at = None;
        if let Some(Focus::Creature(id)) = self.plan.focus
            && self.plan.goal == Goal::Skirmish
            && self
                .last_seen
                .is_some_and(|(_, t)| s.now.saturating_sub(t) <= 60)
            && let Some(other) = s.neighbors().find(|m| m.id == id)
            && self.regular_target(other, s.me.at)
            && dist(other.at, s.me.at) <= 256.
            && in_reach(Mark::creature(other))
        {
            return Some(Mark::creature(other));
        }
        // The neighboring group search uses an open radius. The acquisition
        // limit is inclusive, including targets standing exactly 16 away.
        s.closest(16f32.next_up(), |m| {
            self.regular_target(*m, s.me.at)
                && dist(m.at, s.me.at) <= 256.
                && in_reach(Mark::creature(*m))
                && Mark::creature(*m).visible(w, s.me)
        })
        .map(Mark::creature)
    }

    pub(super) fn throw_plan(
        &mut self,
        w: &mut World,
        s: &Senses,
        difficulty: Difficulty,
        caravan: Option<Plan>,
    ) -> Plan {
        let target = (difficulty != Difficulty::Peaceful && !s.ridden)
            .then(|| self.opponent(w, s))
            .flatten();
        let Some(mark) = target else {
            self.last_seen = None;
            self.wake_at = None;
            self.alarm = None;
            self.defend = None;
            return if self.kind == SnowGolem {
                self.roam(w, s, 0.046, 6.)
            } else if let Some(plan) = caravan
                && !s.ridden
                && s.mate.is_none()
            {
                plan
            } else {
                self.farm_animal(w, s)
            };
        };
        if self.wake_at.is_some_and(|until| s.now < until) {
            return Plan::escape(s.me, mark.feet, 0.105);
        }
        let visible = mark.visible(w, s.me);
        let interval = if self.kind == SnowGolem { 20 } else { 40 };
        if self.plan.goal != Goal::Skirmish
            || self.plan.focus != Some(mark.focus)
            || self.plan.until != s.now
            || self.last_seen.is_none()
        {
            self.last_seen = None;
            self.next_attack = s.now + interval;
        }
        if visible {
            self.last_seen = Some((gaze_point(mark), s.now));
        } else if s.now >= self.next_attack {
            self.next_attack = s.now + 1 + interval;
        }
        if self.last_seen.is_none() {
            return Plan::wait(Goal::Rest, s.me.at);
        }
        // Chase only as far as the last visible feet, independently of gaze.
        let point = if visible {
            mark.feet
        } else {
            self.plan.destination
        };
        let (speed, stop) = if self.kind == SnowGolem {
            (0.085, 8.)
        } else {
            (0.07, 12.)
        };
        Plan::go(Goal::Skirmish, point, speed)
            .within(if visible { stop } else { 0.5 })
            .target(mark.focus)
            .until(s.now + 1)
    }

    pub(super) fn throw(&mut self, w: &mut World, s: &Senses, actions: &mut Vec<Action>) {
        if self.plan.goal != Goal::Skirmish
            || self.next_attack != s.now
            || !self.last_seen.is_some_and(|(_, t)| t == s.now)
        {
            return;
        }
        let Some(mark) = self.plan.focus.and_then(|focus| Mark::find(s, focus)) else {
            return;
        };
        let me = s.me;
        if self.kind == SnowGolem {
            let start = above(me.at, 1.6);
            let target = above(mark.eye, -1.1);
            let velocity = lob(start, target, 1.6, 12., s.draw(w));
            actions.push(Action::Missile(start, velocity, false, me.id));
            self.next_attack = s.now + 20;
        } else {
            let (height, forward) = if me.young {
                (0.78825, 0.725)
            } else {
                (1.6765, 0.95)
            };
            let dx = mark.feet[0] - me.at[0];
            let dz = mark.feet[2] - me.at[2];
            let range = dx.hypot(dz);
            let ahead = forward / range.max(0.001);
            let start = [
                me.at[0] + dx * ahead,
                me.at[1] + height,
                me.at[2] + dz * ahead,
            ];
            let target = above(mark.feet, mark.height / 3.);
            let velocity = lob(start, target, 1.5, 10., s.draw(w));
            actions.push(Action::Shot(start, velocity, ShotKind::Spit, me.id));
            self.next_attack = s.now + 40;
            if s.lead.is_none() {
                self.alarm = None;
                self.defend = None;
            }
        }
        self.release = Some((s.now, gaze_point(mark)));
    }
}

fn lob(from: Point, to: Point, speed: f32, spread: f32, seed: u64) -> Point {
    let mut delta: Point = std::array::from_fn(|axis| to[axis] - from[axis]);
    delta[1] += 0.2 * delta[0].hypot(delta[2]);
    let length = dist(delta, [0.; 3]).sqrt().max(0.001);
    std::array::from_fn(|axis| {
        let bits = mix(seed ^ axis as u64);
        let error = ((bits as u32) as f32 - (bits >> 32) as f32) / u32::MAX as f32;
        speed * (delta[axis] / length + spread * 0.0172275 * error)
    })
}
