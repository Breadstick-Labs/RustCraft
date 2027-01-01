//! Air-breathing swimmers. The whole turn, including the swimmer selected
//! for a speed boost, runs once on the host before any player receives it.
use super::*;
use crate::environment::Precipitation;
use brain::Focus;
use rustcraft_voxel::player::body_contact;

mod escort;
#[cfg(test)]
mod tests;

const AIR: u16 = 4800;
const MOISTURE: u16 = 2400;
const LIFT: f32 = 0.7;

fn airborne_speed(velocity: f32) -> f32 {
    (velocity - 0.08) * 0.98
}

#[cfg(feature = "studio")]
impl crate::life::ActorView {
    /// Replay a clear breach from 0.55 blocks under the surface. The
    /// camera follows along the waterline, leaving the vertical arc visible.
    pub fn stage_breach(&mut self, step: u32) -> f32 {
        let mut velocity = LIFT;
        let mut y = 0.;
        for _ in 0..step {
            velocity = airborne_speed(velocity);
            y += velocity;
            if y <= 0. {
                y = 0.;
                break;
            }
        }
        self.form = Form::Dolphin(form::Dolphin {
            breaching: y >= 0.55,
            wet: y < 0.55,
            ..Default::default()
        });
        y
    }
}

// Counters are spent ticks. Old brains and fresh arrivals start full.
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Pod {
    submerged: u16,
    dry: u16,
    motion: Point,
    jumping: bool,
    fed: bool,
    goal: Option<[i32; 2]>,
    lookup_after: u64,
    stuck: u8,
    pub(super) target: Option<Focus>,
    unseen: u8,
    playing: u8,
    play_after: u64,
    // As with swimmer selection, a returning rider must be visible
    // and steering again before we resume following.
    #[serde(skip)]
    escort: Option<escort::Escort>,
    #[serde(skip)]
    swimmer: Option<u64>,
    #[serde(skip)]
    refresh: Option<u64>,
}

impl Life {
    pub(in crate::life) fn feed_dolphin(
        &mut self,
        i: usize,
        a: &mut Explorer,
        slot: usize,
        held: u16,
    ) {
        let e = &mut self.entities[i];
        let Some(me) = Mob::snapshot(e, &self.environment, false, self.time) else {
            return;
        };
        let feedback = if me.young {
            if self.flowers.locked(me.id) {
                a.interaction.tell(Feedback::Recovering, self.time);
                return;
            }
            e.age += me.kind.growth_ticks().saturating_sub(e.age) / 200 * 20;
            Feedback::Grew
        } else {
            let brain = self
                .brains
                .entry(me.id)
                .or_insert_with(|| Brain::new(me, self.time));
            brain.dolphin.get_or_insert_with(Default::default).fed = true;
            Feedback::Fed
        };
        if a.mode != crate::progress::Mode::Creative {
            consume(a.held_mut(slot));
        }
        self.affection.insert(me.id, self.time + 16);
        a.journal.use_item(held);
        a.interaction.tell(feedback, self.time);
    }
}

fn wet(w: &World, p: Point, radius: f32, height: f32) -> bool {
    body_contact(p, radius, height, |cell| {
        w.loaded_block(cell).unwrap_or(Block::Stone)
    })
    .water
}

fn covered(w: &World, me: Mob, p: Point) -> bool {
    let nostrils = above(p, me.eye_height() - 0.1);
    !w.loaded_block(cell(nostrils))
        .is_some_and(|b| b.is_bubble_column())
        && wet(w, nostrils, 0.01, 0.02)
}

fn clear(w: &World, me: Mob, p: Point) -> bool {
    terrain::loaded_space(w, p, me.radius(), me.height())
}

// Sight checks must not generate a route through unobserved columns.
fn visible(w: &World, me: Mob, target: Point) -> bool {
    let from = above(me.at, me.eye_height());
    let steps = (dist(from, target).sqrt() * 4.).ceil().clamp(1., 80.) as usize;
    (1..=steps).all(|i| {
        let p = std::array::from_fn(|a| from[a] + (target[a] - from[a]) * i as f32 / steps as f32);
        w.loaded_block(cell(p)).is_some_and(|b| !b.is_solid())
    })
}

