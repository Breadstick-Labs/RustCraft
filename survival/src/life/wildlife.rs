//! Authoritative creature simulation, shared by solo worlds and multiplayer hosts.
//! Each creature decides from the same start-of-tick positions. Apply attacks,
//! projectiles and terrain edits afterwards so iteration order cannot grant a turn.
use super::*;
use crate::environment::mix;
#[cfg(test)]
use rustcraft_voxel::Generator;
use rustcraft_voxel::player::Player;
use std::collections::BTreeSet;

mod allay;
pub(super) mod armadillo;
mod attention;
mod barter;
pub(super) mod bat;
pub(super) mod bees;
mod brain;
mod caravan;
mod copper;
pub(super) use copper::Patina;
mod crossing;
pub use crossing::GateGuests;
pub(super) use crossing::GateIntent;
mod cubes;
mod dispenser;
pub(super) use dispenser::outlet_order;
pub(super) mod display;
pub use display::DisplayGear;
mod dolphin;
mod endermen;
mod family;
mod felines;
mod fox;
mod frogs;
pub(super) mod glow;
mod goats;
mod guardian_patrol;
mod happy_ghast;
mod hatch;
mod heat;
mod herd;
mod horde;
pub(super) use horde::Horde;
pub mod horses;
mod hostile;
mod insomnia;
mod jockeys;
pub use jockeys::Jockey;
mod pandas;
mod parrots;
mod patrol;
mod polar;
pub(super) use insomnia::NightWatch;
mod loadout;
mod losses;
mod nautilus;
mod navigation;
mod nearby;
mod pond;
mod projectiles;
mod rabbits;
mod raids;
pub(super) use raids::{Bells, Raids};
pub mod recovery;
mod relic;
pub mod schools;
pub(super) mod sentries;
mod spyglass;
pub use relic::OminousLoad;
pub(super) use relic::{CarriedOmens, Relics};
mod silverfish;
mod sniffer;
mod spawn;
mod spawners;
mod sunlight;
mod terrain;
mod throwing;
mod trader;
mod transformation;
mod warnings;
mod waves;
mod wolves;
pub(super) use waves::Waves;
#[cfg(test)]
mod tests;
pub mod villagers;

pub(super) use brain::Brain;
use brain::{Goal, Plan};
pub(super) use family::Families;
use projectiles::Action;
use terrain::{above, clear_line};

const ACTIVE_RADIUS: f32 = 64.;
/// A wall can appear in front of an entire crowd on one tick. Bound the work
/// for the dimension as a whole as well as the size of each local search.
const DETOURS_PER_TICK: u8 = 12;

#[derive(Clone, Copy)]
pub(super) struct Observer {
    pub(super) feet: Point,
    pub(super) height: f32,
    pub(super) owner: u64,
    eye: Point,
    pub(super) gaze: Point,
    motion: Point,
    hands: [Option<Stack>; 2],
    helmet: u16,
    empty_armor: [bool; 4],
    pub(super) active: bool,
    pub(super) vulnerable: bool,
    pub(super) position_only: bool,
    awake_ticks: u32,
    sleep: Option<(Cell, Cell)>,
    target_visibility: f32,
    gold: bool,
    health: u8,
    poisoned: bool,
    slow: bool,
    weak: bool,
    quiet: bool,
    swimming: bool,
    startling: bool,
    pub(super) piloting: bool,
    ride_or_flight: bool,
    animal_mount: Option<u64>,
    struck: bool,
    grounded: bool,
}

impl Observer {
    pub(super) fn body(&self) -> rustcraft_voxel::player::PlayerBody {
        rustcraft_voxel::player::PlayerBody {
            feet: self.feet,
            height: self.height,
        }
    }

    pub(super) fn pushed_body(&self, w: &World) -> rustcraft_voxel::player::PlayerBody {
        let mut body = self.body();
        body.feet = w.pushed_feet(body);
        body
    }

    // Attraction is visual. Either hand can draw a creature's attention
    // without spending, transferring or otherwise using the item.
    fn offers(&self, accepts: impl FnMut(Stack) -> bool) -> bool {
        self.hands.into_iter().flatten().any(accepts)
    }

    pub(super) fn looting(players: &[Self], owner: u64) -> u8 {
        players
            .iter()
            .find(|p| !p.position_only && p.active && p.owner == owner)
            .and_then(|p| p.hands[0])
            .map_or(0, |s| s.active_spells().level(21))
    }

    fn holds(&self, item: u16) -> bool {
        self.offers(|s| s.id == item)
    }

    pub(super) fn equipment_vacant(&self, slot: Slot) -> bool {
        match slot {
            Slot::Offhand => self.hands[1].is_none(),
            Slot::Armor(i) => self.empty_armor.get(usize::from(i)) == Some(&true),
            _ => false,
        }
    }

    pub(super) fn at(feet: Point) -> Self {
        Self {
            feet,
            height: rustcraft_voxel::player::HEIGHT,
            eye: above(feet, 1.62),
            gaze: [0.; 3],
            motion: [0.; 3],
            owner: 0,
            hands: [None; 2],
            helmet: 0,
            empty_armor: [false; 4],
            active: true,
            vulnerable: true,
            position_only: true,
            awake_ticks: 0,
            sleep: None,
            target_visibility: 1.,
            gold: false,
            health: 20,
            poisoned: false,
            slow: false,
            weak: false,
            quiet: false,
            swimming: false,
            startling: false,
            ride_or_flight: false,
            animal_mount: None,
            struck: false,
            grounded: true,
            piloting: false,
        }
    }

    pub(super) fn new(actor: &Explorer, player: &Player) -> Self {
        use crate::alchemy::Effect;
        let active =
            actor.vitals.health > 0 && actor.journey.ending != crate::encounter::Ending::Reading;
        Self {
            feet: player.feet,
            height: player.height(),
            owner: actor.owner,
            eye: actor.aiming_player(player).eye().to_array(),
            gaze: player.forward().to_array(),
            motion: player.throw_motion(),
            hands: [actor.pack.items.belt[player.slot], actor.gear.offhand],
            helmet: actor.gear.armor[0].map_or(0, |s| s.id),
            empty_armor: actor.gear.armor.map(|slot| slot.is_none()),
            active,
            vulnerable: active && actor.mode != crate::progress::Mode::Creative,
            position_only: false,
            awake_ticks: actor.awake_ticks,
            sleep: match actor.interaction.activity {
                Activity::Resting { head, foot, .. } => Some((head, foot)),
                _ => None,
            },
            gold: actor
                .gear
                .armor
                .iter()
                .flatten()
                .any(|s| (314..=317).contains(&s.id)),
            health: actor.vitals.health,
            poisoned: actor.poison > 0 || actor.gear.active(Effect::Poison).is_some(),
            slow: actor.gear.active(Effect::Slowness).is_some(),
            quiet: player.sneaking,
            piloting: false,
            ride_or_flight: actor.flying || actor.mount.is_some(),
            animal_mount: match actor.mount {
                Some(Ride::Horse(id) | Ride::Pig(id)) => Some(id),
                _ => None,
            },
            struck: actor.vitals.hurt_phase() > 0.,
            grounded: player.grounded(),
            swimming: actor.sprint_swim && actor.mount.is_none() && !actor.flying,
            startling: actor.sprinting_now || actor.mount.is_some(),
            weak: actor.gear.active(Effect::Weakness).is_some(),
            target_visibility: actor.gear.visibility(false)
                * if player.sneaking { 0.8 } else { 1. },
        }
    }
}

#[derive(Clone, Copy)]
struct Mob {
    id: u64,
    at: Point,
    kind: Creature,
    young: bool,
    infected: bool,
    feigning: bool,
    owner: Option<u64>,
    threat: bool,
    veiled: bool,
    patrolling: bool,
    raid: Option<raids::Duty>,
    aid_health: Option<u16>,
    form: Form,
    llama_strength: u8,
    harnessed: bool,
}

impl Mob {
    fn seeks_turtle_eggs(self) -> bool {
        self.kind.zombie_family() || self.kind == Creature::Pigman
    }

    fn in_simulation_range(self, w: &World, players: &[Observer]) -> bool {
        active(self.at, players)
            || visible_and_loaded(w, self.at, players)
            || self.approaching(w, players)
    }

    fn unowned(kind: Creature, at: Point, young: bool) -> Self {
        Self {
            id: 0,
            kind,
            at,
            young,
            owner: None,
            infected: false,
            feigning: false,
            threat: false,
            patrolling: false,
            raid: None,
            aid_health: None,
            form: Form::Natural,
            llama_strength: 0,
            harnessed: false,
            veiled: false,
        }
    }

    fn snapshot(
        e: &Actor,
        env: &crate::environment::Environment,
        night: bool,
        now: u64,
    ) -> Option<Self> {
        let (kind, young) = match e.body {
            Body::Creature(kind) => (kind, false),
            Body::Young(kind) => (kind, true),
            _ => return None,
        };
        let owner = env.owner.get(&e.id).copied();
        let threat = match kind {
            Creature::Spider if night => true,
            Creature::Spider | Creature::Enderman | Creature::Pigman => {
                env.angry.get(&e.id).is_some_and(|&until| until > now)
            }
            _ => kind.monster(),
        };
        Some(Self {
            id: e.id,
            at: e.at,
            kind,
            young,
            owner,
            infected: e.zombie_villager().is_some(),
            feigning: false,
            threat,
            patrolling: false,
            raid: None,
            aid_health: None,
            form: e.form,
            llama_strength: 0,
            harnessed: false,
            veiled: false,
        })
    }
}

