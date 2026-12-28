//! Draw exactly the movement samples sent on this connection. Each ordered
//! reply retires the covered predictions. Only discrepancies need visual correction.
use glam::{Vec2, Vec3, Vec3Swizzles};
use rustcraft_net::{Input, TICK_DURATION};
use rustcraft_survival::{alchemy::Effect, life::Explorer};
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::collections::VecDeque;
use web_time::Instant;

const MAX_RECOVERY_TICKS: f32 = (2 * crate::connection::MAX_PENDING) as f32;

struct Sample {
    input: Input,
    expected: Option<Player>,
}

// Share horizontal speed between input and corrections. Adding an eased
// correction on top of a full-speed step creates a visible burst.
struct Travel {
    at: Instant,
    from: Vec2,
    stride: f32,
}

impl Travel {
    fn position(&self, now: Instant, goal: Vec2) -> Vec2 {
        // Without a sampled stride (for example on newly loaded terrain)
        // the destination itself follows the eased correction below.
        if self.stride == 0. {
            return goal;
        }
        let ticks = now
            .saturating_duration_since(self.at)
            .div_duration_f32(TICK_DURATION);
        let delta = goal - self.from;
        // Follow a normal correction at the actual stride. If more than
        // four ticks behind, allow up to 5% extra for gradual recovery.
        let gap = delta.length();
        let stride = (gap / 4.).clamp(self.stride, self.stride * 1.05);
        // Even a tiny partial step into a wall must converge within two
        // input windows after the destination stops changing.
        let distance = stride.max(gap / MAX_RECOVERY_TICKS) * ticks;
        self.from + delta.clamp_length_max(distance)
    }
}

struct Path {
    travel: Travel,
    drawn: Instant,
    at: Instant,
    from_y: f32,
    to: Player,
    correction: Vec3,
    correction_seconds: f32,
    corrected: Instant,
}

fn correction_seconds(delta: Vec3, stride: f32) -> f32 {
    let tick = TICK_DURATION.as_secs_f32();
    let base = (delta.length() * 1.5 / 8.).clamp(3. * tick, 5. * tick);
    if stride == 0. {
        return base;
    }
    // Smoothstep peaks at 1.5 times its average speed. Give a correction
    // opposing a turn enough time to stay within the sampled stride.
    // Fix the duration on receipt so another turn can't retime it mid-step.
    let horizontal = 1.5 * tick * delta.xz().length() / stride;
    base.max(horizontal.min(MAX_RECOVERY_TICKS * tick))
}

impl Path {
    fn residual(&self, now: Instant) -> Vec3 {
        let age = now.saturating_duration_since(self.corrected);
        let t = (age.as_secs_f32() / self.correction_seconds).min(1.);
        self.correction * (1. - t * t * (3. - 2. * t))
    }

    fn height(&self, now: Instant) -> f32 {
        let age = now.saturating_duration_since(self.at);
        let t = age.div_duration_f32(TICK_DURATION).min(1.);
        self.from_y + (self.to.feet[1] - self.from_y) * t
    }

    fn position(&self, now: Instant) -> Vec3 {
        let to = Vec3::from(self.to.feet);
        let correction = self.residual(now);
        let ground = self.travel.position(now, to.xz() + correction.xz());
        Vec3::new(ground.x, self.height(now) + correction.y, ground.y)
    }
}

#[derive(Default)]
pub(super) struct Motion {
    pending: VecDeque<Sample>,
    path: Option<Path>,
    confirmed: Vec3,
    craft: Option<u64>,
    tick: u64,
}

impl Motion {
    pub fn position(&mut self, now: Instant) -> Option<Vec3> {
        let path = self.path.as_mut()?;
        path.drawn = now;
        Some(path.position(now))
    }

