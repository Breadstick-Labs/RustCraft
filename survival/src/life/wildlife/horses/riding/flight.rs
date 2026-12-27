//! The deck is a 4 × 4 platform. Sweep it and the riders' headroom as
//! one volume, so turning and promoting passengers cannot cross an overhang.
use super::*;
use crate::life::wildlife::Observer;
use std::f32::consts::{FRAC_PI_2, TAU};
use terrain::TerrainRead::Loaded;

const HEIGHT: f32 = 4.;
const DECK: [f32; 2] = [2., HEIGHT + collision::RIDER[1]];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Flight {
    yaw: f32,
    velocity: Point,
    pause: u8,
    // Normally the occupied seats are packed in boarding order. If the
    // deck becomes obstructed, keep the remaining physical positions
    // until their occupants can safely move to the front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    occupied: Option<u8>,
    // A level hover at exactly shell height can also be airborne.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    on_eggs: bool,
}

impl Flight {
    fn check_eggs(&mut self, w: &World, at: Point) -> bool {
        let p = crate::life::cell(at);
        self.on_eggs &= at[1] == p[1] as f32 + 7. / 16.
            && w.loaded_block(p).and_then(Block::turtle_eggs).is_some();
        self.on_eggs
    }

    fn position(&self, passenger: usize) -> usize {
        self.occupied
            .and_then(|mask| (0..4).filter(|i| mask & (1 << i) != 0).nth(passenger))
            .unwrap_or(passenger)
    }
}

impl Horse {
    pub(super) fn valid_flight(&self) -> bool {
        self.motion.vertical == 0.
            && (self.seat.is_none() || self.tack.harness().is_some())
            && self.motion.flight.as_ref().is_none_or(|f| {
                f.yaw.abs() <= TAU
                    && f.pause <= 10
                    && f.occupied.is_none_or(|mask| {
                        let count = self.seats().into_iter().flatten().count();
                        mask < 16 && mask.count_ones() as usize == count && mask != (1 << count) - 1
                    })
                    && f.velocity.iter().all(|v| v.abs() <= 0.25)
                    && (f.velocity == [0.; 3] || self.seat.is_some() && f.pause == 0)
            })
    }

    pub(super) fn release_flight_seat(&mut self, index: usize) {
        self.pause_flight();
        let remaining = self.seats().into_iter().flatten().count();
        let f = self.motion.flight.get_or_insert_default();
        if remaining == 0 {
            f.on_eggs = false;
        }
        let before = f.occupied.unwrap_or((1 << (remaining + 1)) - 1);
        let after = before & !(1 << f.position(index));
        f.occupied = (after != (1 << remaining) - 1).then_some(after);
    }

    pub(super) fn compact_seats(&mut self) {
        if let Some(f) = &mut self.motion.flight {
            f.occupied = None;
        }
    }

    pub(in crate::life::wildlife::horses) fn settle_flight_seats(
        &mut self,
        w: &mut World,
        at: Point,
    ) {
        if self
            .motion
            .flight
            .as_ref()
            .is_some_and(|f| f.occupied.is_some())
            && self.flight_room(w, at)
        {
            self.compact_seats();
        }
    }

    pub(super) fn pause_flight(&mut self) {
        let f = self.motion.flight.get_or_insert_default();
        f.pause = 10;
        f.velocity = [0.; 3];
    }

    pub(in crate::life::wildlife::horses) fn flight_room(&self, w: &mut World, at: Point) -> bool {
        self.tack.harness().is_some() && collision::sweep_in(w, at, DECK, 1, 0., Loaded).is_some()
    }

    pub(in crate::life::wildlife::horses) fn flight_exit(
        &self,
        w: &mut World,
        at: Point,
    ) -> Option<Point> {
        let top = terrain::above(at, HEIGHT);
        collision::sweep_in(w, top, collision::RIDER, 1, 0., Loaded).map(|_| top)
    }

