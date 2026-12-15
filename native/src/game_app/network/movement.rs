//! Render one request ahead of the last reply. A silent link can never keep
//! walking the player, and no predicted position is sent back to the host.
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
}

impl Motion {
    pub fn position(&self, now: Instant) -> Vec3 {
        let t = (now.duration_since(self.received).as_secs_f32() / self.duration).min(1.);
        self.from + (Vec3::from(self.to.feet) - self.from) * t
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
        let mut to = confirmed;
        let mut duration = INTERVAL;
        if let Some(last) = previous
            && tick.wrapping_sub(last.tick) == 1
            && now.duration_since(last.received) < TICK_DURATION * 3
            && at.distance_squared(last.to.feet.into()) < 1.
            // Several queued replies may be drained in a single render pass.
            // Don't sweep through their whole backlog on the next draw.
            && at.distance_squared(last.position(now)) < 1.
        {
            // Start at the old path's current point, even if a reply came early.
            from = last.position(now);
            // Follow the host's tick cadence rather than restarting the clock
            // on every packet. Gradually correct clock drift and bound catch-up.
            let elapsed = now.duration_since(last.received).as_secs_f32();
            let remaining = last.duration + TICK - elapsed;
            duration = (remaining + (INTERVAL - remaining) / 8.).clamp(TICK * 0.75, TICK * 1.5);

            // Vertical velocity and grounding aren't serialized. Carry them
            // forward only if the server agrees with the predicted elevation.
            if last.to.feet[1] == confirmed.feet[1] {
                to = last.to;
                to.feet = confirmed.feet;
            }
        }

        // The private action state driving reduced movement isn't replicated.
        // In that case, or while terrain streams in, blend confirmed poses only.
        let [x, _, z] = at.floor().as_ivec3().to_array();
        if actor.weapon_pose.is_none()
            && [-2, 2].into_iter().all(|dx| {
                [-2, 2]
                    .into_iter()
                    .all(|dz| world.loaded(ChunkPos::at(x + dx, z + dz)).is_some())
            })
        {
            // Clear stored momentum on a movement lock or a simulated void
            // respawn. Only a server reply can confirm a relocation.
            if input.step_player(world, &mut to, actor).is_none()
                || at.distance_squared(to.feet.into()) > 4.
            {
                to = confirmed;
            }
        } else {
            to = confirmed;
        }
        Self {
            tick,
            received: now,
            duration,
            from,
            to,
        }
    }
}

#[cfg(test)]
mod tests;
