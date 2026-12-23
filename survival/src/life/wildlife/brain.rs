//! Individual goals, short-term memory and reactions to other actors.
use super::*;
use navigation::Navigation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Goal {
    Rest,
    Roam,
    Forage,
    Shelter,
    Gather,
    Follow,
    Flee,
    Sit,
    Investigate,
    Pursue,
    Skirmish,
    Swim,
    Court,
    Tether,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Focus {
    Player(u64),
    Creature(u64),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Plan {
    pub goal: Goal,
    pub destination: Point,
    pub speed: f32,
    pub stop: f32,
    pub focus: Option<Focus>,
    pub until: u64,
}

impl Plan {
    pub fn go(goal: Goal, destination: Point, speed: f32) -> Self {
        Self {
            goal,
            destination,
            speed,
            stop: 0.12,
            focus: None,
            until: u64::MAX,
        }
    }

    pub fn wait(goal: Goal, point: Point) -> Self {
        Self::go(goal, point, 0.)
    }

    pub fn within(mut self, stop: f32) -> Self {
        self.stop = stop;
        self
    }

    pub fn until(mut self, tick: u64) -> Self {
        self.until = tick;
        self
    }

    pub fn target(mut self, focus: Focus) -> Self {
        self.focus = Some(focus);
        self
    }

    pub fn reached(self, p: Point) -> bool {
        (p[0] - self.destination[0]).hypot(p[2] - self.destination[2]) <= self.stop
    }

    pub fn escape(me: Mob, from: Point, speed: f32) -> Self {
        let dx = me.at[0] - from[0];
        let dz = me.at[2] - from[2];
        let length = dx.hypot(dz);
        let (x, z) = if length > 0.001 {
            (dx / length, dz / length)
        } else {
            (me.id as f32).sin_cos()
        };
        Self::go(
            Goal::Flee,
            [me.at[0] + x * 6., me.at[1], me.at[2] + z * 6.],
            speed,
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Alarm {
    pub owner: u64,
    pub origin: Point,
    pub until: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Brain {
    pub(super) kind: Creature,
    pub(super) home: Point,
    pub(super) plan: Plan,
    pub(super) alarm: Option<Alarm>,
    pub(super) last_seen: Option<(Point, u64)>,
    pub(super) next_attack: u64,
    #[serde(skip)]
    pub(super) strike: Option<(u64, Point)>,
    pub(super) next_blink: u64,
    pub(super) volley: u8,
    pub(super) next_thought: u64,
    pub(super) navigation: Navigation,
    #[serde(default)]
    pub(super) egg_wait: u16,
    #[serde(default)]
    pub(super) grazing: u8,
    #[serde(default)]
    pub(super) next_growth_bonus: u64,
}

impl Brain {
    pub(in crate::life) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if let Some((tick, target)) = self.strike
            && let Some(age @ 0..=7) = now.checked_sub(tick)
        {
            return Some((MobSignal::Strike(age as u8), target));
        }
        let to_go = self.next_attack.saturating_sub(now);
        let action = match self.plan.goal {
            Goal::Follow => MobSignal::Follow,
            Goal::Flee => MobSignal::Flee,
            _ if self.kind == Creature::Skeleton && self.plan.focus.is_some() && to_go <= 16 => {
                MobSignal::Draw(16 - to_go as u8)
            }
            _ => return None,
        };
        let target = if matches!(action, MobSignal::Draw(_)) {
            self.last_seen.filter(|(_, until)| *until >= now)?.0
        } else {
            self.plan.destination
        };
        Some((action, target))
    }

    pub(in crate::life) fn heading(&self, from: Point) -> Point {
        std::array::from_fn(|i| self.plan.destination[i] - from[i])
    }
    pub(super) fn new(me: Mob, now: u64) -> Self {
        Self {
            kind: me.kind,
            home: me.at,
            plan: Plan::wait(Goal::Rest, me.at).until(now),
            alarm: None,
            last_seen: None,
            strike: None,
            next_attack: now + 5 + mix(me.id) % 12,
            next_blink: now,
            volley: 0,
            next_thought: now,
            navigation: Navigation::default(),
            egg_wait: 0,
            grazing: 0,
            next_growth_bonus: 0,
        }
    }

    pub(super) fn step(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        speed: f32,
        actions: &mut Vec<Action>,
        searches: &mut u8,
    ) {
        use Creature::*;
        if self.alarm.is_some_and(|a| a.until <= s.now) {
            self.alarm = None;
            self.next_thought = s.now;
        }
        // A change at dawn or the end of a legacy anger timer must take
        // effect before a queued attack, even between normal decision ticks.
        if matches!(self.kind, Spider | Enderman | Pigman)
            && !s.me.threat
            && self.alarm.is_none()
            && self.plan.focus.is_some()
        {
            self.next_thought = s.now;
        }
        if self.kind == Wolf && s.sitting != (self.plan.goal == Goal::Sit) {
            self.next_thought = s.now;
        }
        if s.mate.is_some()
            || self.plan.goal == Goal::Court
            || s.now >= self.next_thought
            || s.now >= self.plan.until
        {
            let plan = match self.kind {
                Sheep | Cow | Mooshroom | Pig | Chicken | Horse => self.farm_animal(w, s),
                Villager => self.villager(w, s),
                Wolf => self.wolf(w, s),
                Squid => self.squid(w, s),
                GlowSquid => self.glow_plan(w, s),
                // Pollinators use a separate flight controller.
                Bee => Plan::wait(Goal::Rest, e.at),
                TropicalFish | Cod | Salmon | Pufferfish => self.school(w, s),
                SnowGolem => self.golem(w, s),
                Zombie | Skeleton | Husk | Stray | Bogged | Breeze | Spider | CaveSpider
                | Creeper | Silverfish | Slime | Enderman | Pigman | MagmaCube | Blaze | Ghast => {
                    self.monster(w, s)
                }
            };
            if plan.goal != self.plan.goal || dist(plan.destination, self.plan.destination) > 9. {
                self.navigation.clear_route();
            }
            self.plan = plan;
            self.next_thought = s.now + 4 + (s.draw(w) % 4);
        }

        if s.now.is_multiple_of(20) {
            match self.kind {
                Zombie | Skeleton | Stray | Bogged
                    if s.sunny
                        && !terrain::water(at(w, cell(e.at)))
                        && terrain::exposed(w, e.at) =>
                {
                    e.health = e.health.saturating_sub(1);
                }
                Squid if !terrain::water(at(w, cell(e.at))) => {
                    e.health = e.health.saturating_sub(1);
                }
                SnowGolem => actions.push(Action::Snow(cell(e.at))),
                _ => {}
            }
        }
        if e.health == 0 {
            return;
        }
        // Only active adults count down. The interval survives a save and
        // sleeping outside simulation range cannot skip or stack up eggs.
        if self.kind == Chicken && !s.me.young {
            if self.egg_wait == 0 {
                self.egg_wait = 6_000 + (s.draw(w) % 6_001) as u16;
            }
            self.egg_wait -= 1;
            if self.egg_wait == 0 {
                actions.push(Action::Egg(e.at));
            }
        }

        // Never let a pet teleport away from its knot. Keep the usual
        // collision, path search and species-specific movement rules.
        if let Some(end) = s.lead {
            let distance = dist(end, e.at).sqrt();
            if distance > 3.5 || self.plan.goal == Goal::Tether && distance > 2.5 {
                if self.plan.goal != Goal::Tether || dist(end, self.plan.destination) > 4. {
                    self.navigation.clear_route();
                }
                let stride = (0.13 + (distance - 3.5) * 0.04).clamp(0.12, 0.25);
                self.plan = Plan::go(Goal::Tether, end, stride)
                    .within(2.4)
                    .until(s.now + 2);
                self.navigation.advance(w, e, s, self.plan, speed, searches);
                return;
            }
        } else if let Some(place) = self.relocate(w, s) {
            e.at = place;
            self.navigation = Navigation::default();
            self.next_thought = s.now + 1;
            return;
        }
        self.attack(w, s, actions);
        self.navigation.advance(w, e, s, self.plan, speed, searches);
    }

    /// Keep a chosen destination while rechecking immediate needs on a shorter clock.
    pub(super) fn roam(&self, w: &World, s: &Senses, speed: f32, radius: f32) -> Plan {
        if matches!(self.plan.goal, Goal::Roam | Goal::Rest | Goal::Forage)
            && self.plan.until > s.now
        {
            if self.plan.goal == Goal::Roam && self.plan.reached(s.me.at) {
                return Plan::wait(Goal::Rest, s.me.at).until(s.now + 16 + s.draw(w) % 36);
            }
            return self.plan;
        }
        let draw = s.draw(w);
        let angle = (draw % 360) as f32 * std::f32::consts::PI / 180.;
        let (x, z) = angle.sin_cos();
        let mut destination = s.me.at;
        if dist(destination, self.home) > radius * radius {
            destination = self.home;
        } else {
            let steps = 1.5 + ((draw >> 12) % 45) as f32 / 10.;
            destination[0] += steps * x;
            destination[2] += steps * z;
        }
        Plan::go(Goal::Roam, destination, speed).until(s.now + 55 + (draw >> 24) % 90)
    }

    pub(in crate::life) fn contact(
        &mut self,
        w: &mut World,
        e: &Entity,
        actor: &mut Explorer,
        feet: Point,
        now: u64,
        combat: (&splash::Alchemy, &recovery::Recovery),
    ) {
        if now < self.next_attack
            || !matches!(self.plan.focus, Some(Focus::Player(owner)) if owner == actor.owner)
            || !clear_line(w, above(e.at, 0.65), above(feet, 0.9))
        {
            return;
        }
        let damage = match self.kind {
            Creature::Slime if matches!(e.body, Body::Young(_)) => return,
            Creature::MagmaCube if matches!(e.body, Body::Young(_)) => 1,
            Creature::CaveSpider => {
                actor.poison = 140;
                2
            }
            Creature::Zombie
            | Creature::Spider
            | Creature::Pigman
            | Creature::Blaze
            | Creature::MagmaCube
            | Creature::Wolf
            | Creature::Slime
            | Creature::Silverfish => 3,
            Creature::Enderman => 5,
            _ => return,
        };
        actor.hurt(combat.1.attack(combat.0, e.id, damage), 0, true);
        self.strike = Some((now, feet));
        self.next_attack = now + 20;
    }
}

impl Life {
    /// The struck individual and nearby members of its own group remember the
    /// instigator. A distant pack or a second player does not inherit the fight.
    pub(in crate::life) fn alarm(&mut self, id: u64, owner: u64, origin: Point) {
        let now = self.time;
        let night = self.night();
        let Some(struck) = self
            .entities
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| Mob::snapshot(e, &self.environment, night, now))
        else {
            return;
        };
        if struck.kind == Creature::Bee {
            if self.entities.iter().any(|e| e.id == id && e.health > 0) {
                self.bee_alarm(struck.at, owner);
            }
            return;
        }
        let (range, duration) = match struck.kind {
            Creature::Pigman => (16., 600),
            Creature::Wolf if struck.owner.is_none() => (12., 400),
            Creature::Silverfish => (12., 240),
            Creature::Enderman => (0., 800),
            Creature::Spider => (0., 300),
            Creature::GlowSquid => (0., 40),
            Creature::Pig
            | Creature::Sheep
            | Creature::Cow
            | Creature::Mooshroom
            | Creature::Chicken
            | Creature::Horse
            | Creature::Villager => (8., 65),
            _ => return,
        };
        for e in &self.entities {
            if e.health == 0 || (e.id != id && dist(struck.at, e.at) >= range * range) {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, now) else {
                continue;
            };
            if me.kind != struck.kind || me.owner.is_some() {
                continue;
            }
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            brain.alarm = Some(Alarm {
                owner,
                origin,
                until: now + duration,
            });
            brain.next_thought = now;
            if me.kind.monster() || me.kind == Creature::Wolf {
                self.environment.angry.insert(e.id, now + duration);
            }
        }
    }
}
