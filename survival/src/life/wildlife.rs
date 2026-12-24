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
pub(super) mod bat;
pub(super) mod bees;
mod brain;
mod cubes;
mod dolphin;
mod family;
mod felines;
mod foxes;
mod frogs;
pub(super) mod glow;
mod goats;
mod guardian_patrol;
mod hatch;
mod herd;
pub mod horses;
mod hostile;
mod insomnia;
mod parrots;
mod polar;
pub(super) use insomnia::NightWatch;
mod loadout;
mod losses;
mod navigation;
mod nearby;
mod pond;
mod projectiles;
pub mod recovery;
mod relic;
pub mod schools;
pub(super) mod sentries;
pub(super) use relic::Relics;
mod sniffer;
mod spawn;
mod spawners;
mod terrain;
mod throwing;
mod trader;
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
pub(super) use spawners::Countdown;
use terrain::{above, clear_line};

const ACTIVE_RADIUS: f32 = 64.;
/// A wall can appear in front of an entire crowd on one tick. Bound the work
/// for the dimension as a whole as well as the size of each local search.
const DETOURS_PER_TICK: u8 = 12;

#[derive(Clone, Copy)]
pub(super) struct Observer {
    pub(super) feet: Point,
    pub(super) owner: u64,
    eye: Point,
    pub(super) gaze: Point,
    held: u16,
    held_meta: u64,
    bee_lure: bool,
    helmet: u16,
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
    pub(super) rowing: bool,
    ride_or_flight: bool,
    struck: bool,
    grounded: bool,
}

impl Observer {
    pub(super) fn at(feet: Point) -> Self {
        Self {
            feet,
            eye: above(feet, 1.62),
            gaze: [0.; 3],
            owner: 0,
            held: 0,
            held_meta: 0,
            bee_lure: false,
            helmet: 0,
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
            struck: false,
            grounded: true,
            rowing: false,
        }
    }

