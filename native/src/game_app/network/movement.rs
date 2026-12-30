//! Render continuous controls independently from the send cadence. Match the
//! simulated step, retire its samples and replay only unresolved movement.
use super::super::play::STEPS_PER_TICK;
use glam::{Vec2, Vec3, Vec3Swizzles};
use rustcraft_net::{Input, TICK_DURATION};
use rustcraft_survival::{alchemy::Effect, life::Explorer};
use rustcraft_voxel::{ChunkPos, World, player::Player};
use std::collections::VecDeque;
use web_time::Instant;

const MAX_RECOVERY_TICKS: f32 = (2 * crate::connection::MAX_PENDING) as f32;

// At most one forthcoming stride can be visible before a send slot opens.
// This is never an action queue or a source of authoritative position.
struct Draft {
    input: Input,
    base: Player,
}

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
    // Last actual step, even after reaching the end of the draw path.
    // The camera may already be turning while earlier steps are in flight.
    heading: Vec2,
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
    stop: Option<Vec2>,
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
    // Smoothstep peaks at 1.5 times its average speed. A missed step
    // followed by two merged turns can leave a two-stride offset. Keep
    // half the walking speed available for the new heading while easing
    // it out. Cap this allowance at six ticks (two strides at half
    // speed) so a longer interruption still recovers at the usual rate.
    let at_speed = 1.5 * tick * delta.xz().length() / stride;
    let turning = (2. * at_speed).min(6. * tick);
    base.max(turning)
        .max(at_speed.min(MAX_RECOVERY_TICKS * tick))
}

impl Path {
    // An unfinished turn can aim past the physical endpoint. Keep that
    // extra travel out of solid terrain. Only trim it when a new segment
    // has already captured the visible pose, so no draw jumps on receipt.
    fn bound_lead(&mut self, now: Instant, world: &World) {
        let lead = self.residual(now).xz();
        if lead == Vec2::ZERO || self.travel.stride == 0. {
            return;
        }
        let [x, y, z] = self.to.feet;
        if !self
            .to
            .can_occupy_loaded_at(world, [x + lead.x, y, z + lead.y])
        {
            self.correction.x = 0.;
            self.correction.z = 0.;
        }
    }

    fn resume(&mut self, now: Instant) {
        self.travel.from = self.position(now).xz();
        self.travel.at = now;
        self.correction.x = 0.;
        self.correction.z = 0.;
        self.stop = None;
    }

    // A discarded preview, a different sampled action or a change in aim
    // can replace the endpoint partway through a stride. Start from the
    // last visible frame. Only position() adds the vertical correction.
    fn discard_preview(&mut self, at: Instant, draft: Draft) {
        let at = at.max(self.drawn).max(self.travel.at);
        self.travel.from = self.position(at).xz();
        self.travel.at = at;
        self.from_y = self.height(at);
        self.at = at;
        self.to = draft.base;
    }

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
        let mut goal = to.xz() + correction.xz();
        // During a quick turn the camera may be aiming beyond the
        // physical endpoint. If that endpoint already gives us half a
        // stride, aim there. Otherwise use the offset that survives
        // two ticks so it cannot recede before a delayed repeat.
        let delta = goal - self.travel.from;
        if self.travel.stride > 0. && delta.dot(correction.xz()) > 0. {
            let heading = self.travel.heading;
            let toward = to.xz() - self.travel.from;
            let until = self.travel.at + TICK_DURATION * 2;
            let next =
                if heading != Vec2::ZERO && toward.dot(heading) >= heading.length_squared() * 0.5 {
                    to.xz()
                } else if now < until {
                    to.xz() + self.residual(until).xz()
                } else {
                    goal
                };
            if (next - self.travel.from).dot(delta) > 0. {
                // If a late receipt puts the physical step behind the
                // camera, spend half the remaining lead on the turn.
                // Keep the other half for recovery when input stops.
                goal = if toward.dot(heading) < 0. && delta.dot(heading) > 0. {
                    self.travel.from + (next - self.travel.from) * 0.5
                } else {
                    next
                };
            }
        }
        let ground = self.travel.position(now, self.stop.unwrap_or(goal));
        Vec3::new(ground.x, self.height(now) + correction.y, ground.y)
    }
}

