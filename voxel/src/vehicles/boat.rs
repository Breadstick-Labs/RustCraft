//! Follow a waterline or an ice track. Check the deck and rider
//! together so a safe launch cannot later slip under a low bridge.
use super::*;
mod sling;
use crate::player::{block_shape, standing_on};
use glam::{IVec3, Vec3};

const HALF_WIDTH: f32 = 0.43;
const SEAT: f32 = 0.45;

/// Ordinary ice can extend a run, but only a permanent ice track
/// or open water accepts a fresh launch.
pub fn boat_surface(b: Block) -> bool {
    b.is_water() || matches!(b, Block::PackedIce | Block::BlueIce)
}

pub fn boat_position(w: &mut World, [x, y, z]: Cell) -> Point {
    let p = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    if w.get(x, y, z).ice_friction().is_some() {
        [p[0], p[1] + 1., p[2]]
    } else {
        waterline(w, p)
    }
}

fn waterline(w: &mut World, p: Point) -> Point {
    [p[0], (w.water_surface(p) - 0.04).max(p[1] + 0.01), p[2]]
}

fn seat([x, y, z]: Point) -> Point {
    [x, y + SEAT, z]
}

pub(super) fn close(a: Point, b: Point) -> bool {
    (a[1] - b[1]).abs() < 1. && (a[0] - b[0]).hypot(a[2] - b[2]) < 2. * HALF_WIDTH
}

/// Check every touched column before uprooting anything. A pad behind
/// a wall or a blocked bridge must remain in place.
pub(super) fn room(w: &mut World, at: Point, moving: bool) -> Option<Vec<Cell>> {
    let [cx, cy, cz] = cell(at);
    let on_track = at[1] == cy as f32 && w.get(cx, cy - 1, cz).ice_friction().is_some();
    if (!on_track && !w.get(cx, cy, cz).is_water()) || w.get(cx, cy + 1, cz).is_water() {
        return None;
    }
    let low = Vec3::from(at) - Vec3::new(HALF_WIDTH, 0., HALF_WIDTH);
    let high = Vec3::from(at) + Vec3::new(HALF_WIDTH, SEAT + 1.8, HALF_WIDTH);
    let mut pads = vec![];
    for x in low.x.floor() as i32..=high.x.floor() as i32 {
        for z in low.z.floor() as i32..=high.z.floor() as i32 {
            for y in cy - 1..=high.y.floor() as i32 {
                let block = w.get(x, y, z);
                if y < cy && !block.tall_barrier() {
                    continue;
                }
                match block {
                    Block::Air | Block::SnowLayer => continue,
                    Block::Fire
                    | Block::SoulFire
                    | Block::Lava
                    | Block::FlowingLava
                    | Block::NetherPortal
                    | Block::EndPortal => return None,
                    Block::LilyPad if moving && y == cy + 1 && w.get(x, cy, z).is_water() => {
                        pads.push([x, y, z]);
                        continue;
                    }
                    // A hull straddling a full channel and an ice track sits
                    // just below the ice lip until its center crosses.
                    _ if y == cy && at[1] >= cy as f32 + 0.75 && block.ice_friction().is_some() => {
                        continue;
                    }
                    _ if block.is_water() && y <= cy + 1 => continue,
                    _ if block.is_water() => return None,
                    _ => {}
                }
                let p = IVec3::new(x, y, z);
                if block_shape(w, p, block, true)
                    .parts()
                    .iter()
                    .any(|s| s.overlaps(low - p.as_vec3(), high - p.as_vec3()))
                {
                    return None;
                }
            }
        }
    }
    Some(pads)
}

impl Fleet {
    /// Aim an unoccupied boat toward its lead. The ordinary sail step
    /// still accounts for the current, collisions and the water surface.
    pub fn tow(&mut self, id: u64, to: Point) {
        let Some(boat) = self
            .crafts
            .iter_mut()
            .find(|b| b.view.id == id && b.view.kind.boat() && !b.aloft && b.rider.is_none())
        else {
            return;
        };
        let [x, _, z] = boat.view.at;
        let (dx, dz) = (to[0] - x, to[2] - z);
        let distance = dx.hypot(dz);
        if distance > 2.5 {
            boat.dir = [dx / distance, dz / distance];
            boat.view.yaw = dx.atan2(dz);
            boat.speed = ((distance - 2.5) * 0.10).min(0.3);
        } else {
            boat.speed *= 0.75;
        }
    }

