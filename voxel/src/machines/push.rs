//! Check terrain and occupants as a single stroke. No intermediate block
//! writes are visible during clearance tests, including at chunk seams.
use super::*;
use crate::{player, shape};
use glam::{IVec3, Vec3};

type Point = [f32; 3];
pub(super) type Contact<'a> = dyn FnMut(&mut World, Stroke) -> bool + 'a;

impl World {
    /// Initial velocity of a body displaced by a moving slime face this tick.
    pub fn slime_launch(&self, feet: Point) -> Option<Point> {
        self.launches
            .iter()
            .rev()
            .find(|(end, _, _)| *end == feet)
            .map(|(_, _, v)| *v)
    }

    /// Two occupants may finish at the same feet but only one touched slime.
    pub fn slime_launch_for(&self, feet: Point, body: PressureBody) -> Option<Point> {
        self.launches
            .iter()
            .rev()
            .find(|(end, hit, _)| *end == feet && hit.dimensions() == body.dimensions())
            .map(|(_, _, v)| *v)
    }

    /// Project a position-only sample through all accepted strokes this tick.
    pub fn after_push(&self, feet: Point) -> Point {
        self.pushes
            .iter()
            .find(|(body, _)| body.feet == feet)
            .map_or(feet, |&(_, q)| q)
    }

    /// A standing player and a gliding player can share a starting position.
    pub fn pushed_feet(&self, body: player::PlayerBody) -> Point {
        self.pushes
            .iter()
            .find(|(p, _)| *p == body)
            .map_or(body.feet, |&(_, q)| q)
    }

    pub(crate) fn record_push(&mut self, body: player::PlayerBody, end: Point) {
        if let Some(pair) = self.pushes.iter_mut().find(|(p, _)| *p == body) {
            pair.1 = end;
        } else if end != body.feet {
            self.pushes.push((body, end));
        }
    }
}

/// Inclusive block range to check for a group of bodies. A tick can contain
/// many strokes, but most of them are nowhere near a particular group.
pub struct PushBounds {
    first: IVec3,
    last: IVec3,
}

impl Default for PushBounds {
    fn default() -> Self {
        Self {
            first: IVec3::MAX,
            last: IVec3::MIN,
        }
    }
}

impl PushBounds {
    pub fn include(&mut self, feet: Point, body: PressureBody) {
        let (radius, height) = body.dimensions();
        let p = Vec3::from(feet);
        // Round outwards. A fence in the cell below can reach the feet.
        let low = (p - Vec3::new(radius, 0., radius)).floor().as_ivec3();
        let high = (p + Vec3::new(radius, height, radius)).floor().as_ivec3();
        self.first = self.first.min(low - IVec3::Y);
        self.last = self.last.max(high);
    }

    pub fn may_touch(&self, stroke: Stroke) -> bool {
        (stroke.low - SIDES).cmple(self.last).all() && (stroke.high + SIDES).cmpge(self.first).all()
    }
}

// A connected block can grow a new arm beside the moving row.
const SIDES: IVec3 = IVec3::new(1, 0, 1);

#[derive(Clone, Copy)]
pub struct Stroke {
    low: IVec3,
    high: IVec3,
    delta: IVec3,
    head: Option<IVec3>,
    // Sparse assemblies occupy only their destinations, not the enclosing
    // box. A connected stroke moves at most twelve blocks. Four bits per
    // axis therefore suffice for each offset relative to the low corner.
    destinations: Option<[u16; 12]>,
}

impl Stroke {
    pub(super) fn extension(head: Cell, d: Cell, blocks: i32) -> Self {
        let start = IVec3::from(head);
        let end = IVec3::from(offset(head, d, blocks));
        Self {
            low: start.min(end),
            high: start.max(end),
            delta: d.into(),
            head: Some(start),
            destinations: None,
        }
    }

    pub(super) fn pull(head: Cell, d: Cell) -> Self {
        Self {
            low: head.into(),
            high: head.into(),
            delta: -IVec3::from(d),
            head: None,
            destinations: None,
        }
    }

