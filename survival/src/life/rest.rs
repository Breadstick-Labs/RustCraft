//! Resolve bed use against the world as it exists now. Only the checkpoint
//! survives a save. Occupancy lasts for the connected player's current rest.
use super::{
    Activity, Aim, Block, Body, Cell, Creature, DAY, Explorer, Feedback, Life, Point, REST_TICKS,
    World, at, center,
};
use crate::progress::Mode;
use rustcraft_voxel::{machines::PressureBody, player::standing_on};

#[cfg(test)]
mod tests;

// The side used for waking must not overwrite the permanent checkpoint.
// Like activity and occupancy this belongs to the live session only.
#[derive(Clone, Debug)]
pub(super) struct StrawRest {
    foot: Cell,
    other_side: bool,
    pub(super) abandoned: bool,
}

pub(super) fn halves(world: &mut World, target: Cell) -> Option<(Cell, Cell)> {
    if target[0].unsigned_abs() >= 16_000_000
        || target[2].unsigned_abs() >= 16_000_000
        || !world.contains_y(target[1])
    {
        return None;
    }
    let block = at(world, target);
    if block == Block::Bed {
        // A single-cell bed is valid in early worlds.
        return Some((target, target));
    }
    let (partner, expected) = block.bed_partner(target)?;
    if at(world, partner) != expected {
        return None;
    }
    Some(if block.is_bed_head() {
        (target, partner)
    } else {
        (partner, target)
    })
}

fn near(feet: Point, p: Cell) -> bool {
    let c = center(p);
    (feet[0] - c[0]).abs() <= 3. && (feet[2] - c[2]).abs() <= 3. && (feet[1] - c[1]).abs() <= 2.
}

fn direction(head: Cell, foot: Cell) -> [i32; 2] {
    if head == foot {
        [0, -1]
    } else {
        [head[0] - foot[0], head[2] - foot[2]]
    }
}

