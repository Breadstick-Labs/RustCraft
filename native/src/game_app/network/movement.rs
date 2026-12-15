//! Render the outstanding request. If one reply is late, the host continues
//! held controls. Preview at most one such extra tick, then stop.
use glam::Vec3;
use rustcraft_net::{Input, TICK_DURATION};
use rustcraft_survival::life::Explorer;
use rustcraft_voxel::{ChunkPos, World, player::Player};
use web_time::Instant;

const TICK: f32 = TICK_DURATION.as_secs_f32();
// Leave a little of the step to draw if the next reply is a few ms late.
const INTERVAL: f32 = TICK * 1.25;

pub(super) struct Motion {
    tick: u64,
    received: Instant,
    duration: f32,
    from: Vec3,
    to: Player,
    held: Player,
}

impl Motion {
    pub fn position(&self, now: Instant) -> Vec3 {
        let elapsed = now.duration_since(self.received).as_secs_f32();
        let to = Vec3::from(self.to.feet);
        if elapsed <= self.duration {
            self.from + (to - self.from) * (elapsed / self.duration)
        } else {
            to + (Vec3::from(self.held.feet) - to) * ((elapsed - self.duration) / TICK).min(1.)
        }
    }

    pub fn receive(
        previous: Option<&Self>,
        now: Instant,
        tick: u64,
        confirmed: Player,
        input: Input,
        actor: &Explorer,
        world: &mut World,
    ) -> Self {
        let at = Vec3::from(confirmed.feet);
        let mut from = at;
        let mut start = confirmed;
        let mut matched = false;
        let mut duration = INTERVAL;
        let history = previous.and_then(|last| match tick.wrapping_sub(last.tick) {
            1 => Some((last, last.to, TICK)),
            2 => Some((last, last.held, 2. * TICK)),
            _ => None,
        });
        if let Some((last, expected, interval)) = history
            && now.duration_since(last.received) < TICK_DURATION * 3
            && at.distance_squared(expected.feet.into()) < 1.
            // Several queued replies may be drained in a single render pass.
            // Don't sweep through their whole backlog on the next draw.
            && at.distance_squared(last.position(now)) < 1.
        {
            // Start at the old path's current point, even if a reply came early.
            from = last.position(now);
            // Follow the host's tick cadence rather than restarting the clock
            // on every packet. Gradually correct clock drift and bound catch-up.
            let elapsed = now.duration_since(last.received).as_secs_f32();
            let remaining = last.duration + interval - elapsed;
            duration = (remaining + (INTERVAL - remaining) / 8.).clamp(TICK * 0.75, TICK * 1.5);

            // Vertical velocity and grounding aren't serialized. Carry them
            // forward only if the server agrees with the predicted elevation.
            matched = expected.feet == confirmed.feet;
            if expected.feet[1] == confirmed.feet[1] {
                start = expected;
                start.feet = confirmed.feet;
            }
        }

        let mut to = confirmed;
        let mut held = confirmed;
        if let Some(next) = preview(start, input, actor, world) {
            to = next;
            held = next;
            if matched
                && input.command.is_none()
                && (input.movement != [0, 0] || input.jump || actor.flying && input.descend)
            {
                held = preview(next, input, actor, world).unwrap_or(next);
            }
        }
        Self {
            tick,
            received: now,
            duration,
            from,
            to,
            held,
        }
    }
}

fn preview(
    mut player: Player,
    input: Input,
    actor: &Explorer,
    world: &mut World,
) -> Option<Player> {
    // Reduced movement depends on private action state. In that case, or
    // while nearby terrain streams in, blend confirmed poses only.
    let at = Vec3::from(player.feet);
    let [x, _, z] = at.floor().as_ivec3().to_array();
    if actor.weapon_pose.is_some()
        || ![-2, 2].into_iter().all(|dx| {
            [-2, 2]
                .into_iter()
                .all(|dz| world.loaded(ChunkPos::at(x + dx, z + dz)).is_some())
        })
    {
        return None;
    }
    input.step_player(world, &mut player, actor)?;
    // Only the server can confirm a relocation after a void fall.
    (at.distance_squared(player.feet.into()) <= 4.).then_some(player)
}

#[cfg(test)]
mod tests;
