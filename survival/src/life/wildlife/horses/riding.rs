use super::super::terrain;
use super::{Horse, collision, mix, radius};
use crate::life::Point;
use rustcraft_voxel::{Block, World, player::body_contact};
use serde::{Deserialize, Serialize};

mod camel;
mod flight;
mod ocean;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Seat {
    pub(super) owner: u64,
    pub(super) last: u64,
}

pub(super) fn empty(seats: &[Option<Seat>; 2]) -> bool {
    seats.iter().all(Option::is_none)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Motion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flight: Option<flight::Flight>,
    vertical: f32,
    peak: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    swim: Option<ocean::Swim>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camel: Option<camel::Stride>,
}

impl Motion {
    pub(super) fn valid(&self) -> bool {
        (-4.0..=1.).contains(&self.vertical) && self.peak.is_none_or(f32::is_finite)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Controls {
    yaw: f32,
    pitch: f32,
    walk: [f32; 2],
    pub(super) sprint: bool,
    facing: bool,
    held: bool,
    pressed: bool,
    charge: u8,
}

// Moving means that the rider controller already advanced the body this
// tick. Only Autonomous may also use ordinary wildlife navigation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::life) enum RideStep {
    Autonomous,
    Tamed,
    Bucked,
    Submerged,
    Moving { jumped: bool, fall: u8 },
}

impl Horse {
    pub(in crate::life) fn can_be_passenger(&self) -> bool {
        self.seat.is_none() && self.jockey.is_none() && self.trap_age.is_none()
    }

    pub(in crate::life) fn rider(&self) -> Option<u64> {
        self.seat.map(|seat| seat.owner)
    }

    pub(super) fn seats(&self) -> [Option<Seat>; 4] {
        [self.seat, self.rear, self.extra[0], self.extra[1]]
    }

    pub(in crate::life) fn riders(&self) -> [Option<u64>; 4] {
        self.seats().map(|seat| seat.map(|s| s.owner))
    }

    /// A saved seat can still be waiting for its next dismount step.
    pub(in crate::life) fn rider_tickets(&self) -> impl Iterator<Item = (u64, u64)> {
        self.seats()
            .into_iter()
            .flatten()
            .map(|seat| (seat.owner, seat.last))
    }

    pub(super) fn valid_seats(&self) -> bool {
        let riders = self.riders();
        riders.iter().enumerate().all(|(i, owner)| {
            owner.is_none() || !riders[..i].contains(owner) && !riders[..i].contains(&None)
        }) && if self.traits == Self::HAPPY_GHAST {
            self.valid_flight()
        } else {
            self.motion.flight.is_none()
                && empty(&self.extra)
                && (self.rear.is_none() || self.traits == Self::CAMEL)
        }
    }

    // The lead can lift an occupied horse. As with a captive animal
    // on foot, compute tension from the shared start-of-tick position.
    pub(in crate::life::wildlife) fn tow(&mut self, w: &mut World, at: &mut Point, to: Point) {
        let rise = (to[1] - 7. - at[1]).clamp(0., 0.24);
        if rise > 0. {
            at[1] += self.tow_limit(w, *at, 1, rise);
            self.motion.vertical = 0.;
            self.motion.peak = None;
        }
        let dx = to[0] - at[0];
        let dz = to[2] - at[2];
        let length = dx.hypot(dz);
        if length > 3.5 {
            let rate = ((length - 3.5) * 0.08).min(0.24) / length;
            for (axis, d) in [(0, dx), (2, dz)] {
                at[axis] += self.tow_limit(w, *at, axis, d * rate);
            }
        }
    }
    pub(super) fn airborne(&self) -> bool {
        self.motion.peak.is_some()
    }

    pub(in crate::life) fn charged(&self) -> u8 {
        self.controls.charge
    }

    pub(in crate::life) fn board(
        &mut self,
        kind: crate::life::Creature,
        owner: u64,
        now: u64,
        young: bool,
        roll: u64,
    ) -> bool {
        let flying = kind == crate::life::Creature::HappyGhast;
        if flying && self.tack.harness().is_none() {
            return false;
        }
        if !young
            && self.seat.is_some()
            && (flying || kind.camel())
            && !self.riders().contains(&Some(owner))
        {
            if let Some(seat) = std::iter::once(&mut self.rear)
                .chain(self.extra.iter_mut().take(if flying { 2 } else { 0 }))
                .find(|s| s.is_none())
            {
                *seat = Some(Seat { owner, last: now });
                if flying {
                    // Admission already checked clearance for the whole deck.
                    self.compact_seats();
                }
                return true;
            }
            return false;
        }
        if young || !self.can_be_passenger() {
            return false;
        }
        if !self.tame() {
            self.threshold.get_or_insert_with(|| {
                (mix(roll ^ 0xb09c_0865) % u64::from(super::temper_limit(kind))) as u8
            });
        }
        self.seat = Some(Seat { owner, last: now });
        self.controls = Controls::default();
        true
    }

    pub(in crate::life) fn dismount(&mut self, owner: u64) -> bool {
        let mut seats = self.seats();
        let Some(i) = seats
            .iter()
            .position(|s| s.is_some_and(|s| s.owner == owner))
        else {
            return false;
        };
        seats[i] = None;
        seats[i..].rotate_left(1);
        [self.seat, self.rear, self.extra[0], self.extra[1]] = seats;
        if self.traits == Self::HAPPY_GHAST {
            self.release_flight_seat(i);
        }
        if i == 0 {
            self.stop_swim();
            self.controls = Controls::default();
        }
        true
    }

