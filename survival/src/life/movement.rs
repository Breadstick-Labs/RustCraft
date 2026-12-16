//! Use one fixed controller step for solo, host, agents and prediction.
//! Only authoritative callers spend the resulting effort.
use super::{Explorer, Player, Station, World};
use crate::progress::Mode;
use rustcraft_voxel::player::Stride;

pub const PHYSICS_HZ: f32 = 60.;

#[derive(Default)]
pub struct Effort {
    pub sprint: bool,
    stride: Stride,
}

impl Explorer {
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
        if self.mode == Mode::Creative && self.flying {
            player.fly(
                w,
                direction.into(),
                f32::from(jump) - f32::from(descend),
                DT,
            );
            return Effort::default();
        }
        let sprint = self.running(run, direction[1], descend);
        let stride =
            player.step_with_speed(w, direction.into(), jump, DT, self.movement_speed(sprint));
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
