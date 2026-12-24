//! Resolve the whole fleet before sensors or riders observe a step. Carts
//! propose motion on their own rails, then contacts limit that motion and
//! transfer an impulse for the next tick. No fixed couplers or saved links.
use super::{CART_HALF_WIDTH, Cell, Fleet, Point, RailPath, Vehicle, VehicleView, World, cell};
use crate::player::{HALF, HEIGHT, block_shape};
use glam::{IVec3, Vec2, Vec3};

const WIDTH: f32 = 2. * CART_HALF_WIDTH;
const CART_HEIGHT: f32 = 0.7;
const MAX_SPEED: f32 = 0.4;
pub(super) const WALK_IMPULSE: f32 = 0.05;

/// Scale both vectors into the unit box. Its entry parameter remains in
/// world units, so a wall or a device clips the ray at its actual face.
pub(super) fn cart_hit(at: Point, eye: Point, look: Point, reach: f32) -> Option<f32> {
    let size = Vec3::new(WIDTH, CART_HEIGHT, WIDTH);
    let local = Vec3::from(eye) - Vec3::from(at) + Vec3::new(CART_HALF_WIDTH, 0., CART_HALF_WIDTH);
    crate::shape::Bounds::FULL.ray(local / size, Vec3::from(look) / size, reach)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    start: Point,
    driven: bool,
    players: Vec<Point>,
    walking: [Vec2; 2],
    pub(super) impact: f32,
    pub(super) derailed: bool,
    falling: f32,
    pub(super) landed: f32,
    clipped: bool,
}

impl Motion {
    /// Take the strongest contact from each side. Repeated samples cannot
    /// stack and two equal opposing pushes cancel in either player order.
    pub(super) fn walk_into(&mut self, impulse: Vec2) {
        self.walking[0] = self.walking[0].min(impulse);
        self.walking[1] = self.walking[1].max(impulse);
    }

    pub(super) fn begin(&mut self, at: Point, driven: bool) {
        self.start = at;
        self.driven = driven;
        self.impact = 0.;
        self.landed = 0.;
        self.clipped = false;
    }

    pub(super) fn take_walk(&mut self) -> [f32; 2] {
        let [low, high] = std::mem::take(&mut self.walking);
        (low + high).clamp_length_max(WALK_IMPULSE).to_array()
    }

    pub(super) fn on_rail(&mut self, surface: f32) {
        self.derailed = false;
        if self.falling > 0. {
            self.landed = std::mem::take(&mut self.falling) + (self.start[1] - surface).max(0.);
        }
    }
}

impl VehicleView {
    /// Horizontal axis facing this cart and the remaining room for the
    /// player's center on that axis, after accounting for sideways motion.
    /// A long preview can cross both faces, so test only its lateral extent.
    pub fn walking_clearance(self, from: Point, next: Point) -> Option<(usize, f32)> {
        let at = self.at;
        if self.kind.boat() || next[1] >= at[1] + CART_HEIGHT || next[1] + HEIGHT <= at[1] {
            return None;
        }
        let axis = if (from[0] - at[0]).abs() > (from[2] - at[2]).abs() {
            0
        } else {
            2
        };
        let side = 2 - axis;
        let clearance = HALF + CART_HALF_WIDTH;
        (at[axis] != from[axis] && (at[side] - next[side]).abs() < clearance)
            .then(|| (axis, ((at[axis] - from[axis]).abs() - clearance).max(0.)))
    }
}

impl Fleet {
    /// Horizontal speed, incoming speed at a solid wall, off-rail state,
    /// and distance fallen on landing. Impact and landing last one tick.
    pub fn cart_motion(&self, id: u64) -> Option<(f32, f32, bool, f32)> {
        let v = self
            .crafts
            .iter()
            .find(|v| v.view.id == id && !v.view.kind.boat())?;
        let motion = &v.motion;
        Some((v.speed, motion.impact, motion.derailed, motion.landed))
    }

    /// Register actual unmounted players once per tick, independently of
    /// activity centers (which also include riders and headless observers).
    pub fn cart_obstacle(&mut self, feet: Point) {
        for v in &mut self.crafts {
            let [x, y, z] = v.view.at;
            if !v.view.kind.boat()
                && (feet[0] - x).abs() < 1.5
                && (feet[2] - z).abs() < 1.5
                && (feet[1] - y).abs() < HEIGHT + MAX_SPEED
            {
                v.motion.players.push(feet);
            }
        }
    }

