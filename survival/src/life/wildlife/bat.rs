//! Ceiling checks, disturbance and inertial flight for ambient bats.
use super::*;
use rustcraft_voxel::shape;

pub(in crate::life) const HANGING: u8 = 1;
const GRAVITY: f32 = 0.08;
const LIFT_DRAG: f32 = 0.98 * 0.6;

/// Resolve motion against loaded shapes only. A step is shorter than the
/// bat's width, so single-axis tests cannot skip even a thin face.
fn open(w: &World, p: Point, height: f32) -> bool {
    let r = 0.25;
    let body = rustcraft_voxel::machines::PressureBody::Creature { radius: r, height };
    let low = [p[0] - r, p[1], p[2] - r];
    let high = [p[0] + r, p[1] + height, p[2] + r];
    if low[1] < w.min_y() as f32 || high[1] > w.max_y() as f32 {
        return false;
    }
    let [x0, y0, z0] = cell(low);
    let [x1, y1, z1] = cell(high);
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in (y0 - 1).max(w.min_y())..=y1.min(w.max_y() - 1) {
                let q = [x, y, z];
                let Some(b) = w.loaded_block(q) else {
                    return false;
                };
                if b == Block::Air || (y < y0 && !b.tall_barrier()) {
                    continue;
                }
                let s = shape::resolve(b, q, true, |n| w.loaded_block(n).unwrap_or(Block::Stone));
                if body.intersects_shape(p, q, &s) {
                    return false;
                }
            }
        }
    }
    true
}

/// The live column may differ from the generated height after building
/// a roof or opening a shaft. Never load a column to schedule an attempt.
pub(super) fn sheltered(w: &mut World, [x, y, z]: Cell) -> bool {
    let overhead = [x, y + 1, z];
    w.loaded_block(overhead).is_some()
        && crate::environment::upper_blocks(w, overhead).any(|(_, b)| b != Block::Air)
}

/// Natural arrivals need extra open space to unfold beneath a slab.
pub(super) fn covered(w: &mut World, site: Cell) -> bool {
    let [x, y, z] = site;
    w.loaded_block([x, y + 1, z])
        .is_some_and(|b| !b.is_fluid() && !b.is_waterlogged())
        && open(w, [x as f32 + 0.5, y as f32, z as f32 + 0.5], 1.5)
        && sheltered(w, site)
}

fn perch(w: &World, me: Mob) -> Option<Point> {
    let [x, y, z] = cell(me.at);
    if !w
        .loaded_block([x, y + 1, z])
        .is_some_and(shape::conducts_redstone)
    {
        return None;
    }
    let p = [me.at[0], (y + 1) as f32 - me.height(), me.at[2]];
    open(w, p, me.height()).then_some(p)
}

fn disturbed(w: &mut World, s: &Senses) -> bool {
    attention::nearest(s, 4., |p| {
        terrain::archer_sight(w, above(s.me.at, s.me.eye_height()), p.eye)
    })
    .is_some()
}

fn waypoint(p: Cell) -> Point {
    let [x, y, z] = p;
    [x as f32 + 0.5, y as f32 + 0.1, z as f32 + 0.5]
}

impl Brain {
    pub(super) fn bat_step(&mut self, w: &mut World, e: &mut Entity, s: &Senses, speed: f32) {
        let me = s.me;
        let draw = s.draw(w);
        let hanging = e.fleece & HANGING != 0;
        let hurt = self.alarm.take().is_some();
        if !hurt
            && (hanging || draw.is_multiple_of(100))
            && let Some(at) = perch(w, me)
            && !disturbed(w, s)
        {
            if !hanging
                || self.plan.goal != Goal::Rest
                || self.plan.destination == me.at
                || (draw >> 16).is_multiple_of(200)
            {
                let phase = ((draw >> 32) % 360) as f32;
                let (dx, dz) = phase.to_radians().sin_cos();
                self.plan = Plan::wait(Goal::Rest, [at[0] + dx, at[1], at[2] + dz]);
            }
            e.at = at;
            e.fleece = HANGING;
            self.navigation = Default::default();
            return;
        }
        e.fleece = 0;
        if hanging {
            self.plan = Plan::wait(Goal::Rest, e.at);
            self.navigation = Default::default();
            self.navigation.recoil = Some([0., -GRAVITY * LIFT_DRAG, 0.]);
            return;
        }

        // Never request columns or spend a ground-route search on a bat.
        let q = cell(self.plan.destination);
        if self.plan.goal != Goal::Roam
            || q[1] <= w.min_y()
            || w.loaded_block(q) != Some(Block::Air)
            || (draw >> 16).is_multiple_of(30)
            || dist(q.map(|v| v as f32 + 0.5), e.at) < 4.
        {
            let [x, y, z] = cell(me.at);
            let spread = |bits: u64| (bits % 7) as i32 - ((bits >> 8) % 7) as i32;
            let q = [
                x + spread(draw),
                y + ((draw >> 20) % 6) as i32 - 2,
                z + spread(draw >> 40),
            ];
            self.plan = Plan::wait(Goal::Roam, waypoint(q));
        }

        // The persisted impulse belongs to flight until landing. It never
        // enters the ground navigation, fall or pathfinding routines.
        let mut v = self.navigation.recoil.take().unwrap_or_default();
        let mut grounded = false;
        let scale = speed.clamp(0., 1.5);
        for i in [1, 0, 2] {
            let d = self.plan.destination[i] - e.at[i];
            let goal = if i == 1 { 0.7 } else { 0.5 };
            let steer = if d == 0. { 0. } else { goal * d.signum() };
            v[i] = (0.9 * v[i] + 0.1 * steer).clamp(-0.31, 0.31);
            let mut next = e.at;
            next[i] += v[i] * scale;
            if open(w, next, me.height()) {
                e.at = next;
            } else {
                grounded |= i == 1 && v[i] < 0.;
                v[i] = 0.;
            }
        }
        let drag = if grounded { 0.546 } else { 0.91 };
        self.navigation.recoil = Some([drag * v[0], (v[1] - GRAVITY) * LIFT_DRAG, drag * v[2]]);
    }
}

#[cfg(test)]
mod spawning;
#[cfg(test)]
mod tests;
