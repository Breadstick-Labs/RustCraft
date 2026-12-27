//! Two independent seats share one body and one driver's charge. Preserve
//! momentum and recovery across a passenger change, never the old inputs.
use super::*;
use crate::life::{Creature, wildlife::Mob};
use terrain::TerrainRead;

const RECOVERY: u8 = 55;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Stride {
    velocity: [f32; 2],
    yaw: f32,
    recovery: u8,
}

// An untouched animal has no recorded facing. Use its standing +Z pose.
fn offset(mut at: Point, yaw: Option<f32>, rear: bool) -> Point {
    let (s, c) = yaw.map_or((0., -1.), f32::sin_cos);
    let d = if rear { -0.7 } else { 0.5 };
    at[0] += d * s;
    at[2] -= d * c;
    at[1] += collision::seat(Creature::Camel);
    at
}

fn passenger(at: Point, yaw: Option<f32>, rider: Mob, rear: bool) -> Point {
    let mut p = offset(at, yaw, rear);
    p[1] = at[1] + if rider.young { 1.8125 } else { 1.3 };
    p
}

#[derive(Clone, Copy)]
struct Seats {
    players: u8,
    reserve_front: bool,
    passenger: Option<Mob>,
}

fn limit(
    w: &mut World,
    at: Point,
    seats: Seats,
    yaw: Option<f32>,
    axis: usize,
    delta: f32,
) -> Option<f32> {
    let [width, height, _] = Creature::Camel.species().adult;
    let mut d = collision::sweep_in(
        w,
        at,
        [width / 2., height],
        axis,
        delta,
        TerrainRead::Loaded,
    )?;
    for i in 0..seats.players {
        d = collision::sweep_in(
            w,
            offset(at, yaw, i > 0),
            collision::RIDER,
            axis,
            d,
            TerrainRead::Loaded,
        )?;
    }
    if let Some(rider) = seats.passenger {
        // The driver may leave without a terrain read (disconnect, forced
        // release or expiry). Keep the rider's future +Z front seat clear
        // as well as its current seat behind the driver.
        for rear in [true, false] {
            if !rear && !seats.reserve_front {
                break;
            }
            let p = passenger(at, if rear { yaw } else { None }, rider, rear);
            d = collision::sweep_in(
                w,
                p,
                [rider.radius(), rider.height()],
                axis,
                d,
                TerrainRead::Loaded,
            )?;
        }
    }
    Some(d)
}

impl Horse {
    pub(in crate::life::wildlife::horses) fn valid_camel(&self, kind: Creature) -> bool {
        if !kind.camel() {
            return self.traits != Self::CAMEL && self.motion.camel.is_none();
        }
        self.traits == Self::CAMEL
            && self.temper == 0
            && self.threshold.is_none()
            && self.tamer.is_none()
            && self.motion.camel.is_none_or(|c| {
                c.recovery <= RECOVERY
                    && c.yaw.abs() <= std::f32::consts::TAU
                    && c.velocity[0].hypot(c.velocity[1]) <= 2.5
            })
    }

    pub(in crate::life::wildlife::horses) fn anchor(
        &self,
        kind: Creature,
        at: Point,
        owner: u64,
    ) -> Point {
        if kind == Creature::HappyGhast {
            self.flight_seat(at, owner)
        } else if kind.camel() {
            offset(
                at,
                self.motion.camel.map(|c| c.yaw),
                self.rider() != Some(owner),
            )
        } else {
            terrain::above(at, collision::seat(kind))
        }
    }

    pub(in crate::life::wildlife) fn camel_rear(&self, at: Point, rider: Mob) -> Point {
        passenger(at, self.motion.camel.map(|c| c.yaw), rider, true)
    }

    pub(in crate::life::wildlife) fn camel_room(
        &self,
        w: &mut World,
        at: Point,
        rear: bool,
        passenger: Option<Mob>,
    ) -> bool {
        limit(
            w,
            at,
            Seats {
                players: 1 + u8::from(rear),
                reserve_front: true,
                passenger,
            },
            self.motion.camel.map(|c| c.yaw),
            1,
            0.,
        )
        .is_some()
    }

    pub(super) fn tow_limit(&self, w: &mut World, at: Point, axis: usize, d: f32) -> f32 {
        if self.traits == Self::CAMEL {
            limit(
                w,
                at,
                Seats {
                    players: 1 + u8::from(self.rear.is_some()),
                    reserve_front: true,
                    passenger: None,
                },
                self.motion.camel.map(|c| c.yaw),
                axis,
                d,
            )
            .unwrap_or(0.)
        } else {
            collision::allowed(w, at, true, axis, d)
        }
    }

