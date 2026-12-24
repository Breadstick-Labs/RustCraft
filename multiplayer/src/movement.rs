//! One authoritative movement tick, also used on a copy for client rendering.
use crate::Input;
use rustcraft_survival::{
    encounter::Ending,
    life::{Effort, Explorer},
};
use rustcraft_voxel::{World, player::Player};
use std::time::Duration;

pub const TICK_DURATION: Duration = Duration::from_millis(50);

/// Convert a render interval into authoritative ticks. A long stall only
/// catches up two ticks and never leaves an unbounded simulation backlog.
pub fn frame_ticks(elapsed: &mut f32, dt: f32) -> u32 {
    let step = TICK_DURATION.as_secs_f32();
    *elapsed += dt.clamp(0., 0.1);
    let count = ((*elapsed + 1e-7) / step).floor() as u32;
    *elapsed = (*elapsed - count as f32 * step).max(0.);
    count
}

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
        self.player_strides(world, player, actor, |_, _| {})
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
        mut landed: impl FnMut(&mut World, &Player),
    ) -> Option<[Effort; 3]> {
        player.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        player.pitch = self.pitch.clamp(-1.54, 1.54);
        player.slot = usize::from(self.slot);
        if !Self::can_stride(actor) {
            return None;
        }
        Some(std::array::from_fn(|_| {
            let grounded = player.grounded();
            let effort = actor.move_player(
                world,
                player,
                self.movement.map(f32::from),
                self.jump,
                self.descend,
                self.sprint,
            );
            if !grounded && player.grounded() {
                landed(world, player);
            }
            effort
        }))
    }
}
