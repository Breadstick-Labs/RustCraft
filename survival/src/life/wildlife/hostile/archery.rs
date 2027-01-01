//! Bow control runs once per active tick. Navigation and aim have separate
//! targets, so stepping sideways cannot pull a shot off its intended line.
use super::*;

const DRAW: u8 = crate::life::signals::BOW_DRAW_TICKS;
const MEMORY: u64 = 60;
const WALK_SPEED: f32 = 0.138;
const STRAFE_SPEED: f32 = 0.097;
const WOLF_RANGE: f32 = 6.;
const FLEE_SPRINT_RANGE: f32 = 7.;
const FLEE_SPRINT: f32 = 0.198;
const FLEE_TIMEOUT: u64 = 102;
use attention::{Mark, REACH};
mod powder;
mod pursuit;
use pursuit::Stride;

// Movement toward an already chosen point, with no live aim or charge.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct ArcherWalk {
    owner: u64,
    last: Point,
    stride: Stride,
    started: u64,
    updated: u64,
}

fn walk_budget() -> u64 {
    (REACH / WALK_SPEED).ceil() as u64
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Bow {
    pub(in crate::life::wildlife) focus: Focus,
    last: Point,
    seen: u64,
    updated: u64,
    visible: u16,
    draw: Option<u8>,
    turn: f32,
    gaze: Point,
    back: bool,
    clockwise: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stride: Option<Stride>,
}

impl Bow {
    pub(in crate::life::wildlife) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.updated != now {
            return None;
        }
        let action = self.draw.map_or(MobSignal::Rest, MobSignal::Draw);
        Some((action, self.gaze))
    }

    fn approach(&mut self, w: &mut World, s: &Senses, roll: u64) -> Plan {
        let me = s.me;
        let distance = dist(me.at, self.last);
        if self.visible < 20 || distance > 225. {
            // Pursuit can satisfy the sight requirement, but the first
            // direction change needs 20 ticks of uninterrupted strafing.
            self.visible = self.visible.min(19);
            if self.visible > 0
                && distance > 225.
                && let Some(stride) = self.stride.as_mut()
                && let Some(plan) = stride.follow(w, me, self.last)
            {
                return plan;
            }
            self.stride = None;
            // Ease into a pursuit, preserving speed on brief loss of sight.
            let pace = if self.visible == 0 {
                WALK_SPEED
            } else {
                WALK_SPEED * (1. - 0.68_f32.powi(i32::from(self.visible.min(16))))
            };
            return Plan::go(Goal::Pursue, self.last, pace).within(0.75);
        }
        if self.visible.is_multiple_of(20) && self.visible > 20 {
            if roll % 10 < 3 {
                self.clockwise = !self.clockwise;
            }
            if (roll >> 16) % 10 < 3 {
                self.back = !self.back;
            }
        }
        if distance < 225. * 0.25 {
            self.back = true;
        }
        if distance > 225. * 0.75 {
            self.back = false;
        }
        let [x, y, z] = me.at;
        let dx = self.last[0] - x;
        let dz = self.last[2] - z;
        let gap = dx.hypot(dz);
        // Within a stride a full sidestep can turn the bearing faster
        // than the bow can track. Back out along the aim at overlap.
        let side = if self.clockwise { 1. } else { -1. } * (gap / STRAFE_SPEED).min(1.);
        let (dx, dz, len) = if gap == 0. {
            let (dx, dz) = self.turn.sin_cos();
            (dx, dz, 1.)
        } else {
            (dx, dz, gap)
        };
        let forward = if self.back { -1. } else { 1. };
        self.stride =
            matches!(self.focus, Focus::Player(_)).then(|| Stride::strafe(me.at, self.clockwise));
        Plan::go(
            Goal::Skirmish,
            [
                x + 2. * (forward * dx + side * dz) / len,
                y,
                z + 2. * (forward * dz - side * dx) / len,
            ],
            STRAFE_SPEED,
        )
    }
}

enum Clearance {
    Interior,
    Edge,
}

