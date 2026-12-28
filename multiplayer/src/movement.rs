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

/// A tick can span several input frames. Retain just the controls for each
/// stride that has started, never an action, inventory selection or pose.
#[derive(Clone, Copy)]
pub(crate) struct Controls {
    movement: [i8; 2],
    yaw: f32,
    pitch: f32,
    jump: bool,
    descend: bool,
    sprint: bool,
}

impl From<Input> for Controls {
    fn from(input: Input) -> Self {
        Self {
            movement: input.movement,
            yaw: input.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: input.pitch.clamp(-1.54, 1.54),
            jump: input.jump,
            descend: input.descend,
            sprint: input.sprint,
        }
    }
}

pub(crate) type Strides = [Option<Controls>; 3];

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
        self.player_strides(world, player, actor, &[None; 3], |_, _, _, _| {})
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
        strides: &Strides,
        mut observe: impl FnMut(usize, &mut World, &Player, bool),
    ) -> Option<[Effort; 3]> {
        let latest = Controls::from(self);
        player.yaw = latest.yaw;
        player.pitch = latest.pitch;
        player.slot = usize::from(self.slot);
        if !Self::can_stride(actor) {
            return None;
        }
        let efforts = std::array::from_fn(|i| {
            let controls = strides[i].unwrap_or(latest);
            player.yaw = controls.yaw;
            player.pitch = controls.pitch;
            let grounded = player.grounded();
            let effort = actor.move_player(
                world,
                player,
                controls.movement.map(f32::from),
                controls.jump,
                controls.descend,
                controls.sprint,
            );
            observe(i, world, player, !grounded && player.grounded());
            effort
        });
        // An edit still uses the aim that arrived with its action edge.
        player.yaw = latest.yaw;
        player.pitch = latest.pitch;
        Some(efforts)
    }
}

#[cfg(test)]
mod combat;