    /// Once cart contacts settle, limit an approaching player's ground
    /// step to the free space left by the cart. Never move a player
    /// backwards out of an existing overlap or cancel a sideways escape.
    pub fn limit_cart_step(&self, w: &mut World, from: Point, feet: &mut Point) {
        let stride = (feet[0] - from[0]).hypot(feet[2] - from[2]);
        if from[1] != feet[1] || !(0.001..=MAX_SPEED).contains(&stride) {
            return;
        }
        let mut next = *feet;
        for cart in self.views() {
            if let Some((axis, space)) = cart.walking_clearance(from, next) {
                let toward = (cart.at[axis] - from[axis]).signum();
                if (next[axis] - from[axis]) * toward > space {
                    next[axis] = from[axis] + toward * space;
                }
            }
        }
        if next != *feet
            && crate::player::support(w, next).is_some()
            && !crate::player::blocked(w, next.into())
        {
            *feet = next;
        }
    }

    pub(super) fn resolve_contacts(&mut self, w: &mut World) {
        let mut carts = Vec::new();
        for v in &mut self.crafts {
            if v.view.kind.boat() {
                continue;
            }
            if !v.motion.players.is_empty() {
                let mut players = std::mem::take(&mut v.motion.players);
                for feet in players.drain(..) {
                    if feet[1] < v.view.at[1] + CART_HEIGHT
                        && v.view.at[1] < feet[1] + HEIGHT
                        && limit(v, None, feet, HALF + CART_HALF_WIDTH)
                    {
                        v.speed = 0.;
                    }
                }
                v.motion.players = players;
            }
            carts.push(v);
        }
        if carts.iter().all(|v| v.motion.start == v.view.at) {
            return;
        }
        // Sort by position so vehicle creation and save order cannot decide
        // who receives a push. A cart travels at most .4 blocks per tick.
        carts.sort_unstable_by(|a, b| a.motion.start.partial_cmp(&b.motion.start).unwrap());
        let mut pairs = Vec::new();
        for (i, a) in carts.iter().enumerate() {
            for (j, b) in carts.iter().enumerate().skip(i + 1) {
                if b.motion.start[0] - a.motion.start[0] > WIDTH + 2. * MAX_SPEED {
                    break;
                }
                if (b.motion.start[2] - a.motion.start[2]).abs() <= WIDTH + 2. * MAX_SPEED {
                    pairs.push((i, j, false));
                }
            }
        }
        // Clipping the front of a queue can constrain a following cart.
        // Each pair transfers momentum once, regardless of queue length.
        for _ in 0..carts.len() {
            let mut changed = false;
            for &mut (i, j, ref mut touched) in &mut pairs {
                let (left, right) = carts.split_at_mut(j);
                let a = &mut *left[i];
                let b = &mut *right[0];
                if let Some(raised) = stack(a, b) {
                    changed |= raised;
                    continue;
                }
                // Neighboring carts on a 1:1 ramp are up to one block apart
                // vertically. Independent flat tracks one block apart do not touch.
                let dy = (a.view.at[1] - b.view.at[1]).abs();
                if dy >= WIDTH + 0.001 {
                    continue;
                }
                changed |= wait_for_turn(w, a, b) || wait_for_turn(w, b, a);
                let at = b.view.at;
                if limit(a, Some(b), at, WIDTH) {
                    if !*touched {
                        transfer(a, b);
                        *touched = true;
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for v in carts {
            if v.motion.clipped && v.motion.start[1] != v.view.at[1] && !v.motion.derailed {
                let [x, y, z] = cell(v.view.at);
                for level in [y, y - 1] {
                    if let Some(path) = RailPath::in_world(w, [x, level, z]) {
                        path.align(w, [x, level, z], &mut v.view.at);
                        break;
                    }
                }
            }
        }
    }
}

impl Vehicle {
    /// Travel limits affect displacement only. Keep the original momentum
    /// for drag, collisions and dismounting.
    pub(super) fn rail_travel(&self, wet: bool) -> f32 {
        let cap = match (self.view.kind == super::VehicleKind::FurnaceCart, wet) {
            (true, true) => 0.15,
            (true, false) | (false, true) => 0.2,
            (false, false) => MAX_SPEED,
        };
        let factor = if self.rider.is_some() { 0.75 } else { 1. };
        (self.speed * factor).min(cap)
    }

    pub(super) fn hit_wall(&mut self) {
        self.motion.impact = self.speed;
        self.speed = 0.;
    }

    pub(super) fn end_of_track(&mut self, w: &mut World, [x, y, z]: Cell) {
        let [dx, dz] = self.dir;
        let ahead = if dx.abs() > dz.abs() {
            [dx.signum() as i32, 0]
        } else {
            [0, dz.signum() as i32]
        };
        // The block at the high end supports the missing rail. A real
        // obstruction there starts one level above the foot of the ramp.
        let rising = RailPath::in_world(w, [x, y, z]).and_then(RailPath::rise) == Some(ahead);
        if w.get(x + ahead[0], y + i32::from(rising), z + ahead[1])
            .is_solid()
        {
            // Entering the final rail still leaves up to half a block
            // before the leading face actually reaches the wall.
            let axis = if ahead[0] != 0 { 0 } else { 2 };
            let sign = self.dir[axis].signum();
            let center = [x, y, z][axis] as f32 + 0.5;
            let clearance = (center - self.view.at[axis]) * sign + (0.5 - CART_HALF_WIDTH);
            let travel = self.rail_travel(w.get(x, y, z).is_waterlogged());
            self.view.at[axis] += sign * travel.min(clearance.max(0.));
            if travel < clearance {
                return;
            }
            self.hit_wall();
        } else {
            self.speed = 0.;
        }
    }

    /// After losing a support, settle on actual block tops. An empty rail
    /// endpoint alone isn't a wall or a fall.
    pub(super) fn off_track(&mut self, w: &mut World) {
        self.speed = 0.;
        self.motion.derailed = true;
        let p = Vec3::from(self.view.at);
        let drop = (0.04 + (self.motion.falling * 0.08).sqrt()).min(0.8);
        let low = p - Vec3::new(CART_HALF_WIDTH, drop, CART_HALF_WIDTH);
        let high = p + Vec3::new(CART_HALF_WIDTH, 0.0001, CART_HALF_WIDTH);
        let mut floor = w.min_y() as f32;
        for x in low.x.floor() as i32..=high.x.floor() as i32 {
            for z in low.z.floor() as i32..=high.z.floor() as i32 {
                for y in low.y.floor() as i32 - 1..=p.y.floor() as i32 {
                    let q = IVec3::new(x, y, z);
                    let b = w.get(x, y, z);
                    for part in block_shape(w, q, b, true).parts() {
                        let top = y as f32 + f32::from(part.max[1]) / 16.;
                        if top <= high.y && part.overlaps(low - q.as_vec3(), high - q.as_vec3()) {
                            floor = floor.max(top);
                        }
                    }
                }
            }
        }
        self.view.at[1] = low.y.max(floor);
        self.motion.falling += p.y - self.view.at[1];
        if self.view.at[1] == floor {
            self.motion.landed = std::mem::take(&mut self.motion.falling);
        }
    }
}

// A top contact starts with clear vertical separation and overlapping
// footprints. Side contacts on a grade still use the horizontal solver.
// Return whether the correction moved a cart, so a stack can settle in
// either iteration order. As soon as the bottom rolls clear, gravity wins.
fn stack(a: &mut Vehicle, b: &mut Vehicle) -> Option<bool> {
    let (lo, hi) = if a.motion.start[1] < b.motion.start[1] {
        (a, b)
    } else {
        (b, a)
    };
    let top = lo.view.at[1] + CART_HEIGHT;
    if hi.motion.start[1] < lo.motion.start[1] + CART_HEIGHT
        || hi.view.at[1] > top
        || [0, 2].into_iter().any(|i| {
            (hi.motion.start[i] - lo.motion.start[i]).abs() >= WIDTH - 0.00001
                || (hi.view.at[i] - lo.view.at[i]).abs() >= WIDTH
        })
    {
        return None;
    }
    let lift = top - hi.view.at[1];
    if lift > 0. {
        let motion = &mut hi.motion;
        let fall = motion.landed + std::mem::take(&mut motion.falling);
        motion.landed = (fall - lift).max(0.);
        motion.derailed = true;
        hi.view.at[1] = top;
    }
    Some(lift > 0.)
}

// On two touching quarter circles the lead cart doubles back before it
// clears the inbound lane. Leave its exit open instead of wedging its
// leading corner against the cart following it into the turn.
fn wait_for_turn(w: &mut World, rear: &mut Vehicle, front: &mut Vehicle) -> bool {
    let start = rear.motion.start;
    let end = rear.view.at;
    let axis = if start[0] == end[0] { 2 } else { 0 };
    let cross = 2 - axis;
    let travel = end[axis] - start[axis];
    let lead = front.view.at;
    if travel == 0.
        || start[cross] != end[cross]
        || start[1] != lead[1]
        || (lead[cross] - start[cross]).abs() > 1.
    {
        return false;
    }
    let sign = travel.signum();
    let mut mouth = start;
    // The turn starts at the cell boundary the front bumper would
    // cross if the cart advanced another half width.
    mouth[axis] = (end[axis] * sign + WIDTH).floor() * sign;
    let past = (lead[axis] - mouth[axis]) * sign;
    // The follower stays one cart width away on the cross axis until
    // it is this far around its radius-0.5 arc.
    let tangent = (0.25 - (WIDTH - 0.5).powi(2)).sqrt();
    if !(tangent - WIDTH..=0.5).contains(&past) || (lead[cross] == start[cross] && past < 0.) {
        return false;
    }
    let mut p = cell(mouth);
    p[axis] -= i32::from(sign < 0.);
    let mut bend = |[x, y, z]: Cell| {
        let b = w.get(x, y, z);
        if b.launch_id() != 66 {
            return None;
        }
        RailPath::model([x, y, z], b, |[i, j, k]| w.get(i, j, k))
            .bend
            .map(|turn| [turn.x, 0., turn.z])
    };
    let Some(turn) = bend(p) else {
        return false;
    };
    if turn[axis] != -sign || (lead[cross] - start[cross]) * turn[cross] < 0. {
        return false;
    }
    p[cross] += turn[cross] as i32;
    let mut exit = turn;
    exit[cross] *= -1.;
    if bend(p) != Some(exit) {
        return false;
    }
    // Waiting for clearance is not a solid impact. Never roll back a
    // cart that was already closer to the entrance at the start.
    let allowed = ((mouth[axis] - start[axis]) * sign - WIDTH).max(0.);
    if travel.abs() <= allowed + 0.00001 {
        return false;
    }
    rear.view.at[axis] = start[axis] + sign * allowed;
    rear.motion.clipped = true;
    // Share momentum along the arc while the lead cart is still in it.
    // A push across the two parallel lanes would reverse the returning
    // cart instead of helping a heavy load clear the turn.
    if past >= 0. && rear.speed > front.speed && !front.motion.driven {
        if front.speed == 0. {
            transfer(rear, front);
        } else if front.dir[cross / 2] * turn[cross] >= 0. {
            let impulse = (rear.speed - front.speed) * 0.5;
            rear.speed -= impulse;
            front.speed += impulse;
        }
    }
    true
}

// Clamp motion along a cart's own path. If both carts approach, they share
// the available space in proportion to their travel. Separating bodies,
// including a player behind a walking push, must be able to move apart.
fn limit(a: &mut Vehicle, b: Option<&mut Vehicle>, at: Point, clearance: f32) -> bool {
    if [0, 2]
        .into_iter()
        .any(|k| (at[k] - a.view.at[k]).abs() >= clearance)
    {
        return false;
    }
    let from = b.as_ref().map_or(at, |v| v.motion.start);
    let delta = |k: usize| from[k] - a.motion.start[k];
    let k = if delta(0).abs() > delta(2).abs() {
        0
    } else {
        2
    };
    let sign = delta(k).signum();
    let closing_a = (a.view.at[k] - a.motion.start[k]) * sign;
    let closing_b = (from[k] - at[k]) * sign;
    let excess = closing_a + closing_b - (delta(k).abs() - clearance).max(0.);
    if excess < 0.00001 {
        return false;
    }
    let fraction = (1. - excess / (closing_a.max(0.) + closing_b.max(0.))).max(0.);
    let clip = |v: &mut Vehicle| {
        let start = Vec3::from(v.motion.start);
        v.view.at = start.lerp(v.view.at.into(), fraction).to_array();
        v.motion.clipped = true;
        v.motion.impact = if v.view.kind == super::VehicleKind::TntCart {
            v.speed.abs()
        } else {
            0.
        };
    };
    if closing_a > 0. {
        clip(a);
    }
    if closing_b > 0.
        && let Some(b) = b
    {
        clip(b);
    }
    true
}

fn transfer(a: &mut Vehicle, b: &mut Vehicle) {
    let dx = b.motion.start[0] - a.motion.start[0];
    let dz = b.motion.start[2] - a.motion.start[2];
    let speed = |v: &Vehicle| v.speed * (dx * v.dir[0] + dz * v.dir[1]).signum();
    let (left, right) = (speed(a), speed(b));
    // Furnace thrust dominates an ordinary impact. Two free carts share
    // momentum, retaining a small separating impulse.
    let mean = (left + right) * 0.5;
    let (u, v) = match (a.motion.driven, b.motion.driven) {
        (true, false) if left > 0. => (left * 0.95, left + right * 0.2 + 0.05),
        (false, true) if right < 0. => (right + left * 0.2 - 0.05, right * 0.95),
        _ => {
            let impulse = ((left - right) * 0.5).clamp(0., 0.05);
            (mean - impulse, mean + impulse)
        }
    };
    let set = |cart: &mut Vehicle, next: f32| {
        if next == 0. {
            cart.speed = 0.;
            return;
        }
        if cart.speed == 0. {
            let scale = next.signum() / dx.hypot(dz).max(0.001);
            cart.dir = [dx * scale, dz * scale];
        } else if speed(cart) * next < 0. {
            cart.dir = cart.dir.map(|n| -n);
        }
        cart.speed = next.abs().min(MAX_SPEED);
    };
    set(a, u);
    set(b, v);
}