impl Life {
    pub(super) fn warn_pod(&mut self, struck: Mob, source: Focus) {
        if struck.young
            || self.rules.difficulty == Difficulty::Peaceful
            || !self
                .entities
                .iter()
                .any(|e| e.id == struck.id && e.health > 0)
        {
            return;
        }
        for e in &self.entities {
            if !matches!(e.body, Body::Creature(Creature::Dolphin))
                || e.health == 0
                || [0, 2]
                    .into_iter()
                    .any(|axis| (e.at[axis] - struck.at[axis]).abs() >= 17.4)
                || (e.at[1] - struck.at[1]).abs() >= 10.6
            {
                continue;
            }
            let Some(mob) = Mob::snapshot(e, &self.environment, false, self.time) else {
                continue;
            };
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(mob, self.time));
            let state = brain.dolphin.get_or_insert_with(Default::default);
            if e.id == struck.id || state.target.is_none() {
                state.target = Some(source);
                state.unseen = 0;
            }
        }
    }

    fn playmate(&self, w: &World, me: Mob) -> Option<usize> {
        self.entities
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                matches!(e.body, Body::Drop(stack) if stack.count>0)
                    && e.health > 0
                    && dist(me.at, e.at) <= 64.
                    && self.pickups.available(e)
                    && wet(w, e.at, 0.125, 0.25)
                    && visible(w, me, e.at)
            })
            .min_by(|(_, a), (_, b)| {
                dist(a.at, me.at)
                    .total_cmp(&dist(b.at, me.at))
                    .then(a.id.cmp(&b.id))
            })
            .map(|(i, _)| i)
    }

    pub(super) fn dolphin_turn(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) {
        let me = s.me;
        if !me.loaded_footprint(w, me.at) {
            return;
        }
        let water = wet(w, me.at, me.radius(), me.height());
        let ready = self
            .brains
            .get(&me.id)
            .and_then(|b| b.dolphin.as_deref())
            .is_none_or(|pod| pod.play_after <= s.now);
        let toy = if water && ready {
            self.playmate(w, me)
        } else {
            None
        };
        let meal = self.meal_pulse(me.id);
        let point = toy.map(|i| self.entities[i].at);
        let e = &mut self.entities[index];
        let speed = self.alchemy.terrain_speed(at(w, cell(e.at)), e, me.kind);
        let breathing = self
            .alchemy
            .active(me.id, crate::alchemy::Effect::WaterBreathing)
            .is_some();
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, s.now));
        let state = brain.dolphin.get_or_insert_with(Default::default);
        let moist = water
            || self
                .environment
                .weather
                .precipitation_from(w, cell(above(me.at, 1.)))
                == Some(Precipitation::Rain);
        if moist {
            state.dry = 0;
        } else {
            state.dry = state.dry.saturating_add(1);
            if state.dry >= MOISTURE {
                e.health = e.health.saturating_sub(1);
                state.dry = MOISTURE - 10;
            }
        }
        if !covered(w, me, me.at) {
            state.submerged = 0;
        } else if !breathing {
            state.submerged = state.submerged.saturating_add(1);
            if state.submerged >= AIR + 20 {
                e.health = e.health.saturating_sub(2);
                state.submerged = AIR;
            }
        }
        if e.health == 0 {
            return;
        }
        if self.rules.difficulty == Difficulty::Peaceful || me.young {
            state.target = None;
        }
        brain.plan = state.plan(w, s, brain.plan, water, point);
        if state.refresh == Some(s.now)
            && let Some(owner) = state.swimmer
        {
            self.swimmers_in_tow.insert(owner);
        }
        if water
            && !state.jumping
            && brain.plan.goal == Goal::Roam
            && s.draw(w).is_multiple_of(5)
            && let Some(motion) = breach(w, me, brain.plan.destination)
        {
            state.jumping = true;
            state.motion = motion;
        }
        state.move_body(w, e, me, brain.plan, water, speed);
        let moved = Mob { at: e.at, ..me };
        if brain.plan.goal == Goal::Pursue
            && let Some(Focus::Creature(id)) = brain.plan.focus
            && brain.next_attack <= s.now
            && dist(brain.plan.destination, e.at) <= 2.3
            && visible(w, moved, brain.plan.destination)
        {
            actions.push(Action::Strike(id, moved));
            brain.release = Some((s.now, above(brain.plan.destination, -1.62)));
            brain.next_attack = s.now + 20;
        }
        state.playing = state.playing.saturating_sub(1);
        // Tracking a floating object is possible even with pickups off.
        // Redirecting the stack, like picking it up, needs mob griefing.
        if self.rules.mob_griefing
            && brain.plan.goal == Goal::Forage
            && let Some(i) = toy
            && dist(brain.plan.destination, e.at) < 1.44
            && visible(w, moved, brain.plan.destination)
        {
            // Redirect the existing stack in place. No hand copy, fresh
            // entity, or lifetime reset on a second pass through the pod.
            let [x, _, z] = e.at;
            let [tx, _, tz] = brain.plan.destination;
            let yaw = if (tx - x).hypot(tz - z) > 0.01 {
                (tx - x).atan2(tz - z)
            } else {
                (s.draw(w) % 360) as f32 * std::f32::consts::PI / 180.
            };
            let velocity = [yaw.sin() * 0.3, 0.3, yaw.cos() * 0.3];
            if self.pickups.play(&self.entities[i], velocity) {
                state.playing = 8;
                state.play_after = s.now + s.draw(w) % 100;
            }
        }
        let e = &mut self.entities[index];
        let wet_now = wet(w, e.at, me.radius(), me.height());
        if wet_now && state.motion[1] <= 0. {
            state.jumping = false;
        }
        e.form = Form::Dolphin(form::Dolphin {
            fed: meal,
            wet: wet_now,
            breaching: state.jumping,
            playing: state.playing > 0,
            guiding: brain.plan.goal == Goal::Gather,
        });
    }
}