    pub fn boat_over(&self, [x, y, z]: Cell) -> bool {
        self.views().any(|v| {
            v.kind.boat()
                && v.at[1].floor() as i32 == y
                && (v.at[0] - (x as f32 + 0.5)).abs() < 0.5 + HALF_WIDTH
                && (v.at[2] - (z as f32 + 0.5)).abs() < 0.5 + HALF_WIDTH
        })
    }

    /// Terrain may have changed since launch. Do not issue a ticket if
    /// this passenger would already be inside a solid block.
    pub fn board_boat(&mut self, w: &mut World, id: u64, time: u64) -> Option<(u64, Point)> {
        let v = self
            .crafts
            .iter()
            .find(|v| v.view.id == id && v.view.kind.boat())?;
        if v.aloft {
            return None;
        }
        let boat = v.view;
        room(w, boat.at, false)?;
        if !boat.seats_clear(w, 1 + usize::from(v.rider.is_some())) {
            return None;
        }
        let ticket = self.board(id, time)?;
        let v = self.crafts.iter_mut().find(|v| v.view.id == id)?;
        if v.mob_driver && v.passenger.is_some() {
            v.passenger = Some((v.rider.replace(ticket)?, time));
            v.mob_driver = false;
            v.last_ridden = time;
        }
        let index = v.index(ticket)?;
        Some((ticket, boat.seat(index)?))
    }

    /// Prefer a nearby bank in the direction of view. In open water,
    /// leave the passenger at deck height without a jump into the ceiling.
    pub fn boat_exit(&self, w: &mut World, ticket: u64, look: Point) -> Option<Point> {
        let boat = self
            .crafts
            .iter()
            .find(|v| v.index(ticket).is_some() && v.view.kind.boat())?;
        let at = boat.view.at;
        let [x, y, z] = cell(at);
        let mut sides = CARDINAL;
        let facing = |[dx, dz]: [i32; 2]| dx as f32 * look[0] + dz as f32 * look[2];
        sides.sort_by(|a, b| facing(*b).total_cmp(&facing(*a)));
        for [dx, dz] in sides {
            for floor in [y, y + 1, y - 1] {
                if let Some(feet) = standing_on(w, [x + dx, floor, z + dz])
                    && (feet[1] - at[1]).abs() <= 1.0
                {
                    return Some(feet);
                }
            }
        }
        // Open water has no standing surface. Recheck the deck before
        // placing a standing player there, as a roof may have been built
        // after boarding. A blocked exit keeps the ticket for a retry.
        room(w, at, false)?;
        Some(seat(at))
    }
}

