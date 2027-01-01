//! The captain keeps the distant destination private. The others only
//! receive each local waypoint, and finish their own current leg first.
use super::*;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(in crate::life::wildlife) struct March {
    target: Option<Cell>,
    retry_at: u64,
    pub(in crate::life::wildlife) engaged: Option<brain::Focus>,
}

fn offset([x, y, z]: Cell, draw: u64, span: i32) -> Cell {
    let d = |v: u64| (v % span as u64) as i32 - span / 2;
    [
        x.saturating_add(d(draw)),
        y,
        z.saturating_add(d(draw >> 32)),
    ]
}

fn feet([x, y, z]: Cell) -> Point {
    [x as f32 + 0.5, y as f32, z as f32 + 0.5]
}

fn leg(w: &World, at: Point, target: Cell) -> Option<Cell> {
    // Bias the next ten-block step to one side of the straight line.
    // The heading adjustment is measured in radians.
    let [x, y, z] = feet(target);
    let (a, b) = 90_f32.sin_cos();
    let (dx, dz) = (x - at[0], z - at[2]);
    let sx = dx - 0.4 * (dx * b + dz * a);
    let sz = dz - 0.4 * (dz * b - dx * a);
    let scale = 10. / sx.hypot(sz).hypot((y - at[1]) * 0.6).max(1e-5);
    let [x, _, z] = cell([at[0] + sx * scale, at[1], at[2] + sz * scale]);
    foot(w, x, z)
}

impl Life {
    pub(super) fn enlist(&mut self, at: Point, draw: u64, leader: bool) {
        let mut mob = Mob::unowned(Pillager, at, false);
        mob.id = self.next_id;
        let mut brain = Brain::new(mob, self.time);
        brain.patrol = Some(Box::new(March {
            target: leader.then(|| offset(cell(at), draw, 1000)),
            ..Default::default()
        }));
        self.brains.insert(self.next_id, brain);
    }

    pub(in crate::life::wildlife) fn rally(&mut self, id: u64, point: Cell) {
        if let Some(group) = self.brains.get_mut(&id).and_then(|b| b.patrol.as_mut()) {
            group.target = Some(point);
        }
    }

    pub(in crate::life::wildlife) fn engage(&mut self, id: u64, focus: brain::Focus) {
        // Alert friends already watching the same threat. Never forward
        // coordinates or substitute another player's target.
        if let Some(brain) = self.brains.get_mut(&id)
            && brain.plan.focus == Some(focus)
            && let Some(march) = brain.patrol.as_mut()
        {
            march.engaged = Some(focus);
        }
    }
}

impl Brain {
    pub(in crate::life::wildlife) fn hold_ground(
        &mut self,
        s: &Senses,
        d: f32,
        focus: brain::Focus,
        actions: &mut Vec<Action>,
    ) -> bool {
        let Some(march) = self.patrol.as_mut() else {
            return false;
        };
        if march.engaged == Some(focus) {
            return false;
        }
        if d > 10.
            && !self
                .alarm
                .is_some_and(|a| focus == brain::Focus::Player(a.owner))
        {
            march.engaged = None;
            return true;
        }
        march.engaged = Some(focus);
        actions.extend(
            s.neighbors()
                .filter(|m| m.id != s.me.id && m.patrolling && dist(m.at, s.me.at) <= 64.)
                .map(|m| Action::Engage(m.id, focus)),
        );
        false
    }

    pub(in crate::life::wildlife) fn march(
        &mut self,
        w: &World,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> Option<Plan> {
        let march = self.patrol.as_mut()?;
        let me = s.me;
        march.engaged = None;
        if s.ridden {
            return None;
        }
        let walking = self.plan.goal == Goal::Follow && !self.plan.reached(me.at);
        if walking && self.plan.until > s.now {
            return Some(self.plan);
        }
        let idle = Plan::wait(Goal::Rest, me.at).until(s.now + 1);
        if march.retry_at > s.now {
            return Some(idle);
        }
        let mut group = s
            .neighbors()
            .filter(|other| {
                other.id != me.id
                    && other.patrolling
                    && (other.at[0] - me.at[0])
                        .abs()
                        .max((other.at[2] - me.at[2]).abs())
                        < 16. + me.radius() + other.radius()
                    && other.at[1] - me.at[1] < 16. + me.height()
                    && me.at[1] - other.at[1] < 16. + other.height()
            })
            .peekable();
        if group.peek().is_none() {
            self.patrol = None;
            self.home = me.at;
            return None;
        }
        let Some(target) = march.target else {
            // A leader may fall before it can issue the first order.
            if group.any(|m| m.form == Form::Captain) {
                return Some(idle);
            }
            self.patrol = None;
            self.home = me.at;
            return None;
        };
        let leader = me.form == Form::Captain;
        if leader && dist(above(feet(target), 0.5), me.at) < 100. {
            march.target = Some(offset(cell(me.at), s.draw(w), 1000));
            return Some(idle);
        }
        // On flat ground these are the steady strides for a 0.35 walking
        // speed with captain and companion pace multipliers.
        let plan = |p, speed| {
            Plan::go(Goal::Follow, feet(p), speed)
                .within(0.5)
                .until(s.now + 200)
        };
        if (!walking || self.plan.until == march.retry_at)
            && let Some(next) = leg(w, me.at, target)
        {
            if leader {
                actions.extend(group.map(|m| Action::Rally(m.id, next)));
            }
            return Some(plan(next, if leader { 0.0955 } else { 0.1322 }));
        }
        // No local surface or the previous leg timed out. Try one nearby
        // destination, then leave the patrol route alone for ten seconds.
        march.retry_at = s.now + 200;
        let [x, _, z] = offset(cell(me.at), s.draw(w), 16);
        Some(foot(w, x, z).map_or(idle, |site| plan(site, 0.1322)))
    }
}