impl Pod {
    // Search once per feeding, never send the remote anchor to observers.
    // Use a short local waypoint and turn around intervening walls.
    fn guide(&mut self, w: &World, s: &Senses, old: Plan) -> Option<Plan> {
        let me = s.me;
        if self.goal.is_none() && self.fed && s.now >= self.lookup_after {
            self.fed = false;
            self.lookup_after = s.now + 20;
            let [x, _, z] = cell(me.at);
            let site = rustcraft_voxel::structures::dolphin_site(w.generator(), w.seed(), [x, z])?;
            self.goal = Some([site.origin[0], site.origin[2]]);
        }
        let [x, z] = self.goal?;
        self.fed = false;
        let dx = x as f32 + 0.5 - me.at[0];
        let dz = z as f32 + 0.5 - me.at[2];
        let len = dx.hypot(dz);
        if len < 4. || self.stuck >= 30 {
            self.goal = None;
            self.stuck = 0;
            return None;
        }
        if old.goal == Goal::Gather && old.until > s.now && dist(old.destination, me.at) > 0.16 {
            return Some(old);
        }
        let (dx, dz) = (dx / len, dz / len);
        for angle in [0f32, 0.65, -0.65, 1.3, -1.3] {
            let (sin, cos) = angle.sin_cos();
            let x = cos * dx - sin * dz;
            let z = sin * dx + cos * dz;
            for rise in [0., 0.5, -0.5] {
                let mut waypoint = None;
                for i in 1..=12 {
                    let d = i as f32 * 0.5;
                    let p = [me.at[0] + x * d, me.at[1] + rise * d, me.at[2] + z * d];
                    if !covered(w, me, p) || !clear(w, me, p) {
                        break;
                    }
                    if i >= 3 {
                        waypoint = Some(p);
                    }
                }
                if let Some(p) = waypoint {
                    self.stuck = 0;
                    return Some(Plan::go(Goal::Gather, p, 0.28).until(s.now + 12));
                }
            }
        }
        self.stuck += 1;
        Some(Plan::wait(Goal::Gather, me.at))
    }

