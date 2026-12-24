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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    // Air spent since this amphibian last touched water. A missing
    // counter is a full supply, including on older saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pond_air: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dolphin: Option<Box<dolphin::Pod>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) bird: Option<Box<parrots::Bird>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) play_dead: Option<u8>,
    pub(super) kind: Creature,
    // A Vindicator keeps this trait after a second tag changes its caption.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) johnny: bool,
    pub(super) home: Point,
    pub(super) plan: Plan,
    pub(super) alarm: Option<Alarm>,
    pub(super) last_seen: Option<(Point, u64)>,
    pub(super) next_attack: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pursuit: Option<Box<hostile::Pursuit>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) barrage: Option<Box<hostile::Barrage>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) magic: Option<Box<hostile::Magic>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ritual: Option<Box<hostile::Ritual>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) crown: Option<Box<hostile::Crown>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) grove: Option<Box<hostile::Grove>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) herd: Option<Box<hostile::Herd>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) flight: Option<Box<hostile::Swoop>>,
    // Contact hurts each player independently, even while following a golem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) cube_contacts: Vec<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) drink: Option<(u8, u16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) stare: Option<(u64, u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) bow: Option<Box<hostile::Bow>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) attention: Option<Box<attention::Attention>>,
    // A released shaft and its brief follow-through outlive the target.
    // Starting a new pursuit or fleeing cannot cancel that visible event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) release: Option<(u64, Point)>,
    #[serde(skip)]
    pub(super) strike: Option<(u64, Point)>,
    pub(super) next_blink: u64,
    #[serde(skip)]
    pub(super) next_refuge: u64,
    #[serde(skip)]
    pub(super) bell_refuge: Option<(Cell, u64)>,
    #[serde(skip)]
    pub(super) night_bed: Option<Cell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_sleep: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) guard_seen: Option<u64>,
    #[serde(default)]
    pub(in crate::life) boost_until: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life) boost_start: Option<u64>,
    #[serde(default)]
    pub(in crate::life) ignited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) wake_at: Option<u64>,
    #[serde(skip)]
    pub(super) evade: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) defend: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) rearing: Option<polar::Rearing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) goat: Option<Box<goats::Run>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) protect: Option<(u64, u64)>,
    pub(super) volley: u8,
    pub(super) next_thought: u64,
    pub(super) navigation: Navigation,
    #[serde(default)]
    pub(super) egg_wait: u16,
    // Turtles count down on their own beach. A pregnant frog holds zero
    // until she reaches land bordering a suitable patch of open water.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life) nest_wait: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) digging: Option<Box<sniffer::Digging>>,
    #[serde(default)]
    pub(super) grazing: u8,
    #[serde(default)]
    pub(super) next_growth_bonus: u64,
}