// Connected shapes can also read through a neighboring stair.
fn loaded_band(w: &World, me: Mob, dest: Point, low: f32, high: f32) -> Option<Clearance> {
    use rustcraft_voxel::ChunkPos;

    let [x, _, z] = dest;
    let r = me.radius();
    let [x0, y0, z0] = cell([x - r, low, z - r]);
    let [x1, y1, z1] = cell([x + r, high, z + r]);
    // In the interior even a post checking a stair's far side stays
    // in the same column. Only resolve individual shapes near an edge.
    let column = ChunkPos::at(x0 - 2, z0 - 2);
    if column == ChunkPos::at(x1 + 2, z1 + 2) {
        return w.loaded(column).map(|_| Clearance::Interior);
    }
    for x in x0..=x1 {
        for z in z0..=z1 {
            for y in y0..=y1 {
                let p = [x, y, z];
                let b = w.loaded_block(p)?;
                if rustcraft_voxel::shape::connected(b) || b == Block::ChorusPlant {
                    let mut complete = true;
                    rustcraft_voxel::shape::resolve(b, p, true, |q| {
                        w.loaded_block(q).unwrap_or_else(|| {
                            complete = false;
                            Block::Air
                        })
                    });
                    if !complete {
                        return None;
                    }
                }
            }
        }
    }
    Some(Clearance::Edge)
}

fn escape_landing(w: &mut World, me: Mob, dest: Point, step: f32) -> Option<Point> {
    loaded_band(
        w,
        me,
        dest,
        (dest[1] - step).floor() - 2.,
        dest[1] + step + me.height(),
    )?;
    landing(w, me, dest, step, step)
}

impl Mob {
    pub(in crate::life::wildlife) fn loaded_strafe(self, w: &mut World, dest: Point) -> bool {
        let y = dest[1];
        let (low, high) = (y - 1.25, y + 1.001);
        // Cover surface_contact (including its two lower cells) and the
        // current head height. Flat steps never query shapes above that.
        let head = high.max(y + self.height());
        match loaded_band(w, self, dest, low.floor() - 2., head) {
            None => false,
            Some(Clearance::Interior) => true,
            Some(Clearance::Edge) => {
                // Only a real rise requires another layer of headroom.
                terrain::surface(w, dest, self.radius(), low, high).is_none_or(|floor| {
                    floor <= y
                        || loaded_band(w, self, dest, head.floor() + 1., floor + self.height())
                            .is_some()
                })
            }
        }
    }

    pub(in crate::life::wildlife) fn loaded_rise(self, w: &World, raised: Point) -> bool {
        loaded_band(
            w,
            self,
            raised,
            raised[1].floor() - 1.,
            raised[1] + self.height(),
        )
        .is_some()
    }
}

impl Brain {
    fn flee_wolf(&self, w: &mut World, s: &Senses, roll: u64) -> Option<Plan> {
        let me = s.me;
        let wolf = s.visible_kind(w, FLEE_SPRINT_RANGE, Creature::Wolf);
        let mut plan = self.plan;
        // Finish an established route even after leaving the detection
        // radius. Older saves have unbounded, single-step escape plans.
        if plan.goal == Goal::Flee
            && plan.until != u64::MAX
            && plan.until > s.now
            && !plan.reached(me.at)
            && wolf.is_none_or(|m| dist(plan.destination, m.at) > dist(me.at, m.at))
            && escape_landing(w, me, plan.destination, 0.).is_some()
        {
            plan.speed = if wolf.is_some() {
                FLEE_SPRINT
            } else {
                WALK_SPEED
            };
            return Some(plan);
        }
        let wolf = wolf.filter(|m| dist(me.at, m.at) <= WOLF_RANGE * WOLF_RANGE)?;
        // Try a route roughly once every three ticks. Always try before
        // stepping across the boundary, or pursuit can reverse that step.
        let edge = dist(me.at, wolf.at) >= (WOLF_RANGE - FLEE_SPRINT).powi(2);
        let step = Plan::escape(me, wolf.at, FLEE_SPRINT);
        if edge || roll.is_multiple_of(3) {
            let route = |w: &mut World, dest| {
                let dest = escape_landing(w, me, dest, 1.)?;
                Some(Plan::go(Goal::Flee, dest, FLEE_SPRINT).until(s.now + FLEE_TIMEOUT))
            };
            // Reflect the offset into the half-plane away from the wolf.
            let [x, y, z] = me.at;
            let dx = f32::from((roll >> 16) as u16 % 33) - 16.;
            let dz = f32::from((roll >> 32) as u16 % 33) - 16.;
            let dot = dx * (x - wolf.at[0]) + dz * (z - wolf.at[2]);
            let dest = [x + dx * dot.signum(), y, z + dz * dot.signum()];
            if dot != 0.
                && let Some(plan) = route(w, dest)
            {
                return Some(plan);
            }
            if edge && let Some(plan) = route(w, step.destination) {
                return Some(plan);
            }
        }
        Some(step.until(s.now + 1))
    }

