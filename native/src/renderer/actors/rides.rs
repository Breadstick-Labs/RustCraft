//! Vehicle IDs and creature IDs have separate namespaces. Build the seat
//! lookup before either peers or entities, independent of snapshot order.
use crate::machine_art::{Rowing, TrackPose};
use glam::{Quat, Vec3};
use rustcraft_survival::life::{Body, Entity};
use rustcraft_voxel::vehicles::VehicleView;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Rides {
    current: HashMap<u64, Ride>,
    prior: HashMap<u64, Ride>,
    seats: Vec<([f32; 3], u64, usize)>,
    pub pivots: Vec<[f32; 4]>,
    pub heads: Vec<[f32; 4]>,
}

#[derive(Clone, Copy)]
pub(super) struct Ride {
    pub view: VehicleView,
    tick: u64,
    pub slot: usize,
    pub translation: Vec3,
    turn: f32,
    pub stroke: Rowing,
    pub rail: TrackPose,
    pub occupied: bool,
    continuous: bool,
}

impl Ride {
    fn new(view: VehicleView, tick: u64, slot: usize, occupied: bool) -> Self {
        Self {
            view,
            tick,
            slot,
            translation: Vec3::ZERO,
            turn: 0.,
            stroke: Rowing::default(),
            rail: TrackPose::default(),
            occupied,
            continuous: false,
        }
    }

    fn follow(&mut self, prior: Self, blend: f32, flags: u8) {
        let elapsed = self.tick.saturating_sub(prior.tick);
        // A Studio pack wipe can expose the very same frame twice.
        if self.tick == prior.tick
            && self.view.at == prior.view.at
            && self.view.yaw == prior.view.yaw
        {
            if self.occupied {
                self.stroke = prior.stroke;
                if flags & 0x40 != 0 {
                    self.stroke.advance(flags, 0);
                }
            }
            return;
        }
        let delta = Vec3::from(prior.view.at) - Vec3::from(self.view.at);
        // Blue ice reaches 40/11 blocks per tick.
        let limit = if self.view.kind.boat() { 3.7 } else { 0.6 };
        if self.view.kind.item() != prior.view.kind.item()
            || !(1..=3).contains(&elapsed)
            || delta.x.hypot(delta.z) > elapsed as f32 * limit
            || delta.y.abs() > elapsed as f32
        {
            return;
        }
        self.continuous = true;
        let angle = prior.view.yaw - self.view.yaw;
        // Private play has a fixed world clock. An early network packet
        // instead continues from the last visible pose, including its yaw.
        self.translation = delta + prior.translation * (1. - blend);
        let from = angle + prior.turn * (1. - blend);
        self.turn = from.sin().atan2(from.cos());
        if self.occupied && self.view.kind.boat() {
            self.stroke = prior.stroke;
            let blades = if flags & 0x40 != 0 {
                flags
            } else if delta.x.hypot(delta.z) > 0.01 || angle.abs() > 0.001 {
                0x30
            } else {
                0
            };
            self.stroke.advance(blades, elapsed);
        }
    }

    // w=0 is a regular translation, w=1 a walking viewer. Magnitudes
    // starting at two identify a vehicle pivot. Positive hides the local
    // avatar in first person, independently of the rest of the craft.
    pub fn offset(self, viewer: bool) -> [f32; 4] {
        let code = (self.slot + 2) as f32;
        self.translation
            .extend(if viewer { code } else { -code })
            .to_array()
    }

    fn viewer_offset(self, feet: [f32; 3], blend: f32) -> Vec3 {
        let local = Vec3::from(feet) - Vec3::from(self.view.at);
        let remaining = 1. - blend;
        self.translation * remaining + Quat::from_rotation_y(self.turn * remaining) * local - local
    }
}

/// World-space gaze follows the short arc between the two aim angles.
/// Cancel the hull turn for the head and helmet around the neck pivot.
#[derive(Default)]
pub(super) struct Gaze {
    seat: Option<(u64, usize)>,
    yaw: f32,
    previous: f32,
}