impl Brain {
    pub(in crate::life) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.kind == Creature::Bat {
            // Bat waypoints refer to the body. The shared aim projection
            // expects the feet of a standing player.
            return Some((MobSignal::Rest, above(self.plan.destination, 0.45 - 1.62)));
        }
        if let Some(g) = &self.grove {
            return g.signal(now, self.release);
        }
        if let Some(action) = self.goat.as_deref().and_then(|g| g.signal(now)) {
            return Some(action);
        }
        // A new rite can begin only two ticks after a mirror cast. Give
        // the next windup its full duration, including the first nock.
        let ritual = self.ritual.as_ref().and_then(|r| r.signal(now));
        if matches!(ritual, Some((MobSignal::Draw(_), _))) {
            return ritual;
        }
        if let Some((tick, target)) = self
            .strike
            .into_iter()
            .chain(self.release)
            .max_by_key(|p| p.0)
            && let Some(age) = now.checked_sub(tick)
            && age < u64::from(self.kind.strike_ticks())
        {
            return Some((MobSignal::Strike(age as u8), target));
        }
        if let Some((n, _)) = self.drink {
            return Some((
                MobSignal::Drink(n.min(31)),
                self.barrage
                    .as_ref()
                    .map_or(self.plan.destination, |b| b.aim()),
            ));
        }
        if let Some(m) = &self.crown {
            return m.signal(now);
        }
        if self.ritual.is_some() {
            return ritual;
        }
        if let Some(m) = &self.magic {
            return m.signal(now);
        }
        if let Some(b) = &self.barrage {
            return b.signal(now);
        }
        if let Some(h) = &self.pursuit {
            return h.signal(now);
        }
        if let Some((_, _, updated)) = self.stare
            && updated == now
            && let Some((point, _)) = self.last_seen
        {
            return Some((MobSignal::Rest, point));
        }
        if let Some(bow) = &self.bow {
            return bow.signal(now);
        }
        let to_go = self.next_attack.saturating_sub(now);
        if matches!(self.kind, Creature::IronGolem | Creature::PolarBear) {
            if self.plan.goal == Goal::Investigate {
                return Some((MobSignal::Rest, self.plan.destination));
            }
            if self.plan.goal == Goal::Pursue {
                return self
                    .last_seen
                    .filter(|&(_, tick)| tick == now)
                    .map(|(aim, _)| (MobSignal::Follow, aim));
            }
        }
        let action = match self.plan.goal {
            Goal::Follow => MobSignal::Follow,
            Goal::Gather | Goal::Forage if self.kind == Creature::Dolphin => MobSignal::Follow,
            Goal::Investigate if self.kind == Creature::Dolphin => MobSignal::Rest,
            Goal::Rest | Goal::Investigate
                if matches!(self.kind, Creature::Allay | Creature::Dolphin)
                    && self.plan.focus.is_some() =>
            {
                MobSignal::Rest
            }
            Goal::Pursue
                if matches!(
                    self.kind,
                    Creature::Axolotl
                        | Creature::Dolphin
                        | Creature::Wolf
                        | Creature::Cat
                        | Creature::Ocelot
                ) =>
            {
                MobSignal::Follow
            }
            Goal::Skirmish if self.thrower() && self.last_seen.is_some_and(|(_, t)| t == now) => {
                if (1..=8).contains(&to_go) {
                    MobSignal::Draw(((8 - to_go) * 19 / 7) as u8)
                } else {
                    MobSignal::Follow
                }
            }
            Goal::Flee => MobSignal::Flee,
            _ if self.kind == Creature::Shulker
                && self.last_seen.is_some_and(|(_, t)| t == now) =>
            {
                if to_go <= 19 {
                    MobSignal::Draw(((19 - to_go) * 20 / 19) as u8)
                } else {
                    MobSignal::Follow
                }
            }
            _ => return None,
        };
        let target = if self.kind == Creature::Shulker
            || self.plan.goal == Goal::Skirmish && self.thrower()
        {
            self.last_seen.filter(|(_, until)| *until >= now)?.0
        } else if matches!(self.kind, Creature::Allay | Creature::Dolphin) {
            // The signal's aim adds the standing player's eye offset.
            // This flight path already points to the drop or actual eyes.
            above(self.plan.destination, -1.62)
        } else {
            self.plan.destination
        };
        Some((action, target))
    }

    pub(in crate::life) fn mark_johnny(
        brains: &mut std::collections::BTreeMap<u64, Self>,
        entity: &Entity,
        now: u64,
    ) {
        let Some(mut me) = entity
            .collision_body()
            .filter(|m| m.kind == Creature::Vindicator)
        else {
            return;
        };
        me.id = entity.id;
        brains
            .entry(entity.id)
            .or_insert_with(|| Self::new(me, now))
            .johnny = true;
    }

    pub(in crate::life) fn dodge(
        brains: &mut std::collections::BTreeMap<u64, Self>,
        entity: &Entity,
        now: u64,
    ) {
        // A projectile can reach a new arrival before its first decision.
        let Some(mut me) = entity.collision_body() else {
            return;
        };
        me.id = entity.id;
        let brain = brains.entry(me.id).or_insert_with(|| Self::new(me, now));
        brain.evade = true;
        brain.next_blink = now;
    }

    pub(in crate::life) fn cube_pulse(&self, now: u64) -> Option<crate::life::CubePulse> {
        use crate::life::CubePulse::{Jump, Land};
        let (tick, rising) = self.navigation.cube_edge?;
        let age = now.checked_sub(tick).filter(|&age| age < 3)? as u8;
        Some(if rising { Jump(age) } else { Land(age) })
    }

    pub(in crate::life) fn squid_ink(&self, now: u64) -> u8 {
        self.alarm
            .and_then(|a| now.checked_sub(a.until.saturating_sub(40)))
            .filter(|&age| age < 20)
            .map_or(0, |n| n as u8 + 1)
    }

    pub(in crate::life) fn heading(&self, from: Point) -> Point {
        std::array::from_fn(|i| self.plan.destination[i] - from[i])
    }
    pub(super) fn new(me: Mob, now: u64) -> Self {
        Self {
            kind: me.kind,
            johnny: false,
            home: me.at,
            plan: Plan::wait(Goal::Rest, me.at).until(now),
            alarm: None,
            next_refuge: 0,
            bell_refuge: None,
            night_bed: None,
            last_sleep: None,
            guard_seen: None,
            boost_until: 0,
            boost_start: None,
            ignited: false,
            wake_at: None,
            evade: false,
            defend: None,
            rearing: None,
            goat: None,
            protect: None,
            last_seen: None,
            strike: None,
            release: None,
            bow: None,
            pursuit: None,
            barrage: None,
            magic: None,
            ritual: None,
            crown: None,
            grove: None,
            herd: None,
            flight: None,
            cube_contacts: Vec::new(),
            pond_air: None,
            dolphin: None,
            bird: None,
            play_dead: None,
            drink: None,
            stare: None,
            attention: None,
            next_attack: if me.kind == Creature::Goat {
                now + 600 + mix(me.id) % 5401
            } else if me.archer()
                || me.hunter()
                || me.salvo()
                || matches!(
                    me.kind,
                    Creature::Creaking
                        | Creature::IronGolem
                        | Creature::PolarBear
                        | Creature::Dolphin
                        | Creature::Wolf
                        | Creature::Cat
                        | Creature::Ocelot
                        | Creature::Silverfish
                        | Creature::Slime
                        | Creature::MagmaCube
                )
            {
                now
            } else {
                now + 5 + mix(me.id) % 12
            },
            next_blink: if me.kind == Creature::Goat {
                now + 600 + mix(me.id ^ 0x5217) % 601
            } else {
                now
            },
            volley: 0,
            next_thought: now,
            navigation: Navigation::default(),
            egg_wait: 0,
            nest_wait: None,
            digging: None,
            grazing: 0,
            next_growth_bonus: 0,
        }
    }

    pub(super) fn step(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        (speed, difficulty, burning): (f32, Difficulty, bool),
        actions: &mut Vec<Action>,
        searches: &mut u8,
    ) {
        use Creature::*;
        if self.kind == Bat {
            self.bat_step(w, e, s, speed);
            return;
        }
        if e.rolled_up() {
            if matches!(self.plan.focus, Some(Focus::Player(_))) {
                self.next_growth_bonus = s.now + 100;
            }
            self.navigation.clear_route();
            self.plan = Plan::wait(Goal::Rest, e.at).until(s.now + 1);
            self.next_thought = s.now + 1;
            // Defense stops deliberate travel, not falling or knockback.
            self.navigation.advance(w, e, s, self.plan, speed, searches);
            return;
        }
        if self.alarm.is_some_and(|a| a.until <= s.now) {
            self.alarm = None;
            self.next_thought = s.now;
        }
        if self.kind == Goat && self.goat_step(w, e, s, (speed, difficulty), actions, searches) {
            return;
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
        // Do not let a pending bite or follow step outlive the owner.
        // A guest can leave, return, or die between scheduled decisions.
        if self.kind.companion()
            && let Some(owner) = s.me.owner
            && (s.sitting || s.player(owner).is_none()) != (self.plan.goal == Goal::Sit)
        {
            self.next_thought = s.now;
        }
        if s.me.archer()
            || self.thrower()
            || s.me.tusked()
            || s.me.hunter()
            || s.me.salvo()
            || matches!(
                self.kind,
                Guardian
                    | ElderGuardian
                    | Warden
                    | Evoker
                    | Illusioner
                    | Wither
                    | Creaking
                    | Phantom
                    | Silverfish
                    | Slime
                    | MagmaCube
            )
            || matches!(
                self.kind,
                Armadillo | Wolf | Cat | Ocelot | Parrot | IronGolem | PolarBear
            )
            || (self.kind == Pig && self.gaze(s.now).is_none())
            || s.mate.is_some()
            || self.plan.goal == Goal::Court
            || s.now >= self.next_thought
            || s.now >= self.plan.until
        {
            let plan = match self.kind {
                Sheep | Cow | Mooshroom | Chicken | Horse => self.farm_animal(w, s),
                Pig => self.pig(w, s),
                // The fuse check already chose this tick's target and movement.
                Creeper => self.plan,
                Villager => self.villager(w, s),
                Wolf => self.wolf(w, s, burning),
                Cat | Ocelot => self.feline(w, s, burning),
                Parrot => self.parrot(w, s, burning),
                Frog if s.me.young => self.plan,
                Turtle if self.nest_wait.is_some() => {
                    Plan::go(Goal::Follow, self.home, 0.07).within(0.5)
                }
                Turtle if terrain::water(at(w, cell(e.at))) && s.mate.is_none() => self.squid(w, s),
                Shulker => Plan::wait(Goal::Rest, s.me.at),
                Frog | Sniffer | Turtle => self.farm_animal(w, s),
                HappyGhast => {
                    if self.plan.goal == Goal::Roam && self.plan.until > s.now {
                        self.plan
                    } else {
                        let draw = s.draw(w);
                        let [x, y, z] = self.home;
                        let offset = |bits: u64| (bits % 13) as f32 - 6.;
                        let point = [
                            x + offset(draw),
                            y + 1. + ((draw >> 8) % 4) as f32,
                            z + offset(draw >> 16),
                        ];
                        Plan::go(Goal::Roam, point, 0.045).until(s.now + 120)
                    }
                }
                Squid => self.squid(w, s),
                GlowSquid => self.glow_plan(w, s),
                // Pollinators use a separate flight controller.
                Bee => Plan::wait(Goal::Rest, e.at),
                TropicalFish | Cod | Salmon | Pufferfish => self.school(w, s),
                SnowGolem | Llama | TraderLlama => self.throw_plan(w, s, difficulty),
                Skeleton | Stray | Bogged | Parched if e.weapon() == Weapon::Bow => {
                    self.pursuit = None;
                    self.archery(w, s, difficulty, actions)
                }
                Piglin if !s.me.young && e.weapon() != Weapon::Crossbow => {
                    self.hunt(w, s, e.weapon(), difficulty, actions)
                }
                Piglin | Pillager | Witch | Blaze | Ghast | Breeze => {
                    self.barrage(w, s, e.weapon(), difficulty, actions)
                }
                Ravager | Vex | Vindicator | PiglinBrute | Skeleton | Stray | Bogged | Parched
                | Zombie | Husk | Frostbite | Drowned | Pigman | Enderman | Endermite | Spider
                | CaveSpider | WitherSkeleton => self.hunt(w, s, e.weapon(), difficulty, actions),
                Silverfish => self.skitter(w, s),
                Slime | MagmaCube => self.cube_plan(w, s),
                Giant => Plan::wait(Goal::Rest, s.me.at),
                Allay | Axolotl | Bat | Dolphin => self.plan,
                Nautilus | ZombieNautilus => self.squid(w, s),
                Armadillo => self.armadillo_plan(w, s),
                PolarBear => self.defend_cubs(w, s, burning),
                Camel | CamelHusk | Donkey | Fox | Goat | Mule | Panda | Rabbit | SkeletonHorse
                | Strider | ZombieHorse => self.farm_animal(w, s),
                IronGolem => self.patrol(w, s, difficulty),
                CopperGolem | WanderingTrader | SulfurCube => self.roam(w, s, 0.055, 12.),
                Guardian | ElderGuardian | Warden => self.channel(w, s, actions),
                Evoker | Illusioner => self.ritual(w, s, e.weapon(), difficulty, actions),
                Wither => self.bombard(w, s, e, difficulty, actions),
                Creaking => self.stalk(w, s, e),
                Hoglin | Zoglin => self.herd_plan(w, s),
                Phantom => self.swoop(w, s, e, speed, difficulty, actions),
            };
            // A corner can hide and reveal the same target repeatedly. Keep
            // the waypoints until the body clears it, even after the eyes do.
            let same_chase = matches!(
                (self.plan.goal, plan.goal),
                (Goal::Investigate, Goal::Pursue) | (Goal::Pursue, Goal::Investigate)
            ) && plan.destination == self.plan.destination;
            if !same_chase
                && (plan.goal != self.plan.goal
                    || dist(plan.destination, self.plan.destination) > 9.)
            {
                self.navigation.clear_route();
            }
            self.plan = plan;
            self.next_thought = s.now + 4 + (s.draw(w) % 4);
        }

        if self.kind == Armadillo {
            self.armadillo_gaze(w, s);
        } else if self.kind == Wolf {
            self.wolf_gaze(w, s);
        } else if matches!(self.kind, Cat | Ocelot | Parrot | PolarBear) {
            self.companion_gaze(w, s, self.plan);
        }
        if self.kind == Phantom || e.creaking_frozen() {
            self.navigation.clear_route();
            self.navigation.recoil = None;
            return;
        }
        if self.kind == Vex && self.wake_at.is_some_and(|when| s.now >= when) {
            e.health = e.health.saturating_sub(1);
            self.wake_at = Some(s.now + 20);
        }
        if self.kind == Silverfish {
            if self.wake_at.is_some_and(|t| s.now >= t) {
                self.wake_at = None;
                actions.push(Action::Wake(cell(e.at)));
            } else if self.wake_at.is_none()
                && self.alarm.is_none()
                && self.plan.focus.is_none()
                && matches!(self.plan.goal, Goal::Rest | Goal::Roam)
                && s.draw(w).is_multiple_of(100)
            {
                actions.push(Action::Burrow(e.id, cell(e.at)));
            }
        }
        if self.kind == SnowGolem {
            actions.push(Action::Snow(e.at));
        } else if self.kind == Squid
            && s.now.is_multiple_of(20)
            && !terrain::breathable_water(at(w, cell(e.at)))
        {
            e.health = e.health.saturating_sub(1);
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
                actions.push(Action::Drop(e.at, Stack::one(344)));
            }
        } else if self.kind == Frog
            && !s.me.young
            && self.nest_wait.is_some()
            && !matches!(self.plan.goal, Goal::Flee | Goal::Pursue | Goal::Tether)
            && frogs::spawn_site(w, e.at).is_some()
        {
            actions.push(Action::Nest(e.id));
        } else if self.kind == Turtle
            && !s.me.young
            && let Some(wait) = &mut self.nest_wait
            && dist(e.at, self.home) <= 9. * 9.
        {
            *wait = wait.saturating_sub(1);
            if *wait == 0 {
                actions.push(Action::Nest(e.id));
                *wait = 20;
            }
        } else if self.kind == Sniffer && !s.me.young {
            self.sniff(w, s, actions);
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
        if self.thrower() {
            self.throw(w, s, actions);
        } else if self.kind != Parrot {
            self.attack(w, s, actions);
        }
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
        combat: (
            &splash::Alchemy,
            &recovery::Recovery,
            Difficulty,
            &mut afflictions::Afflictions,
        ),
    ) {
        if e.cube_size().is_some() {
            let Some(m) = e.collision_body() else { return };
            if e.health == 0
                || m.cube_damage() == 0
                || combat.2 == Difficulty::Peaceful
                || self
                    .cube_contacts
                    .iter()
                    .any(|&(id, until)| id == actor.owner && now < until)
                || !terrain::archer_sight(w, above(e.at, m.eye_height()), above(feet, 1.62))
            {
                return;
            }
            let raw = arrows::flight::scaled(m.cube_damage(), combat.2);
            let damage = combat.1.attack(combat.0, e.id, raw);
            let incoming = std::array::from_fn(|i| feet[i] - e.at[i]);
            if !actor.guard_hit(now, incoming, damage) {
                actor.hurt(damage, 0, true);
            }
            self.cube_contacts.retain(|&(_, until)| now < until);
            self.cube_contacts.push((actor.owner, now + 10));
            self.cube_contacts.sort_unstable();
            // Simultaneous contacts use the lowest owner for the presentation.
            if !self
                .cube_contacts
                .iter()
                .any(|&(id, until)| id < actor.owner && until == now + 10)
            {
                self.release = Some((now, feet));
            }
            return;
        }
        if now < self.next_attack
            || !matches!(self.plan.focus, Some(Focus::Player(owner)) if owner == actor.owner)
            || self.kind != Creature::Vex
                && !clear_line(
                    w,
                    above(
                        e.at,
                        if matches!(
                            self.kind,
                            Creature::Silverfish
                                | Creature::Dolphin
                                | Creature::Wolf
                                | Creature::IronGolem
                                | Creature::PolarBear
                        ) {
                            e.gaze_height()
                        } else {
                            0.65
                        },
                    ),
                    above(feet, 0.9),
                )
        {
            return;
        }
        let damage = if self.pursuit.is_some() {
            arrows::flight::scaled(self.hit_strength(e), combat.2)
        } else {
            match self.kind {
                Creature::IronGolem if combat.2 != Difficulty::Peaceful && e.fleece & 16 == 0 => {
                    Mob::guard_power(e.id, now, combat.2)
                }
                Creature::PolarBear if matches!(e.body, Body::Creature(Creature::PolarBear)) => {
                    arrows::flight::scaled(6, combat.2)
                }
                Creature::Blaze => arrows::flight::scaled(6, combat.2),
                Creature::Phantom => arrows::flight::scaled(2, combat.2),
                Creature::Silverfish => arrows::flight::scaled(1, combat.2),
                Creature::Creaking if !e.creaking_frozen() => arrows::flight::scaled(3, combat.2),
                Creature::Hoglin | Creature::Zoglin => arrows::flight::scaled(
                    Mob::tusk_damage(matches!(e.body, Body::Young(_)), e.id, now),
                    combat.2,
                ),
                Creature::Wolf if combat.2 != Difficulty::Peaceful => {
                    arrows::flight::scaled(4, combat.2)
                }
                Creature::Dolphin
                    if self.plan.goal == Goal::Pursue
                        && self.plan.until == now + 1
                        && matches!(e.body, Body::Creature(Creature::Dolphin))
                        && combat.2 != Difficulty::Peaceful =>
                {
                    arrows::flight::scaled(3, combat.2)
                }
                _ => return,
            }
        };
        let health = actor.vitals.health;
        let damage = combat.1.attack(combat.0, e.id, damage);
        let incoming = std::array::from_fn(|i| feet[i] - e.at[i]);
        if !actor.guard_hit(now, incoming, damage) {
            actor.hurt(damage, 0, true);
        } else if self.kind == Creature::Vindicator
            && matches!(e.weapon(), Weapon::IronAxe | Weapon::GoldenAxe)
        {
            actor.weapon = None;
            combat.3.disable(actor.owner, now);
        } else if self.kind == Creature::Ravager && mix(e.id ^ now) & 1 == 0 {
            self.wake_at = Some(now + 40);
        }
        self.strike = Some((now, feet));
        self.next_attack = now + 20;
        if matches!(
            self.kind,
            Creature::Phantom
                | Creature::Silverfish
                | Creature::Dolphin
                | Creature::Wolf
                | Creature::IronGolem
                | Creature::PolarBear
        ) {
            // Persist the follow-through even if the world saves on contact.
            self.release = self.strike;
        }
        self.record_contact(now);
        if matches!(self.kind, Creature::Hoglin | Creature::Zoglin) {
            self.tusk_hit(now, matches!(e.body, Body::Young(_)), feet);
        }
        if self.kind == Creature::Creaking {
            self.release = Some((now, feet));
            self.next_attack = now + 41;
        }
        if actor.vitals.health < health
            && let Some(dose) = self.melee_dose(e.weapon(), combat.2)
        {
            if self.kind == Creature::CaveSpider {
                actor.poison = actor.poison.max(dose.ticks);
            } else {
                actor.apply(dose);
            }
        }
    }
}