impl Vehicle {
    pub(super) fn sail(
        &mut self,
        w: &mut World,
        boats: &mut [(u64, Point)],
        rowing: bool,
        mut uproot: impl FnMut(&mut World, Cell),
    ) {
        let [x, y, z] = cell(self.view.at);
        let ice = (self.view.at[1] == y as f32)
            .then(|| w.get(x, y - 1, z).ice_friction())
            .flatten();
        let drag = ice.unwrap_or(0.9);
        let old_yaw = self.view.yaw;
        let [side, forward] = self.oars.take().unwrap_or_else(|| {
            if rowing {
                self.view.yaw = self.dir[0].atan2(self.dir[1]);
            }
            [0., if rowing { 1. } else { 0. }]
        });
        self.turn = self.turn * drag - side.to_radians();
        // A boat can turn even when no translation is possible. Sweep the
        // passenger arc in small increments, including on low-drag ice.
        let yaw = (self.view.yaw + self.turn).rem_euclid(std::f32::consts::TAU);
        let delta = yaw - old_yaw;
        let angle = delta.sin().atan2(delta.cos());
        let steps = (angle.abs() / 0.15).ceil() as usize;
        if self.rider.is_none()
            || (1..=steps).all(|i| {
                let mut pose = self.view;
                pose.yaw = old_yaw + angle * i as f32 / steps as f32;
                pose.seats_clear(w, 1 + usize::from(self.passenger.is_some()))
            })
        {
            self.view.yaw = yaw;
        } else {
            self.view.yaw = old_yaw;
            self.turn = 0.;
        }
        use crate::vehicles::Paddles;
        self.paddles = match forward > 0. {
            true => Paddles::Forward,
            _ if side > 0. => Paddles::Left,
            _ if side < 0. => Paddles::Right,
            _ if forward < 0. => Paddles::Reverse,
            _ => Paddles::Idle,
        };
        let thrust = if forward > 0. {
            forward * 0.04
        } else if forward < 0. {
            forward * 0.005
        } else {
            side.abs() * 0.005
        };
        let (sin, cos) = self.view.yaw.sin_cos();
        let vx = self.dir[0] * self.speed + sin * thrust;
        let vz = self.dir[1] * self.speed + cos * thrust;
        self.speed = vx.hypot(vz);
        if self.speed > 0.00001 {
            self.dir = [vx / self.speed, vz / self.speed];
        } else {
            self.speed = 0.;
        }
        if let Some(friction) = ice {
            // At 20 Hz a 0.04 impulse balances drag at 40 or 72.73 m/s.
            // Sweep in increments shorter than a hull radius, checking even
            // a one-cell gap, another boat or a low ceiling along the run.
            let speed = self.speed.min(0.04 / (1. - friction));
            let steps = (speed / 0.34).ceil() as usize;
            for _ in 0..steps {
                let at = self.view.at;
                let next = [
                    at[0] + self.dir[0] * speed / steps as f32,
                    at[1],
                    at[2] + self.dir[1] * speed / steps as f32,
                ];
                let [nx, ny, nz] = cell(next);
                let floor = w.get(nx, ny - 1, nz);
                if floor.ice_friction().is_none() && !floor.is_water() {
                    self.speed = 0.;
                    return;
                }
                let dest = if floor.is_water() {
                    waterline(w, [next[0], next[1] - 1., next[2]])
                } else {
                    next
                };
                if !self.move_boat(w, boats, dest, &mut uproot) {
                    // A fast ice step can leave enough of a gap to accelerate
                    // into the same wall again next tick. Approach contact
                    // within a few millimetres, staying on the original ice.
                    if !floor.is_water() && speed > 0.04 {
                        let mut limit = dest;
                        for _ in 0..7 {
                            let near = self.view.at;
                            let mid = [
                                (near[0] + limit[0]) * 0.5,
                                near[1],
                                (near[2] + limit[2]) * 0.5,
                            ];
                            if !self.move_boat(w, boats, mid, &mut uproot) {
                                limit = mid;
                            }
                        }
                    }
                    return;
                }
                if floor.is_water() {
                    self.speed = speed.min(0.4) * 0.9;
                    return;
                }
            }
            self.speed = speed * friction;
            return;
        }
        self.speed = self.speed.min(0.4);
        let at = self.view.at;
        let flow = w.water_current(at, 0.).unwrap_or_default();
        let next = [
            at[0] + self.dir[0] * self.speed + flow[0] * 0.07,
            at[1],
            at[2] + self.dir[1] * self.speed + flow[2] * 0.07,
        ];
        let [x, y, z] = cell(next);
        if at[1] >= y as f32 + 0.75 && w.get(x, y, z).ice_friction().is_some() {
            self.move_boat(w, boats, [next[0], y as f32 + 1., next[2]], &mut uproot);
            return;
        }
        // A hull can row against a current or drop over a lip. Only a
        // continuous column under the same hull can lift it to a new layer.
        let Some(mut level) = (y - 1..=y).rev().find(|&h| w.get(x, h, z).is_water()) else {
            self.speed = 0.;
            return;
        };
        // A saved boat from a deeper launch can start several cells
        // underwater. Follow its continuous column, never jump a barrier.
        if x == at[0].floor() as i32 && z == at[2].floor() as i32 {
            while level + 1 < w.max_y() && w.get(x, level + 1, z).is_water() {
                level += 1;
            }
        }
        let dest = waterline(w, [next[0], level as f32, next[2]]);
        if dest == at || self.move_boat(w, boats, dest, &mut uproot) {
            self.speed *= drag;
        }
    }