    fn acquire(
        w: &mut World,
        s: &Senses,
        current: Option<Mark>,
        first_tick: bool,
        roll: u64,
    ) -> Option<Mark> {
        let me = s.me;
        // Try on spawn, then on alternating goal ticks. Each target class
        // gets its own one-in-five draw, independent of observer order.
        if current.is_some_and(|m| matches!(m.focus, Focus::Player(_)))
            || !first_tick && !(s.now ^ me.id).is_multiple_of(2)
        {
            return current;
        }
        let scans = mix(roll ^ s.now);
        if (scans as u16).is_multiple_of(5)
            && let Some(player) = Mark::acquire_player(w, s)
        {
            return Some(player);
        }
        // A player can displace an ordinary creature target. Equal-priority
        // goals keep their target even when a nearer candidate appears.
        if current.is_some() {
            return current;
        }
        for (kind, chance) in [
            (Creature::IronGolem, (scans >> 16) as u16),
            (Creature::Turtle, (scans >> 32) as u16),
        ] {
            // The neighborhood search uses an open radius.
            if chance.is_multiple_of(5)
                && let Some(mob) = s.closest_matching(REACH.next_up(), Some(kind), |m| {
                    dist(me.at, m.at) <= REACH * REACH
                        && (kind != Creature::Turtle || m.young && !water(at(w, cell(m.at))))
                        && Mark::creature(*m).visible(w, me)
                })
            {
                return Some(Mark::creature(mob));
            }
        }
        None
    }

    fn resume_walk(&mut self, s: &Senses) -> Option<Box<ArcherWalk>> {
        let walk = self.archer_walk.take()?;
        if self.plan.goal != Goal::Investigate
            || self.plan.focus.is_some()
            || self.plan.until != walk.started.saturating_add(walk_budget())
        {
            return None;
        }
        // Replace last tick's heading with the fixed endpoint. A stopped
        // walker can still finish its route, without momentum or aim.
        self.plan.destination = walk.last;
        self.plan.speed = WALK_SPEED;
        (self.plan.until > s.now
            && walk.updated.checked_add(1) == Some(s.now)
            && walk.stride.velocity(s.me.at).is_some()
            && s.player(walk.owner).is_some_and(|p| p.vulnerable))
        .then_some(walk)
    }

    // Losing a player to range ends the draw, but a walk already in
    // progress can finish at the last visible position. Never steer
    // toward the player's new location or extend an expired route.
    fn finish_pursuit(
        &mut self,
        w: &mut World,
        s: &Senses,
        previous: Option<&Bow>,
        mut walk: Option<Box<ArcherWalk>>,
    ) -> Option<Plan> {
        let me = s.me;
        let mut plan = self.plan;
        let budget = walk_budget();
        match plan.goal {
            Goal::Pursue => {
                let bow = previous?;
                let Focus::Player(owner) = bow.focus else {
                    return None;
                };
                let player = s.player(owner)?;
                if bow.visible == 0
                    || plan.focus != Some(bow.focus)
                    || !player.vulnerable
                    || dist(me.at, player.feet) <= REACH * REACH
                {
                    return None;
                }
                plan = Plan::go(Goal::Investigate, bow.last, WALK_SPEED)
                    .within(plan.stop)
                    .until(s.now + budget);
                walk = bow.stride.clone().map(|stride| {
                    Box::new(ArcherWalk {
                        owner,
                        last: bow.last,
                        stride,
                        started: s.now,
                        updated: s.now,
                    })
                });
            }
            // A melee search after changing equipment has no time limit.
            Goal::Investigate
                if plan.focus.is_none()
                    && (1..=budget).contains(&plan.until.saturating_sub(s.now)) => {}
            _ => return None,
        }
        let distance = dist(me.at, plan.destination).sqrt();
        if plan.reached(me.at) || distance > REACH || me.at[1] != plan.destination[1] {
            return None;
        }
        // Only finish open, level walks. New cover or missing terrain
        // cancels the route instead of starting a search around it.
        let steps = (distance * 2.).ceil() as usize;
        for n in 1..=steps {
            let t = n as f32 / steps as f32;
            let point = std::array::from_fn(|i| me.at[i] + t * (plan.destination[i] - me.at[i]));
            escape_landing(w, me, point, 0.)?;
        }
        // Use a short heading for navigation, keeping the actual endpoint
        // and expiry fixed. Finish the last step at normal walking pace.
        if distance > 1. + plan.stop
            && let Some(mut walk) = walk
            && let Some(step) = walk.stride.follow(w, me, plan.destination)
        {
            plan.destination = step.destination;
            plan.speed = step.speed;
            walk.updated = s.now;
            self.archer_walk = Some(walk);
        }
        Some(plan)
    }