/// Reuse bounds across the strokes of one machine tick. Bodies keep their
/// stable indices until the effects of this tick are applied.
pub(super) fn piston_contacts(
    entities: &mut [Entity],
) -> impl FnMut(&mut World, rustcraft_voxel::machines::Stroke) -> bool + '_ {
    use rustcraft_voxel::machines::PushBounds;
    const GROUP: usize = 32;
    let mut bounds: Vec<PushBounds> = Vec::new();
    let mut shifts = Vec::new();
    move |w, stroke| {
        // A quiet circuit or small herd needs no index.
        if bounds.is_empty() && entities.len() > GROUP {
            for group in entities.chunks(GROUP) {
                let mut area = PushBounds::default();
                for e in group {
                    area.include(e.at, e.pressure_body());
                }
                bounds.push(area);
            }
        }

        // Test all bodies before moving any. A trapped pickup must stall
        // the same stroke as a creature without clearance.
        shifts.clear();
        for (i, group) in entities.chunks(GROUP).enumerate() {
            if bounds.get(i).is_some_and(|area| !area.may_touch(stroke)) {
                continue;
            }
            for (j, e) in group.iter().enumerate() {
                if e.health == 0 {
                    continue;
                }
                let end = if matches!(e.body, Body::Drop(_)) {
                    stroke.pickup(w, e.at)
                } else if let Some(me) = e.collision_body() {
                    stroke.displace(w, me.at, me.radius(), me.height())
                } else {
                    continue;
                };
                let Some(end) = end else { return false };
                if end != e.at {
                    shifts.push((i * GROUP + j, end));
                }
            }
        }
        for &(i, end) in &shifts {
            let e = &mut entities[i];
            stroke.launch(w, e.at, end, e.pressure_body());
            e.at = end;
            // A second stroke can reach a body at its new location.
            if let Some(area) = bounds.get_mut(i / GROUP) {
                area.include(end, e.pressure_body());
            }
        }
        true
    }
}

#[cfg(test)]
static NO_SEATS: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();

struct Senses<'a> {
    trusted: Option<[u64; 2]>,
    lead: Option<Point>,
    me: Mob,
    others: &'a [(usize, Mob)],
    groups: &'a [nearby::Group],
    moved_pets: &'a [Point],
    players: &'a [Observer],
    now: u64,
    night: bool,
    sunny: bool,
    sitting: bool,
    ridden: bool,
    jockey_chicken: bool,
    seats: &'a std::collections::BTreeMap<u64, u64>,
    work: Option<Point>,
    mate: Option<Point>,
}

impl Senses<'_> {
    fn neighbors(&self) -> impl Iterator<Item = Mob> + '_ {
        self.others.iter().map(|&(_, mob)| mob)
    }

    fn closest(&self, range: f32, filter: impl FnMut(&Mob) -> bool) -> Option<Mob> {
        self.closest_matching(range, None, filter)
    }

    fn visible_kind(&self, w: &mut World, range: f32, kind: Creature) -> Option<Mob> {
        let eye = above(self.me.at, self.me.eye_height());
        self.closest_matching(range, Some(kind), |m| {
            clear_line(w, eye, above(m.at, m.eye_height() * 0.75))
        })
    }

    fn visible_mob(&self, w: &mut World, range: f32, filter: impl Fn(&Mob) -> bool) -> Option<Mob> {
        let eye = above(self.me.at, self.me.eye_height());
        self.closest(range, |m| {
            filter(m) && clear_line(w, eye, above(m.at, m.eye_height() * 0.75))
        })
    }

    fn player(&self, owner: u64) -> Option<Observer> {
        self.players
            .iter()
            .filter(|p| p.active && p.owner == owner)
            .min_by(|a, b| dist(a.feet, self.me.at).total_cmp(&dist(b.feet, self.me.at)))
            .copied()
    }

    fn closest_player(&self, range: f32, filter: impl Fn(&Observer) -> bool) -> Option<Observer> {
        self.players
            .iter()
            .filter(|p| p.active && filter(p))
            .map(|p| (dist(self.me.at, p.feet), p))
            .filter(|(distance, _)| *distance <= range * range)
            .min_by(|(a, first), (b, second)| a.total_cmp(b).then(first.owner.cmp(&second.owner)))
            .map(|(_, p)| *p)
    }

    fn visible_player(
        &self,
        w: &mut World,
        range: f32,
        filter: impl Fn(&Observer) -> bool,
    ) -> Option<Observer> {
        let mut best = None;
        let mut limit = range * range;
        for player in self.players {
            let d = dist(self.me.at, player.feet);
            if player.active
                && filter(player)
                && (d < limit
                    || (d == limit && best.is_some_and(|p: Observer| player.owner < p.owner)))
                && clear_line(
                    w,
                    above(self.me.at, self.me.eye_height()),
                    above(player.feet, 1.),
                )
            {
                limit = d;
                best = Some(*player);
            }
        }
        best
    }

    /// Deterministic per individual, independent of entity order and render frames.
    fn draw(&self, w: &World) -> u64 {
        mix(w.seed() ^ self.me.id.rotate_left(31) ^ self.now)
    }
}

fn hot(w: &World, p: Point) -> bool {
    use rustcraft_voxel::climate::Habitat::*;
    let [x, y, z] = cell(p);
    w.generator().is_nether()
        || matches!(
            w.habitat(x, y, z),
            Desert
                | Badlands
                | ErodedBadlands
                | WoodedBadlands
                | Savanna
                | SavannaPlateau
                | WindsweptSavanna
        )
}

fn active(at: Point, players: &[Observer]) -> bool {
    players
        .iter()
        .any(|p| dist(at, p.feet) <= ACTIVE_RADIUS * ACTIVE_RADIUS)
}

// Keep both sides of a visible fight running, including their shots, while
// the terrain around them is loaded. A target might be a passive creature.
fn visible_and_loaded(w: &World, at: Point, players: &[Observer]) -> bool {
    let [x, _, z] = cell(at);
    players
        .iter()
        .any(|p| dist(at, p.feet) < Life::VIEW_RADIUS_SQUARED)
        && spawn::ready(w, x, z)
}

impl Life {
    // Accepted meals and growth-lock flowers share a 16 tick affection.
    // Pulse the first eight host frames for species with a distinct eat cue.
    fn meal_pulse(&self, id: u64) -> bool {
        self.affection
            .get(&id)
            .is_some_and(|&end| end >= self.time.saturating_add(8))
    }