    pub(super) fn try_push(
        self,
        w: &mut World,
        players: impl IntoIterator<Item = player::PlayerBody>,
        entities: &mut Contact<'_>,
    ) -> bool {
        let mut shifts = Vec::new();
        for body in players {
            let p = w.pushed_feet(body);
            let Some(end) = self.displace(w, p, player::HALF, body.height) else {
                return false;
            };
            if end != p {
                shifts.push((body, end));
            }
        }
        if !entities(w, self) {
            return false;
        }
        for (body, end) in shifts {
            self.launch(w, w.pushed_feet(body), end, body.pressure_body());
            w.record_push(body, end);
        }
        true
    }

    pub(super) fn assembly(head: Option<Cell>, d: Cell, moving: &[Cell]) -> Self {
        debug_assert!(!moving.is_empty() && moving.len() <= 12);
        let delta = IVec3::from(d);
        let head = head.map(IVec3::from);
        let mut low = head.unwrap_or_else(|| IVec3::from(moving[0]) + delta);
        let mut high = low;
        for &p in moving {
            let q = IVec3::from(p) + delta;
            low = low.min(q);
            high = high.max(q);
        }
        let mut occupied = [u16::MAX; 12];
        for (code, &p) in occupied.iter_mut().zip(moving) {
            *code = Self::pack(IVec3::from(p) + delta - low);
        }
        Self {
            low,
            high,
            delta,
            head,
            destinations: Some(occupied),
        }
    }

    fn pack(q: IVec3) -> u16 {
        debug_assert!(q.min_element() >= 0 && q.max_element() < 16);
        (q.x | q.y << 4 | q.z << 8) as u16
    }

    fn changes(self, p: IVec3) -> bool {
        p.cmpge(self.low).all()
            && p.cmple(self.high).all()
            && (self.head == Some(p)
                || self
                    .destinations
                    .as_ref()
                    .is_none_or(|set| set.contains(&Self::pack(p - self.low))))
    }

    pub(super) fn has_outlet(self, w: &mut World, p: Cell) -> bool {
        self.has_outlet_for(w, p, self.delta.to_array())
    }

    fn has_outlet_for(self, w: &mut World, p: Cell, direction: Cell) -> bool {
        NEIGHBORS
            .into_iter()
            .filter(|&d| d != direction.map(|n| -n))
            .any(|d| {
                let q = IVec3::from(offset(p, d, 1));
                if !w.contains_y(q.y) {
                    return false;
                }
                let b = self.projected(w, q);
                !b.is_solid() && !(b.is_fire() || b.is_lava())
            })
    }

    fn projected(self, w: &mut World, p: IVec3) -> Block {
        if Some(p) == self.head {
            return Block::piston_head(self.delta.to_array());
        }
        if self.changes(p) {
            return read(w, (p - self.delta).to_array());
        }
        if self.destinations.is_some() {
            // A vacated side branch can open a path even if its previous
            // material was solid. Never vacate the piston base.
            let to = p + self.delta;
            if Some(to) != self.head && self.changes(to) {
                return Block::Air;
            }
        } else if self.head.is_none() && p == self.low - self.delta {
            return Block::Air;
        }
        // A displaced door, bed or plant releases its matching half.
        // A second branch filling this cell already took precedence above.
        let block = read(w, p.to_array());
        if let Some((other, expected)) = Machines::displaced_partner(p.to_array(), block)
            && self.changes(other.into())
            && read(w, other) == expected
        {
            Block::Air
        } else {
            block
        }
    }

    fn intersects(self, w: &mut World, p: IVec3, lo: Vec3, hi: Vec3) -> bool {
        // The moving face sweeps the full cell. A body in a corner of
        // the final rod shape still has to clear the moving face.
        let base = p.as_vec3();
        if self.head == Some(p) {
            return shape::Bounds::FULL.overlaps(lo - base, hi - base);
        }
        let b = self.projected(w, p);
        if b == Block::Air {
            return false;
        }
        shape::resolve(b, p.to_array(), true, |cell| self.projected(w, cell.into()))
            .parts()
            .iter()
            .any(|s| s.overlaps(lo - base, hi - base))
    }