impl Life {
    pub(in crate::life) fn protect_owner(&mut self, owner: u64, target: u64, at: Point) {
        self.call_pack(owner, target, at, true);
    }

    pub(in crate::life) fn alert_wolves(&mut self, owner: u64, target: u64, at: Point) {
        self.call_pack(owner, target, at, false);
    }

    fn call_pack(&mut self, owner: u64, target: u64, at: Point, defensive: bool) {
        if self.environment.owner.is_empty()
            || self.horses.get(&target).is_some_and(|h| h.tamer.is_some())
        {
            return;
        }
        for e in &self.entities {
            if e.health == 0
                || !matches!(
                    e.body,
                    Body::Creature(Creature::Wolf) | Body::Young(Creature::Wolf)
                )
                || e.id == target
                || self.environment.owner.get(&e.id) != Some(&owner)
                || self.environment.sitting.contains(&e.id)
                || dist(at, e.at) > 16. * 16.
            {
                continue;
            }
            if let Some(me) = Mob::snapshot(e, &self.environment, self.night(), self.time) {
                let brain = self
                    .brains
                    .entry(e.id)
                    .or_insert_with(|| Brain::new(me, self.time));
                let memory = if defensive {
                    &mut brain.protect
                } else {
                    &mut brain.defend
                };
                *memory = Some((target, self.time + 200));
                brain.next_thought = self.time;
            }
        }
    }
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
        self.alert_wolves(owner, id, origin);
        if struck.kind == Creature::PolarBear {
            self.warn_bears(struck, Focus::Player(owner), origin);
            return;
        }
        if struck.kind == Creature::IronGolem {
            self.provoke_guardian(struck, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Wolf {
            self.warn_pack(struck, Focus::Player(owner), origin);
            return;
        }
        if struck.kind == Creature::Armadillo {
            self.startle_shell(id, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Dolphin {
            self.warn_pod(struck, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Bat {
            if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                e.fleece = 0;
            }
            return;
        }
        if matches!(
            struck.kind,
            Creature::Llama | Creature::TraderLlama | Creature::WanderingTrader
        ) {
            self.protect_caravan(struck, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Bee {
            if self.entities.iter().any(|e| e.id == id && e.health > 0) {
                self.bee_alarm(struck.at, owner);
            }
            return;
        }
        let (range, duration) = match struck.kind {
            Creature::Pigman => (16., 600),
            Creature::Hoglin if struck.young => (0., 100),
            Creature::Hoglin => (16., 200),
            Creature::Silverfish => (12., 240),
            Creature::Enderman => (0., 800),
            Creature::Warden => (0., 1200),
            Creature::Evoker | Creature::Vex | Creature::Ravager | Creature::Vindicator => {
                (12., 300)
            }
            Creature::Spider
            | Creature::CaveSpider
            | Creature::Zombie
            | Creature::Husk
            | Creature::Frostbite
            | Creature::Drowned
            | Creature::Endermite
            | Creature::Skeleton
            | Creature::Parched
            | Creature::Bogged
            | Creature::Stray => (0., 300),
            Creature::Squid | Creature::GlowSquid => (0., 40),
            Creature::Goat => (0., 100),
            Creature::Allay | Creature::Parrot => (0., 60),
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
            if me.kind != struck.kind || me.owner.is_some() && me.kind != Creature::Parrot {
                continue;
            }
            if me.kind == Creature::Hoglin && me.young && me.id != id {
                continue;
            }
            let brain = self
                .brains
                .entry(e.id)
                .or_insert_with(|| Brain::new(me, now));
            if me.kind == Creature::Silverfish && e.id == id {
                brain.wake_at.get_or_insert(now + 20);
            }
            brain.alarm = Some(Alarm {
                owner,
                origin,
                until: now + duration,
            });
            brain.next_thought = now;
            if me.kind.monster() {
                self.environment.angry.insert(e.id, now + duration);
            }
        }
    }
}
