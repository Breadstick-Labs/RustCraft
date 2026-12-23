//! Short, swept flight steps. Use the same dimensions for navigation,
//! pressure, the hand ray, exits and newborn clearance.
use super::*;

fn safe(w: &mut World, me: Mob, p: Point, led: bool) -> bool {
    if p[1] < w.min_y() as f32 || p[1] + me.height() >= w.max_y() as f32 {
        return false;
    }
    let target = at(w, cell(p));
    if !led && (target.is_open_door() || target.is_open_trapdoor()) {
        return false;
    }
    if target.is_water() && !at(w, cell(me.at)).is_water() {
        return false;
    }
    terrain::fits(w, me, p)
}

fn step(w: &mut World, me: Mob, to: Point, led: bool) -> bool {
    // Each axis is shorter than the smallest body width. Check halfway
    // too so even a diagonal cannot cut through a thin moving face.
    let middle = std::array::from_fn(|i| (me.at[i] + to[i]) * 0.5);
    safe(w, me, middle, led) && safe(w, me, to, led)
}

impl Forager {
    pub(super) fn steer(&mut self, w: &mut World, s: &Senses, plan: Plan, speed: f32) -> Point {
        let me = s.me;
        let here = me.at;
        let length = dist(plan.destination, here).sqrt();
        if speed <= 0. || plan.speed == 0. || length <= plan.stop {
            self.blocked = 0;
            return here;
        }
        let stride = (plan.speed * speed).min(0.21).min(length);
        let delta: Point =
            std::array::from_fn(|i| (plan.destination[i] - here[i]) * stride / length);
        let lead = matches!(plan.goal, Goal::Follow | Goal::Tether);
        let target = std::array::from_fn(|i| here[i] + delta[i]);
        if step(w, me, target, lead) {
            self.blocked = 0;
            return target;
        }
        self.blocked = self.blocked.saturating_add(1);
        if self.blocked >= 45 && plan.goal == Goal::Forage {
            self.avoid = self.flower.take();
            self.hover = 0;
            self.blocked = 0;
            self.retry = 1;
        }
        let sign = if me.id & 1 == 0 { 1. } else { -1. };
        for offset in [
            [delta[0], 0., delta[2]],
            [delta[0], 0., 0.],
            [0., 0., delta[2]],
            // Rise past a full obstacle before following small vertical
            // corrections. Alternating corrections trap a bee at the back
            // of its home after leaving through the opposite face.
            [0., stride, 0.],
            [-sign * delta[2], 0., sign * delta[0]],
            [sign * delta[2], 0., -sign * delta[0]],
            [0., delta[1], 0.],
            [0., -stride, 0.],
        ] {
            let p = std::array::from_fn(|i| here[i] + offset[i]);
            if dist(here, p) > 0.00001 && step(w, me, p, lead) {
                return p;
            }
        }
        here
    }

    pub(super) fn roam(&self, w: &mut World, s: &Senses, prior: Plan) -> Plan {
        let me = s.me;
        if prior.goal == Goal::Roam && prior.until > s.now && dist(me.at, prior.destination) > 0.04
        {
            return prior;
        }
        let draw = s.draw(w);
        let drift = if self.home.is_none() { -1.3 } else { 0. };
        let anchor = self.home.map(center).unwrap_or(me.at);
        let dx = (draw % 15) as f32 - 7. + drift;
        let dz = ((draw >> 8) % 15) as f32 - 7. + drift;
        let mut to = [anchor[0] + dx, anchor[1], anchor[2] + dz];
        // Stay just above local cover rather than walking onto a floor.
        let [x, y, z] = cell(me.at);
        let ground = (w.min_y()..=y)
            .rev()
            .take(5)
            .find(|&level| w.get(x, level, z).is_solid());
        to[1] = ground
            .map_or(me.at[1] - 0.8, |g| {
                g as f32 + 1.7 + ((draw >> 21) % 9) as f32 * 0.12
            })
            .clamp(w.min_y() as f32 + 0.25, w.max_y() as f32 - 0.7);
        Plan::go(Goal::Roam, to, 0.08).until(s.now + 55)
    }
}

pub(super) fn entrance(w: &mut World, me: Mob, p: Cell) -> bool {
    let middle = above(me.at, me.height() / 2.);
    if dist(middle, center(p)) > 1.15 * 1.15 || !at(w, p).bee_home() {
        return false;
    }
    for axis in [0, 2, 1] {
        let sign = if middle[axis] >= center(p)[axis] {
            1
        } else {
            -1
        };
        let mut neighbor = p;
        neighbor[axis] += sign;
        if at(w, neighbor).is_fluid() {
            continue;
        }
        let mut point = center(neighbor);
        point[1] -= me.height() / 2.;
        if dist(point, me.at) < 0.48 * 0.48
            && safe(w, me, point, false)
            && clear_line(w, middle, center(neighbor))
        {
            return true;
        }
    }
    false
}

/// Bees may enter through a free side even when the marked exit is blocked.
/// Aim for a neighboring body-sized opening, never the solid hive center.
pub(super) fn approach(w: &mut World, me: Mob, p: Cell) -> Option<Point> {
    let mut nearest = None;
    for [dx, dy, dz] in [
        [0, 0, 1],
        [0, 0, -1],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
    ] {
        let cell = [p[0] + dx, p[1] + dy, p[2] + dz];
        let point = above(center(cell), -me.height() / 2.);
        let d = dist(me.at, point);
        if nearest.is_some_and(|(prior, _)| prior <= d) {
            continue;
        }
        if !at(w, cell).is_fluid() && safe(w, me, point, false) {
            nearest = Some((d, point));
        }
    }
    nearest.map(|(_, p)| p)
}

impl Life {
    pub(in crate::life::wildlife) fn bee_baby_site(
        &self,
        w: &mut World,
        child: Mob,
    ) -> Option<Point> {
        for offset in [
            [0.55, 0., 0.],
            [-0.55, 0., 0.],
            [0., 0., 0.55],
            [0., 0., -0.55],
            [0., 0.6, 0.],
            [0., -0.45, 0.],
        ] {
            let at = std::array::from_fn(|i| child.at[i] + offset[i]);
            if safe(w, child, at, false)
                && child.clear_slide(w, at, true)
                && self.spawn_room(w, Mob { at, ..child })
            {
                return Some(at);
            }
        }
        None
    }
}
