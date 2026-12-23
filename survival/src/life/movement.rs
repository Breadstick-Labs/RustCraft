//! Use one fixed controller step for solo, host, agents and prediction.
//! Only authoritative callers spend the resulting effort.
use super::{Explorer, Life, Player, Ride, Station, World};
use crate::progress::Mode;
use rustcraft_voxel::player::Stride;

pub const PHYSICS_HZ: f32 = 60.;

#[derive(Default)]
pub struct Effort {
    pub sprint: bool,
    stride: Stride,
}

impl Life {
    /// Solo can queue a short tap between world ticks. The host supplies
    /// one sample per tick. Prediction never advances the fleet.
    pub fn control_carts(&mut self, actor: &Explorer, player: &Player, [side, forward]: [f32; 2]) {
        if self.fleet.views().next().is_none()
            || actor.station != Station::Closed
            || actor.vitals.health == 0
            || actor.interaction.resting()
            || actor.journey.ending == crate::encounter::Ending::Reading
            || [side, forward] == [0.; 2]
        {
            return;
        }
        match actor.mount {
            Some(Ride::Craft(ticket))
                if self.fleet.rider_kind(ticket)
                    == Some(rustcraft_voxel::vehicles::VehicleKind::Cart) =>
            {
                let (sin, cos) = player.yaw.sin_cos();
                let direction = [sin * forward + cos * side, 0., -cos * forward + sin * side];
                self.fleet.steer(ticket, direction, true, self.time);
            }
            None if !actor.flying
                && player.grounded()
                && let Some(from) = actor.last_position =>
            {
                self.fleet.push_carts(from, player.feet);
            }
            _ => {}
        }
    }
}

impl Explorer {
    /// The local camera and the authoritative controller use the same eligibility.
    pub fn sprinting(&self, requested: bool, forward: f32, descend: bool) -> bool {
        if self.mode == Mode::Creative && self.flying {
            requested
                && forward > 0.
                && self.mount.is_none()
                && !self.interaction.resting()
                && self.station == Station::Closed
        } else {
            self.running(requested, forward, descend)
        }
    }

    pub fn move_player(
        &self,
        w: &mut World,
        player: &mut Player,
        direction: [f32; 2],
        jump: bool,
        descend: bool,
        run: bool,
    ) -> Effort {
        const DT: f32 = 1. / PHYSICS_HZ;
        if self.mount.is_some() {
            return Effort::default();
        }
        // An open station takes the controls, but it cannot hold an
        // explorer in midair or cancel a current, descent or landing.
        let (direction, jump, descend, run) = if self.station == Station::Closed {
            (direction, jump, descend, run)
        } else {
            ([0., 0.], false, false, false)
        };
        player.sneaking = descend && !self.flying;
        if self.interaction.resting() {
            player.settle(w, DT);
            return Effort::default();
        }
        let sprint = self.sprinting(run, direction[1], descend);
        if self.mode == Mode::Creative && self.flying {
            player.fly_with_sprint(
                w,
                direction.into(),
                f32::from(jump) - f32::from(descend),
                sprint,
                DT,
            );
            return Effort {
                sprint,
                ..Effort::default()
            };
        }
        use crate::alchemy::Effect;
        let control = rustcraft_voxel::player::Motion {
            speed: self.movement_speed(sprint),
            sprint,
            jump_speed: (8.3 + 2. * f32::from(self.gear.jump_level()))
                * (1. - f32::from(self.gear.frost()) / 280.),
            slow_falling: self.gear.active(Effect::SlowFalling).is_some(),
            weaving: self.gear.active(Effect::Weaving).is_some(),
            leather_boots: self.gear.armor[3].is_some_and(|s| s.id == 301 && s.valid()),
        };
        let stride = player.step_with_motion(w, direction.into(), jump, DT, control);
        Effort { sprint, stride }
    }
}

impl Effort {
    pub fn apply(self, actor: &mut Explorer) {
        if self.stride.jumped {
            actor.journal.jumps = actor.journal.jumps.saturating_add(1);
        }
        if actor.mode == Mode::Creative {
            return;
        }
        let mut cost = self.stride.swim * 0.01;
        if self.sprint {
            cost += self.stride.ground * 0.1;
        }
        if self.stride.jumped {
            cost += if self.sprint { 0.2 } else { 0.05 };
        }
        actor.vitals.exhaust(cost);
    }
}
