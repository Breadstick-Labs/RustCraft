//! Air patrol and single-pass attacks. The return path is fixed at break-off
//! so that a retreat can't track a player who has since taken cover.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Swoop {
    updated: u64,
    health: u16,
    ready: u64,
    phase: Flight,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Flight {
    Launch,
    Circle,
    Dive {
        owner: u64,
        start: Point,
        since: u64,
        duration: u64,
    },
    Climb {
        perch: Point,
        until: u64,
    },
}

fn choose(w: &mut World, s: &Senses, locked: Option<u64>) -> Option<Observer> {
    let [x, y, z] = s.me.at;
    let reach = 16. + 2. * s.me.radius();
    s.players
        .iter()
        .copied()
        .filter(|p| {
            if !p.active || !p.vulnerable || locked.is_some_and(|o| o != p.owner) {
                return false;
            }
            // The scan is a box, including its high corners. A dive can
            // follow its original mark sideways within the active radius.
            // Stealth still shortens detection in either phase.
            let in_scan = (p.feet[0] - x).abs().max((p.feet[2] - z).abs()) <= reach
                && (p.feet[1] - y).abs() <= ACTIVE_RADIUS;
            let detectable =
                dist(s.me.at, p.feet) <= (ACTIVE_RADIUS * p.target_visibility).max(2.).powi(2);
            (in_scan || locked.is_some())
                && (detectable || in_scan && p.target_visibility >= 1.)
                && attention::Mark::player(*p).visible(w, s.me)
        })
        .max_by(|a, b| {
            a.feet[1]
                .total_cmp(&b.feet[1])
                .then_with(|| b.owner.cmp(&a.owner))
        })
}

fn repelled(s: &Senses, elapsed: u64, actions: &mut Vec<Action>) -> bool {
    // Alternate goal ticks by actor. A new check must be more than twenty
    // ticks after the previous one. The saved dive start anchors both.
    let first = 2 + s.me.id % 2;
    if elapsed < first || !(elapsed - first).is_multiple_of(22) {
        return false;
    }
    // Check bodies against the flight box expanded on every face. Cover
    // does not shield the flier, and all cats in range respond together.
    let [x, y, z] = s.me.at;
    let mut scared = false;
    for cat in s.neighbors().filter(|m| m.kind == Creature::Cat) {
        let [cx, cy, cz] = cat.at;
        if (cx - x).abs().max((cz - z).abs()) < 16. + s.me.radius() + cat.radius()
            && cy - y < 16. + s.me.height()
            && y - cy < 16. + cat.height()
        {
            actions.push(Action::Hiss(cat.id));
            scared = true;
        }
    }
    scared
}

fn advance(w: &mut World, e: &mut Entity, me: Mob, to: Point, limit: f32) -> bool {
    let d = dist(me.at, to).sqrt();
    let distance = d.min(limit);
    let parts = (distance / 0.12).ceil() as u32;
    for n in 1..=parts {
        let f = distance / d * n as f32 / parts as f32;
        let p = std::array::from_fn(|i| me.at[i] + (to[i] - me.at[i]) * f);
        if !terrain::fits(w, me, p) {
            return false;
        }
        e.at = p;
    }
    true
}

impl Brain {
    /// The target can take cover after the flier moves. A missed bite
    /// ends this pass without announcing a strike or spending a shield.
    pub(in crate::life::wildlife) fn sweep_sight(
        &mut self,
        w: &mut World,
        e: &Entity,
        eye: Point,
    ) -> bool {
        if terrain::archer_sight(w, above(e.at, e.gaze_height()), eye) {
            return true;
        }
        self.plan = Plan::wait(Goal::Rest, e.at);
        false
    }

    pub(super) fn in_sweep(&self, e: &Entity, feet: Point, now: u64) -> bool {
        let [x, y, z] = e.at;
        self.flight
            .as_ref()
            .is_some_and(|s| s.updated == now && matches!(s.phase, Flight::Dive { .. }))
            && (x - feet[0]).abs().max((z - feet[2]).abs()) < 0.95
            && y < feet[1] + 2.
            && feet[1] < y + 0.7
    }

