//! Bodies are anchored at their bottom center. Only a positive overlap
//! with the sensitive area counts, including across a column boundary.
use super::*;
use crate::player::{HALF, HEIGHT as PLAYER_HEIGHT, PICKUP_RADIUS};
use crate::vehicles::RailPath;

const RAIL_TOP: f32 = 0.8;
const PLATE_TOP: f32 = 0.25;

#[derive(Clone, Copy)]
pub enum PressureBody {
    Player,
    Creature { radius: f32, height: f32 },
    Loose,
    Pickup,
    Cart,
    Boat,
}

impl PressureBody {
    pub(super) fn dimensions(self) -> (f32, f32) {
        match self {
            Self::Player => (HALF, PLAYER_HEIGHT),
            Self::Creature { radius, height } => (radius, height),
            Self::Loose | Self::Pickup => (PICKUP_RADIUS, 2. * PICKUP_RADIUS),
            Self::Cart => (0.49, 0.4),
            Self::Boat => (0.43, 0.45),
        }
    }

    /// Test two bodies at their feet. Adjacent faces may touch.
    pub fn overlaps(self, feet: [f32; 3], other: Self, at: [f32; 3]) -> bool {
        let (radius, height) = self.dimensions();
        let (other_radius, other_height) = other.dimensions();
        let clearance = radius + other_radius;
        (feet[0] - at[0]).abs() < clearance
            && (feet[2] - at[2]).abs() < clearance
            && feet[1] < at[1] + other_height
            && at[1] < feet[1] + height
    }

    /// Positive overlap with an isolated block, including inset cactus sides.
    pub fn intersects(self, feet: [f32; 3], cell: [i32; 3], block: Block) -> bool {
        let shape = if block.launch_id() == 203 {
            crate::shape::resolve(block, cell, true, |_| Block::Air)
        } else {
            crate::shape::at(block, [Block::Air; 4], true)
        };
        self.intersects_shape(feet, cell, &shape)
    }

    /// Use the resolved corners when a proposed edit depends on neighbors.
    pub fn intersects_shape(
        self,
        feet: [f32; 3],
        cell: [i32; 3],
        shape: &crate::shape::Shape,
    ) -> bool {
        use glam::Vec3;
        let (radius, height) = self.dimensions();
        let base = Vec3::from_array(cell.map(|n| n as f32));
        let feet = Vec3::from_array(feet);
        let low = feet - Vec3::new(radius, 0., radius) + Vec3::splat(0.0001) - base;
        let high = feet + Vec3::new(radius, height, radius) - Vec3::splat(0.0001) - base;
        shape.parts().iter().any(|part| part.overlaps(low, high))
    }

