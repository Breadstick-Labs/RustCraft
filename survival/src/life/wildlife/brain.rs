//! Individual goals, short-term memory and reactions to other actors.
use super::*;
use navigation::Navigation;
mod records;
mod vex;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct PigmanCall {
    pub direct: bool,
    pub wait: u8,
}

// A single unexposed update interrupts even the final stage of a conversion.
pub(super) fn exposure(counter: &mut Option<u16>, exposed: bool, threshold: u16) -> bool {
    if !exposed {
        *counter = None;
        return false;
    }
    let ticks = counter.get_or_insert(0);
    *ticks = ticks.saturating_add(1);
    *ticks >= threshold
}

pub(super) const CROSSBOW_USES: u16 = 465;

fn crossbow_wear<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    let wear = Option::<u16>::deserialize(d)?;
    if wear.is_some_and(|n| !(1..CROSSBOW_USES).contains(&n)) {
        return Err(serde::de::Error::custom("invalid pillager crossbow wear"));
    }
    Ok(wear)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Brain {
    // Air spent since this amphibian last touched water. A missing
    // counter is a full supply, including on older saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pond_air: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) freeze_ticks: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dolphin: Option<Box<dolphin::Pod>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "nautilus::restore"
    )]
    pub(super) nautilus: Option<Box<nautilus::Hunt>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) bird: Option<Box<parrots::Bird>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) fox: Option<Box<fox::Hunt>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) fox_guard: Option<Box<fox::Defense>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) play_dead: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) drown_ticks: Option<u16>,
    pub(super) kind: Creature,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) patrol: Option<Box<patrol::March>>,
    // A Vindicator keeps this trait after a second tag changes its caption.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) johnny: bool,
    pub(super) home: Point,
    pub(super) plan: Plan,
    pub(super) alarm: Option<Alarm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pigman_call: Option<PigmanCall>,
    pub(super) last_seen: Option<(Point, u64)>,
    pub(super) next_attack: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pursuit: Option<Box<hostile::Pursuit>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) barrage: Option<Box<hostile::Barrage>>,
    // Used shots stay with the weapon between fights. Older saves have
    // an unused crossbow when the ordinary equipment code grants one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crossbow_wear"
    )]
    pub(super) crossbow_wear: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) magic: Option<Box<hostile::Magic>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ritual: Option<Box<hostile::Ritual>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) summoned: Option<Box<vex::Summoned>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) crown: Option<Box<hostile::Crown>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) grove: Option<Box<hostile::Grove>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) herd: Option<Box<hostile::Herd>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) piglin: Option<Box<hostile::Instinct>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) play: Option<jockeys::Play>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "barter::restore"
    )]
    pub(super) barter: Option<barter::Exchange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) flight: Option<Box<hostile::Swoop>>,
    // Contact hurts each player independently, even while following a golem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) cube_contacts: Vec<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) drink: Option<(u8, u16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) hero_gift: Option<villagers::Gift>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) stare: Option<(u64, u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) bow: Option<Box<hostile::Bow>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) archer_walk: Option<Box<hostile::ArcherWalk>>,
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
    pub(super) sleeping_at: Option<Cell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_wake: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_gossip: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) guard_seen: Option<u64>,
    #[serde(default)]
    pub(in crate::life) boost_until: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life) boost_start: Option<u64>,
    #[serde(
        rename = "ignited",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub(in crate::life) legacy_ignited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) wake_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ravager_recovery: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ravager_bite: Option<u8>,
    #[serde(skip)]
    pub(super) evade: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) defend: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) rearing: Option<polar::Rearing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) panda: Option<pandas::Activity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) goat: Option<Box<goats::Run>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) protect: Option<(u64, u64)>,
    pub(super) volley: u8,
    pub(super) next_thought: u64,
    pub(super) navigation: Navigation,
    #[serde(default)]
    pub(super) egg_wait: u16,
    #[serde(
        default,
        skip_serializing_if = "full_air",
        rename = "squid_dry",
        deserialize_with = "aquatic_air"
    )]
    pub(super) dry_ticks: u16,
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
    #[serde(skip)]
    pub(super) copper: Option<Box<copper::Route>>,
}