impl Gaze {
    pub fn update(&mut self, ride: Ride, seat: usize, aim: f32, blend: f32) -> f32 {
        let prior = self.seat.replace((ride.view.id, seat));
        let delta = self.yaw - (-aim) + self.previous * (1. - blend);
        self.previous = if ride.continuous && prior == self.seat {
            delta.sin().atan2(delta.cos())
        } else {
            0.
        };
        self.yaw = -aim;
        self.previous - ride.turn
    }
}

impl Rides {
    pub fn sample(&mut self, frame: &super::ActorFrame<'_>, limit: usize, blend: f32) {
        self.update(
            &frame.entities[..frame.entities.len().min(limit)],
            frame.tick,
            blend,
        );
        for ride in self.current.values_mut() {
            ride.rail = TrackPose::sample(ride.view, |p| {
                frame
                    .world
                    .loaded_block(p)
                    .unwrap_or(rustcraft_voxel::Block::Air)
            });
        }
    }

    pub fn update(&mut self, entities: &[Entity], tick: u64, blend: f32) {
        std::mem::swap(&mut self.current, &mut self.prior);
        self.current.clear();
        self.seats.clear();
        self.pivots.clear();
        self.heads.clear();
        for e in entities {
            let Body::Vehicle(kind, yaw) = e.body else {
                continue;
            };
            let view = VehicleView {
                kind,
                yaw,
                id: e.id,
                at: e.at,
            };
            let occupancy = e.fleece & 3;
            let mut ride = Ride::new(view, tick, self.pivots.len(), matches!(occupancy, 1 | 2));
            if let Some(previous) = self.prior.get(&e.id) {
                ride.follow(*previous, blend, e.fleece);
            }
            // A scripted cut, reverse seek or direct export can arrive at
            // any tick without first sampling the start of this stroke.
            if e.fleece & 0x80 != 0 {
                ride.stroke = Rowing::default();
                if ride.occupied && kind.boat() {
                    ride.stroke.advance(e.fleece, tick);
                }
            }
            for (index, feet) in crate::machine_art::occupied_seats(view, e.fleece) {
                self.seats.push((feet, e.id, index));
            }
            self.pivots
                .push(Vec3::from(view.at).extend(ride.turn).to_array());
            self.current.insert(e.id, ride);
        }
        // Studio can have a much larger cast than a network snapshot.
        self.seats
            .sort_unstable_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    }

    pub fn vehicle(&self, id: u64) -> Option<Ride> {
        self.current.get(&id).copied()
    }

    pub fn seat(&self, at: [f32; 3]) -> Option<(Ride, usize)> {
        let start = self
            .seats
            .partition_point(|(feet, _, _)| feet[0] < at[0] - 0.001);
        let &(_, id, index) = self.seats[start..]
            .iter()
            .take_while(|(feet, _, _)| feet[0] <= at[0] + 0.001)
            .find(|(feet, _, _)| Vec3::from(*feet).abs_diff_eq(at.into(), 0.001))?;
        Some((self.vehicle(id)?, index))
    }

