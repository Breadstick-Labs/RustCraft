//! One authoritative movement tick, also used on a copy for client rendering.
use crate::Input;
use glam::Vec2;
use rustcraft_survival::{
    encounter::Ending,
    life::{Explorer, Station},
    progress::Mode,
};
use rustcraft_voxel::{World, player::Player};
use std::time::Duration;

pub const TICK_DURATION: Duration = Duration::from_millis(50);

impl Input {
    /// Returns whether the player sprinted, or None when movement is locked.
    /// Only the host applies costs, records jumps and executes actions.
    pub fn step_player(
        self,
        world: &mut World,
        player: &mut Player,
        actor: &Explorer,
    ) -> Option<bool> {
        player.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        player.pitch = self.pitch.clamp(-1.54, 1.54);
        player.slot = usize::from(self.slot);
        if actor.mount.is_some()
            || actor.journey.ending == Ending::Reading
            || actor.vitals.health == 0
            || !matches!(actor.station, Station::Closed)
        {
            return None;
        }
        player.sneaking = self.descend && !actor.flying;
        if actor.interaction.resting() {
            for _ in 0..3 {
                player.settle(world, 1. / 60.);
            }
            return Some(false);
        }
        let motion = Vec2::from(self.movement.map(f32::from));
        let sprint = actor.running(self.sprint, motion.y, self.descend);
        for _ in 0..3 {
            if actor.mode == Mode::Creative && actor.flying {
                player.fly(
                    world,
                    motion,
                    f32::from(self.jump) - f32::from(self.descend),
                    1. / 60.,
                );
            } else {
                player.step_with_speed(
                    world,
                    motion,
                    self.jump,
                    1. / 60.,
                    actor.movement_speed(sprint),
                );
            }
        }
        Some(sprint)
    }
}