    pub fn sent(
        &mut self,
        at: Instant,
        input: Input,
        turned: Option<Instant>,
        actor: &Explorer,
        world: &mut World,
    ) {
        let expected = self.path.as_mut().and_then(|path| {
            let next = preview(path.to, input, actor, world, self.pending.len())?;
            let old = Vec3::from(path.to.feet);
            let goal = Vec3::from(next.feet).xz();
            let stride = old.xz().distance(goal);
            // A timer can fire just after a draw that already displayed
            // the previous endpoint. Don't backdate motion into that draw.
            let earliest = path.drawn.max(path.travel.at);
            let at = at.max(earliest);
            if stride > 0. {
                // A turn may have waited for a free slot. Begin at the key
                // change, never before the latest draw. Spread a shortened
                // first step over the remaining time to avoid a pause.
                let start = turned.unwrap_or(at).clamp(earliest, at);
                let from = path.position(start).xz();
                let stride = if turned.is_some() {
                    let ticks = 1. + (at - start).div_duration_f32(TICK_DURATION);
                    stride.min(from.distance(goal) / ticks)
                } else {
                    stride
                };
                path.travel = Travel {
                    at: start,
                    from,
                    stride,
                };
            }
            // An early turn can arrive partway through a jump.
            path.from_y = path.height(at);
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
        let retired = self.pending.len().saturating_sub(pending);
        let expected = self
            .pending
            .drain(..retired)
            .next_back()
            .and_then(|sample| sample.expected);
        // An exit onto the platform can be shorter than the warp threshold.
        // Retain the input queue but never ease a walk from a seat or vice versa.
        let craft = match actor.mount {
            Some(rustcraft_survival::life::Ride::Craft(id)) => Some(id),
            _ => None,
        };
        let expected = if std::mem::replace(&mut self.craft, craft) != craft {
            self.path = None;
            None
        } else {
            expected
        };
        let at = Vec3::from(confirmed.feet);
        let error = at - expected.map_or(self.confirmed, |p| p.feet.into());
        let gap = tick.wrapping_sub(self.tick);
        self.confirmed = at;
        self.tick = tick;
        let mut end = confirmed;
        // Preserve ordinary jumps at matching elevations. Sprint jumps
        // also carry Soul Speed, but require an exact launch and position
        // match. Any new or corrected impulse overrides prediction.
        if let Some(predicted) = expected
            && predicted.feet[1] == confirmed.feet[1]
            && predicted.swimming == confirmed.swimming
            && predicted.launch_velocity() == confirmed.launch_velocity()
            && (confirmed.launch_velocity().is_none() || predicted.feet == confirmed.feet)
        {
            end = predicted;
            end.feet = confirmed.feet;
        }
        // Reapply only continuous movement on a copy. Discrete actions, chat,
        // inventory and world edits are never resubmitted or simulated here.
        for (elapsed, sample) in self.pending.iter_mut().enumerate() {
            sample.expected = preview(end, sample.input, actor, world, elapsed);
            if let Some(next) = sample.expected {
                end = next;
            }
        }

        let to = Vec3::from(end.feet);
        let reset = |from: Vec3| Path {
            travel: Travel {
                at: now,
                from: from.xz(),
                stride: from.xz().distance(to.xz()),
            },
            drawn: now,
            at: now,
            from_y: from.y,
            to: end,
            corrected: now,
            correction: Vec3::ZERO,
            correction_seconds: TICK_DURATION.as_secs_f32(),
        };
        let Some(path) = &mut self.path else {
            self.path = Some(reset(to));
            return;
        };
        // Check for a warp against the acknowledged sample, since the
        // latest view can be several ticks ahead on a long connection.
        let old = Vec3::from(path.to.feet);
        let shift = to - old;
        // A stroke can have replaced the previously drawn position with a
        // solid. A late patch can arrive after the position correction.
        let embedded = || {
            let mut shown = confirmed;
            shown.feet = path.position(now).to_array();
            shown.obstructed_by_edit(world)
        };
        if error.length_squared() > 4. * gap.clamp(1, 5) as f32 || embedded() {
            *path = reset(to);
        } else if expected.is_none() && self.pending.iter().all(|s| s.expected.is_none()) {
            *path = reset(path.position(now));
        } else {
            if shift != Vec3::ZERO {
                let mut remaining = path.residual(now) - shift;
                if shift.xz() != Vec2::ZERO {
                    let shown = path.position(now).xz();
                    path.travel.from = shown;
                    path.travel.at = now;
                    // A correction behind an unfinished turn should ease in
                    // so a late reply never immediately reverses the camera.
                    // Otherwise use the new destination at the same speed.
                    let reversing = (old.xz() - shown).dot(to.xz() - shown) < 0.;
                    if !reversing && path.travel.stride > 0. {
                        remaining = Vec3::Y * remaining.y;
                    }
                }
                path.correction = remaining;
                path.correction_seconds = correction_seconds(remaining, path.travel.stride);
                path.corrected = now;
                path.from_y += shift.y;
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
    elapsed: usize,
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
    // A pending stroke can straddle the end of Grace or a simultaneous
    // movement penalty. Expire each dose independently on the prediction
    // copy, including during replay. Never age the acknowledged frame.
    let expired = |d: &rustcraft_survival::alchemy::Dose| {
        usize::from(d.ticks) <= elapsed
            && matches!(
                d.effect,
                Effect::DolphinsGrace
                    | Effect::Levitation
                    | Effect::SlowFalling
                    | Effect::Speed
                    | Effect::Slowness
                    | Effect::JumpBoost
                    | Effect::Weaving
            )
    };
    let mut predicted;
    let actor = if actor.gear.effects.iter().any(expired) {
        predicted = actor.clone();
        predicted.gear.effects.retain(|d| !expired(d));
        &predicted
    } else {
        actor
    };
    input.step_player(world, &mut player, actor)?;
    // Only the server can confirm a relocation after a void fall.
    (at.distance_squared(player.feet.into()) <= 4.).then_some(player)
}

#[cfg(test)]
mod tests;