    // A dropped stack clipped into solid terrain cannot trip a wire. Only
    // inspect the pickup's footprint after a potential wire hit, and include
    // the taller collision bounds of posts in the cell below.
    fn clipped_pickup(self, w: &World, [x, y, z]: [f32; 3]) -> bool {
        use crate::vehicles::occupied_cells;
        if !matches!(self, Self::Pickup) {
            return false;
        }
        let (r, h) = self.dimensions();
        let read = |p| {
            w.loaded_block(p)
                .or_else(|| w.edited_block(p))
                .unwrap_or(Block::Air)
        };
        for ix in occupied_cells(x, -r..r) {
            for iz in occupied_cells(z, -r..r) {
                for iy in occupied_cells(y, -1.0..h) {
                    let p = [ix, iy, iz];
                    let block = read(p);
                    if block.is_solid() {
                        let shape = crate::shape::resolve(block, p, true, read);
                        if self.intersects_shape([x, y, z], p, &shape) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn sensor(self, block: Block) -> Option<(f32, f32)> {
        // Inset from each side and height above the base. The plate
        // keeps its footprint when depressed. Rails sense the chassis
        // over the central strip and allow for height changes on slopes.
        match tag(block) {
            28 if matches!(self, Self::Cart) => Some((0.2, RAIL_TOP)),
            70 if !matches!(self, Self::Player | Self::Creature { .. }) => None,
            70 | 72 => Some((1. / 16., PLATE_TOP)),
            248 => Some((0., 0.5)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct DetectorRise([i8; 2]);

impl DetectorRise {
    fn high(self, p: Cell) -> Option<Cell> {
        let [dx, dz] = self.0.map(i32::from);
        (dx.abs() + dz.abs() == 1).then(|| offset(p, [dx, 1, dz], 1))
    }
}

struct Contact {
    rise: Option<[i32; 2]>,
}

impl Machines {
    fn detector_path(&self, w: &World, p: Cell, block: Block) -> Option<RailPath> {
        if tag(block) != 28 {
            return None;
        }
        let high = self
            .nodes
            .get(&p)
            .filter(|n| n.id == 28 && n.manual)
            .and_then(|n| n.detector_rise?.high(p));
        Some(RailPath::at(p, block, |q| {
            if let Some(material) = w.loaded_block(q).or_else(|| w.edited_block(q)) {
                return material;
            }
            // A confirmed ramp had two supporting faces and an upper rail.
            // The generated mine rail and natural floors have no saved edits.
            // Supply their track properties only while those cells are unknown.
            if let Some(high) = high {
                if q == high {
                    return Block::Rail;
                }
                let above = offset(q, [0, 1, 0], 1);
                if above == p || above == high {
                    return Block::Stone;
                }
            }
            Block::Air
        }))
    }

    // The comparator samples live overlap, even between pressure deadlines.
    // Use the same cart bounds and remembered ramp as the digital contact.
    pub(crate) fn detects_cart(&self, w: &World, p: Cell, block: Block, feet: [f32; 3]) -> bool {
        tag(block) == 28
            && self
                .sensor_contact(w, p, block, PressureBody::Cart, feet)
                .is_some()
    }

    fn sensor_contact(
        &self,
        w: &World,
        p @ [ix, iy, iz]: Cell,
        block: Block,
        body: PressureBody,
        [x, y, z]: [f32; 3],
    ) -> Option<Contact> {
        let (inset, top) = body.sensor(block)?;
        let (r, h) = body.dimensions();
        let inside = |v: f32, i: i32| v > i as f32 + inset - r && v < i as f32 + (1. - inset) + r;
        if !inside(x, ix) || !inside(z, iz) {
            return None;
        }
        let base = iy as f32;
        // The line can be newly connected before its pose is published.
        if tag(block) == 248
            && (self.nodes.get(&p).is_some_and(|n| n.setting != 0)
                && (y >= base + 5. / 32. || y + h <= base + 1. / 16.)
                || body.clipped_pickup(w, [x, y, z]))
        {
            return None;
        }
        let path = self.detector_path(w, p, block);
        let surface = base
            + path.map_or(0., |track| {
                track.height((x - ix as f32).clamp(0., 1.), (z - iz as f32).clamp(0., 1.))
            });
        (y > surface - h && y < surface + top).then(|| Contact {
            rise: path.and_then(RailPath::rise),
        })
    }

    /// Register every intersected sensor before advancing the signal clock.
    pub fn press(&mut self, w: &World, [x, y, z]: [f32; 3], body: PressureBody, time: u64) {
        let (r, h) = body.dimensions();
        // Keep the cell scan bounded even for malformed external inputs.
        // The widest bodies are Ghasts, the tallest is a Giant.
        if !(0. < r && r <= 2. && 0. < h && h <= 12.) {
            return;
        }
        // The high end of an inclined detector reaches into the next cell.
        let cart = matches!(body, PressureBody::Cart);
        let top = if cart { RAIL_TOP + 1. } else { 0.5 };
        let first = (y.floor() as i32).saturating_sub(i32::from(cart));
        for iy in first..=(y + h).floor() as i32 {
            let base = iy as f32;
            if y <= base - h || y >= base + top {
                continue;
            }
            for ix in (x - r).floor() as i32..=(x + r).floor() as i32 {
                for iz in (z - r).floor() as i32..=(z + r).floor() as i32 {
                    let p = [ix, iy, iz];
                    // A pressure plate can also be part of a landmark. Never
                    // generate a column for a distant parked cart.
                    let Some(block) = w.loaded_block(p).or_else(|| w.edited_block(p)) else {
                        continue;
                    };
                    if let Some(hit) = self.sensor_contact(w, p, block, body, [x, y, z]) {
                        self.hold_sensor(w, p, block, time, hit.rise);
                    }
                }
            }
        }
    }

    /// Inject a contact whose cell has already been resolved.
    pub fn contact(&mut self, w: &mut World, p: Cell, cart: bool, loose: bool, time: u64) {
        let body = if cart {
            PressureBody::Cart
        } else if loose {
            PressureBody::Loose
        } else {
            PressureBody::Player
        };
        let block = read(w, p);
        if body.sensor(block).is_some() {
            let rise = self.detector_path(w, p, block).and_then(RailPath::rise);
            self.hold_sensor(w, p, block, time, rise);
        }
    }

    fn hold_sensor(&mut self, w: &World, p: Cell, block: Block, time: u64, rise: Option<[i32; 2]>) {
        if matches!(block.launch_id(), 207 | 208) {
            self.weigh(p, block, time);
            return;
        }
        // Natural explosives have never passed through edit(). Register
        // the supporting block lazily, before propagating the first edge.
        if block == Block::StonePlate {
            let support = offset(p, [0, -1, 0], 1);
            if w.loaded_block(support) == Some(Block::Tnt) {
                self.nodes
                    .entry(support)
                    .or_insert_with(|| Node::new(Block::Tnt));
            }
        }
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        let changed = !n.manual;
        n.manual = true;
        n.detector_rise = rise.map(|d| DetectorRise(d.map(|v| v as i8)));
        if n.pending.is_none_or(|(due, _)| due <= time) {
            // Keep the sampling phase. Retire a renewed deadline so a
            // steady contact never reloads an evicted column.
            let due = time.saturating_add(if n.id == 248 { 10 } else { 20 });
            let previous = n.pending.replace((due, 0));
            if let Some((old, _)) = previous {
                self.cancel_deadline(p, old);
            }
            self.due.entry(due).or_default().insert(p);
        }
        if changed {
            self.wake(p);
        }
    }
    /// Contacts arrive before a tick, once per body regardless of stack size.
    /// Recount at the next ten-tick sample. Reaching the previous strength
    /// cancels the provisional wake so a steady load stays off the work queue.
    fn weigh(&mut self, p: Cell, block: Block, time: u64) {
        let n = self.nodes.entry(p).or_insert_with(|| Node::new(block));
        let next = time.saturating_add(10);
        let renewed = n.pending.filter(|(due, _)| *due > time);
        let count = match renewed {
            Some((due, _)) if due != next => return,
            Some((_, count)) => count.saturating_add(1),
            None => 1,
        };
        let previous = n.pending.replace((next, count));
        n.manual = true;
        if block.weigh(count) == n.signal {
            self.dirty.remove(&p);
        } else {
            self.dirty.insert(p);
        }
        if renewed.is_none() {
            if let Some((old, _)) = previous {
                self.cancel_deadline(p, old);
            }
            self.due.entry(next).or_default().insert(p);
        }
    }

    /// Use the resolved impact against the support. The arrow stays owned by
    /// the projectile simulation, so a released shot cannot renew the timer.
    pub fn lodged_arrow(&mut self, w: &World, support: Cell, at: [f32; 3], time: u64) {
        self.press(w, at, PressureBody::Loose, time);
        for dir in NEIGHBORS {
            let p = offset(support, dir, 1);
            let Some(b) = w.edited_block(p) else {
                continue;
            };
            if b.launch_id() != 206 || b.support() != Some(dir.map(|d| -d)) {
                continue;
            }
            let local: [f32; 3] = std::array::from_fn(|i| at[i] - p[i] as f32);
            let hit = crate::shape::at(b, [Block::Air; 4], false)
                .parts()
                .iter()
                .any(|bounds| {
                    bounds.overlaps(
                        local.map(|v| v - 0.001).into(),
                        local.map(|v| v + 0.001).into(),
                    )
                });
            if !hit {
                continue;
            }
            let n = self.nodes.entry(p).or_insert_with(|| Node::new(b));
            if n.pending.is_some_and(|(due, _)| due > time) {
                continue;
            }
            let changed = !n.manual;
            n.manual = true;
            n.attachment = dir.map(|v| -v);
            let next = time.saturating_add(b.button_ticks());
            if let Some((old, _)) = n.pending.replace((next, 0)) {
                self.cancel_deadline(p, old);
            }
            self.due.entry(next).or_default().insert(p);
            if changed {
                self.wake(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicles::{Fleet, VehicleKind};

    #[test]
    fn the_detector_requires_cart_overlap_on_all_six_faces() {
        let mut world = World::new(442);
        let p = [16, 116, -17];
        for axis in 0..3 {
            let (min, max) = match axis {
                1 => (116. - 0.4, 116.8),
                _ => (p[axis] as f32 + 0.2 - 0.49, p[axis] as f32 + 0.8 + 0.49),
            };
            for d in [-1. / 128., 0., 1. / 128.] {
                for face in [min + d, max - d] {
                    let mut machines = Machines::default();
                    let mut at = [16.5, 116.14, -16.5];
                    at[axis] = face;
                    world.set(16, 116, -17, Block::DetectorRail);
                    machines.press(&world, at, PressureBody::Boat, 1);
                    machines.tick(&mut world, 1);
                    assert_eq!(machines.signal(p), 0);
                    machines.press(&world, at, PressureBody::Cart, 2);
                    machines.tick(&mut world, 2);
                    assert_eq!(machines.signal(p) > 0, d > 0., "{at:?}");
                }
            }
        }
    }

    #[test]
    fn a_cart_on_a_bend_can_reach_a_diagonal_wood_plate() {
        for pad in [Block::StonePlate, Block::WoodPlate] {
            let mut world = World::new(442);
            let mut machines = Machines::default();
            let mut fleet = Fleet::default();
            for (x, z) in [(14, 0), (15, 0), (15, 1), (15, 2)] {
                world.set(x, 116, z, Block::Rail);
            }
            world.set(14, 116, 1, pad);
            let id = fleet
                .launch(&mut world, VehicleKind::Cart, [14, 116, 0], [1., 0., 0.])
                .unwrap();
            let ticket = fleet.board(id, 0).unwrap();
            let mut touched = false;
            for tick in 1..=40 {
                fleet.steer(ticket, [1., 0., 1.], true, tick);
                fleet.tick(&mut world, &mut machines, &[[14., 116., 0.]], tick);
                machines.tick(&mut world, tick);
                if !touched && machines.signal([14, 116, 1]) > 0 {
                    let [x, _, z] = fleet.views().next().unwrap().at;
                    assert!(x > 15. && x - 0.49 < 14.9375);
                    assert!(z < 1. && z + 0.49 > 1.0625);
                    touched = true;
                }
            }
            assert_eq!(touched, pad == Block::WoodPlate);
        }
    }
}
