//! Wolves choose one visible target before locomotion and contact. A
//! player's pet never inherits another player's orders or targets.
use super::*;
use brain::{Alarm, Focus};
use herd::{chase, court};

const RANGE: f32 = 16.;
const STRIDE: f32 = 0.18;

impl Mob {
    pub(super) fn bite_reaches(self, feet: Point, height: f32, radius: f32) -> bool {
        self.at[1] < feet[1] + height
            && feet[1] < self.at[1] + self.height()
            && (feet[0] - self.at[0])
                .abs()
                .max((feet[2] - self.at[2]).abs())
                < self.radius() + radius + 0.83
    }

    fn may_assist(self, enemy: Mob) -> bool {
        !matches!(enemy.kind, Creature::Creeper | Creature::Ghast)
            && (enemy.owner.is_none() || enemy.kind == Creature::Wolf && enemy.owner != self.owner)
    }
}

impl Life {
    /// A single alarm crosses the nearby pack once, never chaining from a
    /// recruited helper. Sitting animals and owners cannot be conscripted.
    pub(super) fn warn_pack(&mut self, struck: Mob, attacker: Focus, origin: Point) {
        let now = self.time;
        let who = match attacker {
            Focus::Player(owner) => Some(owner),
            Focus::Creature(id) => self.environment.owner.get(&id).copied(),
        };
        if who.is_some() && who == struck.owner {
            return;
        }
        for e in &self.entities {
            if e.health == 0
                || !matches!(
                    e.body,
                    Body::Creature(Creature::Wolf) | Body::Young(Creature::Wolf)
                )
                || attacker == Focus::Creature(e.id)
                || self.environment.sitting.contains(&e.id)
            {
                continue;
            }
            let [dx, dy, dz] = std::array::from_fn(|i| (e.at[i] - struck.at[i]).abs());
            if dx > 16. || dy > 10. || dz > 16. {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, false, now) else {
                continue;
            };
            if me.owner != struck.owner || me.owner.is_some() && who == me.owner {
                continue;
            }
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            match attacker {
                Focus::Player(owner) => {
                    let until = now + 400 + 20 * (mix(e.id ^ now) % 20);
                    brain.alarm = Some(Alarm {
                        owner,
                        origin,
                        until,
                    });
                    self.environment.angry.insert(e.id, until);
                }
                Focus::Creature(target) => brain.defend = Some((target, now + 200)),
            }
            brain.next_thought = now;
        }
    }
}

impl Brain {
    pub(in crate::life) fn fleeing_danger(&self) -> bool {
        matches!(self.kind, Creature::Wolf | Creature::Cat | Creature::Parrot)
            && self.plan.goal == Goal::Flee
    }

    pub(super) fn panic_run(me: Mob, now: u64, draw: u64) -> Plan {
        let angle = (draw % 360) as f32 * std::f32::consts::PI / 180.;
        let (x, z) = angle.sin_cos();
        let [ox, oy, oz] = me.at;
        Plan::go(Goal::Flee, [ox + x * 5., oy, oz + z * 5.], 0.24).until(now + 22)
    }

    // Check for a nearby escape once per run. Search only resident cells
    // and only on the current level, with path collision left to navigation.
    pub(super) fn cooler(w: &mut World, me: Mob) -> Option<Point> {
        let [x, y, z] = cell(me.at);
        let mut best = 25.;
        let mut goal = None;
        for dx in -5..=5 {
            for dz in -5..=5 {
                let p = [x + dx, y, z + dz];
                if !w.loaded_block(p).is_some_and(terrain::water) {
                    continue;
                }
                let at = [p[0] as f32 + 0.5, me.at[1], p[2] as f32 + 0.5];
                let d = dist(me.at, at);
                if d <= best
                    && me.loaded_footprint(w, at)
                    && terrain::fits(w, me, at)
                    && clear_line(w, above(me.at, me.eye_height()), above(at, me.eye_height()))
                {
                    best = d;
                    goal = Some(at);
                }
            }
        }
        goal
    }