    pub(super) fn light_creeper(&mut self, index: usize) -> bool {
        let Some(me) = Mob::snapshot(
            &self.entities[index],
            &self.environment,
            self.night(),
            self.time,
        ) else {
            return false;
        };
        self.brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, self.time));
        !std::mem::replace(&mut self.creepers.entry(me.id).or_default().ignited, true)
    }
    pub(super) fn wildlife_step(&mut self, w: &mut World, players: &[Observer]) {
        self.swimmers_in_tow.clear();
        self.horse_steps.clear();
        self.shell_breath.retain(|_, until| *until > self.time);
        self.refresh_traders(w, players);
        self.retire_visitors(w, players);
        self.retire_wildlife(w, players);
        if !self.glow_squids.is_empty() && !players.is_empty() {
            self.retire_glow_squids(players);
        }
        self.city_residents(w, players);
        self.shulker_bullets(w, players);
        self.shoulder_step(w, players);
        self.step_missiles(w, players);
        self.storm_traps(w, players);
        self.weather_golems(w);
        let mut seats = self.sync_jockeys();
        self.spider_riders(w, &mut seats, players);
        let ravager_riders = self.ravager_riders(w, &mut seats, players);
        // Steering uses the rider's last complete plan, independent of
        // visitation order. The new aim still launches from this tick's seat.
        let steering: std::collections::BTreeMap<_, _> = seats
            .iter()
            .filter_map(|(&rider, &mount)| {
                if self.jockey_on(mount).is_some_and(|front| front != rider) {
                    return None;
                }
                self.brains.get(&rider).map(|brain| (mount, brain.plan))
            })
            .collect();
        let now = self.time;
        let night = self.night();
        let sunny = !night
            && self.environment.weather == crate::environment::Weather::Clear
            && w.generator().is_overworld();
        self.burning.retain(|_, until| *until > now);

        // Older worlds used a single anger timer for every pigman.
        if self.pigman_anger > now {
            for e in &self.entities {
                if matches!(e.body, Body::Creature(Creature::Pigman)) {
                    self.environment.angry.insert(e.id, self.pigman_anger);
                }
            }
        }
        self.pigman_anger = 0;

        let targets = self.lead_targets(w, players);
        let mut mobs = self.prepare_mobs(w, players, night);
        let caravans = self.caravans(&mobs, &targets);
        let ram_stands = self.ram_stands(w, players, &mobs);
        let play = self.piglin_play(w, &mobs, &mut seats);
        self.shoulder_calls(&mobs, players);
        self.armadillo_steps(w, players, &mut mobs);
        let mut collected = BTreeSet::new();
        let mut panda_food = pandas::Forage::default();
        let mut finds = std::collections::BTreeMap::new();
        for (index, mob) in &mut mobs {
            if mob.kind == Creature::WanderingTrader && !mob.young {
                self.trader_drink(w, mob);
            }
            if mob.kind == Creature::Fox
                && let Some(at) = self.fox_turn(w, *index, mob, &mut collected)
            {
                finds.insert(mob.id, at);
            }
        }
        self.assign_work(w, &mobs, players);
        self.hear_bells(w, &mobs);
        self.village_watch(w, &mut mobs, players);
        let groups = nearby::groups(&mobs);
        self.scavenge(w, &mobs, &mut collected);
        let partners = self.partners(w, &mobs);
        let mut actions = Vec::new();
        let mut arrivals = Vec::new();
        let mut guards = Vec::new();
        let mut bites = Vec::new();
        let mut blocks = Vec::new();
        let mut searches = DETOURS_PER_TICK;
        let mut flown = Vec::new();
        let mut moved_pets = Vec::new();
        let mut breached = Vec::new();
        let mut copper = copper::Work::new(&mobs, &self.brains, now);
        let mut gold = hostile::GoldHolders::new(players);
        // Rotate priority so the same individuals cannot take every search.
        let first = (now as usize).wrapping_mul(usize::from(DETOURS_PER_TICK)) % mobs.len().max(1);
        for &(index, me) in mobs[first..].iter().chain(&mobs[..first]) {
            self.afflictions.aura(&self.entities[index], now, players);
            let barter = if me.kind == Creature::Piglin {
                self.barter_turn(w, me, players, &mut collected)
            } else if me.kind == Creature::WanderingTrader
                && self.families.browsing.contains_key(&me.id)
            {
                Some(Plan::wait(Goal::Rest, me.at))
            } else {
                None
            };
            if me.kind == Creature::Enderman
                && self.rules.mob_griefing
                && let Some(site) = self.entities[index].enderman_site(w.seed(), now)
            {
                blocks.push((me.id, me.at, site));
            }
            let seated = self.passengers.contains_key(&me.id);
            if seated && me.kind != Creature::CopperGolem {
                if me.kind == Creature::Allay && !me.young {
                    self.seated_courier(w, index, me, now);
                }
                if let Some(fish) = self.swimmers.get_mut(&me.id) {
                    fish.breathe(w, me, &mut self.entities[index]);
                }
                continue;
            }
            let mate = partners.get(&me.id).map(|&(_, mate)| mate.at);
            let egg_seeker = me.seeks_turtle_eggs();
            let work = if me.kind == Creature::Fox {
                finds.get(&me.id).copied()
            } else if me.kind == Creature::IronGolem {
                self.families.offers.get(&me.id).and_then(|&(id, _)| {
                    mobs.iter()
                        .find(|(_, m)| m.id == id)
                        .map(|(_, m)| above(m.at, m.eye_height() - 1.62))
                })
            } else if egg_seeker {
                self.rules
                    .mob_griefing
                    .then(|| self.environment.turtle_bait(w, me.at))
                    .flatten()
            } else {
                self.mill
                    .as_ref()
                    .and_then(|mill| mill.destination(me.id, me.at))
                    .or_else(|| self.workplace(me))
            };
            let mut senses = Senses {
                trusted: self.families.trust.get(&me.id).copied(),
                lead: targets.get(&me.id).copied(),
                me,
                others: &mobs,
                groups: &groups,
                moved_pets: &moved_pets,
                mate,
                players,
                now,
                night,
                sunny: if me.kind == Creature::Fox {
                    !night
                        && w.generator().is_overworld()
                        && self.environment.weather != crate::environment::Weather::Thunder
                } else {
                    sunny && !self.alchemy.fireproof(me.id)
                },
                sitting: self.environment.sitting.contains(&me.id)
                    || (me.kind == Creature::Panda
                        && w.generator().is_overworld()
                        && self.environment.weather == crate::environment::Weather::Thunder),
                work,
                jockey_chicken: me.kind == Creature::Chicken && self.jockey_chicken(me.id),
                seats: &seats,
                ridden: self.horses.get(&me.id).is_some_and(|h| h.rider().is_some())
                    || self.pigman_riders.contains_key(&me.id)
                    || self.saddles.get(&me.id).is_some_and(|seat| {
                        seat.is_some_and(|(_, last)| now.saturating_sub(last) <= 5)
                    }),
            };
            if me.kind == Creature::Panda && !me.young {
                senses.work = self.panda_turn(w, &senses, &mut panda_food, &mut collected);
            }
            if me.kind == Creature::Bee {
                self.fly_bee(w, index, &senses, &mut arrivals, &mut actions);
                continue;
            }
            if me.kind == Creature::Parrot {
                self.listen_parrot(w, &senses);
            }
            if me.kind == Creature::Dolphin {
                self.dolphin_turn(w, index, &senses, &mut actions);
                continue;
            }
            let delivery = (me.kind == Creature::Allay && !me.young)
                .then(|| self.courier_turn(w, index, &senses, &mut collected));
            let sulfur = if me.kind == Creature::SulfurCube {
                if self.move_sulfur(w, index, &senses, &mut actions) {
                    continue;
                }
                self.sulfur_destination(w, &senses)
            } else {
                None
            };
            if me.kind == Creature::CopperGolem && !me.young {
                self.copper_turn(w, &senses, seated, &mut copper);
            }
            if seated {
                continue;
            }
            let offer = if me.kind == Creature::Villager {
                self.hero_gift_turn(w, index, &senses)
            } else {
                barter
            };
            let brain = self
                .brains
                .entry(me.id)
                .or_insert_with(|| Brain::new(me, now));
            if brain.kind != me.kind {
                // A shorn mooshroom or a lightning-struck pig keeps its identity.
                *brain = Brain::new(me, now);
            }
            // Roaming would otherwise continue a saved route to a now-protected clutch.
            if egg_seeker && work.is_none() && brain.plan.goal == Goal::Forage {
                brain.plan.until = now;
            }
            if me.kind == Creature::Fox && !self.rules.pvp {
                brain.stop_fox_pvp();
            }
            if me.archer() && brain.defend.is_some() {
                brain.check_wolf_range(&senses, &self.entities);
            }
            let mixed = if me.kind == Creature::CamelHusk && senses.ridden {
                self.jockeys
                    .iter()
                    .find(|j| j.mount == me.id)
                    .and_then(|j| self.entities.iter().find(|e| e.id == j.rider))
                    .and_then(|e| e.collision_body())
            } else {
                None
            };
            let e = &mut self.entities[index];
            let hand = if me.infected {
                self.recovery.patient_kit(e.id, e.kit).weapon(me.kind)
            } else {
                e.weapon()
            };
            if let Some(plan) = offer.or_else(|| play.get(&me.id).copied()) {
                brain.plan = plan.until(now + 1);
                brain.next_thought = now + 1;
                if !seats.contains_key(&me.id) {
                    let speed = self.alchemy.terrain_speed(at(w, cell(e.at)), e, me.kind);
                    brain
                        .navigation
                        .advance(w, e, &senses, brain.plan, speed, &mut searches);
                }
                continue;
            }
            if let Some(&mount) = seats.get(&me.id) {
                let mut senses = senses;
                senses.sunny &= e.kit.armor(0) == ArmorMaterial::None;
                brain.alarm = brain.alarm.filter(|a| a.until > now);
                brain.plan = if me.kind == Creature::Piglin && me.young {
                    Plan::wait(Goal::Sit, me.at)
                } else if me.kind == Creature::Villager {
                    brain.villager(w, &senses)
                } else if me.kind == Creature::Strider {
                    // A grown calf may now carry a human. The human's rod
                    // controls only the upper animal, anchored to its parent.
                    senses.ridden = self
                        .horses
                        .get_mut(&me.id)
                        .and_then(|h| h.strider_rider(now))
                        .is_some();
                    // Choose a destination from the parent's position so a
                    // calf never tries to follow the animal below.
                    senses.me.at[1] -= 1.7;
                    brain.farm_animal(w, &senses)
                } else if me.archer() {
                    brain.archery(w, &senses, e.age == 1, self.rules.difficulty, &mut actions)
                } else if me.kind == Creature::Pillager {
                    brain.barrage(w, &senses, e.weapon(), self.rules.difficulty, &mut actions)
                } else if me.kind == Creature::Evoker {
                    brain.ritual(w, &senses, e.weapon(), self.rules, &mut actions)
                } else {
                    let ride = if hand.spear() {
                        senses.neighbors().find(|m| m.id == mount)
                    } else {
                        None
                    };
                    brain.hunt(
                        w,
                        &senses,
                        (e.age, hand, ride),
                        self.rules.difficulty,
                        &mut actions,
                    )
                };
                if me.kind == Creature::Pigman {
                    brain.update_pigman_alarm(&senses, &mut self.environment.angry, &mut actions);
                } else if me.kind == Creature::Piglin {
                    gold.watch(w, &senses, brain);
                }
                if me.kind == Creature::Vindicator || hand.spear() {
                    brain.attack(w, &senses, &mut actions, true);
                }
                continue;
            }
            if let Some((plan, toss)) = delivery {
                brain.plan = plan.until(now + 1);
                brain.next_thought = now + 1;
                if let Some(aim) = toss {
                    brain.strike = Some((now, aim));
                }
            }
            if let Some(plan) = sulfur {
                brain.plan = plan.until(now + 1);
                brain.next_thought = now + 1;
            }
            if me.kind == Creature::Shulker {
                let target = if self.rules.difficulty == Difficulty::Peaceful {
                    None
                } else {
                    attention::nearest(&senses, 16., |p| {
                        p.vulnerable && attention::Mark::player(p).visible(w, me)
                    })
                };
                guards.push((index, target, senses.draw(w)));
                continue;
            }
            if me.kind == Creature::Silverfish && self.alchemy.hurt_silverfish.contains(&me.id) {
                // The effect tick happened just before this AI pass.
                brain.call_for_help(now.saturating_sub(1), me.id, e.age.saturating_sub(1));
            }
            if me.kind.fish()
                && let Some(fish) = self.swimmers.get_mut(&me.id)
                && fish.update(w, e, &senses, &mut actions)
            {
                brain.plan = Plan::wait(Goal::Rest, e.at).until(now);
                brain.next_thought = now;
                continue;
            }
            if me.kind == Creature::Enderman {
                brain.watch_gaze(w, &senses, &mut self.environment.angry);
            } else if me.kind == Creature::Wolf {
                brain.wet_coat(w, me, self.environment.weather);
            }
            let terrain = at(w, cell(e.at));
            let speed = if me.kind == Creature::Vex {
                self.alchemy.speed(e.id)
            } else {
                self.alchemy.terrain_speed(terrain, e, me.kind)
            };
            let speed = if me.kind == Creature::Panda {
                speed * e.panda_speed()
            } else {
                speed
            };
            let thorns = |e: &Entity| {
                !matches!(me.kind, Creature::Fox | Creature::Bee)
                    && matches!(terrain.sweet_berry_age(), Some(1..))
                    && now.is_multiple_of(10)
                    && ((me.at[0] - e.at[0]).abs() >= 0.003 || (me.at[2] - e.at[2]).abs() >= 0.003)
            };
            if me.kind == Creature::Creeper {
                let charge = self.creepers.entry(me.id).or_default();
                if brain.prime(w, &senses, charge.ignited, &mut charge.fuse_ticks) {
                    let power = if charge.powered { 6 } else { 3 };
                    actions.push(Action::Blast(e.id, e.at, power));
                    e.health = 0;
                    continue;
                }
            }
            // Driven mounts skip the ordinary step below. Roll once at the
            // mount's final position, after any rider-clearance rollback.
            let mut mounted_step = |w: &mut World, at: Point| {
                // Sweeps stop exactly at the shell. A descending mount can
                // still be airborne inside the ordinary step tolerance.
                if self.rules.mob_griefing && at[1] == at[1].floor() + 7. / 16. {
                    self.environment
                        .trample(w, now, at, at[1] < me.at[1], me.id);
                }
            };
            if senses.ridden {
                // A driven mount can bypass autonomous movement entirely.
                brain.navigation.recoil = None;
            }
            if (senses.jockey_chicken
                || matches!(
                    me.kind,
                    Creature::ZombieNautilus
                        | Creature::ZombieHorse
                        | Creature::CamelHusk
                        | Creature::Strider
                        | Creature::Spider
                ))
                && mixed.is_none()
                && self.jockeys.iter().any(|j| j.mount == me.id)
            {
                let plan = steering
                    .get(&me.id)
                    // Only egg seekers forage from a jockey seat. Recheck the previous
                    // tick's order before moving, even if the rider has yet to think.
                    .filter(|plan| {
                        plan.goal != Goal::Forage
                            || self.rules.mob_griefing
                                && incubation::exposed_turtle_egg(w, cell(plan.destination))
                    })
                    .copied()
                    .unwrap_or_else(|| Plan::wait(Goal::Rest, me.at));
                brain.follow_rider(w, e, &senses, plan, speed, &mut searches);
                for (index, j) in self.jockeys.iter().filter(|j| j.mount == me.id).enumerate() {
                    let Some(&(_, rider)) = mobs.iter().find(|(_, m)| m.id == j.rider) else {
                        continue;
                    };
                    if me.kind == Creature::Chicken && me.young {
                        e.at = jockeys::chick_step(w, me, rider, e.at);
                    }
                    let moved = Mob { at: e.at, ..me };
                    if !jockeys::room_for_rider(w, moved, rider, index > 0)
                        || rider.kind == Creature::Strider
                            && self.horses.get(&rider.id).is_some_and(|h| {
                                !h.strider_passage(w, rider.at, jockeys::seat(moved, rider))
                            })
                    {
                        e.at = me.at;
                        brain.navigation.clear_route();
                        break;
                    }
                }
                mounted_step(w, e.at);
                continue;
            }
            if me.kind == Creature::HappyGhast
                && !me.young
                && let Some(on_eggs) = match self.horses.get_mut(&me.id) {
                    Some(h) => h.drive_flight(w, &mut e.at, now, players),
                    None => players
                        .iter()
                        .any(|p| horses::Horse::above_deck(p, e.at))
                        .then_some(false),
                }
            {
                if on_eggs {
                    mounted_step(w, e.at);
                }
                if e.at[1] < w.min_y() as f32 - 64. {
                    e.health = 0;
                }
                continue;
            }
            if me.kind == Creature::Strider
                && let Some(h) = self.horses.get_mut(&me.id)
                && h.drive_strider(w, e, &senses, brain, speed)
            {
                mounted_step(w, e.at);
                continue;
            }
            if me.kind.nautilus()
                && let Some(h) = self.horses.get_mut(&me.id)
                && let Some(step) = h.drive_swim(me, w, &mut e.at, now, speed)
            {
                mounted_step(w, e.at);
                if e.at[1] < w.min_y() as f32 - 64. {
                    e.health = 0;
                } else if let Some(owner) = h.rider() {
                    self.horse_steps.insert((me.id, owner), step);
                }
                continue;
            }
            if (me.kind.horse_mount() || me.kind.camel())
                && let Some(h) = self.horses.get_mut(&me.id)
            {
                let roll = senses.draw(w);
                if !me.kind.camel() {
                    h.regenerate(&mut e.health, roll);
                }
                if h.jockey.is_some() {
                    let plan = steering
                        .get(&me.id)
                        .copied()
                        .unwrap_or_else(|| Plan::wait(Goal::Rest, me.at));
                    brain.follow_rider(w, e, &senses, plan, speed, &mut searches);
                    if !horses::room_for_rider(w, e.at) {
                        e.at = me.at;
                        brain.navigation.clear_route();
                    }
                    mounted_step(w, e.at);
                    continue;
                }
                let [rider, passenger, ..] = h.riders();
                let wild = h.tamer.is_none();
                let step = if mixed.is_some() {
                    h.drive_camel(w, &mut e.at, now, speed, mixed)
                } else {
                    h.drive(me.kind, w, &mut e.at, now, roll, speed)
                };
                if wild && let Some(owner) = h.tamer {
                    self.achievements.award(owner, crate::progress::Goal::Tame);
                    self.affection.insert(me.id, now + 24);
                    self.wild_since.remove(&me.id);
                }
                if let Some(owner) = rider
                    && !matches!(step, horses::RideStep::Autonomous)
                {
                    self.horse_steps.insert((me.id, owner), step);
                }
                if let horses::RideStep::Moving { fall, .. } = step {
                    // A fall reaches both seats, but only the driver jumped.
                    if let Some(owner) = passenger.filter(|_| fall > 0) {
                        self.horse_steps.insert(
                            (me.id, owner),
                            horses::RideStep::Moving {
                                jumped: false,
                                fall,
                            },
                        );
                    }
                    if let Some(anchor) = senses.lead
                        && h.rider().is_some()
                    {
                        h.tow(w, &mut e.at, anchor);
                    }
                    mounted_step(w, e.at);
                    let damage = if terrain.sweet_berry_age().is_some() {
                        u8::from(thorns(e))
                    } else {
                        self.alchemy.fall(e.id, fall / 2)
                    };
                    rescue::hands!(self).injure(
                        e,
                        self.alchemy.damage(e, damage),
                        &mut self.alchemy,
                    );
                    if e.at[1] < w.min_y() as f32 - 64. {
                        e.health = 0;
                    }
                    continue;
                }
            }
            if me.kind == Creature::Pig
                && senses.ridden
                && let Some(Some((owner, _))) = self.saddles.get(&me.id)
                && let Some(p) = senses.player(*owner).filter(|p| p.holds(643))
            {
                // Only the seated rider controls the pig. Keep ordinary terrain,
                // collision and lead handling, and reconsider heading every tick.
                brain.steer(&senses, p);
                let [dx, _, dz] = p.gaze;
                let len = dx.hypot(dz).max(0.001);
                let [x, y, z] = me.at;
                let pace = brain.ridden_pace(now);
                brain.plan = Plan::go(
                    Goal::Follow,
                    [x + 4. * dx / len, y, z + 4. * dz / len],
                    pace,
                )
                .until(now + 1);
                brain.next_thought = now + 1;
                brain.navigation.clear_route();
            }
            if me.kind == Creature::Witch {
                brain.quaff(
                    w,
                    e,
                    &senses,
                    &mut self.alchemy,
                    self.burning.contains_key(&me.id),
                );
            }
            if me.amphibian() {
                let wet = terrain::water(at(w, cell(e.at)));
                let rain = !wet
                    && me.kind == Creature::Axolotl
                    && self.environment.weather.precipitation(w, e.at)
                        == Some(crate::environment::Precipitation::Rain);
                let resting = self
                    .families
                    .hunt_pause
                    .get(&me.id)
                    .is_some_and(|&end| end > now);
                brain.pond_turn(w, e, &senses, wet, rain, resting);
                if e.health == 0 {
                    continue;
                }
            } else {
                brain.pond_air = None;
            }
            let too_hot = matches!(
                me.kind,
                Creature::Wolf | Creature::Parrot | Creature::PolarBear
            ) && !self.alchemy.fireproof(me.id)
                && (self.burning.contains_key(&me.id) || me.touches_heat(w));
            let undead = me.kind.zombie_family() || me.kind == Creature::Pigman;
            if undead
                && self
                    .horde
                    .breaking(w, &senses, self.rules.difficulty, &mut breached)
            {
                brain.plan = Plan::wait(Goal::Rest, e.at).until(now + 1);
                brain.next_thought = now + 1;
                brain.navigation.clear_route();
                brain
                    .navigation
                    .advance(w, e, &senses, brain.plan, speed, &mut searches);
            } else {
                let rider = ravager_riders.get(&me.id);
                let driver = rider.and_then(|r| {
                    // A crossbowman stops the beast to aim. A passenger's
                    // own retreat does not reverse its mount's charge.
                    let plan = *steering.get(&me.id)?;
                    (r.kind == Creature::Pillager && plan.goal == Goal::Pursue && plan.speed == 0.)
                        .then_some(plan)
                });
                // The Wither regenerates one point this turn. Once the
                // displayed bar was already full, that includes its fraction.
                if me.kind == Creature::Wither
                    && e.health == me.kind.max_hp()
                    && e.age.is_multiple_of(20)
                {
                    self.alchemy.armor_wounds.remove(&e.id);
                }
                let foraging = brain.plan.goal == Goal::Forage && brain.plan.until > now;
                brain.step(
                    w,
                    e,
                    &senses,
                    (
                        speed,
                        self.rules,
                        too_hot,
                        driver,
                        hand,
                        caravans.get(&me.id).copied(),
                        &ram_stands,
                    ),
                    &mut actions,
                    &mut searches,
                );
                // One sniff on starting an approach to berries. Continuing a
                // saved approach or already standing at the crop stays quiet.
                if me.kind == Creature::Fox
                    && !foraging
                    && brain.plan.goal == Goal::Forage
                    && !brain.plan.reached(me.at)
                    && dist(e.at, brain.plan.destination) < dist(me.at, brain.plan.destination)
                {
                    self.machines.fox_sniff(now, cell(e.at));
                }
                if me.kind == Creature::Pigman {
                    brain.update_pigman_alarm(&senses, &mut self.environment.angry, &mut actions);
                } else if me.kind == Creature::Piglin {
                    gold.watch(w, &senses, brain);
                }
                if e.at != me.at
                    && (rider.is_some_and(|&r| {
                        !jockeys::room_for_rider(w, Mob { at: e.at, ..me }, r, false)
                    }) || jockeys::nursery(me)
                        && !jockeys::clear_stack(w, e.at, me.id, me.kind, &self.jockeys))
                {
                    e.at = me.at;
                    brain.navigation.clear_route();
                }
                if me.kind == Creature::Ravager && e.health > 0 {
                    let hit = std::mem::take(&mut brain.navigation.ravager_collision);
                    actions.push(Action::Ravage(e.at, hit));
                }
                if undead
                    && self.rules.difficulty == Difficulty::Hard
                    && me.at == e.at
                    && e.health > 0
                {
                    self.horde.blocked_at_door(w, &senses, brain.plan, speed);
                }
            }
            if me.kind == Creature::Allay && e.at != me.at {
                if allay::room_to_fly(&senses, e.at, &flown) {
                    flown.push(e.at);
                } else {
                    e.at = me.at;
                }
            }
            // Flying above a floor is neither a footstep nor a landing.
            // Keep thorn contact, but never trample, impale or vibrate.
            if me.kind == Creature::Parrot
                && let Some(bird) = &mut brain.bird
            {
                let here = Mob { at: e.at, ..me };
                // Movement stalls when the rest of a wing spans a missing
                // column. Keep the last contact until the floor is known.
                if here.loaded_footprint(w, e.at) {
                    bird.airborne =
                        terrain::floor_here(w, here).is_none_or(|y| (y - e.at[1]).abs() > 0.001);
                }
            }
            if me.kind.ambient_flyer()
                || me.kind == Creature::Vex
                || me.kind == Creature::Parrot && brain.in_flight()
            {
                if me.owner.is_some() && me.kind == Creature::Parrot && e.at != me.at {
                    moved_pets.push(e.at);
                }
                if thorns(e) {
                    rescue::hands!(self).injure(e, self.alchemy.damage(e, 1), &mut self.alchemy);
                }
                continue;
            }
            if me.kind == Creature::IronGolem && brain.plan.goal != Goal::Investigate {
                self.families.offers.remove(&me.id);
            }
            if senses.ridden {
                let clear = match me.kind {
                    k if k.camel() => self
                        .horses
                        .get(&me.id)
                        .is_some_and(|h| h.camel_room(w, e.at, h.riders()[1].is_some(), mixed)),
                    k if k.tack_mount() => horses::clear_seat(w, e.at, k),
                    Creature::Pig => horses::room_for_passenger(w, above(e.at, 1.)),
                    Creature::Pigman => horses::room_for_passenger(w, above(e.at, 2.)),
                    _ => true,
                };
                if !clear {
                    e.at = me.at;
                }
            }
            if self.rules.mob_griefing && me.kind != Creature::Turtle {
                self.environment
                    .trample(w, now, e.at, e.at[1] < me.at[1], e.id);
            }
            if let Some(amount) = brain.navigation.impalement(w, me, e.at)
                && !combat::storm_protected(&self.creature_recovery, e, now)
            {
                let damage = self.alchemy.fall(e.id, amount);
                rescue::hands!(self).injure(e, self.alchemy.damage(e, damage), &mut self.alchemy);
                if e.health == 0 {
                    continue;
                }
            }
            if thorns(e) && !combat::storm_protected(&self.creature_recovery, e, now) {
                rescue::hands!(self).injure(e, self.alchemy.damage(e, 1), &mut self.alchemy);
            }
            if terrain::step_vibrates(w, me, e.at) {
                self.machines.vibrate(w, cell(e.at), now, 1, false);
            }
            if matches!(me.kind, Creature::Fox | Creature::Rabbit)
                && let Some(site) = brain.bite_site(w, e, now)
            {
                bites.push((me, site));
            }
            if me.kind == Creature::Sheep
                && brain.graze(w, e, &senses, me.young && !self.flowers.locked(me.id))
            {
                let p = cell(e.at);
                self.machines.vibrate(w, p, now, 8, false);
                if self.rules.mob_griefing && herd::grazing_plant(at(w, p)) {
                    self.environment.set(w, self.time, p, Block::Air);
                }
                e.set_shorn(false);
            }
            // Keep the shared perception snapshot intact. A second pet
            // regrouping this tick must also see earlier arrival sites.
            if me.kind.companion() && me.owner.is_some() && e.at != me.at {
                moved_pets.push(e.at);
            }
        }
        self.piglin_hunts(w, &mobs);
        self.finish_breaches(w, breached);
        // Sight uses the shared snapshot. Check physical clearance after
        // movement so each relocation sees any earlier arrivals this tick.
        for (index, target, roll) in guards {
            self.guard(w, index, players, target, roll, &mut actions);
        }
        for (me, site) in bites {
            self.forage_bite(w, me.kind, site, me.id);
        }
        for (id, start, site) in blocks {
            self.move_block(w, id, start, site, players);
        }
        let looting = self.resolve_actions(w, actions);
        self.waves(players);
        self.advance_pairs(w, &partners);
        self.admit_bees(w, arrivals);
        self.tend_patients(w, &mobs, players);
        self.guest_steps(w, &mobs);
        // Defer all world-step loot until the resident is removed. Several
        // causes can reach the same ID in one step. Newly dropped items and
        // split forms take their first turn on the next tick.
        let mut fallen = Vec::new();
        let mut spilled = Vec::new();
        let mut discarded = Vec::new();
        let mut vanished = Vec::new();
        self.entities.retain_mut(|e| {
            e.spend_carried_health();
            if !self.horde.empty() {
                self.horde.observe(e, &self.brains, self.rules);
            }
            // Timed disappearance is not a kill. Use the existing saved
            // entity age, so an old or resumed world cannot restart the clock.
            if matches!(e.body, Body::Creature(Creature::Endermite))
                && e.health > 0
                && e.age >= 2400
                && !self.names.contains_key(&e.id)
                && w.loaded_block(cell(e.at)).is_some()
            {
                self.brains.remove(&e.id);
                self.wild_since.remove(&e.id);
                return false;
            }
            // An incomplete checkpoint can omit the entire flight map.
            // Drop orphan shots here even when the guidance pass was idle.
            if matches!(e.body, Body::ShulkerBullet { .. }) {
                return e.health > 0 && self.sentries.tracks(e.id);
            }
            // Items moved into a mob are still in circulation. Deleting
            // their contents here would invalidate packed homes and books.
            if collected.contains(&e.id) {
                return false;
            }
            if e.health == 0 && e.bee() {
                self.apiary.flight.remove(&e.id);
            }
            if e.health == 0 && e.at[1] < w.min_y() as f32 - 64. {
                vanished.push(e.id);
            }
            if e.health == 0
                && e.at[1] >= w.min_y() as f32 - 64.
                && matches!(e.body, Body::Creature(_) | Body::Young(_))
            {
                fallen.push(e.clone());
            }
            if let Body::Drop(item) = e.body
                && (e.health == 0 || e.age >= pickups::lifetime(item.id))
            {
                if e.health == 0 && e.at[1] >= w.min_y() as f32 - 64. {
                    if let Some(slots) = self.shulkers.take(item) {
                        spilled.extend(slots.into_iter().flatten().map(|s| (e.at, s)));
                    }
                    if let Some(items) = self.bundles.take(item) {
                        spilled.extend(items.into_iter().map(|s| (e.at, s)));
                    }
                }
                if item.has_payload() {
                    discarded.push(item);
                }
                return false;
            }
            e.health > 0
        });
        for item in discarded {
            self.discard_home(item);
        }
        self.discard_mob_cargo(vanished);
        for (at, stack) in spilled {
            self.drop_stack(at, stack);
        }
        if !seats.is_empty() || !self.jockeys.is_empty() {
            // A projectile can kill both actors before seating this tick.
            // Resolve the passenger's reward while its mount is still known.
            fallen.sort_by_key(|e| self.jockey_vehicle(e).is_none());
        }
        for e in fallen {
            let level = looting.get(&e.id).copied().unwrap_or(0);
            self.finish_creature(w, e, level);
        }
        if !seats.is_empty()
            || !self.jockeys.is_empty()
            || !self.recovery.jockey_chickens.is_empty()
        {
            self.sync_jockeys();
            // Includes stale driver expiry and deaths reported without a world.
            self.clear_camel_riders(w, None);
        }
        // A passenger may have died or received knockback this step.
        self.sync_passengers();
        self.clean_attackers();
        self.reinforcements(w, players);
        self.siege_step(w, players);
        self.patrol_step(w, players);
        self.creepers.retain(|_, charge| charge.active());
        if now.is_multiple_of(20) {
            self.prune_memories();
            self.cages
                .retain(|&p, record| w.loaded_cell(p).is_none_or(|b| record.matches(b)));
        }
    }

    fn prepare_mobs(
        &mut self,
        w: &mut World,
        players: &[Observer],
        night: bool,
    ) -> Vec<(usize, Mob)> {
        let now = self.time;
        let mut mobs = Vec::new();
        let growing = self.horse_growth(w, players);
        let world_time = self.world_time();
        let mut natural = None;
        let mut drops = Vec::new();
        let mut regroup = now.is_multiple_of(40);
        let mut shed = Vec::new();
        let sun = if self.environment.weather == crate::environment::Weather::Clear
            && w.generator().is_overworld()
        {
            sunlight::chance(self.world_time())
        } else {
            0
        };
        let sky = (self.daylight() * 15.).round() as u8;
        for (index, e) in self.entities.iter_mut().enumerate() {
            if e.health == 0 {
                continue;
            }
            if matches!(
                e.body,
                Body::Creature(
                    Creature::Endermite
                        | Creature::Allay
                        | Creature::ArmorStand
                        | Creature::Mannequin
                )
            ) && w.loaded_block(cell(e.at)).is_none()
            {
                continue;
            }
            // Leave custody intact, but do not generate the walker's terrain
            // or publish a stare left over from a previous simulation step.
            if matches!(e.body, Body::Creature(Creature::Creaking))
                && w.loaded_block(cell(e.at)).is_none()
            {
                e.pause_creaking();
                continue;
            }
            if matches!(e.body, Body::Young(_)) && self.flowers.locked(e.id) {
                e.age = 0;
            } else if matches!(e.body, Body::Thrown { item: 262, .. })
                && self.tridents.contains_key(&e.id)
                && !players.iter().any(|p| dist(e.at, p.feet) < 128. * 128.)
            {
                // Dispenser flight also pauses beyond the last observer.
                // A dormant weapon must not outlive its flight on return.
                continue;
            } else {
                e.age = e.age.saturating_add(1);
            }
            if !matches!(
                e.body,
                Body::Thrown { .. }
                    | Body::Missile { .. }
                    | Body::Shot { .. }
                    | Body::ShulkerBullet { .. }
                    | Body::Creature(Creature::Bat | Creature::LanternMoth)
            ) {
                self.environment
                    .leaf_contact(w, now, &self.machines, e.at, e.pressure_body());
            }
            if let Some(mut mob) = Mob::snapshot(e, &self.environment, night, now) {
                mob.raid = self.raids.duty(w, e);
                if !self.raids.empty() && mob.accepts_aid() && !self.relics.trial_member(mob.id) {
                    mob.aid_health = Some(e.health);
                }
                mob.patrolling = mob.kind == Creature::Pillager
                    && mob.raid.is_none()
                    && self.brains.get(&mob.id).is_some_and(|b| b.patrol.is_some());
                if mob.kind.llama() {
                    mob.llama_strength =
                        horses::llama_strength(self.horses.get(&e.id), w.seed(), e.id);
                }
                // Public appearance alone cannot grant protection. Restore
                // the projection from the host's actual item after reload.
                let material = if mob.kind == Creature::SulfurCube {
                    let group = self
                        .families
                        .carried
                        .get(&e.id)
                        .filter(|s| !mob.young && s.count == 1)
                        .and_then(|&s| Swallowed::of(s));
                    e.form = group.map_or(Form::Natural, Form::Sulfur);
                    mob.form = e.form;
                    group
                } else {
                    None
                };
                let loaded_cube = material.is_some();
                // A pre-treatment host may have re-saved just the public body.
                if mob.infected {
                    self.recovery.admit(e.id);
                }
                // Old saves can still have a pending burn from before a
                // species gained immunity. Clear it before any periodic hit.
                if !self.burning.is_empty() && mob.kind.fireproof() {
                    self.burning.remove(&mob.id);
                }
                let simulated = if mob.kind == Creature::CopperGolem {
                    copper::active(w, mob)
                } else if matches!(mob.kind, Creature::Vex | Creature::SulfurCube) {
                    // A summon or flight can cross the streaming boundary.
                    // Wait for that column before consulting local terrain.
                    let [x, _, z] = cell(mob.at);
                    w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_some()
                        && mob.in_simulation_range(w, players)
                } else {
                    mob.in_simulation_range(w, players)
                        || mob.owner.is_some_and(|id| {
                            !self.environment.sitting.contains(&mob.id)
                                && players.iter().any(|p| p.active && p.owner == id)
                        })
                };
                if simulated && mob.kind == Creature::ArmorStand {
                    display::settle(w, &mut self.displays, &mut mob, e);
                    if e.at[1] < w.min_y() as f32 - 64. {
                        e.health = 0;
                        continue;
                    }
                }
                // Silverfish wait at most twenty active turns after a hit.
                // Include this turn when active and preserve the countdown
                // when dormant. Other species use wake_at for longer waits.
                if mob.kind == Creature::Silverfish
                    && let Some(t) = self.brains.get_mut(&e.id).and_then(|b| b.wake_at.as_mut())
                {
                    let deadline = (*t).min(now.saturating_add(19));
                    *t = if simulated {
                        deadline
                    } else {
                        deadline.saturating_add(1)
                    };
                }
                // Protect the cube immediately. Its movement turn starts a new
                // fuse or advances an old one, never both on the same tick.
                if material == Some(Swallowed::Tnt)
                    && (self.families.primer.contains_key(&e.id)
                        || simulated && (self.burning.contains_key(&e.id) || mob.touches_heat(w)))
                {
                    if simulated {
                        mobs.push((index, mob));
                    }
                    continue;
                }
                if simulated {
                    if mob.kind == Creature::Warden && self.recovery.emerge(e.id) {
                        continue;
                    }
                    if mob.kind == Creature::Vex && Brain::vex_step(&mut self.brains, e, now) {
                        continue;
                    }
                    if mob.kind == Creature::HappyGhast {
                        mob.harnessed = self
                            .horses
                            .get(&e.id)
                            .and_then(|h| h.tack.harness())
                            .is_some();
                        happy_ghast::recover(w, self.environment.weather, mob, e, now);
                    }
                    let before_conversion = mob.kind;
                    if mob.kind == Creature::Skeleton && !mob.young {
                        self.brains
                            .entry(e.id)
                            .or_insert_with(|| Brain::new(mob, now))
                            .freeze_skeleton(w, e, &mut mob, now);
                    }
                    if mob.kind.zombie_family() && !mob.infected {
                        let old = mob.kind;
                        self.brains
                            .entry(e.id)
                            .or_insert_with(|| Brain::new(mob, now))
                            .transform_undead(w, e, &mut mob, now);
                        if mob.kind != old {
                            let local = self.night_watch.strength_at(
                                cell(e.at),
                                self.rules.difficulty,
                                world_time,
                            );
                            self.horde.convert(
                                e,
                                mix(w.seed() ^ now ^ e.id.rotate_left(19)),
                                local,
                            );
                        }
                    }
                    let exchange = if mob.kind == Creature::Piglin {
                        self.brains.get(&e.id).and_then(|brain| brain.barter)
                    } else {
                        None
                    };
                    if matches!(
                        mob.kind,
                        Creature::Hoglin | Creature::Piglin | Creature::PiglinBrute
                    ) && self
                        .brains
                        .entry(e.id)
                        .or_insert_with(|| Brain::new(mob, now))
                        .exposure(e, &mut mob, w.generator().is_nether(), now)
                    {
                        if self.brains[&e.id].barter.is_some() {
                            self.recovery.replace_spawn_hand(e, Weapon::Bare);
                        }
                        if let Some(state) = exchange {
                            shed.extend(state.loose_gold(false).map(|stack| (e.at, stack)));
                        }
                        self.alchemy.absorb(
                            e.id,
                            crate::alchemy::Dose {
                                ticks: 201,
                                ..crate::alchemy::SULFUR_GAS
                            },
                            true,
                        );
                    }
                    if mob.kind != before_conversion {
                        // These conversions restore the new body to full health.
                        self.alchemy.armor_wounds.remove(&e.id);
                    }
                    if w.sulfur_gas(e.at, mob.radius(), mob.height()) {
                        // Creature effects age at the end of this tick.
                        let mut dose = crate::alchemy::SULFUR_GAS;
                        dose.ticks += 1;
                        self.alchemy.absorb(e.id, dose, true);
                    }
                    if !loaded_cube
                        && let Some(damage) =
                            self.environment
                                .spike_damage(e.at, mob.radius(), mob.height())
                        && !combat::storm_protected(&self.creature_recovery, e, now)
                    {
                        rescue::hands!(self).injure(
                            e,
                            self.alchemy.damage(e, damage),
                            &mut self.alchemy,
                        );
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                if simulated
                    && (w.has_wither_roses()
                        || !self.flowers.mobs.empty()
                        || !self.flowers.skull_mobs.empty()
                        || !self.flowers.struck_mobs.empty()
                        || !self.flowers.fed_bees.is_empty())
                {
                    let touched = w.has_wither_roses()
                        && rustcraft_voxel::player::body_contact(
                            e.at,
                            mob.radius(),
                            mob.height(),
                            |p| w.edited_block(p).unwrap_or(Block::Air),
                        )
                        .wither_rose;
                    if self.flowers.tick_mob(
                        e.id,
                        now,
                        touched,
                        self.rules.difficulty != crate::Difficulty::Peaceful
                            && !matches!(mob.kind, Creature::Wither | Creature::WitherSkeleton),
                    ) && !combat::storm_protected(&self.creature_recovery, e, now)
                        && (!self.flowers.skull_mobs.active(e.id, now)
                            || self
                                .alchemy
                                .creature_hit(&mut self.creature_recovery, e, now, 1)
                                > 0)
                    {
                        rescue::hands!(self).injure(
                            e,
                            self.alchemy.unarmored_damage(e, 1),
                            &mut self.alchemy,
                        );
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                // Allay regeneration is due every tenth courier turn. A
                // loaded but distant column must not advance that clock.
                if matches!(mob.kind, Creature::Bee | Creature::Allay) && !simulated {
                    e.age = e.age.saturating_sub(1);
                    continue;
                }
                let before_chill = e.health;
                let cold_pulse = self.alchemy.cold_pulse(e, mob.kind, simulated);
                let insulated = || {
                    loaded_cube
                        || self.burning.contains_key(&e.id)
                        || (0..4).any(|slot| e.kit.armor(slot) == ArmorMaterial::Leather)
                        || (mob.kind == Creature::Wolf
                            && self.alchemy.wolf_armor.contains_key(&e.id))
                        || (mob.kind.is_display()
                            && self
                                .displays
                                .get(&e.id)
                                .is_some_and(display::DisplayState::insulated))
                        || self
                            .horses
                            .get(&e.id)
                            .is_some_and(|h| h.tack.material() == Some(horses::Armor::Leather))
                };
                if self
                    .alchemy
                    .active(e.id, crate::alchemy::Effect::Freezing)
                    .is_some()
                {
                    use splash::conditions::Exposure;
                    let exposure = if insulated() {
                        Exposure::Insulated
                    } else if simulated {
                        Exposure::Active
                    } else {
                        Exposure::Sleeping(&mut natural)
                    };
                    self.alchemy.freeze(w, e, exposure);
                    if e.health == 0 {
                        rescue::hands!(self).save(e, &mut self.alchemy);
                    }
                    if e.health == 0 {
                        continue;
                    }
                } else if simulated {
                    // The same inset body test drives frost damage and
                    // snow conversions. A clear foot cell can hide a head
                    // or shoulder submerged in the neighboring snow.
                    let exposed =
                        splash::conditions::accepts(mob.kind, crate::alchemy::Effect::Freezing)
                            && mob.touches_powder(w)
                            && !insulated();
                    self.alchemy
                        .powder_contact(e, mob.kind, exposed, cold_pulse);
                    if e.health == 0 {
                        rescue::hands!(self).save(e, &mut self.alchemy);
                    }
                    if e.health == 0 {
                        continue;
                    }
                }
                if e.health < before_chill {
                    self.alchemy.record_injury(e, None);
                }
                if simulated && mob.kind == Creature::Wolf && e.health < before_chill {
                    let brain = self
                        .brains
                        .entry(e.id)
                        .or_insert_with(|| Brain::new(mob, now));
                    brain.navigation.clear_route();
                    brain.plan = Brain::panic_run(mob, now, mix(e.id ^ now));
                }
                if matches!(mob.kind, Creature::Squid | Creature::Nautilus) && simulated {
                    // Seated residents still need air, even when they skip movement.
                    let brain = self
                        .brains
                        .entry(mob.id)
                        .or_insert_with(|| Brain::new(mob, now));
                    terrain::breathe_water(w, mob, &mut brain.dry_ticks, e);
                    if e.health == 0 {
                        continue;
                    }
                }
                if mob.kind == Creature::GlowSquid {
                    if !simulated {
                        // Only active residents consult terrain. Restored
                        // active cells must not depend on cache residency.
                        e.age = e.age.saturating_sub(1);
                        continue;
                    }
                    if let Some(swimmer) = self.glow_squids.get_mut(&e.id) {
                        swimmer.step(w, e, self.passengers.contains_key(&e.id));
                        mob.at = e.at;
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                // A melting snow golem takes its first hit on exposure.
                // Reuse the species timer for its ten-tick hurt interval.
                let snow = mob.kind == Creature::SnowGolem;
                if simulated
                    && (snow
                        && self
                            .brains
                            .get(&e.id)
                            .is_none_or(|b| b.next_growth_bonus <= now)
                        || now.is_multiple_of(20)
                            && matches!(mob.kind, Creature::Blaze | Creature::Enderman))
                {
                    let wet = terrain::water(at(w, cell(e.at)))
                        || self.environment.weather.precipitation(w, e.at)
                            == Some(crate::environment::Precipitation::Rain);
                    let melt = mob.kind == Creature::SnowGolem
                        && hot(w, e.at)
                        && !self.alchemy.fireproof(e.id);
                    if wet || melt {
                        if snow {
                            self.brains
                                .entry(e.id)
                                .or_insert_with(|| Brain::new(mob, now))
                                .next_growth_bonus = now + 10;
                        }
                        rescue::hands!(self).injure(
                            e,
                            self.alchemy.damage(e, 1),
                            &mut self.alchemy,
                        );
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                if mob.kind == Creature::ArmorStand {
                    if simulated {
                        let (pulse, contacts) = display::fire_tick(
                            w,
                            &mut self.environment,
                            &mut self.burning,
                            &self.displays,
                            mob,
                            now,
                            self.rules.mob_griefing,
                        );
                        self.alchemy.scorch_stand(e, pulse, contacts);
                    }
                    continue;
                }
                let mut contact_burn = false;
                let mut contact = None;
                if simulated && !mob.kind.fireproof() && !self.alchemy.fireproof(e.id) {
                    // Read only loaded blocks. A body may straddle the edge of
                    // the active world, including while riding or in flight.
                    let heat = mob.heat_contact(w, loaded_cube);
                    if heat.ignition != 0 {
                        let end = self.burning.entry(e.id).or_default();
                        *end = (*end).max(now + heat.ignition);
                    }
                    contact = heat.touch;
                    // Magma underfoot uses the periodic floor check.
                    let direct = mob.kind == Creature::SulfurCube
                        || heat.ignition != 0
                        || contact.is_some_and(|touch| touch.campfire_damage != 0);
                    if heat.damage != 0
                        && (direct || now.is_multiple_of(10))
                        && !combat::storm_protected(&self.creature_recovery, e, now)
                    {
                        contact_burn = true;
                        let damage = if direct {
                            self.alchemy.creature_hit(
                                &mut self.creature_recovery,
                                e,
                                now,
                                heat.damage,
                            )
                        } else {
                            heat.damage
                        };
                        if damage != 0 {
                            rescue::hands!(self).burn(
                                e,
                                self.alchemy.damage(e, damage),
                                &mut self.alchemy,
                                now,
                            );
                            if e.health == 0 {
                                continue;
                            }
                        }
                    }
                }
                // Sun renews the same eight-second fire as other ignition
                // sources. Shade stops renewal. Quenching and damage below
                // run exactly once, even with overlapping sources of fire.
                if simulated && mob.sun_check(w, now, sun) {
                    let wear = mix(now ^ e.id.rotate_left(13) ^ 0x5ea2).is_multiple_of(2);
                    let protected = match mob.kind {
                        Creature::ZombieHorse | Creature::ZombieNautilus => {
                            self.horses
                                .get(&e.id)
                                .is_some_and(|h| h.tack.armor.is_some())
                                || mob.kind == Creature::ZombieNautilus
                                    && e.kit.armor(1) != ArmorMaterial::None
                        }
                        _ if mob.infected => self.recovery.shaded(mob.id, wear),
                        _ if self.recovery.wear_acquired_helmet(e, wear) => true,
                        _ => sunlight::helmet(e, &mut self.helmet_wear, wear),
                    };
                    if !protected && !mob.kind.fireproof() && !self.alchemy.fireproof(e.id) {
                        let end = self.burning.entry(e.id).or_default();
                        *end = (*end).max(now + 160);
                    }
                }
                // Resolve contact before both the burn pulse and maturation.
                if !self.burning.is_empty() && self.burning.contains_key(&e.id) {
                    if mob.quench(w, &mut self.environment, now, contact) {
                        self.burning.remove(&e.id);
                    } else if !contact_burn
                        && now.is_multiple_of(20)
                        && !self.alchemy.fireproof(e.id)
                    {
                        // Leaving a flame just before a periodic burn pulse
                        // must not bypass the direct hit's recovery window.
                        let damage =
                            self.alchemy
                                .creature_hit(&mut self.creature_recovery, e, now, 1);
                        rescue::hands!(self).burn(
                            e,
                            self.alchemy.damage(e, damage),
                            &mut self.alchemy,
                            now,
                        );
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                if mob.young
                    && !mob.infected
                    && !matches!(
                        mob.kind,
                        Creature::Slime
                            | Creature::MagmaCube
                            | Creature::Zombie
                            | Creature::Husk
                            | Creature::Drowned
                            | Creature::Piglin
                            | Creature::Pigman
                            | Creature::Zoglin
                            | Creature::Frostbite
                    )
                    && e.age >= mob.kind.growth_ticks()
                {
                    // Age continues in distant pens. Check clearance when the
                    // column is available without forcing it back into memory.
                    let [x, _, z] = cell(mob.at);
                    let reserved = growing.get(&mob.id).copied();
                    let mut adult = Mob {
                        young: false,
                        at: reserved.unwrap_or(mob.at),
                        ..mob
                    };
                    let read = if reserved.is_some() {
                        terrain::TerrainRead::Loaded
                    } else {
                        adult.terrain_read()
                    };
                    if (simulated || w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_some())
                        && (!mob.kind.horse_mount() || reserved.is_some())
                        && terrain::fits_read(w, adult, adult.at, read)
                    {
                        if mob.kind == Creature::Turtle {
                            shed.push((e.at, Stack::one(589)));
                        } else if mob.kind == Creature::SulfurCube {
                            e.health = mob.kind.max_hp();
                        } else if mob.kind == Creature::Frog {
                            e.health = mob.kind.max_hp();
                            let variant = frogs::variant(w, e.at);
                            e.paint(variant);
                            adult.form = e.form;
                        }
                        // A kit can pick up an item, but only adults spawn
                        // with finds. Never upgrade stale cargo at maturity.
                        if mob.kind == Creature::SulfurCube
                            || (mob.kind == Creature::Fox
                                && !self.families.fox_chew.contains_key(&mob.id))
                        {
                            self.families.eject(mob.id);
                        }
                        if let Some(at) = reserved {
                            e.at = at;
                        }
                        e.body = Body::Creature(mob.kind);
                        mob = adult;
                    }
                }
                // Damage and physical contacts apply to a display, but it
                // never acquires a route, prey, or a place in the herd.
                if simulated && !mob.kind.is_display() {
                    if mob.kind == Creature::Axolotl
                        && self.brains.get(&mob.id).is_some_and(Brain::feigning)
                    {
                        mob.feigning = true;
                    }
                    self.environment.step_on_ore(w, now, mob.at);
                    if matches!(mob.kind, Creature::Spider | Creature::CaveSpider) {
                        mob.threat = self
                            .environment
                            .angry
                            .get(&mob.id)
                            .is_some_and(|&t| t > now)
                            || w.loaded_light_at(cell(mob.at), sky)
                                .is_some_and(|level| level < 12)
                            || mob.kind == Creature::CaveSpider
                                && self.brains.get(&mob.id).is_some_and(|b| {
                                    matches!(b.plan.focus, Some(brain::Focus::Player(_)))
                                });
                    }
                    mobs.push((index, mob));
                }
            } else if let Body::Drop(stack) = e.body
                && active(e.at, players)
            {
                let previous = e.at;
                let landed = self.pickups.advance(w, e);
                // Apply contact after movement, before stacking or collection.
                // The normal death pass owns nested items and payload cleanup.
                let contact = rustcraft_voxel::player::body_contact(e.at, 0.125, 0.25, |p| {
                    w.loaded_block(p).unwrap_or(Block::Air)
                });
                if !stack.resists_fire() && contact.lava {
                    e.health = e.health.saturating_sub(4);
                    if e.health == 0 {
                        continue;
                    }
                }
                if landed {
                    if !contact.water
                        && !Block::from_launch_id(stack.id).is_some_and(Block::dampens_vibrations)
                        && !rustcraft_voxel::player::pickup_support(w, e.at, previous)
                            .is_some_and(Block::dampens_vibrations)
                    {
                        self.machines.vibrate(w, cell(e.at), now, 2, false);
                    }
                    self.environment.step_on_ore(w, now, e.at);
                }
                if e.age < pickups::lifetime(stack.id) {
                    drops.push(index);
                    regroup |= landed
                        || (now.is_multiple_of(2) && (e.age <= 2 || cell(e.at) != cell(previous)));
                }
            }
        }
        for (feet, item) in shed {
            self.drop_stack(feet, item);
        }
        if regroup && drops.len() > 1 {
            self.pickups.group(&mut self.entities, &drops);
        }
        mobs
    }

    pub(super) fn retire_monsters(&mut self) {
        let mut retired = Vec::new();
        self.entities.retain(|e| {
            let remove = matches!(e.body, Body::Creature(k) | Body::Young(k)
                if !k.allowed_in_peaceful());
            if remove {
                retired.push(e.id);
            }
            !remove
        });
        self.discard_mob_cargo(retired);
        self.prune_recovery(None);
    }

    // Disappearance without a kill has no drop pass. Retire each carrier's
    // custody records before this tick can be saved, including nested contents.
    fn discard_mob_cargo(&mut self, ids: Vec<u64>) {
        let mut lost = Vec::new();
        for id in ids {
            self.creepers.remove(&id);
            self.saddles.remove(&id);
            self.pigman_riders.remove(&id);
            self.apiary.flight.remove(&id);
            if let Some(horse) = self.horses.remove(&id) {
                lost.extend(horse.cargo.into_iter().flatten());
            }
            self.alchemy.wolf_armor.remove(&id);
            self.swimmers.remove(&id);
            self.glow_squids.remove(&id);
            if let Some(c) = self.families.allays.remove(&id) {
                lost.extend(c.items());
            }
            self.copper_weather.remove(&id);
            lost.extend(self.copper_cargo.remove(&id));
            lost.extend(self.families.panda_meals.remove(&id).and_then(|m| m.food()));
            if let Some(state) = self.displays.remove(&id) {
                lost.extend(state.stacks());
            }
            if self.families.fox_chew.contains_key(&id) {
                lost.extend(self.families.eject(id));
            }
            self.recovery.lose_gear(id, &mut lost);
        }
        for item in lost {
            self.discard_home(item);
        }
    }

    fn prune_memories(&mut self) {
        self.pickups.prune(&self.entities);
        let living: BTreeSet<_> = self
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(_) | Body::Young(_)))
            .map(|e| e.id)
            .collect();
        self.flowers.prune(self.time, &living);
        self.horde.prune(&living);
        self.sentries.residents.retain(|id| living.contains(id));
        self.helmet_wear.retain(|id, _| living.contains(id));
        self.gate_delay.retain(|id, _| living.contains(id));
        self.alchemy.shells.retain(|id, _| living.contains(id));
        self.alchemy
            .powder_phase
            .retain(|id, _| living.contains(id));
        self.alchemy.wolf_armor.retain(|id, _| living.contains(id));
        self.families
            .hunt_pause
            .retain(|id, until| living.contains(id) && *until > self.time);
        self.families.assists.retain(|_, hunters| {
            hunters.retain(|id, end| living.contains(id) && *end >= self.time);
            !hunters.is_empty()
        });
        self.wild_since.retain(|id, _| living.contains(id));
        self.families.trust.retain(|id, _| living.contains(id));
        self.families.pandas.retain(|id, _| living.contains(id));
        self.families
            .panda_meals
            .retain(|id, _| living.contains(id));
        self.families
            .collars
            .retain(|id, _| living.contains(id) && self.environment.owner.contains_key(id));
        self.apiary.flight.retain(|id, _| living.contains(id));
        self.horses.retain(|id, _| living.contains(id));
        self.swimmers.retain(|id, _| living.contains(id));
        self.brains.retain(|id, _| living.contains(id));
        self.careers.retain(|id, _| living.contains(id));
        self.prune_recovery(Some(&living));
        self.creepers.retain(|id, _| living.contains(id));
        let env = &mut self.environment;
        for timers in [&mut env.love, &mut env.cooldown, &mut env.angry] {
            timers.retain(|id, until| living.contains(id) && *until > self.time);
        }
        env.owner.retain(|id, _| living.contains(id));
        env.sitting.retain(|id| living.contains(id));
    }
}

impl Brain {
    // Physical blows use strike, even for actors that can also project a
    // ranged effect. A lingering older release must not label a newer blow.
    pub(super) fn released_at(&self, tick: u64) -> bool {
        self.release.is_some_and(|(t, _)| t == tick)
    }
}