    pub(super) fn flight_seat(&self, [x, y, z]: Point, owner: u64) -> Point {
        let index = self
            .riders()
            .iter()
            .position(|&r| r == Some(owner))
            .unwrap_or_default();
        let (yaw, index) = self
            .motion
            .flight
            .as_ref()
            .map_or((0., index), |f| (f.yaw, f.position(index)));
        let (s, c) = (yaw + index as f32 * FRAC_PI_2).sin_cos();
        [x + s * 1.7, y + HEIGHT, z - c * 1.7]
    }

    pub(in crate::life::wildlife) fn above_deck(p: &Observer, at: Point) -> bool {
        p.active
            && (p.feet[0] - at[0]).abs() < 3.
            && (p.feet[2] - at[2]).abs() < 3.
            && (HEIGHT - 0.00001..HEIGHT + 2.).contains(&(p.feet[1] - at[1]))
    }

    /// None delegates to autonomous movement. Otherwise report egg contact
    /// from the last downward collision while the clutch still supports us.
    pub(in crate::life::wildlife) fn drive_flight(
        &mut self,
        w: &mut World,
        at: &mut Point,
        now: u64,
        players: &[Observer],
    ) -> Option<bool> {
        for seat in self.seats().into_iter().flatten() {
            if now.saturating_sub(seat.last) > 5 {
                self.dismount(seat.owner);
            }
        }
        self.settle_flight_seats(w, *at);
        let riders = self.riders();
        if players
            .iter()
            .any(|p| Self::above_deck(p, *at) && !riders.contains(&Some(p.owner)))
        {
            self.pause_flight();
        }
        if let Some(f) = &mut self.motion.flight
            && f.pause > 0
        {
            f.pause -= 1;
            self.controls = Controls::default();
            return Some(f.check_eggs(w, *at));
        }
        let driver = self.seat?;
        if now.saturating_sub(driver.last) > 1 {
            self.controls = Controls::default();
        }
        let f = self.motion.flight.get_or_insert_default();
        let c = &mut self.controls;
        // Turning sweeps each seat across the deck even at zero thrust.
        // A new block or an unloaded corner can invalidate the boarding check.
        if c.facing && collision::sweep_in(w, *at, DECK, 1, 0., Loaded).is_some() {
            let turn = c.yaw % TAU - f.yaw;
            f.yaw = (f.yaw + 0.08 * turn.sin().atan2(turn.cos())) % TAU;
        }
        let (sine, cosine) = f.yaw.sin_cos();
        let (up, flat) = c.pitch.sin_cos();
        let [right, forward] = std::mem::take(&mut c.walk);
        let ahead = if forward < 0. { forward * 0.5 } else { forward };
        let climb = if c.held || c.pressed { 0.5 } else { 0. };
        c.pressed = false;
        let input = [
            right * cosine + ahead * flat * sine,
            ahead * up + climb,
            right * sine - ahead * flat * cosine,
        ];
        let acceleration = self.traits.speed * 3.9 * self.traits.speed * (5. / 3.);
        let fluid = body_contact(*at, DECK[0], HEIGHT, |p| {
            w.loaded_block(p).unwrap_or(Block::Stone)
        });
        let drag = if fluid.lava {
            0.5
        } else if fluid.water {
            0.8
        } else {
            0.91
        };
        for axis in [1, 0, 2] {
            let requested = f.velocity[axis] + acceleration * input[axis];
            if requested == 0. {
                continue;
            }
            let step = collision::sweep_in(w, *at, DECK, axis, requested, Loaded);
            if axis == 1 {
                f.on_eggs = requested < 0. && step.is_some_and(|d| d != requested);
            }
            let d = step.unwrap_or(0.);
            at[axis] += d;
            f.velocity[axis] = if d == requested { d * drag } else { 0. };
        }
        Some(f.check_eggs(w, *at))
    }
}