    pub(super) fn wolf(&self, w: &mut World, s: &Senses, burning: bool) -> Plan {
        use Creature::*;
        let me = s.me;
        if self.fleeing_danger() && self.plan.until > s.now && !self.plan.reached(me.at) {
            return self.plan;
        }
        if burning {
            if let Some(pond) = Self::cooler(w, me) {
                return Plan::go(Goal::Flee, pond, 0.24)
                    .within(0.15)
                    .until(s.now + 24);
            }
            return Self::panic_run(me, s.now, s.draw(w));
        }
        let owner = me.owner.and_then(|id| s.player(id));
        if me.owner.is_some() && (s.sitting || owner.is_none()) {
            return Plan::wait(Goal::Sit, me.at);
        }

        // Wild animals give llamas room. Strength is stable per animal;
        // one in 25 starts has access to strengths four and five.
        let draw = s.draw(w);
        if owner.is_none()
            && (s.now ^ me.id).is_multiple_of(4)
            && let Some(llama) = s.visible_mob(w, 24., |m| matches!(m.kind, Llama | TraderLlama))
        {
            let roll = mix(w.seed() ^ llama.id);
            let strength = 1 + (roll >> 8) % if roll.is_multiple_of(25) { 5 } else { 3 };
            if strength >= draw % 5 {
                return Plan::escape(me, llama.at, 0.21).until(s.now + 32);
            }
        }

        for (target, until) in [self.protect, self.defend].into_iter().flatten() {
            if s.now < until
                && let Some(enemy) =
                    s.visible_mob(w, RANGE.next_up(), |m| m.id == target && me.may_assist(*m))
            {
                return chase(enemy, STRIDE).until(s.now + 1);
            }
        }
        if let Some(alarm) = self.alarm
            && me.owner != Some(alarm.owner)
        {
            return self.retaliate(w, s, STRIDE).until(s.now + 1);
        }

        // Keep the hunt between selection rolls. An adult turtle or a
        // hatchling that has returned to water is no longer prey.
        let old = self.plan.focus;
        let wild = owner.is_none();
        if wild
            && let Some(prey) = s.closest(RANGE.next_up(), |m| {
                let animal = matches!(m.kind, Sheep | Rabbit | Fox);
                let turtle = m.kind == Turtle && m.young;
                (animal || turtle)
                    && (old == Some(Focus::Creature(m.id)) || draw.is_multiple_of(10))
                    && (!turtle
                        || terrain::floor_here(w, *m) == Some(m.at[1])
                            && !terrain::water(at(w, cell(m.at))))
                    && clear_line(
                        w,
                        above(me.at, me.eye_height()),
                        above(m.at, m.eye_height()),
                    )
            })
        {
            return chase(prey, STRIDE).until(s.now + 1);
        }
        if let Some(enemy) = s.visible_mob(w, RANGE.next_up(), |m| {
            matches!(m.kind, Skeleton | Stray | Bogged | Parched | WitherSkeleton)
        }) {
            return chase(enemy, STRIDE).until(s.now + 1);
        }
        if let Some(owner) = owner {
            let distance = dist(me.at, owner.feet);
            if distance >= 100.
                || distance > 4.
                    && (self.plan.goal == Goal::Follow || terrain::water(at(w, cell(me.at))))
            {
                let speed = if terrain::water(at(w, cell(me.at))) {
                    0.13
                } else {
                    STRIDE
                };
                return Plan::go(Goal::Follow, owner.feet, speed)
                    .within(2.)
                    .target(Focus::Player(owner.owner));
            }
            if let Some(mate) = s.mate {
                return court(me, mate);
            }
            if self.plan.goal == Goal::Roam
                && self.plan.until > s.now
                && dist(self.plan.destination, owner.feet) < 81.
            {
                return self.plan;
            }
            if s.now >= self.next_blink.saturating_add(40) && draw.is_multiple_of(120) {
                let (x, z) = ((draw >> 8) as u16 as f32 * std::f32::consts::TAU / 65536.).sin_cos();
                let [ox, oy, oz] = owner.feet;
                return Plan::go(Goal::Roam, [ox + x * 4., oy, oz + z * 4.], 0.10)
                    .until(s.now + 60);
            }
            return Plan::wait(Goal::Rest, me.at);
        }
        self.group(s, 5.)
            .unwrap_or_else(|| self.roam(w, s, 0.068, 18.))
    }
}