    pub(super) fn new(actor: &Explorer, player: &Player) -> Self {
        use crate::alchemy::Effect;
        let active =
            actor.vitals.health > 0 && actor.journey.ending != crate::encounter::Ending::Reading;
        Self {
            feet: player.feet,
            owner: actor.owner,
            eye: player.eye().to_array(),
            gaze: player.forward().to_array(),
            held: actor.pack.items.belt[player.slot].map_or(0, |s| s.id),
            held_meta: actor.pack.items.belt[player.slot].map_or(0, |s| s.meta),
            helmet: actor.gear.armor[0].map_or(0, |s| s.id),
            bee_lure: actor.pack.items.belt[player.slot].is_some_and(bees::food),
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
            rowing: false,
            ride_or_flight: actor.flying || actor.mount.is_some(),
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
    owner: Option<u64>,
    threat: bool,
    appearance: u8,
}

impl Mob {
    fn unowned(kind: Creature, at: Point, young: bool) -> Self {
        Self {
            id: 0,
            kind,
            at,
            young,
            owner: None,
            infected: false,
            threat: false,
            appearance: 0,
        }
    }

    fn snapshot(
        e: &Entity,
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
            threat,
            appearance: e.fleece,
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

impl Life {
    // Accepted meals and growth-lock flowers share a 16 tick affection.
    // Pulse the first eight host frames for species with a distinct eat cue.
    fn meal_pulse(&self, id: u64) -> u8 {
        u8::from(
            self.affection
                .get(&id)
                .is_some_and(|&end| end >= self.time.saturating_add(8)),
        ) << 5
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
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, self.time));
        !std::mem::replace(&mut brain.ignited, true)
    }
    pub(super) fn wildlife_step(&mut self, w: &mut World, players: &[Observer]) {
        self.swimmers_in_tow.clear();
        self.horse_steps.clear();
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
        let seats = self.sync_jockeys();
        // Steering uses the rider's last complete plan, independent of
        // visitation order. The new aim still launches from this tick's seat.
        let steering: std::collections::BTreeMap<_, _> = seats
            .iter()
            .filter_map(|(&rider, &mount)| self.brains.get(&rider).map(|brain| (mount, brain.plan)))
            .collect();
        let now = self.time;
        let night = self.night();
        let sunny = !night
            && self.environment.weather == crate::environment::Weather::Clear
            && w.generator().is_overworld();
        self.burning
            .retain(|id, until| *until > now && !self.alchemy.fireproof(*id));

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
        self.shoulder_calls(&mobs);
        self.armadillo_steps(w, players, &mut mobs);
        let groups = nearby::groups(&mobs);
        self.assign_work(w, &mobs);
        self.hear_bells(w, &mobs);
        self.village_watch(w, &mobs, players);
        self.scavenge(w, &mobs);
        let partners = self.partners(w, &mobs);
        let mut actions = Vec::new();
        let mut arrivals = Vec::new();
        let mut guards = Vec::new();
        let mut bites = Vec::new();
        let mut searches = DETOURS_PER_TICK;
        let mut flown = Vec::new();
        let mut moved_pets = Vec::new();
        let mut collected = BTreeSet::new();
        let mut loose_food: Option<Vec<usize>> = None;
        // Rotate priority so the same individuals cannot take every search.
        let first = (now as usize).wrapping_mul(usize::from(DETOURS_PER_TICK)) % mobs.len().max(1);
        for &(index, me) in mobs[first..].iter().chain(&mobs[..first]) {
            self.afflictions.aura(&self.entities[index], now, players);
            if self.passengers.contains_key(&me.id) {
                continue;
            }
            let mate = partners.get(&me.id).map(|&(_, mate)| mate.at);
            let work = if me.kind == Creature::IronGolem {
                self.families.offers.get(&me.id).and_then(|&(id, _)| {
                    mobs.iter()
                        .find(|(_, m)| m.id == id)
                        .map(|(_, m)| above(m.at, m.eye_height() - 1.62))
                })
            } else if matches!(
                me.kind,
                Creature::Zombie | Creature::Husk | Creature::Pigman
            ) {
                self.environment.turtle_bait(w, me.at)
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
                sunny: sunny && !self.alchemy.fireproof(me.id),
                sitting: self.environment.sitting.contains(&me.id),
                work,
                ridden: self.horses.get(&me.id).is_some_and(|h| h.rider().is_some())
                    || self.saddles.get(&me.id).is_some_and(|seat| {
                        seat.is_some_and(|(_, last)| now.saturating_sub(last) <= 5)
                    }),
            };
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
            if me.kind == Creature::Fox {
                // Build once, only in the presence of foragers. Piles
                // remain indexed until all transfers have been resolved.
                let piles = loose_food.get_or_insert_with(|| {
                    self.entities
                        .iter()
                        .enumerate()
                        .filter_map(|(i, e)| matches!(e.body, Body::Drop(_)).then_some(i))
                        .collect()
                });
                senses.work = self.fox_scavenge(w, index, &senses, piles, &mut collected);
                if self.entities[index].at != me.at {
                    // Chorus fruit has moved this fox. Discard its old route
                    // and defer a fresh surroundings snapshot to the next turn.
                    continue;
                }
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
            let e = &mut self.entities[index];
            let brain = self
                .brains
                .entry(me.id)
                .or_insert_with(|| Brain::new(me, now));
            if brain.kind != me.kind {
                // A shorn mooshroom or a lightning-struck pig keeps its identity.
                *brain = Brain::new(me, now);
            }
            if seats.contains_key(&me.id) {
                let mut senses = senses;
                senses.sunny &= e.kit.armor(0) == ArmorMaterial::None;
                brain.alarm = brain.alarm.filter(|a| a.until > now);
                brain.plan = brain.archery(w, &senses, self.rules.difficulty, &mut actions);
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
                brain.wake_at.get_or_insert(now + 20);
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
            let speed = self.alchemy.terrain_speed(terrain, e, me.kind);
            let thorns = |e: &Entity| {
                !matches!(me.kind, Creature::Fox | Creature::Bee)
                    && matches!(terrain.sweet_berry_age(), Some(1..))
                    && now.is_multiple_of(10)
                    && ((me.at[0] - e.at[0]).abs() >= 0.003 || (me.at[2] - e.at[2]).abs() >= 0.003)
            };
            if me.kind == Creature::Creeper {
                let fuse = self.creeper_fuses.entry(me.id).or_default();
                if brain.prime(w, &senses, fuse) {
                    let power = if self.charged_creepers.contains(&me.id) {
                        6
                    } else {
                        3
                    };
                    actions.push(Action::Blast(e.id, cell(e.at), power));
                    e.health = 0;
                    continue;
                }
            }
            if senses.ridden {
                // A driven mount can bypass autonomous movement entirely.
                brain.navigation.recoil = None;
            }
            if me.kind.horse_mount()
                && let Some(h) = self.horses.get_mut(&me.id)
            {
                let roll = senses.draw(w);
                h.regenerate(&mut e.health, roll);
                if h.jockey.is_some() {
                    let plan = steering
                        .get(&me.id)
                        .copied()
                        .unwrap_or_else(|| Plan::wait(Goal::Rest, me.at));
                    if brain.plan.goal != plan.goal
                        || dist(brain.plan.destination, plan.destination) > 9.
                    {
                        brain.navigation.clear_route();
                    }
                    brain.plan = plan;
                    brain
                        .navigation
                        .advance(w, e, &senses, plan, speed, &mut searches);
                    if !horses::room_for_rider(w, e.at) {
                        e.at = me.at;
                        brain.navigation.clear_route();
                    }
                    continue;
                }
                let rider = h.rider();
                let wild = h.tamer.is_none();
                let step = h.drive(me.kind, w, &mut e.at, now, roll, speed);
                if wild && h.tamer.is_some() {
                    self.affection.insert(me.id, now + 24);
                    self.wild_since.remove(&me.id);
                }
                if let Some(owner) = rider
                    && !matches!(step, horses::RideStep::Autonomous)
                {
                    self.horse_steps.insert(me.id, (owner, step));
                }
                if let horses::RideStep::Moving { fall, .. } = step {
                    if let Some(anchor) = senses.lead
                        && h.rider().is_some()
                    {
                        h.tow(w, &mut e.at, anchor);
                    }
                    let damage = if terrain.sweet_berry_age().is_some() {
                        u8::from(thorns(e))
                    } else {
                        self.alchemy.fall(e.id, fall / 2)
                    };
                    e.health = e.health.saturating_sub(self.alchemy.damage(e, damage));
                    if e.at[1] < w.min_y() as f32 - 64. {
                        e.health = 0;
                    }
                    continue;
                }
            }
            if me.kind == Creature::Pig
                && senses.ridden
                && let Some(Some((owner, _))) = self.saddles.get(&me.id)
                && let Some(p) = senses.player(*owner).filter(|p| p.held == 643)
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
            brain.step(
                w,
                e,
                &senses,
                (speed, self.rules.difficulty, too_hot),
                &mut actions,
                &mut searches,
            );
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
            if me.kind == Creature::Bat || me.kind == Creature::Parrot && brain.in_flight() {
                if me.owner.is_some() && me.kind == Creature::Parrot && e.at != me.at {
                    moved_pets.push(e.at);
                }
                if thorns(e) {
                    e.health = e.health.saturating_sub(self.alchemy.damage(e, 1));
                }
                continue;
            }
            if me.kind == Creature::IronGolem && brain.plan.goal != Goal::Investigate {
                self.families.offers.remove(&me.id);
            }
            if senses.ridden {
                let clear = match me.kind {
                    k if k.horse_mount() => horses::room_for_rider(w, e.at),
                    Creature::Pig => horses::room_for_passenger(w, above(e.at, 1.)),
                    _ => true,
                };
                if !clear {
                    e.at = me.at;
                }
            }
            if me.kind != Creature::Turtle {
                self.environment
                    .trample(w, now, e.at, e.at[1] < me.at[1], e.id);
            }
            if let Some(amount) = brain.navigation.impalement(w, me, e.at) {
                let damage = self.alchemy.fall(e.id, amount);
                e.health = e.health.saturating_sub(self.alchemy.damage(e, damage));
                if e.health == 0 {
                    continue;
                }
            }
            if thorns(e) {
                e.health = e.health.saturating_sub(self.alchemy.damage(e, 1));
            }
            if cell(e.at) != cell(me.at) {
                let [x, y, z] = cell(e.at);
                if w.loaded_block([x, y - 1, z])
                    .is_some_and(|b| b.is_solid() && !matches!(b.launch_id(), 35 | 171))
                {
                    self.machines.vibrate(w, [x, y, z], now, 1, false);
                }
            }
            if matches!(me.kind, Creature::Fox | Creature::Rabbit)
                && let Some(site) = brain.bite_site(w, e, now)
            {
                bites.push((me.kind, site));
            }
            if me.kind == Creature::Sheep && brain.graze(w, e, &senses) {
                self.machines.vibrate(w, cell(e.at), now, 8, false);
                // A completed graze clears both records even in a checkpoint
                // that only has the appearance bit.
                let p = cell(e.at);
                if at(w, p).dry_grass() {
                    self.environment.set(w, self.time, p, Block::Air);
                }
                self.environment.shorn.remove(&me.id);
                e.fleece &= 15;
            }
            // Keep the shared perception snapshot intact. A second pet
            // regrouping this tick must also see earlier arrival sites.
            if me.kind.companion() && me.owner.is_some() && e.at != me.at {
                moved_pets.push(e.at);
            }
        }
        // Sight uses the shared snapshot. Check physical clearance after
        // movement so each relocation sees any earlier arrivals this tick.
        for (index, target, roll) in guards {
            self.guard(w, index, players, target, roll, &mut actions);
        }
        for (kind, site) in bites {
            self.forage_bite(w, kind, site);
        }
        self.resolve_actions(w, actions);
        self.waves(players);
        self.advance_pairs(w, &partners);
        self.admit_bees(w, arrivals);
        self.tend_patients(w, &mobs);
        // Defer all world-step loot until the resident is removed. Several
        // causes can reach the same ID in one step. Newly dropped items and
        // split forms take their first turn on the next tick.
        let mut fallen = Vec::new();
        let mut spilled = Vec::new();
        let mut lost = Vec::new();
        self.entities.retain(|e| {
            // An incomplete checkpoint can omit the entire flight map.
            // Drop orphan shots here even when the guidance pass was idle.
            if matches!(e.body, Body::ShulkerBullet { .. }) {
                return e.health > 0 && self.sentries.tracks(e.id);
            }
            // Items moved into a courier are still in circulation. Deleting
            // their contents here would invalidate packed homes and books.
            if collected.contains(&e.id) {
                return false;
            }
            if e.health == 0 && e.bee() {
                self.apiary.flight.remove(&e.id);
            }
            if e.health == 0 && e.at[1] < w.min_y() as f32 - 64. {
                self.horses.remove(&e.id);
                self.alchemy.wolf_armor.remove(&e.id);
                self.swimmers.remove(&e.id);
                self.glow_squids.remove(&e.id);
                if let Some(c) = self.families.allays.remove(&e.id) {
                    lost.extend(c.items());
                }
                if let Some(mouth) = self.families.mouths.remove(&e.id) {
                    lost.push(mouth.item);
                }
            }
            if e.health == 0
                && e.at[1] >= w.min_y() as f32 - 64.
                && matches!(e.body, Body::Creature(_) | Body::Young(_))
            {
                fallen.push(e.clone());
            }
            if let Body::Drop(item) = e.body
                && (e.health == 0 || e.age >= if item.id == 689 { 12_000 } else { 6000 })
            {
                if let Some(contents) = self.shulkers.take(item) {
                    for stack in contents.into_iter().flatten() {
                        if e.health == 0 && e.at[1] >= w.min_y() as f32 - 64. {
                            spilled.push((e.at, stack));
                        } else {
                            self.apiary.discard(stack);
                            self.library.discard(stack);
                        }
                    }
                }
                self.apiary.discard(item);
                self.library.discard(item);
                return false;
            }
            e.health > 0
        });
        for item in lost {
            self.discard_home(item);
        }
        for (at, stack) in spilled {
            self.drop_stack(at, stack);
        }
        for e in fallen {
            self.finish_creature(w, e, 0);
        }
        if !seats.is_empty() {
            self.sync_jockeys();
        }
        self.clean_attackers();
        self.creeper_fuses.retain(|_, fuse| *fuse > 0);
        if now.is_multiple_of(20) {
            self.prune_memories();
            self.spawner_ticks.retain(|&p, timer| {
                let cage = match timer {
                    Countdown::Horse { .. } => Block::CowSpawner,
                    Countdown::Fish { .. } => Block::SquidSpawner,
                    Countdown::Ordinary(_) => return true,
                };
                w.loaded_block(p).is_none_or(|b| b == cage)
            });
            self.recovery
                .cages
                .retain(|&p| w.loaded_block(p).is_none_or(|b| b == Block::ZombieSpawner));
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
        let mut natural = None;
        let mut drops = Vec::new();
        let mut regroup = now.is_multiple_of(40);
        let mut scutes = Vec::new();
        let sun = !night
            && self.environment.weather == crate::environment::Weather::Clear
            && w.generator().is_overworld();
        let sky = (self.daylight() * 15.).round() as u8;
        for (index, e) in self.entities.iter_mut().enumerate() {
            if e.health == 0 {
                continue;
            }
            if matches!(e.body, Body::Young(_)) && self.flowers.locked(e.id) {
                e.age = 0;
            } else {
                e.age = e.age.saturating_add(1);
            }
            if !matches!(
                e.body,
                Body::Thrown { .. }
                    | Body::Missile { .. }
                    | Body::Shot { .. }
                    | Body::ShulkerBullet { .. }
                    | Body::Creature(Creature::Bat)
            ) {
                self.environment
                    .leaf_contact(w, now, &self.machines, e.at, e.pressure_body());
            }
            if let Some(mut mob) = Mob::snapshot(e, &self.environment, night, now) {
                // Public appearance alone cannot grant protection. Restore
                // the projection from the host's actual item after reload.
                let material = if mob.kind == Creature::SulfurCube {
                    let group = self
                        .families
                        .carried
                        .get(&e.id)
                        .filter(|s| !mob.young && s.count == 1)
                        .and_then(|&s| Swallowed::of(s));
                    e.fleece = (e.fleece & !31) | group.map_or(0, |m| 16 | m as u8);
                    mob.appearance = e.fleece;
                    group
                } else {
                    None
                };
                let loaded_cube = material.is_some();
                // A pre-treatment host may have re-saved just the public body.
                if mob.infected {
                    self.recovery.admit(e.id);
                }
                let simulated = active(e.at, players)
                    || mob.owner.is_some_and(|id| {
                        !self.environment.sitting.contains(&mob.id)
                            && players.iter().any(|p| p.active && p.owner == id)
                    });
                if material == Some(Swallowed::Tnt) {
                    if simulated && (self.burning.contains_key(&e.id) || mob.touches_heat(w)) {
                        self.families.prime_cube(e.id, 120);
                    }
                    if self.families.primer.contains_key(&e.id) {
                        self.burning.remove(&e.id);
                        if simulated {
                            mobs.push((index, mob));
                        }
                        continue;
                    }
                }
                if simulated {
                    if matches!(
                        mob.kind,
                        Creature::Hoglin | Creature::Piglin | Creature::PiglinBrute
                    ) && self
                        .brains
                        .entry(e.id)
                        .or_insert_with(|| Brain::new(mob, now))
                        .exposure(e, &mut mob, w.generator().is_nether(), now)
                    {
                        self.alchemy.absorb(
                            e.id,
                            crate::alchemy::Dose {
                                ticks: 201,
                                ..crate::alchemy::SULFUR_GAS
                            },
                            true,
                        );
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
                    {
                        e.health = e.health.saturating_sub(self.alchemy.damage(e, damage));
                        if e.health == 0 {
                            continue;
                        }
                    }
                    if w.edited_block(cell(e.at)) == Some(Block::LavaCauldron)
                        && !mob.kind.fireproof()
                        && !self.alchemy.fireproof(e.id)
                        && rustcraft_voxel::player::body_contact(
                            e.at,
                            mob.radius(),
                            mob.height(),
                            |p| w.edited_block(p).unwrap_or(Block::Air),
                        )
                        .lava
                    {
                        let end = self.burning.entry(e.id).or_default();
                        *end = (*end).max(now + 300);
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
                    ) {
                        e.health -= self.alchemy.unarmored_damage(e, 1);
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                if mob.kind == Creature::Bee && !simulated {
                    e.age = e.age.saturating_sub(1);
                    continue;
                }
                let before_chill = e.health;
                if self
                    .alchemy
                    .active(e.id, crate::alchemy::Effect::Freezing)
                    .is_some()
                {
                    let leather = self
                        .horses
                        .get(&e.id)
                        .is_some_and(|h| h.tack.material() == Some(horses::Armor::Leather));
                    use splash::conditions::Exposure;
                    let exposure = if loaded_cube || self.burning.contains_key(&e.id) || leather {
                        Exposure::Insulated
                    } else if simulated {
                        Exposure::Active
                    } else {
                        Exposure::Sleeping(&mut natural)
                    };
                    self.alchemy.freeze(w, e, exposure);
                    if e.health == 0 {
                        continue;
                    }
                } else if simulated {
                    let exposed = !loaded_cube
                        && at(w, cell(e.at)) == Block::PowderSnow
                        && !self.burning.contains_key(&e.id)
                        && !self
                            .horses
                            .get(&e.id)
                            .is_some_and(|h| h.tack.material() == Some(horses::Armor::Leather));
                    self.alchemy.powder_contact(e, mob.kind, exposed);
                    if e.health == 0 {
                        continue;
                    }
                }
                if simulated && mob.kind == Creature::Wolf && e.health < before_chill {
                    let brain = self
                        .brains
                        .entry(e.id)
                        .or_insert_with(|| Brain::new(mob, now));
                    brain.navigation.clear_route();
                    brain.plan = Brain::panic_run(mob, now, mix(e.id ^ now));
                }
                if mob.kind == Creature::GlowSquid {
                    if !simulated {
                        // Only active residents consult terrain. Restored
                        // active cells must not depend on cache residency.
                        e.age = e.age.saturating_sub(1);
                        continue;
                    }
                    if let Some(swimmer) = self.glow_squids.get_mut(&e.id) {
                        swimmer.step(w, e);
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
                        e.health = e.health.saturating_sub(self.alchemy.damage(e, 1));
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                let mut soul_fire = false;
                if simulated && !mob.kind.fireproof() && !self.alchemy.fireproof(e.id) {
                    let [x, y, z] = cell(e.at);
                    soul_fire = at(w, [x, y, z]) == Block::SoulFire;
                    if soul_fire {
                        let end = self.burning.entry(e.id).or_default();
                        *end = (*end).max(now + 160);
                    }
                    if now.is_multiple_of(10) {
                        let heat = if soul_fire {
                            2
                        } else {
                            u8::from(
                                !loaded_cube
                                    && e.at[1] - y as f32 <= 3. / 16.
                                    && at(w, [x, y - 1, z]) == Block::MagmaBlock,
                            )
                        };
                        let contact = rustcraft_voxel::player::body_contact(
                            e.at,
                            mob.radius(),
                            mob.height(),
                            |p| at(w, p),
                        )
                        .campfire_damage;
                        let damage = heat.max(contact);
                        if damage != 0 {
                            e.health = e.health.saturating_sub(self.alchemy.damage(e, damage));
                        }
                        if e.health == 0 {
                            continue;
                        }
                    }
                }
                // Sun renews the same eight-second fire as other ignition
                // sources. Shade stops renewal. Quenching and damage below
                // run exactly once, even with overlapping sources of fire.
                if simulated
                    && sun
                    && matches!(
                        mob.kind,
                        Creature::Skeleton
                            | Creature::Stray
                            | Creature::Bogged
                            | Creature::Zombie
                            | Creature::Drowned
                            | Creature::Phantom
                            | Creature::Frostbite
                    )
                    && !self.alchemy.fireproof(e.id)
                    && !matches!(at(w, cell(e.at)), Block::Cobweb)
                    && !matches!(at(w, cell(terrain::above(e.at, 1.))), Block::Cobweb)
                    && !terrain::water(at(w, cell(e.at)))
                    && terrain::exposed(w, e.at)
                    && e.kit.armor(0) == ArmorMaterial::None
                    && !self.recovery.shaded(w, mob, now)
                {
                    let end = self.burning.entry(e.id).or_default();
                    *end = (*end).max(now + 160);
                }
                // Resolve contact before both the burn pulse and maturation.
                if !self.burning.is_empty() && self.burning.contains_key(&e.id) {
                    if mob.quench(w, &mut self.environment, now, simulated) {
                        self.burning.remove(&e.id);
                    } else if !soul_fire && now.is_multiple_of(20) && !self.alchemy.fireproof(e.id)
                    {
                        e.health -= self.alchemy.damage(e, 1);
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
                            | Creature::Pigman
                            | Creature::Zoglin
                            | Creature::Frostbite
                    )
                    && e.age >= mob.kind.growth_ticks()
                {
                    // Age continues in distant pens. Check clearance when the
                    // column is available without forcing it back into memory.
                    let [x, _, z] = cell(mob.at);
                    let mut adult = Mob {
                        young: false,
                        ..mob
                    };
                    if (simulated || w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_some())
                        && (!mob.kind.horse_mount() || growing.contains(&mob.id))
                        && terrain::fits(w, adult, adult.at)
                    {
                        if mob.kind == Creature::Turtle {
                            scutes.push(e.at);
                        } else if mob.kind == Creature::SulfurCube {
                            e.health = mob.kind.max_hp();
                        } else if mob.kind == Creature::Frog {
                            e.health = mob.kind.max_hp();
                            e.fleece = frogs::variant(w, e.at);
                            adult.appearance = e.fleece;
                        }
                        e.body = Body::Creature(mob.kind);
                        mob = adult;
                    }
                }
                if simulated {
                    if mob.kind == Creature::Axolotl
                        && self.brains.get(&mob.id).is_some_and(Brain::feigning)
                    {
                        mob.appearance |= 16;
                    }
                    self.environment.step_on_ore(w, now, mob.at);
                    if matches!(mob.kind, Creature::Spider | Creature::CaveSpider) {
                        mob.threat = self
                            .environment
                            .angry
                            .get(&mob.id)
                            .is_some_and(|&t| t > now)
                            || w.light_at(cell(mob.at), sky) < 12
                            || mob.kind == Creature::CaveSpider
                                && self.brains.get(&mob.id).is_some_and(|b| {
                                    matches!(b.plan.focus, Some(brain::Focus::Player(_)))
                                });
                    }
                    mobs.push((index, mob));
                }
            } else if matches!(e.body, Body::Drop(_)) && active(e.at, players) {
                let previous = cell(e.at);
                let landed = self.pickups.advance(w, e);
                if landed {
                    let [x, y, z] = cell(e.at);
                    if matches!(e.body,Body::Drop(s) if !matches!(s.id,35|171))
                        && w.loaded_block([x, y - 1, z])
                            .is_some_and(|b| !matches!(b.launch_id(), 35 | 171))
                    {
                        self.machines.vibrate(w, [x, y, z], now, 2, false);
                    }
                    self.environment.step_on_ore(w, now, e.at);
                }
                if e.age < 6000 || matches!(e.body,Body::Drop(s) if s.id==689 && e.age<12_000) {
                    drops.push(index);
                    regroup |=
                        landed || (now.is_multiple_of(2) && (e.age <= 2 || cell(e.at) != previous));
                }
            }
        }
        for feet in scutes {
            self.drop_stack(feet, Stack::one(589));
        }
        if regroup && drops.len() > 1 {
            self.pickups.group(&mut self.entities, &drops);
        }
        mobs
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
        self.alchemy.shells.retain(|id, _| living.contains(id));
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
        self.families
            .collars
            .retain(|id, _| living.contains(id) && self.environment.owner.contains_key(id));
        self.apiary.flight.retain(|id, _| living.contains(id));
        self.horses.retain(|id, _| living.contains(id));
        self.swimmers.retain(|id, _| living.contains(id));
        self.brains.retain(|id, _| living.contains(id));
        self.careers.retain(|id, _| living.contains(id));
        self.recovery.prune(&self.entities, self.time);
        self.charged_creepers.retain(|id| living.contains(id));
        self.creeper_fuses.retain(|id, _| living.contains(id));
        let env = &mut self.environment;
        for timers in [&mut env.love, &mut env.cooldown, &mut env.angry] {
            timers.retain(|id, until| living.contains(id) && *until > self.time);
        }
        env.shorn.retain(|id| living.contains(id));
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