    pub fn viewer_offset(&self, feet: [f32; 3], blend: f32) -> Vec3 {
        self.seat(feet)
            .map_or(Vec3::ZERO, |(ride, _)| ride.viewer_offset(feet, blend))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::{Creature, Life};
    use rustcraft_voxel::vehicles::VehicleKind as Kind;
    use std::f32::consts::{PI, TAU};

    fn entity(kind: Kind, yaw: f32, x: f32, occupied: u8) -> Entity {
        let mut life = Life::default();
        life.entity([x, 70., 0.], Body::Vehicle(kind, yaw), 1);
        let mut e = life.entities.pop().unwrap();
        e.fleece = occupied;
        e
    }

    #[test]
    fn seats_and_hull_rotate_together_across_the_wrap_and_stop() {
        for kind in [
            Kind::Boat,
            Kind::WoodBoat(641),
            Kind::ChestBoat(621),
            Kind::ChestBoat(631),
            Kind::Cart,
        ] {
            let mut rides = Rides::default();
            let from = entity(kind, PI - 0.2, 1., 2);
            let next = entity(kind, -PI + 0.2, 1.4, 2);
            rides.update(&[from], 0, 1.);
            rides.update(std::slice::from_ref(&next), 1, 1.);
            let ride = rides.vehicle(next.id).unwrap();
            assert!((ride.turn + 0.4).abs() < 0.0001);
            let pivot = rides.pivots[ride.slot];
            for i in 0..kind.seat_count() {
                let feet = ride.view.seat(i).unwrap();
                assert_eq!(rides.seat(feet).unwrap().1, i);
                for t in 0..=12 {
                    let alpha = t as f32 / 12.;
                    let position = Vec3::from(feet) + rides.viewer_offset(feet, alpha);
                    let expected = VehicleView {
                        yaw: PI - 0.2 + alpha * 0.4,
                        at: [1. + alpha * 0.4, 70., 0.],
                        ..ride.view
                    }
                    .seat(i)
                    .unwrap();
                    assert!(position.abs_diff_eq(expected.into(), 1e-5));
                    for local in [true, false] {
                        let [x, y, z, code] = ride.offset(local);
                        assert_eq!(code.is_sign_positive(), local);
                        assert_eq!(code.abs() as usize, ride.slot + 2);
                        let q = Vec3::from_slice(&pivot);
                        let point = q
                            + Quat::from_rotation_y(pivot[3] * (1. - alpha))
                                * (Vec3::from(feet) - q)
                            + Vec3::new(x, y, z) * (1. - alpha);
                        assert!(point.abs_diff_eq(position, 1e-5));
                    }
                }
            }
            rides.update(&[next.clone()], 2, 1.);
            let stopped = rides.vehicle(next.id).unwrap();
            assert_eq!(stopped.translation, Vec3::ZERO);
            assert_eq!(stopped.turn, 0.);
            assert_eq!(stopped.stroke.angles(), [0.; 2]);
        }
    }

    #[test]
    fn rowing_coasting_and_blue_ice_use_distinct_motion_signals() {
        let mut rides = Rides::default();
        for (tick, flags, x) in [(0, 0x41, 0.), (1, 0x71, 0.), (2, 0x41, 3.64)] {
            let boat = entity(Kind::WoodBoat(641), 0., x, flags);
            rides.update(std::slice::from_ref(&boat), tick, 1.);
            let ride = rides.vehicle(boat.id).unwrap();
            assert_eq!(ride.stroke.angles() != [0.; 2], tick == 1);
            assert_eq!(ride.translation.x, -x);
        }
    }

    #[test]
    fn gaze_crosses_the_seam_independently_and_does_not_leak_across_seats() {
        let mut rides = Rides::default();
        let mut head = Gaze::default();
        let mut previous = 0.;
        let mut last_yaw = 0.;
        for (tick, aim, yaw, seat) in [
            (0, PI - 0.1, 0., 0),
            (1, -PI + 0.1, 0.7, 0),
            (2, -PI + 0.1, -0.45, 0),
            (3, 0.7, 0., 1),
        ] {
            let boat = entity(Kind::Boat, yaw, 0., 2);
            rides.update(std::slice::from_ref(&boat), tick, 1.);
            let ride = rides.vehicle(boat.id).unwrap();
            let neck = head.update(ride, seat, aim, 1.);
            for i in 0..=10 {
                let a = i as f32 / 10.;
                let head_yaw = -aim + (neck + ride.turn) * (1. - a);
                let expect = match tick {
                    0 | 3 => -aim,
                    1 => -previous - 0.2 * a,
                    _ => -previous,
                };
                assert!((head_yaw - expect).sin().abs() < 1e-5 && (head_yaw - expect).cos() > 0.);
                assert!(
                    (yaw + ride.turn * (1. - a) - (last_yaw + a * (yaw - last_yaw))).abs() < 1e-5
                );
            }
            previous = aim;
            last_yaw = yaw;
        }
    }

    #[test]
    fn stationary_crew_can_row_and_repeat_a_frame_without_advancing_twice() {
        let mut rides = Rides::default();
        for tick in 0..=32 {
            let flags = if tick < 30 { 0x72 } else { 0x42 };
            let boat = entity(Kind::Boat, 0., 0., flags);
            for _ in 0..2 {
                rides.update(std::slice::from_ref(&boat), tick, 1.);
                let pose = rides.vehicle(boat.id).unwrap();
                let expected = if tick < 30 {
                    tick as f32 * TAU / 16.
                } else {
                    0.
                };
                assert!((pose.stroke.angles()[0] - expected).cos() > 0.9999);
                assert_eq!(pose.translation, Vec3::ZERO);
            }
        }
    }

    #[test]
    fn studio_rowing_is_identical_after_seeking_forward_back_or_cutting() {
        let mut rides = Rides::default();
        for tick in [35, 35, 36, 35, 198, 35, 0, 34, 35, 2_000_000_003] {
            for flags in [0xf2, 0xc2, 0xf1, 0xf3] {
                let boat = entity(Kind::Boat, 0., tick as f32, flags);
                rides.update(std::slice::from_ref(&boat), tick, 1.);
                let expected = if matches!(flags, 0xf1 | 0xf2) {
                    (tick % 16) as f32 * TAU / 16.
                } else {
                    0.
                };
                assert_eq!(
                    rides.vehicle(boat.id).unwrap().stroke.angles(),
                    [expected; 2]
                );
            }
        }
    }

    #[test]
    fn early_packets_continue_but_replacements_teleports_and_clears_snap() {
        let mut rides = Rides::default();
        for t in 0..4 {
            let e = entity(Kind::Boat, t as f32 * 0.2, t as f32 * 0.3, 2);
            let prior = rides.vehicle(e.id);
            rides.update(std::slice::from_ref(&e), t, 0.55);
            if let Some(ride) = prior {
                let a = ride.view.seat(1).unwrap();
                let b = rides.vehicle(e.id).unwrap().view.seat(1).unwrap();
                assert!(
                    (Vec3::from(a) + ride.viewer_offset(a, 0.55))
                        .abs_diff_eq(Vec3::from(b) + rides.viewer_offset(b, 0.), 1e-5)
                );
            }
        }
        for (t, kind, x) in [
            (4, Kind::Boat, 50.),
            (5, Kind::ChestBoat(621), 50.2),
            (10, Kind::ChestBoat(621), 50.4),
            (1, Kind::ChestBoat(621), 50.3),
        ] {
            let e = entity(kind, 0., x, 1);
            rides.update(std::slice::from_ref(&e), t, 1.);
            let r = rides.vehicle(e.id).unwrap();
            assert_eq!(r.translation, Vec3::ZERO);
            assert_eq!(r.turn, 0.);
        }
        rides.update(&[], 2, 1.);
        assert!(rides.current.is_empty());
        assert!(rides.seats.is_empty());
        assert!(rides.pivots.is_empty());
    }

    #[test]
    fn occupancy_requires_an_exact_seat_and_vehicle_ids_do_not_shadow_mobs() {
        for (code, front, back) in [
            (0, false, false),
            (1, true, false),
            (2, true, true),
            (3, false, true),
        ] {
            let mut rides = Rides::default();
            let e = entity(Kind::Boat, 0., 0., code);
            let mut mob = e.clone();
            mob.body = Body::Creature(Creature::Chicken);
            rides.update(&[e.clone(), mob], 1, 1.);
            let view = rides.vehicle(e.id).unwrap().view;
            assert_eq!(rides.seat(view.seat(0).unwrap()).is_some(), front);
            assert_eq!(rides.seat(view.seat(1).unwrap()).is_some(), back);
            assert!(rides.seat([0., 70.45, 0.18]).is_none());
            assert_eq!(rides.pivots.len(), 1);
        }
    }
}
