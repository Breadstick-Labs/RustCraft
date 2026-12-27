//! The surface solver owns every ordinary boat. During a lift, sample
//! only loaded terrain and sweep the occupied seats with the hull.
use super::*;

impl Fleet {
    /// Request one tick of lift. Never override a live player ticket,
    /// including a passenger or a pilot who has released the controls.
    pub fn suspend(
        &mut self,
        id: u64,
        holder: Point,
        in_reach: impl FnOnce(Point) -> bool,
        mob: impl Fn(u64) -> bool,
    ) {
        if let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind.boat())
            && in_reach(v.view.at)
            && v.rider.is_none_or(&mob)
            && v.passenger.is_none_or(|(ticket, _)| mob(ticket))
        {
            v.sling = Some(holder);
        }
    }
}

// Preserve six blocks of slack below the carrier. Limit each step so
// that the load can follow flight without teleporting on a tight turn.
const SLACK: f32 = 6.;
const STEP: f32 = 0.25;

impl Vehicle {
    pub(in crate::vehicles) fn carry(
        &mut self,
        w: &World,
        boats: &mut [(u64, Point)],
        holder: Option<Point>,
    ) -> bool {
        let [x, y, z] = self.view.at;
        let target = holder.map(|p| p[1] - SLACK);
        if !self.aloft && target.is_none_or(|height| height <= y) {
            // Ice landings and launches snap to whole blocks. The track
            // may have melted or been mined since the last tick or save.
            // Keep rowing on intact ice and on the water, but resume the
            // swept fall if an ice platform has disappeared.
            let [cx, cy, cz] = cell(self.view.at);
            if y.fract() != 0.
                || w.loaded_block([cx, cy, cz]).is_some_and(Block::is_water)
                || w.loaded_block([cx, cy.saturating_sub(1), cz])
                    .is_some_and(|b| b.ice_friction().is_some())
            {
                return false;
            }
            self.aloft = true;
        }
        self.oars = None;
        self.turn = 0.;
        self.paddles = crate::vehicles::Paddles::Idle;
        self.speed = 0.;
        self.submerged = 0;
        // Start with a clear vertical step. A blocked lift must not slide
        // a surface boat sideways off the edge of its support.
        if self.aloft
            && let Some([u, _, v]) = holder
        {
            let step = glam::Vec2::new(u - x, v - z).clamp_length_max(STEP);
            let to = [x + step.x, y, z + step.y];
            if step != glam::Vec2::ZERO && self.clear(w, boats, to) == Some(true) {
                self.view.at = to;
            }
        }
        let [x, _, z] = self.view.at;
        let dy = target.map_or(-0.4, |h| (h - y).clamp(-STEP, STEP));
        if dy != 0. {
            let mut to = [x, y + dy, z];
            let mut water = false;
            if dy < 0. && w.loaded_block(cell(to)).is_some_and(Block::is_water) {
                let heights =
                    crate::water::corners(cell(to), |p| w.loaded_block(p).unwrap_or(Block::Stone));
                let surface = to[1].floor()
                    + (crate::water::height(heights, x - x.floor(), z - z.floor()) - 0.04)
                        .max(0.01);
                if surface >= to[1] {
                    to[1] = surface.min(y);
                    water = true;
                }
            }
            match self.clear(w, boats, to) {
                Some(true) => {
                    self.view.at = to;
                    self.aloft = !water;
                }
                Some(false) if dy < 0. => {
                    // Settle on a slab or ledge rather than hovering one
                    // descent step above it. Snap exact cells on ice.
                    let (mut low, mut high) = (to[1], y);
                    // Skip the contact search when already at rest, including
                    // a temporary block in the hull or below a passenger.
                    if self.clear(w, boats, [x, y - 0.0001, z]) == Some(true) {
                        for _ in 0..14 {
                            let mid = (low + high) * 0.5;
                            if self.clear(w, boats, [x, mid, z]) == Some(true) {
                                high = mid;
                            } else {
                                low = mid;
                            }
                        }
                    }
                    if low.ceil() <= high && self.clear(w, boats, [x, low.ceil(), z]) == Some(true)
                    {
                        high = low.ceil();
                        // Only an unobstructed landing on a sailing surface
                        // ends gravity. A dry support can disappear after save.
                        let [cx, cy, cz] = cell([x, high, z]);
                        self.aloft = !w
                            .loaded_block([cx, cy.saturating_sub(1), cz])
                            .is_some_and(|b| b.ice_friction().is_some());
                    }
                    self.view.at[1] = high;
                }
                // Missing terrain pauses the descent, including after a save.
                _ => {}
            }
        }
        if let Some((_, p)) = boats.iter_mut().find(|(id, _)| *id == self.view.id) {
            *p = self.view.at;
        }
        true
    }

    fn clear(&self, w: &World, boats: &[(u64, Point)], to: Point) -> Option<bool> {
        let at = self.view.at;
        if boats
            .iter()
            .any(|&(id, p)| id != self.view.id && close(to, p) && d2(to, p) <= d2(at, p))
            || !sweep(w, at, to, HALF_WIDTH, SEAT)?
        {
            return Some(false);
        }
        let next = VehicleView {
            at: to,
            ..self.view
        };
        for i in 0..usize::from(self.rider.is_some()) + usize::from(self.passenger.is_some()) {
            // Envelope of the largest permitted boat passengers.
            if !sweep(w, self.view.seat(i)?, next.seat(i)?, 0.45, 2.)? {
                return Some(false);
            }
        }
        Some(true)
    }
}

fn sweep(w: &World, from: Point, to: Point, radius: f32, height: f32) -> Option<bool> {
    let a = Vec3::from(from);
    let b = Vec3::from(to);
    let low = a.min(b) - Vec3::new(radius, 0., radius);
    let high = a.max(b) + Vec3::new(radius, height, radius);
    let first = low.floor().as_ivec3();
    let last = high.ceil().as_ivec3();
    for x in first.x..last.x {
        for z in first.z..last.z {
            for y in first.y.saturating_sub(1)..last.y {
                let cell = [x, y, z];
                let block = w.loaded_block(cell)?;
                if block == Block::Air || (y < first.y && !block.tall_barrier()) {
                    continue;
                }
                if matches!(
                    block,
                    Block::Fire
                        | Block::SoulFire
                        | Block::Lava
                        | Block::FlowingLava
                        | Block::NetherPortal
                        | Block::EndPortal
                ) {
                    return Some(false);
                }
                let base = IVec3::from(cell).as_vec3();
                let shape = crate::shape::resolve(block, cell, true, |p| {
                    w.loaded_block(p).unwrap_or(Block::Stone)
                });
                if shape
                    .parts()
                    .iter()
                    .any(|s| s.overlaps(low - base, high - base))
                {
                    return Some(false);
                }
            }
        }
    }
    Some(true)
}