    fn move_boat(
        &mut self,
        w: &mut World,
        boats: &mut [(u64, Point)],
        dest: Point,
        uproot: &mut impl FnMut(&mut World, Cell),
    ) -> bool {
        let at = self.view.at;
        if boats
            .iter()
            .any(|&(id, p)| id != self.view.id && close(dest, p) && d2(dest, p) <= d2(at, p))
        {
            self.speed = 0.;
            return false;
        }
        let Some(pads) = room(w, dest, dest[0] != at[0] || dest[2] != at[2]) else {
            self.speed = 0.;
            return false;
        };
        let pose = VehicleView {
            at: dest,
            ..self.view
        };
        if self.rider.is_some() && !pose.seats_clear(w, 1 + usize::from(self.passenger.is_some())) {
            self.speed = 0.;
            return false;
        }
        for p in pads {
            uproot(w, p);
        }
        self.view.at = dest;
        if let Some((_, p)) = boats.iter_mut().find(|(id, _)| *id == self.view.id) {
            *p = dest;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_tracks_connect_to_open_water() {
        let mut w = World::new(71);
        let mut fleet = Fleet::default();
        let mut machines = Machines::default();
        let forward = [1., 0., 0.];
        for x in 0..=15 {
            for z in -1..=1 {
                w.set(
                    x,
                    115,
                    z,
                    match x {
                        4 => Block::PackedIce,
                        5 => Block::Ice,
                        6 => Block::BlueIce,
                        _ => Block::Water,
                    },
                );
            }
        }
        let id = fleet
            .launch(&mut w, VehicleKind::Boat, [1, 115, 0], forward)
            .unwrap();
        let (ticket, _) = fleet.board_boat(&mut w, id, 0).unwrap();
        for i in 0..30 {
            let start = fleet.crafts[0].view.at;
            fleet.steer(ticket, forward, true, i).unwrap();
            fleet.tick(&mut w, &mut machines, &[start], i);
            let [x, y, _] = fleet.crafts[0].view.at;
            assert_eq!(y == 116., (4. ..7.).contains(&x));
        }
        assert!(fleet.crafts[0].view.at[0] > 8.);
    }

    #[test]
    fn frost_tracks_reach_cruising_speed_and_cannot_skip_a_low_bridge() {
        let mut w = World::new(71);
        let forward = [1., 0., 0.];
        let mut machines = Machines::default();
        for (floor, speed) in [(Block::PackedIce, 2.), (Block::BlueIce, 40. / 11.)] {
            let mut fleet = Fleet::default();
            for x in 0..=15 {
                w.set(x, 115, 0, floor);
            }
            w.set(7, 117, 0, Block::Air);
            let id = fleet
                .launch(&mut w, VehicleKind::Boat, [1, 115, 0], forward)
                .unwrap();
            let (ticket, _) = fleet.board_boat(&mut w, id, 0).unwrap();
            for i in 0..700 {
                let start = fleet.crafts[0].view.at;
                fleet.steer(ticket, forward, true, i).unwrap();
                fleet.tick(&mut w, &mut machines, &[start], i);
                let boat = &mut fleet.crafts[0];
                if i == 699 {
                    assert!((boat.view.at[0] - start[0] - speed).abs() < 0.005);
                }
                boat.view.at[0] = 1.5;
            }
            w.set(7, 117, 0, Block::Stone);
            for i in 700..710 {
                let start = fleet.crafts[0].view.at;
                fleet.steer(ticket, forward, true, i).unwrap();
                fleet.tick(&mut w, &mut machines, &[start], i);
            }
            assert!((6.0..6.58).contains(&fleet.crafts[0].view.at[0]));
            assert_eq!(fleet.crafts[0].speed, 0.);
            assert_eq!(
                fleet.launch(&mut w, VehicleKind::Boat, [7, 115, 0], forward),
                None
            );
        }
    }
}

#[cfg(test)]
mod seating {
    use super::*;

    #[test]
    fn controlling_oars_turn_independently_and_coast_then_reverse() {
        let mut w = World::new(61);
        for x in -5..=5 {
            for z in -20..=20 {
                w.set(x, 115, z, Block::Water);
            }
        }
        let mut fleet = Fleet::default();
        let id = fleet
            .launch(
                &mut w,
                VehicleKind::WoodBoat(641),
                [0, 115, 0],
                [0., 0., -1.],
            )
            .unwrap();
        let (a, front) = fleet.board_boat(&mut w, id, 0).unwrap();
        let (b, _) = fleet.board_boat(&mut w, id, 0).unwrap();
        let mut machines = Machines::default();
        for t in 0..55 {
            let axes = match t {
                0..=19 => [0., 1.],
                20..=22 => [1., 0.],
                23..=32 => [0., 0.],
                _ => [0., -1.],
            };
            fleet.control_boat(a, axes, t);
            fleet.control_boat(a, [0.; 2], t); // release before the next physics tick
            fleet.control_boat(b, [-1., 1.], t);
            fleet.steer(a, [1., 0., 0.], true, t).unwrap();
            fleet.steer(b, [1., 0., 0.], true, t).unwrap();
            let before = fleet.crafts[0].view;
            fleet.tick(&mut w, &mut machines, &[front], t);
            let hull = fleet.crafts[0].view;
            assert!(!fleet.rowing(b));
            assert_eq!(fleet.rowing(a), !(23..=32).contains(&t));
            match t {
                0 => assert!((before.at[2] - hull.at[2] - 0.04).abs() < 0.0001),
                19 => {
                    assert!((hull.at[0] - 0.5).abs() < 0.001);
                    assert!((before.at[2] - hull.at[2] - 0.35137).abs() < 0.0001);
                }
                20 => {
                    assert!(hull.yaw < before.yaw);
                    let ride = fleet.occupied_views().next().unwrap().1;
                    assert_eq!(ride.seats.count(), 2);
                    assert_eq!(ride.paddles(), crate::vehicles::Paddles::Left);
                }
                25 => assert!(hull.at[2] < before.at[2]),
                54 => assert!(hull.at[2] > before.at[2]),
                _ => {}
            }
        }
    }

    #[test]
    fn continuous_submersion_ejects_both_seats_only_after_three_seconds() {
        let mut w = World::new(61);
        w.set(0, 115, 0, Block::Water);
        let mut fleet = Fleet::default();
        let id = fleet
            .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., -1.])
            .unwrap();
        let (a, front) = fleet.board_boat(&mut w, id, 0).unwrap();
        let (b, _) = fleet.board_boat(&mut w, id, 0).unwrap();
        w.set(0, 116, 0, Block::Water);
        w.set(0, 117, 0, Block::Stone);
        for t in 1..=60 {
            fleet.steer(a, [0.; 3], false, t).unwrap();
            fleet.steer(b, [0.; 3], false, t).unwrap();
            fleet.tick(&mut w, &mut Machines::default(), &[front], t);
            assert_eq!(fleet.rider_kind(a).is_some(), t < 60);
            assert_eq!(fleet.rider_kind(b).is_some(), t < 60);
        }
    }