#[derive(Default)]
pub(super) struct Motion {
    #[cfg(feature = "interaction-trace")]
    trace: crate::interaction::Walk,
    pending: VecDeque<Sample>,
    draft: Option<Draft>,
    path: Option<Path>,
    confirmed: Vec3,
    host: Option<Player>,
    rocket_boost: u8,
    held: Input,
    sampled_at: Option<u64>,
    held_since: u64,
    craft: Option<u64>,
    tick: u64,
}

impl Motion {
    pub fn sampled_at(&mut self, tick: u64) {
        self.sampled_at = Some(tick);
    }

    pub fn correct(&mut self) {
        self.path = None;
        self.draft = None;
    }

    // Show a direction change immediately, including behind a full send
    // window. Draw cadence cannot create additional steps. A quick tap
    // or reversal stays latched just like the sender's input buffer.
    pub fn live(&mut self, now: Instant, input: Input, actor: &Explorer, world: &mut World) {
        #[cfg(feature = "interaction-trace")]
        self.trace.control(input);
        let sent = self.pending.back().map_or(self.held, |s| s.input);
        let current = self.draft.as_ref().map_or(sent, |d| d.input);
        // A released jump still owns its first stride. A new direction
        // can change that preview while the sender waits for a reply.
        let mut input = input;
        if input.movement != [0, 0] && !sent.jump {
            input.jump |= current.jump;
        }
        if same_controls(current, input) {
            return;
        }
        let resting = |i: Input| i.movement == [0, 0] && !i.jump;
        if resting(input) && (resting(sent) || current.jump || current.movement != sent.movement) {
            return;
        }
        self.cancel_draft(now);
        if resting(input) || same_controls(sent, input) {
            return;
        }
        let Some(path) = &self.path else { return };
        let base = path.to;
        let input = movement_only(input);
        if self.advance(now, input, Some(now), actor, world).is_some() {
            self.draft = Some(Draft { input, base });
        }
    }