    pub(in crate::life::wildlife) fn drive_camel(
        &mut self,
        w: &mut World,
        at: &mut Point,
        now: u64,
        speed: f32,
        passenger: Option<Mob>,
    ) -> RideStep {
        for seat in [self.rear, self.seat].into_iter().flatten() {
            if now.saturating_sub(seat.last) > 5 {
                self.dismount(seat.owner);
            }
        }
        let steering = self.seat.is_some() && self.tack.saddle.is_some();
        if !steering || self.seat.is_some_and(|s| s.last.saturating_add(1) < now) {
            self.controls = Controls::default();
        }
        // A block placed over an empty seat must not pin either occupied
        // seat. Sweep both riders normally and resume reserving the future
        // front position as soon as it is free again.
        let reserve_front = !steering
            || passenger.is_none_or(|r| {
                let p = self::passenger(*at, None, r, false);
                !r.loaded_footprint(w, p) || terrain::fits_read(w, r, p, TerrainRead::Loaded)
            });
        let seats = Seats {
            reserve_front,
            players: u8::from(self.seat.is_some()) + u8::from(self.rear.is_some()),
            passenger,
        };
        let ctl = &mut self.controls;
        let motion = &mut self.motion;
        let mut stride = motion.camel.unwrap_or(Stride {
            yaw: std::f32::consts::PI,
            ..Stride::default()
        });
        stride.recovery = stride.recovery.saturating_sub(1);
        let mut yaw = motion.camel.map(|c| c.yaw);
        // Test both head positions before allowing a driver to turn.
        if ctl.facing {
            let proposed = ctl.yaw % std::f32::consts::TAU;
            if limit(w, *at, seats, Some(proposed), 1, 0.).is_some() {
                yaw = Some(proposed);
                stride.yaw = proposed;
            }
            ctl.facing = false;
        }
        motion.camel = yaw.map(|_| stride);
        if !steering && motion.peak.is_none() && stride.velocity == [0.; 2] {
            return RideStep::Autonomous;
        }
        let mut sweep = |at, axis, d| limit(w, at, seats, yaw, axis, d).unwrap_or(0.);
        let grounded = sweep(*at, 1, -0.01) > -0.01;
        let (s, c) = yaw.map_or((0., -1.), f32::sin_cos);
        let mut jumped = false;
        if steering && grounded && stride.recovery == 0 {
            if ctl.held || ctl.pressed {
                ctl.charge = (ctl.charge + 1).min(10);
            }
            if !ctl.held && ctl.charge > 0 {
                let power = 0.4 + 0.06 * f32::from(ctl.charge);
                let impulse = 2. * power;
                stride.velocity = [s * impulse, -c * impulse];
                motion.vertical = self.traits.jump * 1.4285 * power;
                stride.recovery = RECOVERY;
                ctl.charge = 0;
                jumped = true;
            }
        } else {
            ctl.charge = 0;
        }
        ctl.pressed = false;
        let dy = sweep(*at, 1, motion.vertical);
        let peak = motion.peak.unwrap_or(at[1]).max(at[1]);
        at[1] += dy;
        let gap = sweep(*at, 1, -0.01);
        let landed = dy <= 0. && gap > -0.01;
        let mut fall = 0;
        if landed {
            at[1] += gap;
            motion.vertical = 0.;
            motion.peak = None;
            fall = (peak - at[1] - 7.).floor() as u8;
        } else {
            motion.peak = Some(peak.max(at[1]));
            let rise = if dy == motion.vertical { dy } else { 0. };
            motion.vertical = ((rise - 0.08) * 0.98).max(-4.);
        }
        let [side, forward] = std::mem::take(&mut ctl.walk);
        let side = side * 0.5;
        let ahead = if forward < 0. {
            forward * 0.25
        } else {
            forward
        };
        let sprint = ctl.sprint && forward > 0. && stride.recovery == 0;
        let pace = (self.traits.speed + if sprint { 0.10 } else { 0. })
            * speed.clamp(0., 2.)
            * if grounded { 0.98 } else { 0.098 }
            / side.hypot(ahead).max(1.);
        let top = at[1] + if landed { 1.5 } else { 0. };
        for (i, (axis, direction)) in [(0, s * ahead + c * side), (2, -c * ahead + s * side)]
            .into_iter()
            .enumerate()
        {
            // Use the traction at the start of this tick, including launch.
            stride.velocity[i] += direction * pace;
            let delta = stride.velocity[i];
            let blocked = collision::step_with(at, axis, delta, top - at[1], &mut sweep);
            let drag = if grounded { 0.546 } else { 0.91 };
            stride.velocity[i] = if blocked || delta.abs() < 0.0003 {
                0.
            } else {
                delta * drag
            };
        }
        motion.camel = Some(stride);
        RideStep::Moving { jumped, fall }
    }
}