fn full_air(dry: &u16) -> bool {
    *dry == 0
}

fn aquatic_air<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    let dry = u16::deserialize(de)?;
    if dry >= terrain::DRY_LIMIT {
        return Err(serde::de::Error::custom("invalid aquatic air supply"));
    }
    Ok(dry)
}

impl Brain {
    pub(in crate::life) fn fox_rest(&self) -> Option<bool> {
        if self.kind != Creature::Fox || self.plan.speed != 0. {
            return None;
        }
        match self.plan.goal {
            Goal::Shelter if self.plan.until == u64::MAX => Some(true),
            Goal::Sit => Some(false),
            _ => None,
        }
    }

    pub(in crate::life) fn signal(&self, now: u64) -> Option<(MobSignal, Point)> {
        if self.fox_rest().is_some() {
            return Some((MobSignal::Rest, self.plan.destination));
        }
        if self.kind.ambient_flyer() {
            // Bat waypoints refer to the body. The shared aim projection
            // expects the feet of a standing player.
            return Some((MobSignal::Rest, above(self.plan.destination, 0.45 - 1.62)));
        }
        if self.kind == Creature::Fox
            && let Some(draw) = self.fox.as_deref().and_then(fox::Hunt::pose)
        {
            return Some((MobSignal::Draw(draw), self.plan.destination));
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
        // The next load can start one tick after a crossbow release.
        if self.kind == Creature::Pillager
            && let Some(draw @ (MobSignal::Draw(_), _)) =
                self.barrage.as_ref().and_then(|b| b.signal(now))
        {
            return Some(draw);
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
                        | Creature::Nautilus
                        | Creature::ZombieNautilus
                        | Creature::Rabbit
                        | Creature::Dolphin
                        | Creature::Wolf
                        | Creature::Cat
                        | Creature::Ocelot
                        | Creature::Fox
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

    pub(in crate::life) fn squid_ink(&self, now: u64) -> Option<u8> {
        self.alarm
            .and_then(|a| now.checked_sub(a.until.saturating_sub(40)))
            .filter(|&age| age < 20)
            .map(|n| n as u8)
    }

    pub(in crate::life) fn heading(&self, from: Point) -> Point {
        std::array::from_fn(|i| self.plan.destination[i] - from[i])
    }
    pub(super) fn new(me: Mob, now: u64) -> Self {
        // Undead start at zero exposure, one tick ahead of a reset
        // tracker. Age can advance before the first simulated update.
        let fresh_zombie = me.kind.zombie_family() && !me.infected;
        Self {
            kind: me.kind,
            patrol: None,
            johnny: false,
            drown_ticks: fresh_zombie.then_some(1),
            home: me.at,
            plan: Plan::wait(Goal::Rest, me.at).until(now),
            alarm: None,
            pigman_call: None,
            next_refuge: 0,
            bell_refuge: None,
            night_bed: None,
            last_sleep: None,
            sleeping_at: None,
            last_wake: None,
            last_gossip: None,
            guard_seen: None,
            boost_until: 0,
            boost_start: None,
            legacy_ignited: false,
            wake_at: None,
            ravager_recovery: None,
            ravager_bite: None,
            evade: false,
            defend: None,
            rearing: None,
            panda: None,
            goat: None,
            protect: None,
            last_seen: None,
            strike: None,
            release: None,
            bow: None,
            archer_walk: None,
            pursuit: None,
            barrage: None,
            crossbow_wear: None,
            magic: None,
            ritual: None,
            summoned: None,
            crown: None,
            grove: None,
            herd: None,
            piglin: None,
            play: None,
            barter: None,
            flight: None,
            cube_contacts: Vec::new(),
            pond_air: None,
            freeze_ticks: (fresh_zombie || me.kind == Creature::Skeleton).then_some(1),
            dolphin: None,
            nautilus: None,
            bird: None,
            fox: None,
            fox_guard: None,
            play_dead: None,
            drink: None,
            hero_gift: None,
            stare: None,
            attention: None,
            next_attack: if me.kind == Creature::Goat {
                now + 600 + mix(me.id) % 5401
            } else if me.killer_rabbit()
                || me.archer()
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
                        | Creature::Fox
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
            dry_ticks: 0,
            nest_wait: None,
            digging: None,
            grazing: 0,
            next_growth_bonus: 0,
            copper: None,
        }
    }

    pub(super) fn step(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        (speed, rules, burning, driver, hand, caravan, ram_stands): (
            f32,
            crate::rules::ServerRules,
            bool,
            Option<Plan>,
            Weapon,
            Option<Plan>,
            &[Mob],
        ),
        actions: &mut Vec<Action>,
        searches: &mut u8,
    ) {
        use Creature::*;
        let difficulty = rules.difficulty;
        if self.kind.ambient_flyer() {
            self.ambient_step(w, e, s, speed);
            return;
        }
        if self.kind == Villager && self.sleeping_at.is_some() {
            self.navigation.clear_route();
            self.plan = Plan::wait(Goal::Rest, e.at).until(s.now + 1);
            self.next_thought = s.now + 1;
            return;
        }
        let rolled = e.rolled_up();
        if rolled || self.kind == Ravager && self.ravager_stopped(s, actions) {
            if rolled && matches!(self.plan.focus, Some(Focus::Player(_))) {
                self.next_growth_bonus = s.now + 100;
            }
            self.navigation.clear_route();
            self.plan = Plan::wait(Goal::Rest, e.at).until(s.now + 1);
            self.next_thought = s.now + 1;
            // Defense stops deliberate travel, not falling or knockback.
            self.navigation.advance(w, e, s, self.plan, speed, searches);
            if self.kind == Ravager {
                self.stun_recoil(w, e, s.me);
            }
            return;
        }
        if let Some(alarm) = self.alarm.filter(|a| a.until <= s.now) {
            if self.kind == Creature::PolarBear
                && self.plan.focus == Some(Focus::Player(alarm.owner))
            {
                self.plan.focus = None;
            }
            self.alarm = None;
            self.next_thought = s.now;
        }
        if self.kind == Fox && self.fox_motion(w, e, s, actions) {
            return;
        }
        if self.kind == Goat
            && self.goat_step(w, e, s, (speed, difficulty, ram_stands), actions, searches)
        {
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
                Armadillo
                    | Wolf
                    | Cat
                    | Ocelot
                    | Parrot
                    | IronGolem
                    | PolarBear
                    | Panda
                    | HappyGhast
            )
            || s.me.killer_rabbit()
            || self.kind.nautilus()
            || (self.kind == Fox
                && (s.work.is_some()
                    || self.fox_guard.is_some()
                    || matches!(self.plan.goal, Goal::Shelter | Goal::Sit)))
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
                HappyGhast => self.happy_ghast(w, s),
                Squid => self.squid(w, s),
                GlowSquid => self.glow_plan(w, s),
                // Pollinators use a separate flight controller.
                Bee => Plan::wait(Goal::Rest, e.at),
                TropicalFish | Cod | Salmon | Pufferfish => self.school(w, s),
                SnowGolem | Llama | TraderLlama => self.throw_plan(w, s, difficulty, caravan),
                Skeleton | Stray | Bogged | Parched if e.weapon() == Weapon::Bow => {
                    self.pursuit = None;
                    self.archery(w, s, e.age == 1, difficulty, actions)
                }
                Piglin => {
                    if let Some(plan) = self.piglin_flight(w, s) {
                        self.barrage = None;
                        self.pursuit = None;
                        plan
                    } else if !s.me.young && e.weapon() != Weapon::Crossbow {
                        self.hunt(w, s, (e.age, hand, None), difficulty, actions)
                    } else {
                        self.barrage(w, s, e.weapon(), difficulty, actions)
                    }
                }
                Pillager | Witch | Blaze | Ghast | Breeze => {
                    self.barrage(w, s, e.weapon(), difficulty, actions)
                }
                Ravager | Vex | Vindicator | PiglinBrute | Skeleton | Stray | Bogged | Parched
                | Zombie | Husk | Frostbite | Drowned | Pigman | Enderman | Endermite | Spider
                | CaveSpider | WitherSkeleton => {
                    self.hunt(w, s, (e.age, hand, None), difficulty, actions)
                }
                Silverfish => self.skitter(w, s),
                Slime | MagmaCube => self.cube_plan(w, s),
                Giant | Mannequin | ArmorStand => Plan::wait(Goal::Rest, s.me.at),
                Allay | Axolotl | Bat | Dolphin | LanternMoth => self.plan,
                Nautilus | ZombieNautilus => self.swim_nautilus(w, s, e, difficulty, actions),
                Armadillo => self.armadillo_plan(w, s),
                PolarBear => self.defend_cubs(w, s, burning),
                Panda => self.panda_plan(w, s, difficulty, actions),
                Rabbit if s.me.killer_rabbit() => self.hunt_as_rabbit(w, s, difficulty),
                Fox => self.fox_plan(w, s, difficulty),
                Camel | CamelHusk | Donkey | Goat | Mule | Rabbit | SkeletonHorse | Strider
                | ZombieHorse => self.farm_animal(w, s),
                IronGolem => self.patrol(w, s, difficulty),
                CopperGolem => self.alarm.map_or_else(
                    || self.roam(w, s, 0.055, 12.),
                    |alarm| Plan::escape(s.me, alarm.origin, 0.11).until(s.now + 8),
                ),
                WanderingTrader => self.traveler(w, s),
                SulfurCube => self.roam(w, s, 0.055, 12.),
                Guardian | ElderGuardian | Warden => self.channel(w, s, actions),
                Evoker | Illusioner => self.ritual(w, s, e.weapon(), rules, actions),
                Wither => self.bombard(w, s, e, difficulty, actions),
                Creaking => self.stalk(w, s, e),
                Hoglin | Zoglin => self.herd_plan(w, s),
                Phantom => self.swoop(w, s, e, speed, difficulty, actions),
            };
            let mut plan = s.me.raid_approach(plan);
            if self.kind == Piglin
                && matches!(plan.goal, Goal::Rest | Goal::Roam)
                && let Some(retreat) = self.avoid_souls(w, s.me)
            {
                plan = retreat;
            }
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
            if self.kind == Fox {
                self.stalk_prey(w, s, &mut plan);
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
        if self.kind == Phantom
            || self.kind.nautilus() && self.plan.goal == Goal::Pursue
            || e.creaking_frozen()
        {
            self.navigation.clear_route();
            self.navigation.recoil = None;
            return;
        }
        if self.kind == Silverfish {
            if self.wake_at.is_some_and(|t| s.now >= t) {
                self.wake_at = None;
                actions.push(Action::Wake(cell(e.at), s.draw(w)));
            } else if self.wake_at.is_none()
                && self.alarm.is_none()
                && self.plan.focus.is_none()
                && matches!(self.plan.goal, Goal::Rest | Goal::Roam)
                && let Some(host) = silverfish::burrow_site(e, s.draw(w))
            {
                actions.push(Action::Burrow(e.id, host));
            }
        }
        if self.kind == SnowGolem {
            actions.push(Action::Snow(e.at));
        }
        if e.health == 0 {
            return;
        }
        // Only active adults count down. The interval survives a save and
        // sleeping outside simulation range cannot skip or stack up eggs.
        if self.kind == Chicken && !s.me.young && !s.jockey_chicken {
            if self.egg_wait == 0 {
                self.egg_wait = 6_000 + (s.draw(w) % 6_001) as u16;
            }
            self.egg_wait -= 1;
            if self.egg_wait == 0 {
                let egg = Stack {
                    meta: u64::from(family::egg_variant(e.form.coat())),
                    ..Stack::one(344)
                };
                actions.push(Action::Drop(e.at, egg));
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
            self.attack(w, s, actions, false);
        }
        // A rider can direct movement while its mount keeps its own
        // target, attacks, and reactions to knockback.
        let start = e.at;
        let walking = self.kind == Creaking && self.navigation.recoil.is_none();
        self.navigation
            .advance(w, e, s, driver.unwrap_or(self.plan), speed, searches);
        if walking && self.navigation.impulse.is_none() && self.leaves_grove(start, e.at) {
            // The floor can give way even at the limit of a chase.
            e.at = [start[0], start[1].min(e.at[1]), start[2]];
            self.navigation.clear_route();
        }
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

    pub(in crate::life) fn contact_origin(&self, e: &Entity, now: u64) -> Point {
        // A Vex strikes before moving. It can already be on the far
        // side of a shield when the player consumes this step's attack.
        if self.kind == Creature::Vex {
            self.navigation.vex_origin(now).unwrap_or(e.at)
        } else {
            e.at
        }
    }

    pub(in crate::life) fn contact(
        &mut self,
        w: &mut World,
        e: &Entity,
        actor: &mut Explorer,
        (feet, player): (Point, Option<&Player>),
        now: u64,
        combat: (
            &splash::Alchemy,
            &recovery::Recovery,
            Difficulty,
            &mut afflictions::Afflictions,
            Option<Stack>,
        ),
    ) -> (bool, Option<Point>) {
        let (alchemy, recovery, difficulty, afflictions, mouth) = combat;
        if e.cube_size().is_some() {
            let Some(m) = e.collision_body() else {
                return (false, None);
            };
            if e.health == 0
                || m.cube_damage() == 0
                || difficulty == Difficulty::Peaceful
                || self
                    .cube_contacts
                    .iter()
                    .any(|&(id, until)| id == actor.owner && now < until)
                || !terrain::archer_sight(w, above(e.at, m.eye_height()), above(feet, 1.62))
            {
                return (false, None);
            }
            let raw = f32::from(recovery.attack(alchemy, e.id, m.cube_damage()));
            let damage = match difficulty {
                Difficulty::Easy => raw.min(raw / 2. + 1.),
                Difficulty::Normal => raw,
                Difficulty::Hard => raw * 1.5,
                Difficulty::Peaceful => 0.,
            };
            let incoming = std::array::from_fn(|i| feet[i] - e.at[i]);
            let landed = !actor.guard_against(now, incoming, damage as u8, Combatant::Mob(e.id))
                && actor.contact_hit(damage);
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
            return (landed, None);
        }
        if self.kind.nautilus() && !self.shell_impact(e, feet, now) {
            return (false, None);
        }
        let spear = self.take_player_spear(actor.owner, feet, now);
        if spear.is_none()
            && (now < self.next_attack
                || !matches!(self.plan.focus, Some(Focus::Player(owner)) if owner == actor.owner)
                || !matches!(self.kind, Creature::Vex | Creature::Phantom)
                    && !clear_line(
                        w,
                        above(
                            e.at,
                            if matches!(
                                self.kind,
                                Creature::Silverfish
                                    | Creature::Nautilus
                                    | Creature::ZombieNautilus
                                    | Creature::Dolphin
                                    | Creature::Rabbit
                                    | Creature::Wolf
                                    | Creature::Fox
                                    | Creature::IronGolem
                                    | Creature::PolarBear
                                    | Creature::Panda
                            ) {
                                e.gaze_height()
                            } else {
                                0.65
                            },
                        ),
                        above(feet, 0.9),
                    ))
        {
            return (false, None);
        }
        if self.kind == Creature::Phantom {
            let eye = player.map_or_else(
                || above(feet, actor.eye_height(false)),
                |p| actor.aiming_player(p).eye().to_array(),
            );
            if !self.sweep_sight(w, e, eye) {
                return (false, None);
            }
        }
        // A push-only contact must not gain damage from a strength
        // effect or spend the defender's shield/armor durability.
        if spear.is_some_and(|hit| hit.damage == 0) {
            self.strike = Some((now, feet));
            self.record_contact(now);
            return (false, None);
        }
        let damage = if let Some(hit) = spear {
            arrows::flight::scaled(recovery.spear_damage(e.id, hit.damage), difficulty)
        } else if self.pursuit.is_some() {
            arrows::flight::scaled(self.hit_strength(e, recovery), difficulty)
        } else {
            match self.kind {
                Creature::IronGolem
                    if difficulty != Difficulty::Peaceful && e.form != Form::Constructed =>
                {
                    Mob::guard_power(e.id, now, difficulty)
                }
                Creature::Panda | Creature::Nautilus | Creature::ZombieNautilus
                    if difficulty != Difficulty::Peaceful =>
                {
                    arrows::flight::scaled(self.kind.species().hit, difficulty)
                }
                Creature::PolarBear
                    if self.plan.goal == Goal::Pursue
                        && matches!(e.body, Body::Creature(Creature::PolarBear)) =>
                {
                    arrows::flight::scaled(6, difficulty)
                }
                Creature::Rabbit if e.killer_rabbit() && difficulty != Difficulty::Peaceful => {
                    arrows::flight::scaled(rabbits::DAMAGE, difficulty)
                }
                Creature::Blaze => arrows::flight::scaled(6, difficulty),
                Creature::Phantom => arrows::flight::scaled(2, difficulty),
                Creature::Silverfish => arrows::flight::scaled(1, difficulty),
                Creature::Creaking if !e.creaking_frozen() => arrows::flight::scaled(3, difficulty),
                Creature::Hoglin | Creature::Zoglin => arrows::flight::scaled(
                    Mob::tusk_damage(matches!(e.body, Body::Young(_)), e.id, now),
                    difficulty,
                ),
                Creature::Fox
                    if self.plan.goal == Goal::Pursue
                        && self.plan.until == now + 1
                        && self.fox_guard.is_some()
                        && difficulty != Difficulty::Peaceful =>
                {
                    let bite = self.kind.species().hit;
                    let hit = mouth.map_or(bite, |item| combat::armed_hit(bite, item));
                    arrows::flight::scaled(hit, difficulty)
                }
                Creature::Wolf if difficulty != Difficulty::Peaceful => {
                    arrows::flight::scaled(4, difficulty)
                }
                Creature::Dolphin
                    if self.plan.goal == Goal::Pursue
                        && self.plan.until == now + 1
                        && matches!(e.body, Body::Creature(Creature::Dolphin))
                        && difficulty != Difficulty::Peaceful =>
                {
                    arrows::flight::scaled(3, difficulty)
                }
                _ => return (false, None),
            }
        };
        let damage = if spear.is_some() {
            damage
        } else {
            recovery.attack(alchemy, e.id, damage)
        };
        let origin = self.contact_origin(e, now);
        let incoming = std::array::from_fn(|i| feet[i] - origin[i]);
        let mut landed = false;
        let mut launch = None;
        if !actor.guard_against(now, incoming, damage, Combatant::Mob(e.id)) {
            landed = actor.apply_hit(damage, 0, true);
            if landed && self.kind.nautilus() {
                let strength =
                    8. * actor.gear.knockback_scale() / incoming[0].hypot(incoming[2]).max(0.001);
                launch = Some([incoming[0] * strength, 0., incoming[2] * strength]);
            }
        } else if self.kind == Creature::Vindicator
            && matches!(e.weapon(), Weapon::IronAxe | Weapon::GoldenAxe)
        {
            actor.weapon = None;
            afflictions.disable(actor.owner, now);
        } else if self.kind == Creature::Ravager {
            launch = Some(self.guarded_bite(e, feet, now));
        }
        self.strike = Some((now, feet));
        self.next_attack = now + 20;
        if self.kind == Creature::Panda {
            self.finish_panda_bite(e.form.coat());
        }
        if matches!(
            self.kind,
            Creature::Phantom
                | Creature::Silverfish
                | Creature::Dolphin
                | Creature::Rabbit
                | Creature::Wolf
                | Creature::Fox
                | Creature::IronGolem
                | Creature::PolarBear
                | Creature::Panda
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
        if landed && let Some(dose) = self.melee_dose(e, recovery, difficulty) {
            if self.kind == Creature::CaveSpider {
                actor.poison = actor.poison.max(dose.ticks);
            } else {
                actor.apply(dose);
            }
        }
        (landed, launch)
    }
}

impl Life {
    pub(in crate::life) fn protect_owner(&mut self, owner: u64, target: u64, at: Point) {
        self.warn_foxes(owner, Focus::Creature(target), at);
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
        self.alarm_at(None, id, owner, origin);
    }

    pub(in crate::life) fn alarm_at(
        &mut self,
        w: Option<&World>,
        id: u64,
        owner: u64,
        origin: Point,
    ) {
        let now = self.time;
        let night = self.night();
        let Some(struck) = self
            .entities
            .iter()
            .find(|e| e.id == id && (e.health > 0 || !e.needs_live_alarm()))
            .and_then(|e| Mob::snapshot(e, &self.environment, night, now))
        else {
            return;
        };
        if struck.kind.is_display() {
            return;
        }
        self.alert_wolves(owner, id, origin);
        if struck.young
            && struck.kind == Creature::Piglin
            && self.entities.iter().any(|e| e.id == id && e.health > 0)
        {
            self.release_passenger_mob(id);
        }
        if matches!(struck.kind, Creature::Piglin | Creature::PiglinBrute)
            && let Some(w) = w
        {
            self.warn_piglins(w, struck, owner, origin);
            return;
        }
        if struck.kind == Creature::Panda {
            self.warn_pandas(struck, Focus::Player(owner), origin);
            return;
        }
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
        if struck.kind.zombie_family() || struck.kind == Creature::Pigman {
            self.warn_zombies(struck, owner, origin, true);
            return;
        }
        if struck.kind == Creature::Armadillo {
            self.startle_shell(w, id, Focus::Player(owner));
            return;
        }
        if struck.kind.nautilus() {
            self.provoke_nautilus(struck, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Dolphin {
            self.warn_pod(struck, Focus::Player(owner));
            return;
        }
        if struck.kind == Creature::Bat {
            if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                e.form = Form::Natural;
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
            Creature::Rabbit if struck.killer_rabbit() => (0., 200),
            Creature::Hoglin if struck.young => (0., 100),
            Creature::Hoglin => (16., 200),
            Creature::Silverfish => (12., 240),
            Creature::Enderman => (0., 800),
            Creature::Warden => (0., 1200),
            // Striking a traveller ends its watch. Only the patrol challenge
            // can bring in allies already watching that same attacker.
            Creature::Pillager if self.brains.get(&id).is_some_and(|b| b.patrol.is_some()) => {
                (0., 100)
            }
            Creature::Evoker | Creature::Vex | Creature::Ravager | Creature::Vindicator => {
                (12., 300)
            }
            Creature::Spider
            | Creature::CaveSpider
            | Creature::Endermite
            | Creature::Witch
            | Creature::Skeleton
            | Creature::Parched
            | Creature::Bogged
            | Creature::Stray => (0., 300),
            Creature::Squid | Creature::GlowSquid => (0., 40),
            Creature::Goat => (0., 100),
            Creature::CopperGolem => (0., 65),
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
                brain.call_for_help(now, e.id, e.age);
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