    // A menu can consume a tap before the next send. Remove only
    // that unsent step, retaining the host and all in-flight samples.
    pub fn cancel_draft(&mut self, now: Instant) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let Some(path) = &mut self.path else { return };
        path.discard_preview(now, draft);
    }

    pub fn predicted_player(&self) -> Option<Player> {
        self.path.as_ref().map(|path| path.to)
    }

    #[cfg(test)]
    pub fn predicted_feet(&self) -> Option<[f32; 3]> {
        self.predicted_player().map(|p| p.feet)
    }

    // A peer mesh is built while processing the snapshot, before the
    // camera records the frame. Reading it must not advance the draw clock.
    pub fn preview_position(&self, now: Instant) -> Option<Vec3> {
        self.path.as_ref().map(|path| path.position(now))
    }

    pub fn position(&mut self, now: Instant) -> Option<Vec3> {
        let path = self.path.as_mut()?;
        path.drawn = now;
        let position = path.position(now);
        #[cfg(feature = "interaction-trace")]
        self.trace.draw(position);
        Some(position)
    }

    pub fn sent_sample(
        &mut self,
        at: Instant,
        sample: crate::connection::SampledInput,
        actor: &Explorer,
        world: &mut World,
    ) {
        if sample.before_motion
            && let Some(draft) = &mut self.draft
        {
            // This packet precedes the visible stride. Advance its starting
            // pose, then resample the unsent step against current support.
            // Only the stationary action belongs to the pending queue.
            let input = movement_only(sample.input);
            let expected = preview(draft.base, input, actor, world, self.pending.len());
            self.pending.push_back(Sample { input, expected });
            if let Some(base) = expected {
                draft.base = base;
            }
            // A vertical launch has now moved into the pending queue.
            // Preview only the remaining direction from that height.
            if input.jump {
                draft.input.jump = false;
            }
            let Draft { input, base } = *draft;
            if self.advance(at, input, None, actor, world).is_some() {
                self.draft = Some(Draft { input, base });
            }
        } else {
            self.sent(at, sample.input, sample.turned, actor, world);
        }
    }

    fn sent(
        &mut self,
        at: Instant,
        input: Input,
        turned: Option<Instant>,
        actor: &Explorer,
        world: &mut World,
    ) {
        let input = movement_only(input);
        let expected = self.advance(at, input, turned, actor, world);
        self.pending.push_back(Sample { input, expected });
    }

    // When a stop follows a repeated control it can cancel that last
    // stride in the host's input buffer. A fresh tap always survives.
    fn before_repeat(&self, input: Input) -> Option<Vec2> {
        if input.movement != [0, 0] {
            return None;
        }
        let mut recent = self.pending.iter().rev();
        let last = recent.next()?.input;
        if last.movement == [0, 0] {
            return None;
        }
        let (prior, base) = match recent.next() {
            Some(sample) => (sample.input, sample.expected.as_ref()),
            None => (self.held, self.host.as_ref()),
        };
        let feet = base?.feet;
        same_controls(prior, last).then(|| Vec3::from(feet).xz())
    }

    fn advance(
        &mut self,
        at: Instant,
        input: Input,
        turned: Option<Instant>,
        actor: &Explorer,
        world: &mut World,
    ) -> Option<Player> {
        let previous = self.before_repeat(input);
        let draft = self.draft.take();
        self.path.as_mut().and_then(|path| {
            // Always resample collision and aim from the last sent step.
            // Keep an unchanged preview on its original animation clock.
            let base = draft.as_ref().map_or(path.to, |d| d.base);
            let next = preview(base, input, actor, world, self.pending.len());
            if let Some(draft) = draft {
                if let Some(step) = next
                    && same_controls(draft.input, input)
                    && step.feet == path.to.feet
                {
                    path.to = step;
                    return next;
                }
                path.discard_preview(at, draft);
            }
            let next = next?;
            let old = Vec3::from(path.to.feet);
            let goal = Vec3::from(next.feet).xz();
            let stride = old.xz().distance(goal);
            // A timer can fire just after a draw that already displayed
            // the previous endpoint. Don't backdate motion into that draw.
            let earliest = path.drawn.max(path.travel.at);
            let at = at.max(earliest);
            if stride > 0. || input.movement != [0, 0] {
                if path.stop.is_some() {
                    path.resume(at);
                }
            } else if let Some(before) = previous
                && path.travel.stride > 0.
                && next.grounded()
                && at.saturating_duration_since(path.at) < TICK_DURATION / 2
            {
                // A release in the first half of the repeat is more
                // likely to share its tick. Stop at the preceding step
                // or the point already shown. Keep physics unchanged.
                let shown = path.position(at).xz();
                let direction = goal - before;
                // The camera can already be past both endpoints after a
                // late reversal. A release must not extend that lead.
                if direction != Vec2::ZERO {
                    path.stop = Some(if (before - shown).dot(direction) > 0. {
                        before
                    } else {
                        shown
                    });
                }
            }
            if stride > 0. {
                // A turn may have waited for a free slot. Begin at the key
                // change, never before the latest draw. Spread a shortened
                // first step over the remaining time to avoid a pause.
                let start = turned.unwrap_or(at).clamp(earliest, at);
                let from = path.position(start).xz();
                let stride = if turned.is_some() {
                    let ticks = 1. + (at - start).div_duration_f32(TICK_DURATION);
                    let delta = goal - old.xz();
                    let residual = path.residual(start);
                    let remaining = goal + residual.xz() - from;
                    if remaining.dot(delta) < stride * stride * 0.5 {
                        // With a one-step lead the new endpoint can fall
                        // exactly on the camera. Reserve half a stride for
                        // the visible turn, even if only a fraction of a
                        // milliblock remains. The physical endpoint stays put.
                        let offset = from + delta * 0.5 - goal;
                        let stride = stride * 0.5;
                        path.correction = Vec3::new(offset.x, residual.y, offset.y);
                        // Spend the first stride turning away from the
                        // old heading before easing back to the actual step.
                        path.corrected = start + TICK_DURATION;
                        path.correction_seconds = correction_seconds(path.correction, stride);
                        stride / ticks
                    } else {
                        stride.min(remaining.length() / ticks)
                    }
                } else {
                    stride
                };
                path.travel = Travel {
                    at: start,
                    from,
                    stride,
                    heading: goal - old.xz(),
                };
            }
            // An early turn can arrive partway through a jump.
            path.from_y = path.height(at);
            path.to = next;
            path.at = at;
            if stride > 0. {
                path.bound_lead(at, world);
            }
            Some(next)
        })
    }

    fn retire(
        &mut self,
        tick: u64,
        retired: usize,
        actor: &Explorer,
        world: &mut World,
    ) -> Option<Player> {
        let gap = tick.saturating_sub(self.tick);
        let sampled = self.sampled_at.take().unwrap_or(tick);
        let mut merged = rustcraft_net::InputBuffer::from(self.held);
        let mut last = None;
        for sample in self.pending.drain(..retired) {
            // Match the host's tap latching if press and release share
            // this tick. Subsequent missed ticks use only held controls.
            if retired > 1 {
                merged.push(sample.input);
            }
            last = Some(sample);
        }
        // A batch of redundant controls is one simulation sample. If a
        // delayed input missed a tick, replay the old held controls first.
        // Compare like-for-like even when reading a response several ticks
        // after its action. Long stalls have no reliable prediction history.
        last.and_then(|sample| {
            let predicted = if retired == 1 && gap == 1 {
                sample.expected
            } else if gap > 0 && gap <= crate::connection::MAX_PENDING as u64 {
                let applied = if retired > 1 {
                    merged.sample()
                } else {
                    sample.input
                };
                self.host.and_then(|mut host| {
                    // The reply's timer is already past these strides. Start
                    // with the boost that belonged to the old host position.
                    let mut boost = self.rocket_boost;
                    for step in self.tick + 1..=tick {
                        let (held, since) = if step == sampled {
                            (applied, sampled)
                        } else if step > sampled {
                            (sample.input, sampled)
                        } else {
                            (self.held, self.held_since)
                        };
                        let controls = if step.saturating_sub(since) > 5 {
                            Input {
                                yaw: held.yaw,
                                pitch: held.pitch,
                                slot: held.slot,
                                ..Default::default()
                            }
                        } else {
                            held
                        };
                        host = preview_step(host, controls, actor, world, 0, boost)?;
                        boost = if host.gliding() {
                            boost.saturating_sub(STEPS_PER_TICK as u8)
                        } else {
                            0
                        };
                    }
                    Some(host)
                })
            } else {
                None
            };
            self.held = sample.input;
            self.held_since = sampled;
            predicted
        })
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
        let gap = tick.saturating_sub(self.tick);
        let expected = self.retire(tick, retired, actor, world);
        let stood_up = self.host.is_some_and(|old| old.prone()) && !confirmed.prone();
        self.host = Some(confirmed);
        self.rocket_boost = actor.rocket_boost;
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
        #[cfg(feature = "interaction-trace")]
        if expected.is_some() {
            crate::interaction::mark(
                "reconcile",
                (error.length() * 1_000.).round() as u64,
                retired as u64,
            );
        }
        self.confirmed = at;
        self.tick = tick;
        let mut end = confirmed;
        // Velocity, ground contact, ice carry and launch all come from
        // the same host step. Equal elevation never proves equal velocity.
        let impulse = confirmed.launch_velocity().is_some()
            && confirmed.launch_velocity() != expected.and_then(|p| p.launch_velocity());
        // Reapply only continuous movement on a copy. Discrete actions, chat,
        // inventory and world edits are never resubmitted or simulated here.
        for (elapsed, sample) in self.pending.iter_mut().enumerate() {
            sample.expected = preview(end, sample.input, actor, world, elapsed);
            if let Some(next) = sample.expected {
                end = next;
            }
        }

        if let Some(draft) = &mut self.draft {
            draft.base = end;
            if let Some(next) = preview(end, draft.input, actor, world, self.pending.len()) {
                end = next;
            } else {
                self.draft = None;
            }
        }

        let to = Vec3::from(end.feet);
        let reset = |from: Vec3| Path {
            travel: Travel {
                at: now,
                from: from.xz(),
                stride: from.xz().distance(to.xz()),
                heading: Vec2::ZERO,
            },
            stop: None,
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
            let mut shown = if end.prone() { end } else { confirmed };
            shown.feet = path.position(now).to_array();
            shown.obstructed_by_edit(world)
                || stood_up && !end.prone() && !shown.can_occupy_loaded_at(world, shown.feet)
        };
        if impulse
            || gap > crate::connection::MAX_PENDING as u64
            || error.length_squared() > 4. * gap.clamp(1, 5) as f32
            || embedded()
        {
            *path = reset(to);
        } else if expected.is_none() && self.pending.iter().all(|s| s.expected.is_none()) {
            *path = reset(path.position(now));
        } else {
            // The allowance for a turn protects a held key. After the
            // host confirms a stop, start at the visible position and
            // let the ordinary speed limit finish the correction. Keep
            // the vertical path and any new, unsent turn intact.
            let neutral =
                self.held.movement == [0, 0] && self.draft.is_none() && path.travel.stride > 0.;
            let stopped = (path.stop.is_some() || neutral)
                && self.pending.iter().all(|s| s.input.movement == [0, 0]);
            if stopped && (path.stop.is_some() || path.correction.xz() != Vec2::ZERO) {
                path.resume(now);
            }
            if shift != Vec3::ZERO {
                let mut remaining = path.residual(now) - shift;
                let mut opposing = false;
                if shift.xz() != Vec2::ZERO {
                    let shown = path.position(now).xz();
                    path.travel.from = shown;
                    path.travel.at = now;
                    // A correction behind an unfinished turn should ease in
                    // so a late reply never immediately reverses the camera.
                    // Otherwise use the new destination at the same speed.
                    let reversing = (old.xz() - shown).dot(to.xz() - shown) < 0.;
                    // Once the camera reaches its endpoint, the old delta
                    // can be zero. Use the actual step to recognize a late
                    // correction against a still-held key. Let the next
                    // sample advance before easing the correction.
                    let moving = self
                        .draft
                        .as_ref()
                        .map(|s| s.input.movement)
                        .or_else(|| self.pending.back().map(|s| s.input.movement))
                        .unwrap_or(self.held.movement)
                        != [0, 0];
                    opposing = moving && (to.xz() - shown).dot(path.travel.heading) < 0.;
                    if (stopped || (!reversing && !opposing)) && path.travel.stride > 0. {
                        remaining = Vec3::Y * remaining.y;
                    }
                }
                path.correction = remaining;
                path.correction_seconds = correction_seconds(remaining, path.travel.stride);
                path.corrected = if opposing { now + TICK_DURATION } else { now };
                path.from_y += shift.y;
            }
            path.to = end;
            if shift.xz() != Vec2::ZERO {
                path.bound_lead(now, world);
            }
        }
    }
}

fn same_controls(a: Input, b: Input) -> bool {
    a.movement == b.movement && a.jump == b.jump && a.descend == b.descend && a.sprint == b.sprint
}

fn movement_only(input: Input) -> Input {
    Input {
        edit: None,
        command: None,
        ..input
    }
}

fn preview(
    player: Player,
    input: Input,
    actor: &Explorer,
    world: &mut World,
    elapsed: usize,
) -> Option<Player> {
    let boost = if player.gliding() {
        let steps = elapsed * STEPS_PER_TICK as usize;
        usize::from(actor.rocket_boost).saturating_sub(steps) as u8
    } else {
        0
    };
    preview_step(player, input, actor, world, elapsed, boost)
}

fn preview_step(
    mut player: Player,
    input: Input,
    actor: &Explorer,
    world: &mut World,
    elapsed: usize,
    boost: u8,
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
    // The host samples thrust once for all three strides before it
    // applies effort. A changing, still-active timer needs no copy.
    let actor =
        if (boost == 0) != (actor.rocket_boost == 0) || actor.gear.effects.iter().any(expired) {
            predicted = actor.clone();
            predicted.rocket_boost = boost;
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