    /// Record only committed contacts, after every member of the assembly
    /// has cleared its swept volume. Retraction does not throw bodies.
    pub fn launch(self, w: &mut World, start: Point, end: Point, body: PressureBody) {
        if self.destinations.is_none() || self.head.is_none() || start == end {
            return;
        }
        let (radius, height) = body.dimensions();
        let p = Vec3::from(start);
        let eps = Vec3::splat(0.0001);
        let lo = (p - Vec3::new(radius, 0., radius) + eps)
            .floor()
            .as_ivec3()
            .max(self.low);
        let hi = (p + Vec3::new(radius, height, radius) - eps)
            .floor()
            .as_ivec3()
            .min(self.high);
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    let q = IVec3::new(x, y, z);
                    if self.changes(q) && self.projected(w, q) == Block::SlimeBlock {
                        w.launches
                            .push((end, body, (self.delta.as_vec3() * 20.).to_array()));
                        return;
                    }
                }
            }
        }
    }

    pub fn pickup(self, w: &mut World, p: Point) -> Option<Point> {
        self.displace(w, p, player::PICKUP_RADIUS, 2. * player::PICKUP_RADIUS)
    }

    /// Body coordinates are bottom center. Return unchanged feet outside
    /// the stroke, new feet for a clear path, or None to keep the base idle.
    pub fn displace(self, w: &mut World, feet: Point, radius: f32, height: f32) -> Option<Point> {
        let p = Vec3::from(feet);
        let eps = Vec3::splat(0.0001);
        let lo = p - Vec3::new(radius, 0., radius) + eps;
        let hi = p + Vec3::new(radius, height, radius) - eps;
        let from = (lo.floor().as_ivec3() - IVec3::Y).max(self.low - SIDES);
        let to = hi.floor().as_ivec3().min(self.high + SIDES);
        if from.cmpgt(to).any() {
            return Some(feet);
        }
        // A rider stands on the inset top of the *source*. Its feet
        // need not intersect the destination, especially on a pull.
        let source = p.floor().as_ivec3();
        let dest = source + self.delta;
        let mut contact = self.destinations.is_some()
            && self.delta.y == 0
            && self.changes(dest)
            && self.head != Some(dest)
            && (p.y - source.y as f32 - 15. / 16.).abs() < 0.0001
            && read(w, source.to_array()) == Block::HoneyBlock;
        for x in from.x..=to.x {
            for y in from.y..=to.y {
                for z in from.z..=to.z {
                    let q = IVec3::new(x, y, z);
                    if self.changes(q) {
                        contact |= self.intersects(w, q, lo, hi);
                    } else if shape::connected(read(w, q.to_array()))
                        && self.intersects(w, q, lo, hi)
                    {
                        // This part is stationary. A push along the stroke
                        // cannot clear its side without crossing the arm.
                        return None;
                    }
                }
            }
        }
        if !contact {
            return Some(feet);
        }
        let d = self.delta.as_vec3();
        let end = p + d;
        if end.y < w.min_y() as f32
            || end.y + height > w.max_y() as f32
            || end.x.abs() >= 16_000_000.
            || end.z.abs() >= 16_000_000.
        {
            return None;
        }
        // Sweep the whole body against fixed terrain, including thin panes.
        // Parts moving with it only need to clear its destination.
        let start = lo.min(lo + d);
        let finish = hi.max(hi + d);
        let first = start.floor().as_ivec3() - IVec3::Y;
        let last = finish.floor().as_ivec3();
        for x in first.x..=last.x {
            for y in first.y..=last.y {
                for z in first.z..=last.z {
                    let q = IVec3::new(x, y, z);
                    let (a, b) = if self.changes(q) {
                        (lo + d, hi + d)
                    } else {
                        (start, finish)
                    };
                    if self.intersects(w, q, a, b) {
                        return None;
                    }
                }
            }
        }
        Some(end.to_array())
    }
}