    fn partner(&mut self, w: &World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        let p = s
            .players
            .iter()
            .filter(|p| {
                let limit = if self.swimmer == Some(p.owner) {
                    16.
                } else {
                    10.
                };
                p.active
                    && p.swimming
                    && !p.position_only
                    && dist(me.at, p.feet) <= (limit * p.target_visibility).powi(2)
                    && visible(w, me, above(p.feet, 0.6))
            })
            .min_by(|a, b| {
                let rank = |p: &Observer| Some(p.owner) != self.swimmer;
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| dist(me.at, a.feet).total_cmp(&dist(me.at, b.feet)))
                    .then(a.owner.cmp(&b.owner))
            })?;
        if self.swimmer != Some(p.owner) || s.draw(w).is_multiple_of(6) {
            self.refresh = Some(s.now);
        }
        self.swimmer = Some(p.owner);
        Some(
            Plan::go(Goal::Follow, above(p.feet, 0.45), 0.54)
                .target(Focus::Player(p.owner))
                .within(2.5),
        )
    }

    // Recheck the original attacker every turn. Silence, disappearance,
    // and an invulnerable replacement do not transfer hostility.
    fn defend(&mut self, w: &World, s: &Senses, old: Plan) -> Option<Plan> {
        let focus = self.target.take()?;
        let (feet, aim) = match focus {
            Focus::Player(owner) => {
                let p = s
                    .player(owner)
                    .filter(|p| p.vulnerable && !p.position_only)?;
                (p.feet, above(p.feet, 0.45))
            }
            Focus::Creature(id) => {
                let other = s
                    .neighbors()
                    .find(|m| m.id == id && m.kind != Creature::Dolphin)?;
                (other.at, above(other.at, other.eye_height().min(0.6)))
            }
        };
        if dist(s.me.at, feet) > 256. {
            return None;
        }
        if !visible(w, s.me, aim) {
            if self.unseen >= 60 || old.goal != Goal::Pursue {
                return None;
            }
            self.unseen += 1;
            self.target = Some(focus);
            return Some(Plan::go(Goal::Pursue, old.destination, 0.24).until(s.now + 1));
        }
        self.unseen = 0;
        self.target = Some(focus);
        Some(
            Plan::go(Goal::Pursue, aim, 0.24)
                .target(focus)
                .within(0.8)
                .until(s.now + 1),
        )
    }

    fn plan(&mut self, w: &World, s: &Senses, old: Plan, water: bool, toy: Option<Point>) -> Plan {
        let me = s.me;
        let now = s.now;
        let roll = s.draw(w);
        let previous = self.escort.take();
        if let Some(defense) = self.defend(w, s, old)
            && water
            && self.submerged < AIR - 140
        {
            self.swimmer = None;
            return defense;
        }
        if water
            && self.submerged < AIR - 140
            && s.lead.is_none()
            && let Some(plan) = self.guide(w, s, old)
        {
            self.swimmer = None;
            return plan;
        }
        if water
            && self.submerged < AIR - 140
            && let Some(plan) = self.partner(w, s)
        {
            return plan;
        }
        self.swimmer = None;
        if let Some(end) = s.lead
            && dist(end, me.at) > 3.5 * 3.5
        {
            return Plan::go(Goal::Tether, end, 0.22).within(2.4);
        }
        if !water {
            if old.goal == Goal::Shelter && old.until > now {
                return old;
            }
            return Plan::go(Goal::Shelter, shore(w, me).unwrap_or(me.at), 0.17).until(now + 5);
        }
        if self.submerged >= AIR - 140 {
            if old.goal == Goal::Swim && old.until > now && dist(old.destination, me.at) > 0.1 {
                return old;
            }
            return Plan::go(Goal::Swim, opening(w, me), 0.27).until(now + 8);
        }
        if let Some(threat) = s.closest(8., |m| {
            matches!(m.kind, Creature::Guardian | Creature::ElderGuardian)
                && visible(w, me, above(m.at, m.eye_height()))
        }) {
            return Plan::escape(me, threat.at, 0.23).target(Focus::Creature(threat.id));
        }
        if let Some((pilot, plan)) = escort::follow(w, s, old, previous) {
            self.escort = Some(pilot);
            return plan;
        }
        if let Some(toy) = toy {
            return Plan::go(Goal::Forage, toy, 0.21).within(0.6);
        }
        if old.goal == Goal::Roam && old.until > now && dist(old.destination, me.at) > 0.2 {
            return old;
        }
        if old.goal == Goal::Investigate && old.until > now {
            return old;
        }
        if roll.is_multiple_of(5)
            && let Some(p) = s
                .players
                .iter()
                .find(|p| p.active && dist(p.feet, me.at) < 36. && visible(w, me, p.eye))
        {
            return Plan::wait(Goal::Investigate, p.eye)
                .target(Focus::Player(p.owner))
                .until(now + 12);
        }
        if roll.is_multiple_of(11) {
            let yaw = ((roll % 360) as f32).to_radians();
            let look = [
                me.at[0] + yaw.sin() * 2.,
                me.at[1] + me.eye_height(),
                me.at[2] + yaw.cos() * 2.,
            ];
            return Plan::wait(Goal::Investigate, look).until(now + 20);
        }
        for i in 1..=6 {
            let draw = mix(roll ^ i);
            let next = [
                me.at[0] + (draw % 13) as f32 - 6.,
                me.at[1] + ((draw >> 8) % 7) as f32 - 3.,
                me.at[2] + ((draw >> 16) % 13) as f32 - 6.,
            ];
            if covered(w, me, next) && clear(w, me, next) {
                return Plan::go(Goal::Roam, next, 0.16).until(now + 35);
            }
        }
        Plan::wait(Goal::Rest, me.at)
    }

    // Separate the axes and substep below the smallest juvenile extent.
    // A collision can cancel ascent without stopping horizontal progress.
    fn move_body(
        &mut self,
        w: &World,
        e: &mut Entity,
        me: Mob,
        plan: Plan,
        water: bool,
        speed: f32,
    ) {
        let delta: Point = std::array::from_fn(|i| plan.destination[i] - e.at[i]);
        let length = dist(e.at, plan.destination).sqrt();
        let thrust = plan.speed.min((length - plan.stop).max(0.)) * speed / length.max(0.01);
        let grounded = !water && !clear(w, me, above(e.at, -0.08));
        if water && !self.jumping {
            for (v, d) in self.motion.iter_mut().zip(delta) {
                *v = 0.72 * *v + 0.28 * d * thrust;
            }
        } else if grounded {
            self.motion = [delta[0] * thrust, 0.42, delta[2] * thrust];
            self.jumping = false;
        } else {
            self.motion[1] = airborne_speed(self.motion[1]);
            self.motion[0] *= 0.96;
            self.motion[2] *= 0.96;
        }
        if water && self.motion[1] <= 0. {
            self.jumping = false
        }
        for axis in [1, 0, 2] {
            let amount = self.motion[axis].clamp(-0.9, 0.9);
            if amount.abs() < 0.0001 {
                continue;
            }
            let n = (amount.abs() / 0.20).ceil();
            for _ in 0..n as usize {
                let mut next = e.at;
                next[axis] += amount / n;
                if !clear(w, me, next) {
                    self.motion[axis] = 0.;
                    break;
                }
                e.at = next;
            }
        }
    }
}