    pub(in crate::life::wildlife) fn swoop(
        &mut self,
        w: &mut World,
        s: &Senses,
        e: &mut Entity,
        speed: f32,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let now = s.now;
        let me = s.me;
        let [x, y, z] = me.at;
        let f = self.flight.get_or_insert_with(|| {
            Box::new(Swoop {
                updated: now,
                health: e.health,
                ready: now + 9,
                phase: Flight::Launch,
            })
        });
        let interrupted = f.updated.saturating_add(1) < now || f.health > e.health;
        f.health = e.health;
        f.updated = now;
        if matches!(f.phase, Flight::Launch) {
            if now < f.ready {
                return Plan::wait(Goal::Rest, me.at);
            }
            f.phase = Flight::Circle;
        }
        if matches!(f.phase, Flight::Circle) && now >= f.ready && difficulty != Difficulty::Peaceful
        {
            f.ready = now + 20;
            if let Some(p) = choose(w, s, None) {
                let height = (y - p.feet[1]).abs();
                let horizontal = (x - p.feet[0]).hypot(z - p.feet[2]);
                let duration = (5.8 * height + 8.).max(4. * horizontal).ceil() as u64;
                f.phase = Flight::Dive {
                    owner: p.owner,
                    start: me.at,
                    since: now,
                    duration,
                };
            }
        }

        if let Flight::Dive {
            owner,
            start,
            since,
            duration,
        } = f.phase
        {
            let elapsed = now.saturating_sub(since);
            if !interrupted
                // The first step sets the focus. A blocked bite clears it.
                && (elapsed == 0 || self.plan.focus == Some(Focus::Player(owner)))
                && difficulty != Difficulty::Peaceful
                && elapsed < duration.saturating_add(16)
                && self.release.is_none_or(|(t, _)| t < since)
                && let Some(p) = choose(w, s, Some(owner))
                && !repelled(s, elapsed, actions)
            {
                // Bank high above the approach corridor. Close the horizontal
                // gap in the final arc, with a cap when the target moves.
                let t = (elapsed as f32 / duration.max(1) as f32).min(1.);
                let close = t.powi(8).max(t * (1. - (start[1] - p.feet[1]).abs() / 18.));
                let to = [
                    start[0] + (p.feet[0] - start[0]) * close,
                    start[1] + (p.feet[1] + 0.9 - start[1]) * t,
                    start[2] + (p.feet[2] - start[2]) * close,
                ];
                if advance(w, e, me, to, 0.54 * speed) {
                    return Plan::wait(Goal::Follow, p.feet).target(Focus::Player(owner));
                }
            }
            let mut perch = start;
            if self.release.is_some_and(|(t, _)| t >= since) {
                perch[1] = perch[1].max(y + 6.).min(w.max_y() as f32 - 1.);
                self.home[1] = perch[1];
            }
            f.ready = now + 160 + s.draw(w) % 81;
            f.phase = Flight::Climb {
                perch,
                until: now + 120,
            };
            self.next_attack = f.ready;
        }
        if let Flight::Climb { perch, until } = f.phase {
            if now < until && dist(me.at, perch) > 0.25 && advance(w, e, me, perch, 0.28 * speed) {
                return Plan::wait(Goal::Flee, above(perch, me.eye_height() - 1.62));
            }
            f.phase = Flight::Circle;
        }
        let angle = (now % 240) as f32 * std::f32::consts::TAU / 240. + (me.id % 10) as f32;
        let [cx, cy, cz] = self.home;
        let to = [
            cx + angle.cos() * 6.,
            cy + angle.sin(),
            cz + angle.sin() * 6.,
        ];
        advance(w, e, me, to, 0.18 * speed);
        Plan::wait(Goal::Roam, to)
    }
}
