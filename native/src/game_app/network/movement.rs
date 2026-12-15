//! Draw exactly the movement samples sent on this connection. Each ordered
//! reply replaces one prediction. Only discrepancies need visual correction.
use glam::Vec3;
use rustcraft_net::{Input, TICK_DURATION};
use rustcraft_survival::life::Explorer;
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::collections::VecDeque;
use web_time::Instant;

struct Sample {
    input: Input,
    expected: Option<Player>,
}

struct Path {
    at: Instant,
    from: Vec3,
    to: Player,
    correction: Vec3,
    corrected: Instant,
}

impl Path {
    fn residual(&self, now: Instant) -> Vec3 {
        let age = now.saturating_duration_since(self.corrected);
        // Ease in and out so a late correction doesn't start or stop abruptly.
        // Give larger errors more time, but bound the interval. Otherwise
        // successive missed ticks can keep pushing recovery further away.
        let tick = TICK_DURATION.as_secs_f32();
        let duration = (self.correction.length() * 1.5 / 8.).clamp(3. * tick, 5. * tick);
        let t = (age.as_secs_f32() / duration).min(1.);
        self.correction * (1. - t * t * (3. - 2. * t))
    }

    fn position(&self, now: Instant) -> Vec3 {
        let age = now.saturating_duration_since(self.at);
        let t = age.div_duration_f32(TICK_DURATION).min(1.);
        self.from + (Vec3::from(self.to.feet) - self.from) * t + self.residual(now)
    }
}

#[derive(Default)]
pub(super) struct Motion {
    pending: VecDeque<Sample>,
    path: Option<Path>,
    confirmed: Vec3,
    tick: u64,
}

impl Motion {
    pub fn position(&self, now: Instant) -> Option<Vec3> {
        self.path.as_ref().map(|path| path.position(now))
    }

    pub fn sent(&mut self, at: Instant, input: Input, actor: &Explorer, world: &mut World) {
        let expected = self.path.as_mut().and_then(|path| {
            let next = preview(path.to, input, actor, world)?;
            path.from = path.to.feet.into();
            path.to = next;
            path.at = at;
            Some(next)
        });
        self.pending.push_back(Sample { input, expected });
    }

    pub fn receive(
        &mut self,
        now: Instant,
        tick: u64,
        confirmed: Player,
        pending: usize,
        actor: &Explorer,
        world: &mut World,
    ) {
        // After changing dimensions some replies may belong to the old scene.
        let expected = if self.pending.len() > pending {
            self.pending.pop_front().and_then(|sample| sample.expected)
        } else {
            None
        };
        let at = Vec3::from(confirmed.feet);
        let error = at - expected.map_or(self.confirmed, |p| p.feet.into());
        let gap = tick.wrapping_sub(self.tick);
        self.confirmed = at;
        self.tick = tick;
        let mut end = confirmed;
        // Vertical velocity and grounding aren't serialized. Carry them over
        // only when the server agrees with the predicted elevation.
        if let Some(predicted) = expected
            && predicted.feet[1] == confirmed.feet[1]
        {
            end = predicted;
            end.feet = confirmed.feet;
        }
        // Reapply only continuous movement on a copy. Discrete actions, chat,
        // inventory and world edits are never resubmitted or simulated here.
        for sample in &mut self.pending {
            sample.expected = preview(end, sample.input, actor, world);
            if let Some(next) = sample.expected {
                end = next;
            }
        }

        let to = Vec3::from(end.feet);
        let reset = |from| Path {
            at: now,
            from,
            to: end,
            corrected: now,
            correction: Vec3::ZERO,
        };
        let Some(path) = &mut self.path else {
            self.path = Some(reset(to));
            return;
        };
        // Check for a warp against the acknowledged sample, since the
        // latest view can be several ticks ahead on a long connection.
        let shift = to - Vec3::from(path.to.feet);
        if error.length_squared() > 4. * gap.clamp(1, 5) as f32 {
            *path = reset(to);
        } else if expected.is_none() && self.pending.iter().all(|s| s.expected.is_none()) {
            *path = reset(path.position(now));
        } else {
            if shift != Vec3::ZERO {
                // Keep the current input's direction and phase. Bleed off a
                // small error separately, even through a reversal or stop.
                path.correction = path.residual(now) - shift;
                path.corrected = now;
                path.from += shift;
            }
            path.to = end;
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