    /// Sample solo physics substeps or the host's single world input.
    /// None means an interrupted input stream, not a jump release.
    pub(in crate::life) fn control(
        &mut self,
        owner: u64,
        now: u64,
        yaw: f32,
        input: Option<([f32; 2], bool)>,
    ) {
        let Some(seat) = self.seat.as_mut().filter(|s| s.owner == owner) else {
            return;
        };
        if now < seat.last {
            return;
        }
        seat.last = now;
        let Some((walk, jump)) =
            input.filter(|(walk, _)| yaw.is_finite() && walk.iter().all(|v| v.is_finite()))
        else {
            self.controls = Controls::default();
            return;
        };
        let control = &mut self.controls;
        control.yaw = yaw;
        control.facing = true;
        if walk != [0.; 2] {
            control.walk = walk.map(|a| a.clamp(-1., 1.));
        }
        control.pressed |= jump && !control.held;
        control.held = jump;
    }

    /// Run exactly once at the 20 Hz wildlife boundary. A jump or a fall
    /// continues even when its rider leaves before landing.
    pub(in crate::life) fn drive(
        &mut self,
        kind: crate::life::Creature,
        world: &mut World,
        at: &mut Point,
        now: u64,
        roll: u64,
        speed_factor: f32,
    ) -> RideStep {
        if kind.camel() {
            return self.drive_camel(world, at, now, speed_factor, None);
        }
        if self.seat.is_none() && self.motion.peak.is_none() {
            return RideStep::Autonomous;
        }
        let contact = |world: &mut World, height: f32| {
            let feet = [at[0], at[1] + height, at[2]];
            body_contact(feet, 0.25, 0.10, |[x, y, z]| world.get(x, y, z))
        };
        let feet = contact(world, 0.);
        let afloat = feet.water;
        if feet.powder_snow.is_some() {
            self.motion.peak = Some(at[1]);
            self.motion.vertical = self.motion.vertical.max(-0.075);
        }
        if afloat
            && kind != crate::life::Creature::SkeletonHorse
            && contact(world, 1.35).water
            && let Some(owner) = self.rider()
        {
            self.dismount(owner);
            return RideStep::Submerged;
        }
        if let Some(seat) = self.seat {
            if now.saturating_sub(seat.last) > 5 {
                self.dismount(seat.owner);
            } else {
                if seat.last.saturating_add(1) < now {
                    self.controls = Controls::default();
                }
                if self.tamer.is_none()
                    && now.is_multiple_of(2)
                    && mix(roll ^ 0x4cb2_acd8).is_multiple_of(50)
                {
                    if self.threshold.is_some_and(|limit| self.temper > limit) {
                        self.tamer = Some(seat.owner);
                        return RideStep::Tamed;
                    }
                    self.temper = (self.temper + 5).min(super::temper_limit(kind));
                    self.dismount(seat.owner);
                    return RideStep::Bucked;
                }
            }
        }

        let mounted = self.seat.is_some();
        let steering = mounted && self.tamer.is_some() && self.tack.saddle.is_some();
        if !steering {
            self.controls = Controls::default();
            if self.motion.peak.is_none() {
                return RideStep::Autonomous;
            }
        }
        let ground = collision::allowed(world, *at, mounted, 1, -0.01) > -0.01;
        let traction = rustcraft_voxel::player::honey_factor(world, *at);
        let control = &mut self.controls;
        let motion = &mut self.motion;
        let mut jumped = false;
        if steering && (ground || afloat) {
            if control.held || control.pressed {
                control.charge = (control.charge + 1).min(10);
            }
            if !control.held && control.charge > 0 {
                motion.vertical =
                    self.traits.jump * (0.4 + 0.06 * f32::from(control.charge)) * traction;
                control.charge = 0;
                jumped = true;
            }
        } else {
            control.charge = 0;
        }
        control.pressed = false;
        if afloat {
            motion.peak = None;
            motion.vertical = motion.vertical.max(0.12);
        }
        let dy = collision::allowed(world, *at, mounted, 1, motion.vertical);
        let peak = motion.peak.unwrap_or(at[1]).max(at[1]);
        at[1] += dy;
        let gap = collision::allowed(world, *at, mounted, 1, -0.01);
        let landed = dy <= 0. && gap > -0.01;
        let mut fall = 0;
        if landed {
            at[1] += gap;
            motion.vertical = 0.;
            motion.peak = None;
            if !afloat && feet.powder_snow.is_none() {
                fall = (peak - at[1] - 7.).floor() as u8;
                if fall > 0 {
                    match terrain::surface_contact(world, *at, radius(false), at[1], at[1]) {
                        Some((_, Block::HoneyBlock)) => fall = fall.div_ceil(5),
                        Some((_, b)) if b.is_hay_bale() => fall /= 5,
                        _ => {}
                    }
                }
            }
        } else {
            motion.peak = Some(peak.max(at[1]));
            // Blocks per tick. Apply gravity and drag only after the
            // displacement, including the first tick off the ground.
            let remaining = if dy == motion.vertical { dy } else { 0. };
            motion.vertical = (remaining - 0.08) * 0.98;
        }

        let [side, forward] = std::mem::take(&mut control.walk);
        if steering && (side != 0. || forward != 0.) {
            let lateral = side * 0.5;
            let ahead = if forward < 0. {
                forward * 0.25
            } else {
                forward
            };
            let pace = self.traits.speed() * speed_factor.clamp(0., 2.) * traction
                / 20.
                / lateral.hypot(ahead).max(1.);
            let (s, c) = control.yaw.sin_cos();
            // The step allowance belongs to the entire tick. Using
            // it once on each axis permits a two-block diagonal climb.
            let top = at[1] + f32::from(landed || afloat);
            for (axis, travel) in [(0, s * ahead + c * lateral), (2, -c * ahead + s * lateral)] {
                collision::walk(world, at, axis, travel * pace, top - at[1]);
            }
        }
        RideStep::Moving { jumped, fall }
    }
}