// Start on the last side of approach and walk the perimeter. The surface
// test includes both the player's feet and head. Falling back to standing on
// the mattress also permits beds on narrow ledges in existing worlds.
fn exit(world: &mut World, head: Cell, foot: Cell, other_side: bool) -> Option<Point> {
    let [dx, dz] = direction(head, foot);
    let sign = if other_side { -1 } else { 1 };
    let count = i32::from(head != foot);
    let around = [
        (1, 0),
        (1, -count),
        (1, -count - 1),
        (0, -count - 1),
        (-1, -count - 1),
        (-1, -count),
        (-1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    for (side, along) in around {
        let x = head[0] + dx * along - dz * side * sign;
        let z = head[2] + dz * along + dx * side * sign;
        for below in 0..=2 {
            let y = head[1] - below;
            if at(world, [x, y, z]).is_bed() {
                break;
            }
            if let Some(p) = standing_on(world, [x, y, z])
                && p[1] <= head[1] as f32 + 0.5
            {
                return Some(p);
            }
        }
    }
    standing_on(world, head).or_else(|| standing_on(world, foot))
}

impl Explorer {
    pub fn take_wake_position(&mut self) -> Option<Point> {
        self.wake_position.take()
    }

    pub(crate) fn home_position(&mut self, world: &mut World) -> Point {
        if let Some(saved) = self.bed {
            if let Some((head, foot)) = halves(world, saved)
                && !at(world, head).is_straw_bed()
                && let Some(p) = exit(world, head, foot, self.bed_other_side)
            {
                return p;
            }
            self.bed = None;
        }
        rustcraft_voxel::player::Player::at_spawn(world).feet
    }
}

impl Life {
    fn consume_straw(&mut self, world: &mut World, head: Cell) {
        if let Some(rest) = self.straw_beds.remove(&head)
            && halves(world, head) == Some((head, rest.foot))
            && at(world, head).is_straw_bed()
        {
            self.change(world, head, Block::Air);
        }
    }

    pub(super) fn clear_abandoned_beds(&mut self, world: &mut World) {
        let abandoned: Vec<_> = self
            .straw_beds
            .iter()
            .filter_map(|(&head, rest)| rest.abandoned.then_some(head))
            .collect();
        for head in abandoned {
            self.consume_straw(world, head);
        }
    }

    /// End a session before disconnecting or changing worlds. A bed broken
    /// externally has already yielded its item and cannot be consumed again.
    pub fn leave_bed(&mut self, world: &mut World, actor: &mut Explorer) {
        if let Activity::Resting { head, .. } = actor.interaction.activity {
            actor.interaction.activity = Activity::Idle;
            self.consume_straw(world, head);
        }
    }

    pub(super) fn safe_to_rest(&self, head: Cell, actor: &Explorer) -> bool {
        if actor.mode == Mode::Creative {
            return true;
        }
        let [x, _, z] = center(head);
        let y = head[1] as f32;
        !self.entities.iter().any(|e| {
            let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                return false;
            };
            if e.health == 0
                || !(kind.hostile()
                    || kind == Creature::Pigman && self.pigman_angry_at(e.id, actor.owner))
            {
                return false;
            }
            let PressureBody::Creature { radius, height } = e.pressure_body() else {
                return false;
            };
            // Use the same changing envelope as collision checks. A head
            // can intrude from below, and feet exactly five blocks above
            // the bed remain a threat under the existing sleep rule.
            (e.at[0] - x).abs() < 8. + radius
                && (e.at[2] - z).abs() < 8. + radius
                && e.at[1] <= y + 5.
                && e.at[1] + height > y - 5.
        })
    }

    pub(super) fn start_rest(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        target: Cell,
        aim: Aim,
    ) {
        let Some((head, foot)) = halves(world, target) else {
            actor.interaction.tell(Feedback::BedBlocked, self.time);
            return;
        };
        if !near(aim.feet, head) && !near(aim.feet, foot) {
            actor.interaction.tell(Feedback::TooFar, self.time);
            return;
        }
        if self
            .occupied
            .as_ref()
            .is_some_and(|seats| seats.contains(&head))
        {
            actor.interaction.tell(Feedback::Occupied, self.time);
            return;
        }
        if self.wake_resident(head) {
            return;
        }
        let [dx, dz] = direction(head, foot);
        let c = center(head);
        let side = (aim.feet[2] - c[2]) * dx as f32 - (aim.feet[0] - c[0]) * dz as f32;
        let other = side < 0.;
        if actor.mount.is_some() || exit(world, head, foot, other).is_none() {
            actor.interaction.tell(Feedback::BedBlocked, self.time);
            return;
        }
        // A reachable bed is useful as a checkpoint even during daylight.
        let straw = at(world, head).is_straw_bed();
        if !straw {
            actor.anchor = None;
            actor.bed = Some(head);
            actor.bed_other_side = other;
        }
        if !self.sleep_window() {
            actor.interaction.tell(Feedback::NightOnly, self.time);
        } else if !self.safe_to_rest(head, actor) {
            actor.interaction.tell(Feedback::Unsafe, self.time);
        } else {
            if let Some(seats) = &mut self.occupied {
                seats.insert(head);
            }
            if straw {
                self.straw_beds.insert(
                    head,
                    StrawRest {
                        foot,
                        other_side: other,
                        abandoned: false,
                    },
                );
            } else {
                // A straw bed counts toward the sleep vote, but cannot set a spawn.
                actor.achieve(crate::progress::Goal::Sleep);
            }
            actor.awake_ticks = 0;
            actor.vitals.damaged_since_rest = false;
            actor.interaction.notice = None;
            actor.interaction.activity = Activity::Resting {
                started: self.time,
                head,
                foot,
                health: actor.vitals.health,
                day: self.world_time() / DAY,
            };
        }
    }

    // Nearby monsters prevent entry. Once asleep, damage wakes the player,
    // but an approaching monster alone cannot cancel an accepted rest.
    pub(super) fn valid_rest(&self, world: &mut World, head: Cell, foot: Cell) -> bool {
        halves(world, head) == Some((head, foot))
            && at(world, head).is_straw_bed() == self.straw_beds.contains_key(&head)
    }

    /// Reserve each occupied bed once, before any simultaneous Use requests.
    /// A player who disconnected or changed layers no longer occupies a bed.
    pub fn begin_sleep_tick<'a>(&mut self, players: impl Iterator<Item = &'a Explorer>) {
        let mut beds = std::collections::BTreeSet::new();
        for a in players {
            if a.vitals.health > 0
                && let Activity::Resting { head, .. } = a.interaction.activity
            {
                beds.insert(head);
            }
        }
        self.occupied = Some(beds);
    }

    /// Evaluate the threshold after *all* players act. A late interruption,
    /// including another player removing a bed, must count in this same tick.
    pub fn finish_sleep_tick<'a>(
        &mut self,
        world: &mut World,
        players: impl Iterator<Item = &'a mut Explorer>,
    ) {
        self.clear_abandoned_beds(world);
        if self.occupied.take().is_some_and(|seats| seats.is_empty()) {
            return;
        }
        let mut population = 0;
        let mut sleepers = Vec::new();
        let mut ready = 0;
        let mut first_day = u64::MAX;
        for actor in players {
            if actor.vitals.health == 0 || actor.journey.ending == crate::encounter::Ending::Reading
            {
                self.leave_bed(world, actor);
                continue;
            }
            population += 1;
            let Activity::Resting {
                head,
                foot,
                day,
                started,
                ..
            } = actor.interaction.activity
            else {
                continue;
            };
            let side = self
                .straw_beds
                .get(&head)
                .map_or(actor.bed_other_side, |rest| rest.other_side);
            if actor.vitals.damaged_since_rest
                || !self.valid_rest(world, head, foot)
                || (self.time.wrapping_sub(started) >= REST_TICKS
                    && exit(world, head, foot, side).is_none())
            {
                self.leave_bed(world, actor);
                actor.interaction.tell(Feedback::Interrupted, self.time);
                continue;
            }
            let elapsed = self.time.wrapping_sub(started);
            if elapsed >= REST_TICKS {
                ready += 1;
            }
            first_day = first_day.min(day);
            sleepers.push((actor, head, foot, elapsed, side));
        }
        if ready == 0 {
            return;
        }
        let required = (population * usize::from(self.rules.sleep_percentage))
            .div_ceil(100)
            .max(1);
        let advance = self.rules.advance_time && ready >= required;
        let before_skip = self.world_time();
        let dawn = before_skip / DAY > first_day || !self.sleep_window();
        if advance {
            // The day may already have turned during a late rainstorm.
            if self.world_time() / DAY == first_day {
                self.set_world_time(first_day.saturating_add(1).saturating_mul(DAY));
            }
            self.environment.after_sleep(self.time, world.seed());
        }
        for (actor, head, foot, elapsed, side) in sleepers {
            if !advance {
                if elapsed < REST_TICKS {
                    continue;
                }
                if self.rules.advance_time && !dawn && self.rules.sleep_percentage <= 100 {
                    actor.interaction.tell(
                        Feedback::Waiting(ready.min(255) as u8, required.min(255) as u8),
                        self.time,
                    );
                    continue;
                }
            }
            // A partial vote can wake another player before their landing
            // or final exit check. Leave the unfinished descent to physics.
            let wake = exit(world, head, foot, side);
            self.leave_bed(world, actor);
            if actor.falling || wake.is_none() {
                actor.interaction.tell(Feedback::Interrupted, self.time);
                continue;
            }
            actor.reset_fall();
            actor.wake_position = wake;
            if elapsed >= REST_TICKS && (advance || self.rules.advance_time && dawn) {
                // A passenger has no bedside goal to remember whether sleep began at night.
                let night = Self::night_at(before_skip.wrapping_sub(elapsed));
                self.cat_gift(world, actor.owner, head, foot, night);
            }
            actor.interaction.tell(
                if advance || self.rules.advance_time && dawn {
                    Feedback::Morning
                } else if self.rules.advance_time {
                    Feedback::NoSkip
                } else {
                    Feedback::Rested
                },
                self.time,
            );
        }
    }
}