// Only break the surface above a clear lane with a wet landing.
fn breach(w: &World, me: Mob, goal: Point) -> Option<Point> {
    if covered(w, me, above(me.at, 0.6)) {
        return None;
    }
    let dx = goal[0] - me.at[0];
    let dz = goal[2] - me.at[2];
    let length = dx.hypot(dz);
    if length < 1. {
        return None;
    }
    let (dx, dz) = (dx / length, dz / length);
    for i in 0..=5 {
        let p = [me.at[0] + dx * i as f32, me.at[1], me.at[2] + dz * i as f32];
        if !wet(w, p, me.radius(), me.height())
            || !(0..=3).all(|j| clear(w, me, above(p, j as f32)))
        {
            return None;
        }
    }
    Some([0.4 * dx, LIFT, 0.4 * dz])
}

fn shore(w: &World, me: Mob) -> Option<Point> {
    let [x, y, z] = cell(me.at);
    let mut closest = None;
    let mut distance = f32::INFINITY;
    for i in x - 2..=x + 2 {
        for j in z - 2..=z + 2 {
            for h in y - 1..=y {
                if !w.loaded_block([i, h, j]).is_some_and(terrain::water) {
                    continue;
                }
                let p = [i as f32 + 0.5, h as f32 + 0.1, j as f32 + 0.5];
                let d = dist(me.at, p);
                if d < distance && clear(w, me, p) {
                    distance = d;
                    closest = Some(p)
                }
            }
        }
    }
    closest
}

fn opening(w: &World, me: Mob) -> Point {
    let mut fallback = me.at;
    for h in 1..=8 {
        let p = above(me.at, h as f32 * 0.5);
        if !clear(w, me, p) {
            break;
        }
        fallback = p;
        if !covered(w, me, p) {
            return p;
        }
    }
    if fallback[1] >= me.at[1] + 4. {
        return fallback;
    }
    for step in 1..=3 {
        for [dx, dz] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
            let p = [
                fallback[0] + dx * step as f32,
                fallback[1],
                fallback[2] + dz * step as f32,
            ];
            if clear(w, me, p) && clear(w, me, above(p, 0.5)) && visible(w, me, p) {
                return p;
            }
        }
    }
    fallback
}
