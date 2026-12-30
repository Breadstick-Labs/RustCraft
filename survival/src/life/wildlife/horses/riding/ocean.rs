//! Aquatic steering uses the same rider, jump input and inventory as a
//! horse. Only inertial movement and dash recovery survive a reload.
use super::*;
use crate::life::{Creature, wildlife::Mob};
use std::f32::consts::TAU;

const RECOVERY: u8 = 40;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Swim {
    velocity: Point,
    yaw: f32,
    recovery: u8,
}

impl Horse {
    /// Only the driver of a moving shell can attract a dolphin.
    /// Inertia after releasing the controls still counts. Vertical drift
    /// and a dash into a wall leave no horizontal wake.
    pub(in crate::life) fn moving_nautilus(&self, owner: u64, now: u64) -> bool {
        self.seat
            .is_some_and(|s| s.owner == owner && now.saturating_sub(s.last) < 5)
            && self.tamer.is_some()
            && self.tack.saddle.is_some()
            && self
                .motion
                .swim
                .as_ref()
                .is_some_and(|s| s.velocity[0].hypot(s.velocity[2]) > 1e-5)
    }

    pub(in crate::life::wildlife::horses) fn valid_swim(&self, kind: Creature) -> bool {
        if !kind.nautilus() {
            return self.motion.swim.is_none();
        }
        self.motion.vertical == 0.
            && self.motion.peak.is_none()
            && self.motion.swim.as_ref().is_none_or(|swim| {
                swim.recovery <= RECOVERY
                    && swim.yaw.abs() <= TAU
                    && swim.velocity.iter().all(|v| v.abs() <= 4.)
                    && (swim.velocity == [0.; 3]
                        || (self.seat.is_some() && self.tack.saddle.is_some()))
            })
    }

    pub(in crate::life::wildlife::horses) fn aim_swim(&mut self, owner: u64, pitch: f32) {
        if self.rider() == Some(owner) && pitch.is_finite() {
            let limit = std::f32::consts::FRAC_PI_2;
            self.controls.pitch = pitch.clamp(-limit, limit);
        }
    }

    pub(in crate::life::wildlife::horses) fn stop_swim(&mut self) {
        self.motion.swim = self.motion.swim.take().and_then(|swim| {
            (swim.recovery != 0).then_some(Swim {
                recovery: swim.recovery,
                ..Default::default()
            })
        });
    }

    pub(in crate::life::wildlife) fn drive_swim(
        &mut self,
        me: Mob,
        world: &mut World,
        at: &mut Point,
        now: u64,
        speed_factor: f32,
    ) -> Option<RideStep> {
        if let Some(seat) = self.seat {
            let age = now.saturating_sub(seat.last);
            if age > 5 {
                self.dismount(seat.owner);
            } else if age > 1 {
                self.controls = Controls::default();
            }
        }
        let mut swim = self.motion.swim.take().unwrap_or_default();
        swim.recovery = swim.recovery.saturating_sub(1);
        if self.seat.is_none() || self.tamer.is_none() || self.tack.saddle.is_none() {
            self.controls = Controls::default();
            self.motion.swim = (swim.recovery != 0).then_some(swim);
            return None;
        }

        let water = body_contact(*at, me.radius(), me.height(), |p| {
            world.loaded_block(p).unwrap_or(Block::Stone)
        })
        .water;
        let speed = if me.kind == Creature::ZombieNautilus {
            1.1
        } else {
            1.
        } * speed_factor.clamp(0., 2.);
        let control = &mut self.controls;
        let (pitch, flat) = control.pitch.sin_cos();
        let yaw = control.yaw % TAU;
        let turn = yaw - swim.yaw;
        swim.yaw = (swim.yaw + 0.5 * turn.sin().atan2(turn.cos())) % TAU;
        let (s, c) = swim.yaw.sin_cos();
        let [side, forward] = std::mem::take(&mut control.walk);
        let ahead = if forward < 0. { forward * 0.5 } else { forward };
        let acceleration = speed * if water { 0.0325 } else { 0.02 } / side.hypot(ahead).max(1.);
        swim.velocity[0] += (side * c + ahead * flat * s) * acceleration;
        swim.velocity[2] += (side * s - ahead * flat * c) * acceleration;
        if water {
            swim.velocity[1] += ahead * pitch * acceleration;
        }

        if swim.recovery == 0 && (control.held || control.pressed) {
            control.charge = (control.charge + 1).min(10);
        }
        control.pressed = false;
        let jumped = !control.held && control.charge > 0;
        if jumped {
            let charge = std::mem::take(&mut control.charge);
            let strength = if charge >= 9 {
                1.
            } else {
                0.4 + 0.4 * f32::from(charge) / 9.
            };
            let kick = speed * strength * if water { 1.2 } else { 0.5 };
            let (s, c) = yaw.sin_cos();
            for (v, aim) in swim.velocity.iter_mut().zip([flat * s, pitch, -flat * c]) {
                *v += kick * aim;
            }
            swim.recovery = RECOVERY;
        }

        // Clip both bodies before committing each axis, including a full
        // dash. Lost travel against a wall cannot be banked for later.
        for axis in [1, 0, 2] {
            let v = &mut swim.velocity[axis];
            *v = v.clamp(-4., 4.);
            let step = collision::rider_limit(world, Mob { at: *at, ..me }, axis, *v);
            at[axis] += step;
            if step != *v {
                *v = 0.;
            }
            if water {
                *v *= 0.9;
            } else if axis == 1 {
                *v = (*v - 0.08) * 0.98;
            } else {
                *v *= 0.6;
            }
        }
        self.motion.swim = Some(swim);
        Some(RideStep::Moving { jumped, fall: 0 })
    }
}