    #[test]
    fn every_hull_boards_moves_coasts_and_checks_headroom_on_exit() {
        let mut world = World::new(61);
        for x in -2..=2 {
            for z in -18..=2 {
                world.set(x, 115, z, Block::Water);
            }
        }
        for item in (621..=641).chain([333]) {
            let kind = VehicleKind::from_item(item).unwrap();
            let mut fleet = Fleet::default();
            let mut machines = Machines::default();
            let look = [0., 0., -1.];
            let id = fleet.launch(&mut world, kind, [0, 115, 0], look).unwrap();
            let (driver, start) = fleet.board_boat(&mut world, id, 0).unwrap();
            let passenger = fleet.board_boat(&mut world, id, 0).map(|p| p.0);
            assert_eq!(passenger.is_some(), kind.seat_count() == 2);
            assert!(fleet.board_boat(&mut world, id, 0).is_none());
            for t in 1..=26 {
                fleet.control_boat(driver, [0., if t <= 20 { 1. } else { 0. }], t);
                if let Some(rear) = passenger {
                    fleet.steer(rear, look, false, t).unwrap();
                }
                fleet.tick(&mut world, &mut machines, &[start], t);
                let hull = fleet.views().next().unwrap();
                let seat = fleet.steer(driver, look, false, t).unwrap();
                assert_eq!(Some(seat), hull.seat(0));
                if let Some(rear) = passenger {
                    assert_eq!(fleet.steer(rear, look, false, t), hull.seat(1));
                }
            }
            let hull = fleet.views().next().unwrap();
            assert!(hull.at[2] < -5., "stack {item}");
            let [x, y, z] = cell(hull.at);
            world.set(x, y + 2, z, Block::Stone);
            assert_eq!(fleet.rider_exit(&mut world, driver, look), None);
            world.set(x, y + 2, z, Block::Air);
            assert!(fleet.rider_exit(&mut world, driver, look).is_some());
            world.set(x + 1, y, z, Block::Stone);
            assert_eq!(
                fleet.rider_exit(&mut world, driver, look),
                Some([1.5, (y + 1) as f32, z as f32 + 0.5])
            );
            world.set(x + 1, y, z, Block::Water);
            fleet.dismount(driver);
            if let Some(rear) = passenger {
                assert_eq!(fleet.steer(rear, look, false, 27), hull.seat(0));
            }
        }
    }

