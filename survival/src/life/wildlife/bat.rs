//! Inertial flight for ambient animals, with separate perch and lamp goals.
use super::*;
use rustcraft_voxel::shape;

pub(in crate::life) const HANGING: u8 = 1;
const GRAVITY: f32 = 0.08;
const LIFT_DRAG: f32 = 0.98 * 0.6;

/// Resolve motion against loaded shapes only. A step is shorter than the
/// bat's width, so single-axis tests cannot skip even a thin face.
fn open(w: &World, p: Point, height: f32) -> bool {
    terrain::loaded_space(w, p, 0.25, height)
}

/// The live column may differ from the generated height after building
/// a roof or opening a shaft. Never load a column to schedule an attempt.
pub(super) fn sheltered(w: &mut World, [x, y, z]: Cell) -> bool {
    let overhead = [x, y + 1, z];
    w.loaded_block(overhead).is_some()
        && crate::environment::upper_blocks(w, overhead).any(|(_, b)| b != Block::Air)
}

/// Shared by random cave arrivals and cages. The first coin flip is
/// independent of the 0–3 light cutoff. A roof can be well above the bat.
pub(super) fn admitted(w: &mut World, site: Cell, floor: Block, sky: u8, draw: u64) -> bool {
    draw & 1 == 0
        && matches!(
            floor,
            Block::Stone
                | Block::Granite
                | Block::Andesite
                | Block::Diorite
                | Block::Tuff
                | Block::Deepslate
                | Block::DeepslateX
                | Block::DeepslateZ
        )
        && sheltered(w, site)
        && w.light_at(site, sky) <= ((draw >> 8) & 3) as u8
}

/// Natural arrivals need extra open space to unfold beneath a slab.
/// A cage checks the spawned body's own collision box instead.
pub(super) fn covered(w: &mut World, site: Cell) -> bool {
    let [x, y, z] = site;
    w.loaded_block([x, y + 1, z])
        .is_some_and(|b| !b.is_fluid() && !b.is_waterlogged())
        && open(w, [x as f32 + 0.5, y as f32, z as f32 + 0.5], 1.5)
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

/// Seek clear air beside a nearby lamp. Prefer the strongest, closest
/// source and stagger the bounded lookup across individuals.
fn lamp(w: &World, me: Mob, draw: u64) -> Option<Point> {
    let [x, y, z] = cell(me.at);
    let mut best = None;
    let mut score = 0;
    let side = if draw & 1 == 0 { 1. } else { -1. };
    for dx in -3..=3 {
        for dz in -3..=3 {
            for dy in -2..=2 {
                let p = [x + dx, y + dy, z + dz];
                let Some(light) = w.loaded_cell(p).map(Block::emission).filter(|&v| v >= 8) else {
                    continue;
                };
                let weight = i32::from(light) * 32 - dx * dx - dz * dz - dy * dy;
                if weight > score {
                    let [x, y, z] = waypoint(p);
                    let at = [x + side * 0.85, y + 1., z];
                    if open(w, at, me.height()) {
                        best = Some(at);
                        score = weight;
                    }
                }
            }
        }
    }
    best
}

impl Brain {
    pub(super) fn ambient_step(&mut self, w: &mut World, e: &mut Entity, s: &Senses, speed: f32) {
        let me = s.me;
        let draw = s.draw(w);
        let hanging = e.fleece & HANGING != 0;
        let hurt = self.alarm.take().is_some();
        if me.kind == Creature::Bat
            && !hurt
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

        // Never request columns or spend a ground-route search on a flyer.
        if me.kind == Creature::LanternMoth && s.now >= self.next_thought {
            let until = s.now.saturating_add(17 + draw % 9);
            self.next_thought = until;
            if let Some(at) = lamp(w, me, draw) {
                self.plan = Plan::wait(Goal::Roam, at).until(until);
            }
        }
        let q = cell(self.plan.destination);
        let circling = me.kind == Creature::LanternMoth
            && self.plan.until != u64::MAX
            && self.plan.until > s.now;
        if self.plan.goal != Goal::Roam
            || !circling
                && (q[1] <= w.min_y()
                    || w.loaded_block(q) != Some(Block::Air)
                    || (draw >> 16).is_multiple_of(30)
                    || dist(q.map(|v| v as f32 + 0.5), e.at) < 4.)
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