impl Machines {
    pub(super) fn push_stroke(
        &self,
        w: &mut World,
        stroke: Stroke,
        push: &mut Contact<'_>,
    ) -> bool {
        // Effects run after all pistons. A stroke can close a pending
        // outlet only one cell from its destinations. Allow another exit
        // and ignore a drop that was already sealed before this stroke.
        if !self.pending_drops.is_empty() {
            let lo = stroke.low - IVec3::ONE;
            let hi = stroke.high + IVec3::ONE;
            let range = (lo.to_array(), [i32::MIN; 3])..=(hi.to_array(), [i32::MAX; 3]);
            for &(at, direction) in self.pending_drops.range(range) {
                let p = IVec3::from(at);
                if p.cmpge(lo).all()
                    && p.cmple(hi).all()
                    && let Some(outlet) = Self::drop_outlet(w, at, direction)
                    && stroke.changes(outlet.into())
                    && !stroke.has_outlet_for(w, at, direction)
                {
                    return false;
                }
            }
        }
        push(w, stroke)
    }

    /// Keep a detached part on the outlet side, or use a free neighbouring
    /// cell if a wall closes the outlet. The rear cell belongs to the stroke.
    pub fn drop_outlet(w: &mut World, p: Cell, d: Cell) -> Option<Cell> {
        std::iter::once(d)
            .chain(NEIGHBORS)
            .filter(|&v| v != d.map(|n| -n))
            .map(|v| offset(p, v, 1))
            .find(|&q| {
                w.contains_y(q[1]) && {
                    let block = read(w, q);
                    !block.is_solid() && !(block.is_fire() || block.is_lava())
                }
            })
    }

    /// An old save or an extension while a player was offline can leave
    /// their recorded feet inside an active stroke. Look only along a
    /// continuous moved row. Never dig an exit or skip an intervening wall.
    pub fn recover_pushed_player(&self, w: &mut World, avatar: &mut player::Player) -> bool {
        if self.nodes.is_empty() || !avatar.obstructed_by_edit(w) {
            return false;
        }
        let (lo, hi) = player::bounds(avatar.feet.into());
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    let cell = [x, y, z];
                    let Some(d) = self.stroke_at(w, cell) else {
                        continue;
                    };
                    for direction in std::iter::once(d).chain(NEIGHBORS) {
                        let shift = Stroke::extension(cell, direction, 0);
                        let Some(end) =
                            shift.displace(w, avatar.feet, player::HALF, player::HEIGHT)
                        else {
                            continue;
                        };
                        let [a, b, c] = end.map(|n| n.floor() as i32);
                        if end != avatar.feet
                            && player::standing_on(w, [a, b - 1, c])
                                .is_some_and(|p| (p[1] - end[1]).abs() < 0.01)
                        {
                            avatar.relocate(end);
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn stroke_at(&self, w: &mut World, cell: Cell) -> Option<Cell> {
        NEIGHBORS.into_iter().find(|&d| {
            for n in 0..=12 {
                let p = offset(cell, d, -n);
                match w.edited_block(p) {
                    Some(b) if b.is_piston_head() => {
                        return self.piston_owner(w, p) == Some(offset(p, d, -1));
                    }
                    Some(b) if b.is_solid() => (),
                    _ => return false,
                }
            }
            false
        })
    }

    /// An adjacent piston alone is not evidence of ownership. Only the
    /// extended node facing this exact head can supply the portable block.
    pub fn piston_owner(&self, w: &mut World, head: Cell) -> Option<Cell> {
        let part = read(w, head);
        NEIGHBORS
            .into_iter()
            .filter(|d| part.fits_piston(*d))
            .find_map(|d| {
                let p = offset(head, d, -1);
                let n = self.nodes.get(&p)?;
                (matches!(n.id, 29 | 33)
                    && n.signal != 0
                    && n.facing == d
                    && tag(read(w, p)) == n.id)
                    .then_some(p)
            })
    }
}