    #[test]
    fn each_vehicle_allows_only_its_own_seats() {
        for item in (621..=641).chain([333, 328, 342, 343, 408]) {
            let kind = VehicleKind::from_item(item).unwrap();
            let count = match item {
                333 | 632..=641 => 2,
                328 | 621..=631 => 1,
                _ => 0,
            };
            assert_eq!(kind.seat_count(), count);
            let view = VehicleView {
                id: 1,
                kind,
                at: [1., 2., 3.],
                yaw: std::f32::consts::FRAC_PI_2,
            };
            for i in 0..=2 {
                assert_eq!(view.seat(i).is_some(), i < count);
            }
            if count == 2 {
                assert!(view.seat(0).unwrap()[0] > 1. && view.seat(1).unwrap()[0] < 1.);
            }
        }
    }

    #[test]
    fn rear_clearance_applies_to_boarding_translation_and_turns() {
        let mut w = World::new(61);
        for z in -1..=1 {
            w.set(0, 115, z, Block::Water);
        }
        let mut fleet = Fleet::default();
        let id = fleet
            .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., 1.])
            .unwrap();
        let (front, feet) = fleet.board_boat(&mut w, id, 0).unwrap();
        // The wall is outside the hull but inside a rear passenger's body.
        w.set(0, 116, -1, Block::Stone);
        assert!(fleet.board_boat(&mut w, id, 0).is_none());
        assert_eq!(fleet.rider_position(front), Some(feet));
        w.set(0, 116, -1, Block::Air);
        let (rear, _) = fleet.board_boat(&mut w, id, 0).unwrap();
        let v = &mut fleet.crafts[0];
        let at = v.view.at;
        let mut boats = [(id, at)];
        w.set(0, 116, -2, Block::Stone);
        let dest = [at[0], at[1], at[2] - 1.];
        assert!(!v.move_boat(&mut w, &mut boats, dest, &mut |_, _| {}));
        assert_eq!(v.view.at, at);
        w.set(-1, 116, 0, Block::Stone);
        v.turn = std::f32::consts::FRAC_PI_2 / 0.9;
        v.sail(&mut w, &mut boats, false, |_, _| {});
        assert_eq!(v.view.yaw, 0.);
        assert_eq!(v.turn, 0.);
        fleet.dismount(rear);
        assert!(fleet.crafts[0].move_boat(&mut w, &mut boats, dest, &mut |_, _| {}));
    }

    #[test]
    fn rear_ticket_cannot_steer_or_release_the_driver_and_promotes_on_expiry() {
        let mut w = World::new(61);
        for x in -2..=2 {
            for z in -2..=2 {
                w.set(x, 115, z, Block::Water);
            }
        }
        let mut fleet = Fleet::default();
        let id = fleet
            .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., 1.])
            .unwrap();
        let (a, front) = fleet.board_boat(&mut w, id, 0).unwrap();
        let (b, rear) = fleet.board_boat(&mut w, id, 0).unwrap();
        assert_ne!(front, rear);
        assert!(fleet.board(id, 0).is_none());
        assert!(
            fleet
                .target_except([0.5, 116., -1.], [0., 0., 1.], 4., Some(b))
                .is_none()
        );
        fleet.steer(a, [1., 0., 0.], true, 0).unwrap();
        fleet.steer(b, [-1., 0., 0.], true, 1).unwrap();
        assert_eq!(fleet.crafts[0].push, [1., 0.]);
        fleet.dismount(b);
        assert_eq!(fleet.crafts[0].rider, Some(a));
        let c = fleet.board(id, 2).unwrap();
        assert!(fleet.steer(b, [1., 0., 0.], true, 3).is_none());
        fleet.tick(&mut w, &mut Machines::default(), &[front], 6);
        assert_eq!(fleet.crafts[0].rider, Some(c));
        assert!(fleet.rider_kind(a).is_none());
        assert_eq!(fleet.occupied_views().next().unwrap().1.seats.count(), 1);
    }
}