    pub(in crate::life::wildlife) fn check_wolf_range(&mut self, s: &Senses, entities: &[Entity]) {
        let Some((id, end)) = self.defend else { return };
        if end < s.now || !(s.now ^ s.me.id).is_multiple_of(2) {
            return;
        }
        // Prefer the same pre-movement snapshot used for targeting. A
        // suspended wolf still has a position, even if no one observes it.
        let wolf = s.neighbors().find(|m| m.id == id).or_else(|| {
            entities
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| e.collision_body())
        });
        if wolf.is_some_and(|m| m.kind == Creature::Wolf && dist(s.me.at, m.at) > REACH * REACH) {
            self.defend = None;
        }
    }

    pub(in crate::life::wildlife) fn archery(
        &mut self,
        w: &mut World,
        s: &Senses,
        first_tick: bool,
        difficulty: Difficulty,
        actions: &mut Vec<Action>,
    ) -> Plan {
        let me = s.me;
        let now = s.now;
        let walk = self.resume_walk(s);
        self.release = self
            .release
            .filter(|(tick, _)| matches!(now.checked_sub(*tick), Some(0..=7)));
        let roll = s.draw(w);
        let refuge = if s.sunny && me.kind != Creature::Parched {
            self.refuge(w, s)
        } else {
            None
        };
        if let Some(plan) = refuge
            && plan.destination != me.at
        {
            self.bow = None;
            return plan;
        }
        if let Some(plan) = self.flee_wolf(w, s, roll) {
            self.bow = None;
            return plan;
        }
        // Ignore inactive time. A saved draw continues one tick at a time,
        // and a disconnected or defeated target cannot transfer its charge.
        let previous = self
            .bow
            .take()
            .filter(|b| b.updated.checked_add(1) == Some(now));
        // A missing or hidden attacker cannot suppress a visible threat.
        let revenge = self
            .alarm
            .map(|a| Focus::Player(a.owner))
            .into_iter()
            .chain(
                self.defend
                    .filter(|&(_, end)| end >= now)
                    .map(|(id, _)| Focus::Creature(id)),
            )
            .filter_map(|focus| Mark::find(s, focus))
            .find(|mark| mark.visible(w, me));
        let current = previous
            .as_ref()
            .filter(|b| now.saturating_sub(b.seen) <= MEMORY)
            .and_then(|b| Mark::find(s, b.focus));
        let Some(mark) = revenge.or_else(|| Self::acquire(w, s, current, first_tick, roll)) else {
            if let Some(plan) =
                refuge.or_else(|| self.finish_pursuit(w, s, previous.as_deref(), walk))
            {
                return plan;
            }
            // Roll a new stroll only on goal ticks. Keep a chosen route
            // or rest until it finishes, even between rolls.
            let continuing = matches!(self.plan.goal, Goal::Roam | Goal::Rest | Goal::Forage)
                && self.plan.until > now;
            let choosing = first_tick || (now ^ me.id).is_multiple_of(2);
            if continuing || choosing && mix(roll).is_multiple_of(120) {
                return self.roam(w, s, WALK_SPEED, 15.);
            }
            return Plan::wait(Goal::Rest, me.at).until(now + 1);
        };
        // Carry the old bearing across a target switch. At rest the last
        // path heading gives a stable initial direction.
        let heading = previous.as_ref().map_or_else(
            || {
                let [x, _, z] = self.plan.destination;
                (x - me.at[0]).atan2(z - me.at[2])
            },
            |b| b.turn,
        );
        let mut bow = previous
            .filter(|b| b.focus == mark.focus)
            .unwrap_or_else(|| {
                Box::new(Bow {
                    focus: mark.focus,
                    last: mark.feet,
                    seen: now,
                    updated: now,
                    visible: 0,
                    gaze: mark.feet,
                    draw: None,
                    turn: heading,
                    back: false,
                    clockwise: false,
                    stride: None,
                })
            });
        bow.updated = now;
        let visible = mark.visible(w, me);
        if visible {
            // A continuous walk pauses the time left between shots, but
            // a new acquisition always requires a full, fresh draw.
            if let Some(walk) = walk
                && mark.focus == Focus::Player(walk.owner)
            {
                if self.next_attack > walk.started {
                    self.next_attack = now.saturating_add(self.next_attack - walk.started);
                }
                bow.visible = 19;
                bow.clockwise = walk.stride.clockwise();
                bow.last = walk.last;
                bow.stride = Some(walk.stride);
            }
            bow.seen = now;
            bow.visible = bow.visible.saturating_add(1);
            if let Some(stride) = &mut bow.stride
                && cell(mark.feet) != cell(bow.last)
            {
                stride.retarget(me.at);
            }
            bow.last = mark.feet;
        } else {
            bow.visible = 0;
        }
        let start = above(me.at, me.eye_height() - 0.1);
        let dx = bow.last[0] - start[0];
        let dz = bow.last[2] - start[2];
        let desired = if dx == 0. && dz == 0. {
            bow.turn
        } else {
            dx.atan2(dz)
        };
        let delta = (desired - bow.turn).sin().atan2((desired - bow.turn).cos());
        let limit = 30_f32.to_radians();
        bow.turn += delta.clamp(-limit, limit);
        let aligned = delta.abs() <= limit;
        bow.gaze = if aligned {
            bow.last
        } else {
            let radius = dx.hypot(dz);
            [
                start[0] + radius * bow.turn.sin(),
                bow.last[1],
                start[2] + radius * bow.turn.cos(),
            ]
        };
        if let Some(ticks) = &mut bow.draw {
            *ticks = ticks.saturating_add(1).min(DRAW);
            if *ticks == DRAW && visible && aligned {
                let target = above(mark.feet, mark.height / 3.);
                let velocity = launch(start, target, difficulty, roll, 0.2);
                actions.push(Action::Missile(start, velocity, true, me.id));
                self.release = Some((now, mark.feet));
                self.next_attack =
                    now + if matches!(me.kind, Creature::Bogged | Creature::Parched) {
                        70
                    } else {
                        40
                    } - if difficulty == Difficulty::Hard {
                        20
                    } else {
                        0
                    };
                bow.draw = None;
            }
        } else if visible && now >= self.next_attack {
            bow.draw = Some(0);
        }
        let plan = if let Some(shelter) = refuge {
            bow.stride = None;
            shelter
        } else {
            bow.approach(w, s, roll)
        };
        self.bow = Some(bow);
        plan.target(mark.focus)
    }
}

pub(super) fn launch(
    start: Point,
    target: Point,
    difficulty: Difficulty,
    roll: u64,
    rise: f32,
) -> Point {
    let mut line: Point = std::array::from_fn(|i| target[i] - start[i]);
    line[1] += rise * line[0].hypot(line[2]);
    let len = dist(line, [0.; 3]).sqrt().max(0.001);
    let spread = 0.0172275
        * match difficulty {
            Difficulty::Hard => 2.,
            Difficulty::Normal => 6.,
            _ => 10.,
        };
    std::array::from_fn(|i| {
        // Each axis gets an independent symmetric triangular error.
        let bits = mix(roll ^ 0xb077_0000 ^ i as u64);
        let error = ((bits as u32) as f32 - (bits >> 32) as f32) / u32::MAX as f32;
        1.6 * (line[i] / len + spread * error)
    })
}

#[cfg(test)]
mod tests;
