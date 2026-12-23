//! One authoritative movement tick, also used on a copy for client rendering.
use crate::Input;
use rustcraft_survival::{
    encounter::Ending,
    life::{Effort, Explorer},
};
use rustcraft_voxel::{World, player::Player};
use std::time::Duration;

pub const TICK_DURATION: Duration = Duration::from_millis(50);

impl Input {
    /// Returns whether the player sprinted, or None for a rider, death or the ending.
    /// Menus use neutral controls and keep simulating gravity.
    /// Only the host applies costs, records jumps and executes actions.
    pub fn step_player(
        self,
        world: &mut World,
        player: &mut Player,
        actor: &Explorer,
    ) -> Option<bool> {
        self.player_strides(world, player, actor)
            .map(|steps| steps[0].sprint)
    }

    pub(crate) fn can_stride(actor: &Explorer) -> bool {
        actor.mount.is_none() && actor.journey.ending != Ending::Reading && actor.vitals.health > 0
    }

    pub(crate) fn player_strides(
        self,
        world: &mut World,
        player: &mut Player,
        actor: &Explorer,
    ) -> Option<[Effort; 3]> {
        player.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        player.pitch = self.pitch.clamp(-1.54, 1.54);
        player.slot = usize::from(self.slot);
        if !Self::can_stride(actor) {
            return None;
        }
        Some(std::array::from_fn(|_| {
            actor.move_player(
                world,
                player,
                self.movement.map(f32::from),
                self.jump,
                self.descend,
                self.sprint,
            )
        }))
    }
}
