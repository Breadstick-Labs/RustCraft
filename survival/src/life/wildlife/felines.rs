//! A trusting ocelot still hunts. A pet cat has different priorities:
//! its own player's orders, reunions and a mate replace wild predation.
use super::*;
use brain::Focus;
use herd::court;

mod rest;
pub(super) use rest::Lounge;

const STALK: f32 = 0.071;
const SPRINT: f32 = 0.211;
const WALK: f32 = 0.11;

fn startled(last: Point, next: Point) -> bool {
    let yaw = |p: Point| p[0].atan2(-p[2]);
    let pitch = |p: Point| p[1].atan2(p[0].hypot(p[2]));
    let delta = yaw(last) - yaw(next);
    let limit = 5_f32.to_radians();
    delta.sin().atan2(delta.cos()).abs() > limit || (pitch(last) - pitch(next)).abs() > limit
}

impl Mob {
    fn claw_reaches(self, target: Mob) -> bool {
        dist(self.at, target.at) <= (4. * self.radius()).powi(2)
    }

    pub(super) fn claw_contact(self, w: &mut World, target: Mob) -> bool {
        self.claw_reaches(target)
            && terrain::claws_clear(
                w,
                above(self.at, self.eye_height()),
                above(target.at, target.eye_height()),
            )
    }
}

impl Brain {
    pub(in crate::life) fn feline_pose(&self, now: u64) -> FelinePose {
        use FelinePose::*;
        if !matches!(self.kind, Creature::Cat | Creature::Ocelot) {
            return Idle;
        }
        if let Some(pose) = self.resting_pose(now) {
            return pose;
        }
        match self.plan.goal {
            Goal::Pursue
                if self
                    .release
                    .is_some_and(|(at, _)| now.saturating_sub(at) < 8) =>
            {
                Idle
            }
            Goal::Follow | Goal::Pursue if self.plan.speed == STALK => Stalk,
            Goal::Flee | Goal::Pursue if self.plan.speed >= SPRINT => Sprint,
            _ => Idle,
        }
    }

    pub(in crate::life) fn following_fish(&self) -> bool {
        self.plan.goal == Goal::Follow
            && self.plan.speed == STALK
            && self
                .attention
                .as_ref()
                .is_some_and(|a| a.offering.is_some())
    }

    fn offer(&mut self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        let a = self.attention.get_or_insert_with(Default::default);
        if a.wary_until.is_some_and(|t| t > s.now) {
            return None;
        }
        a.wary_until = None;
        let previous = a.offering.take();
        let offer = s.visible_player(w, 10_f32.next_up(), |p| {
            !p.position_only && p.offers(|s| s.meta == 0 && me.kind.accepts_food_stack(s))
        });
        if let Some((id, feet, gaze)) = previous
            && offer.is_none_or(|p| {
                id != p.owner
                    || (s.trusted.is_none()
                        && dist(p.feet, me.at) < 36.
                        && (dist(feet, p.feet) > 0.01 || startled(gaze, p.gaze)))
            })
        {
            // A new holder cannot inherit an approach in progress.
            a.wary_until = Some(s.now + 100);
            return None;
        }
        let p = offer?;
        let anchor = previous
            .filter(|_| dist(p.feet, me.at) < 36.)
            .map_or(p.feet, |last| last.1);
        a.offering = Some((p.owner, anchor, p.gaze));
        Some(
            Plan::go(Goal::Follow, p.feet, STALK)
                .within(2.45)
                .target(Focus::Player(p.owner)),
        )
    }

    pub(super) fn feline(&mut self, w: &mut World, s: &Senses, burning: bool) -> Plan {
        use Creature::*;
        let me = s.me;
        if burning {
            self.leave_perch();
            if self.plan.goal == Goal::Flee && self.plan.until > s.now && !self.plan.reached(me.at)
            {
                return self.plan;
            }
            if let Some(pond) = Self::cooler(w, me) {
                return Plan::go(Goal::Flee, pond, 0.24)
                    .within(0.15)
                    .until(s.now + 24);
            }
            return Self::panic_run(me, s.now, s.draw(w));
        }
        if let Some(owner) = me.owner {
            let Some(p) = s.player(owner).filter(|_| !s.sitting) else {
                self.leave_perch();
                return Plan::wait(Goal::Sit, me.at);
            };
            if let Some(plan) = self.perch(w, s, p) {
                return plan;
            }
            let d = dist(me.at, p.feet);
            if d >= 100. || d > 25. && self.plan.goal == Goal::Follow {
                return Plan::go(Goal::Follow, p.feet, 0.14)
                    .within(5.)
                    .target(Focus::Player(owner));
            }
            if let Some(mate) = s.mate {
                return court(me, mate);
            }
            if self.plan.goal == Goal::Roam && self.plan.until > s.now
                || (s.now + me.id).is_multiple_of(80)
            {
                return self.roam(w, s, WALK, 6.);
            }
            return Plan::wait(Goal::Rest, me.at).until(s.now + 1);
        }
        if let Some(plan) = self.offer(w, s) {
            return plan;
        }
        if s.trusted.is_none()
            && let Some(p) =
                s.visible_player(w, 16_f32.next_up(), |p| p.vulnerable && !p.position_only)
        {
            return Plan::escape(
                me,
                p.feet,
                if dist(me.at, p.feet) < 49. {
                    SPRINT
                } else {
                    WALK
                },
            );
        }
        let prey = if me.kind == Cat { Rabbit } else { Chicken };
        let eye = above(me.at, me.eye_height());
        let range = 16_f32.next_up();
        let target = s
            .closest_matching(range, Some(prey), |m| {
                me.claw_contact(w, *m) || clear_line(w, eye, above(m.at, m.eye_height() * 0.75))
            })
            .or_else(|| {
                s.closest_matching(range, Some(Turtle), |m| {
                    m.young
                        && terrain::floor_here(w, *m) == Some(m.at[1])
                        && !terrain::water(at(w, cell(m.at)))
                        && (me.claw_contact(w, *m)
                            || clear_line(w, eye, above(m.at, m.eye_height())))
                })
            });
        if let Some(target) = target {
            let d = dist(me.at, target.at);
            let speed = if d < 16. && !me.claw_reaches(target) {
                SPRINT
            } else if d < 225. {
                STALK
            } else {
                WALK
            };
            return Plan::go(Goal::Pursue, target.at, speed)
                .within(if me.young { 0.45 } else { 0.9 })
                .target(Focus::Creature(target.id));
        }
        if let Some(mate) = s.mate {
            return court(me, mate);
        }
        self.roam(w, s, 0.07, 12.)
    }
}
