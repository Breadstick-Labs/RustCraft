use super::*;
use crate::{alchemy::ICE_BALL, progress::Goal};
use arrows::flight::{BodyHit, Sweep};
use rustcraft_voxel::{
    machines::{Effect, Instrument, Note},
    player::PlayerBody,
    vehicles::VehicleKind,
};

// Measure at impact, before knockback. The legacy position-only tick
// cannot associate a live player with a shot, so retain its launch fallback.
pub(super) fn shooter_distance(
    observers: &[wildlife::Observer],
    owner: u64,
    at: Point,
    origin: Option<&Point>,
) -> f32 {
    observers
        .iter()
        .find(|o| o.active && !o.position_only && o.owner == owner)
        .map(|o| &o.feet)
        .or_else(|| {
            observers
                .iter()
                .all(|o| o.position_only)
                .then_some(origin)
                .flatten()
        })
        .map_or(0., |p| (p[0] - at[0]).hypot(p[2] - at[2]))
}

/// All projectile paths score the same block contact. The signal comes
/// from this hit, and the distance uses the shooter at impact.
pub(super) struct TargetHit {
    pub(super) block: Cell,
    pub(super) at: Point,
    pub(super) arrow: bool,
    pub(super) owner: Option<u64>,
    pub(super) origin: Option<Point>,
}

impl TargetHit {
    pub(super) fn apply(
        self,
        w: &mut World,
        time: u64,
        machines: &mut rustcraft_voxel::machines::Machines,
        observers: &[wildlife::Observer],
        progress: &mut achievements::Pending,
    ) {
        if machines.hit_target(w, self.block, self.at, self.arrow, time)
            && w.loaded_block(self.block) == Some(Block::target(15))
            && let Some(owner) = self.owner
            && shooter_distance(observers, owner, self.at, self.origin.as_ref()) >= 30.
        {
            progress.award(owner, Goal::Bullseye);
        }
    }
}

mod cart_damage;
pub(super) mod cart_ignition;
mod debris;
mod fireworks;
mod outfitting;
mod vehicle_dispenser;

pub(super) enum BlastSource {
    Tnt,
    BlockOrMob,
    OtherMob,
    Charged(u64),
    Wither {
        direct: Option<BodyHit>,
        shooter: Option<u64>,
    },
}

// The direct hit already went through normal guard resolution. Only other
// victims can take blast damage. Preserve the attacker through the actor phase.
#[derive(Clone, Copy, Debug)]
pub(super) enum BlastAttack {
    Player(u64),
    Mob,
    Wither {
        direct_player: Option<u64>,
        shooter: Option<u64>,
    },
}

impl BlastAttack {
    pub(super) fn hit_directly(self, owner: u64) -> bool {
        matches!(self, Self::Wither { direct_player: Some(id), .. } if id == owner)
    }

    pub(super) fn source(self) -> Combatant {
        match self {
            Self::Player(id) => Combatant::Player(id),
            Self::Wither {
                shooter: Some(id), ..
            } => Combatant::Mob(id),
            _ => Combatant::UnidentifiedMob,
        }
    }

    pub(super) fn record(
        self,
        attacks: &mut std::collections::BTreeMap<u64, (u64, u64)>,
        victim: u64,
        now: u64,
    ) {
        if let Self::Wither {
            shooter: Some(source),
            ..
        } = self
        {
            attacks.insert(victim, (source, now));
        } else {
            attacks.remove(&victim);
        }
    }
}

// Dispenser effects name the cell ahead of the nozzle. Start 0.7
// blocks from the dispenser center and 0.1 blocks higher.
fn nozzle(at: Cell, direction: Cell) -> Point {
    let center = at.map(|n| n as f32 + 0.5);
    let mut start = std::array::from_fn(|i| center[i] - 0.3 * direction[i] as f32);
    start[1] += 0.1;
    start
}

// A downward outlet can start a stack inside the supporting floor.
// Keep ordinary drops on the machine side of that floor. As with a failed
// bucket, prefer the top. Never move an existing drop.
pub(super) fn loose_outlet(w: &mut World, target: Cell, direction: Cell) -> Point {
    if direction != [0, -1, 0] || (target[1] >= w.min_y() && !at(w, target).is_solid()) {
        return center(target);
    }
    let [x, y, z] = target;
    let above = [x, y + 2, z];
    if above[1] < w.max_y() && !at(w, above).is_solid() {
        center(above)
    } else {
        center([x, y + 1, z])
    }
}

// A filled container can overflow a full magazine. A waterlogged
// fence or a hive may still obstruct the output after the action.
fn container_outlet(w: &mut World, target: Cell, direction: Cell) -> Point {
    let dispenser: Cell = std::array::from_fn(|i| target[i] - direction[i]);
    let eject = [
        target,
        [dispenser[0], dispenser[1] + 1, dispenser[2]],
        std::array::from_fn(|i| dispenser[i] - direction[i]),
        [dispenser[0] - 1, dispenser[1], dispenser[2]],
        [dispenser[0] + 1, dispenser[1], dispenser[2]],
        [dispenser[0], dispenser[1], dispenser[2] - 1],
        [dispenser[0], dispenser[1], dispenser[2] + 1],
        [dispenser[0], dispenser[1] - 1, dispenser[2]],
    ]
    .into_iter()
    .find(|q| w.contains_y(q[1]) && !at(w, *q).is_solid())
    .unwrap_or(dispenser);
    center(eject)
}

// Snapshot the dimensions used for targeting before resolving any strikes.
// A lid can extend beyond the shell, and a rider can fire past its own mount.
#[derive(Clone, Copy)]
struct ProjectileTarget {
    id: u64,
    feet: Point,
    riders: [Option<u64>; 4],
    shape: ProjectileShape,
}

#[derive(Clone, Copy)]
enum ProjectileShape {
    Body { radius: f32, height: f32 },
    Shell(Option<Point>),
    Bullet,
    Breeze,
    Fireball,
}

impl ProjectileTarget {
    fn new(e: &Entity, horses: &std::collections::BTreeMap<u64, horses::Horse>) -> Option<Self> {
        let shape = match e.body {
            Body::ShulkerBullet { .. } => ProjectileShape::Bullet,
            Body::Shot {
                kind: ShotKind::Fireball,
                ..
            } => ProjectileShape::Fireball,
            Body::Creature(Creature::Breeze) => ProjectileShape::Breeze,
            Body::Creature(Creature::Shulker) => ProjectileShape::Shell(e.lid()),
            _ if e.glow_squid() => ProjectileShape::Body {
                radius: e.glow_size() * 0.5,
                height: e.glow_size(),
            },
            _ => {
                let rustcraft_voxel::machines::PressureBody::Creature { radius, height } =
                    e.pressure_body()
                else {
                    return None;
                };
                ProjectileShape::Body { radius, height }
            }
        };
        Some(Self {
            id: e.id,
            feet: e.at,
            riders: horses
                .get(&e.id)
                .map(horses::Horse::riders)
                .unwrap_or_default(),
            shape,
        })
    }

    fn test(self, sweep: &mut Sweep, shooter: Option<u64>) {
        if shooter.is_some() && self.riders.contains(&shooter) {
            return;
        }
        let who = BodyHit::Creature(self.id);
        match self.shape {
            ProjectileShape::Fireball => sweep.test(who, self.feet, 0.5, 1.),
            ProjectileShape::Breeze => sweep.test(who, self.feet, 0.3, 1.77),
            ProjectileShape::Bullet => {
                sweep.sphere(who, self.feet, wildlife::sentries::BULLET_RADIUS)
            }
            ProjectileShape::Shell(lid) => {
                for p in std::iter::once(self.feet).chain(lid) {
                    sweep.test(who, p, 0.5, 1.);
                }
            }
            ProjectileShape::Body { radius, height } => sweep.test(who, self.feet, radius, height),
        }
    }

    fn riders_with(&self, owner: u64) -> Option<[Option<u64>; 4]> {
        self.riders.contains(&Some(owner)).then_some(self.riders)
    }

    fn arrow(
        self,
        sweep: &mut Sweep,
        shooter: Option<u64>,
        flight: &arrows::flight::Flight,
        trident: bool,
    ) {
        if flight.bounced == Some(self.id)
            || (trident && matches!(self.shape, ProjectileShape::Fireball))
        {
            return;
        }
        if flight.shell == Some(self.id) && matches!(self.shape, ProjectileShape::Fireball) {
            sweep.reenter_shell(BodyHit::Creature(self.id), self.feet);
        } else if flight.shell == Some(self.id)
            && let ProjectileShape::Shell(lid) = self.shape
        {
            for feet in std::iter::once(self.feet).chain(lid) {
                sweep.reenter_shell(BodyHit::Creature(self.id), feet);
            }
        } else {
            self.test(sweep, shooter);
        }
    }
}

// Legacy throws sample the destination once per tick. Keep their
// original reach when an old save resumes mid-flight.
fn thrown_contact(
    e: &Entity,
    kind: Creature,
    horses: &std::collections::BTreeMap<u64, horses::Horse>,
    point: Point,
    shooter: Option<&u64>,
) -> bool {
    let mut sweep = Sweep::new(point, [0.; 3], 0, None);
    if kind.tack_mount()
        || kind == Creature::Enderman
        || e.glow_squid()
        || matches!(e.body, Body::Creature(Creature::Shulker | Creature::Breeze))
    {
        if let Some(target) = ProjectileTarget::new(e, horses) {
            target.test(&mut sweep, shooter.copied());
        }
    } else {
        let [x, y, z] = e.at;
        sweep.sphere(BodyHit::Creature(e.id), [x, y + 0.6, z], 0.95);
    }
    sweep.hit.is_some()
}

// Swept pearls stop at the struck face. Legacy pearls use the previous
// sample. Allow the avatar up to half a block back along the incoming path.
// Never search beyond a second wall, sideways or into unstreamed terrain.
fn pearl_arrival(w: &World, start: Point, dest: Point, swept: bool) -> Option<Point> {
    use rustcraft_voxel::player::can_occupy_loaded;
    let contact = if swept { dest } else { start };
    if can_occupy_loaded(w, contact) {
        return Some(contact);
    }
    let length = dist(start, dest).sqrt();
    if length <= f32::EPSILON {
        return None;
    }
    for step in 1..=8 {
        let d = step as f32 / 16.;
        let p = std::array::from_fn(|i| contact[i] + (start[i] - dest[i]) * (d / length));
        if !swept || d > length {
            // This part was not swept this tick. Only extend into open cells.
            let [x, y, z] = cell(p);
            let b = w.loaded_block([x, y, z])?;
            if b != Block::Air && !b.is_water() || w.loaded_block([x, y - 1, z])?.tall_barrier() {
                return None;
            }
        }
        if can_occupy_loaded(w, p) {
            return Some(p);
        }
    }
    None
}

impl Life {
    pub fn throw_item(
        &mut self,
        at: Point,
        direction: Point,
        item: u16,
        owner: Option<u64>,
    ) -> u64 {
        if item == wind::CHARGE {
            return self.cast_wind(at, direction, owner);
        }
        if item == ICE_BALL {
            return self.cast_ice(at, direction, [0.; 3], owner);
        }
        self.launch_projectile(at, direction.map(|d| d * 0.66), item, owner)
    }

    pub(super) fn launch_ball(
        &mut self,
        at: Point,
        direction: Point,
        motion: Point,
        owner: Option<u64>,
        item: u16,
    ) -> u64 {
        let (power, spread) = if owner.is_some() {
            (1.5, 1.)
        } else {
            (1.1, 6.)
        };
        let velocity = self.projectile_velocity(direction, power, spread, motion);
        self.launch_projectile(at, velocity, item, owner)
    }

    fn throw_stack(
        &mut self,
        at: Point,
        direction: Point,
        motion: Point,
        stack: Stack,
        owner: Option<u64>,
    ) {
        let shot = self.launch_ball(at, direction, motion, owner, stack.id);
        self.arrow_flights.entry(shot).or_default().thrown_ball = true;
        if stack.id == 344 {
            self.entities.last_mut().unwrap().form = Form::Egg {
                color: stack.meta as u8,
            };
        }
    }

    pub(super) fn projectile_velocity(
        &self,
        direction: Point,
        power: f32,
        spread: f32,
        motion: Point,
    ) -> Point {
        // Two independent uniform draws give a centered triangular error.
        // Seed by the new projectile for deterministic command replay.
        let seed = self.next_id.wrapping_add(1).rotate_left(19) ^ self.time;
        let sample = |n| (crate::environment::mix(seed ^ n) >> 11) as f64 / (1u64 << 53) as f64;
        std::array::from_fn(|i| {
            let n = (i * 2) as u64;
            let noise = (sample(n) - sample(n + 1)) as f32 * 0.0172275 * spread;
            (direction[i] + noise) * power + motion[i]
        })
    }

    pub(crate) fn launch_projectile(
        &mut self,
        at: Point,
        velocity: Point,
        item: u16,
        owner: Option<u64>,
    ) -> u64 {
        self.entity(at, Body::Thrown { velocity, item }, 1);
        // A stale record in an edited save cannot own a newly allocated shot.
        self.arrow_flights.remove(&self.next_id);
        if let Some(owner) = owner {
            self.throwers.insert(self.next_id, owner);
            if matches!(item, 262 | crate::fireworks::ROCKET) {
                self.arrow_starts.insert(self.next_id, at);
            }
        }
        self.next_id
    }
    fn arrow_targets(&self) -> Vec<ProjectileTarget> {
        if !self
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
        {
            return Vec::new();
        }
        self.entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && match e.body {
                        Body::Creature(_) | Body::Young(_) | Body::ShulkerBullet { .. } => true,
                        Body::Shot {
                            kind: ShotKind::Fireball,
                            ..
                        } => {
                            e.age <= 1200
                                && self.rules.difficulty != Difficulty::Peaceful
                                && self
                                    .arrow_flights
                                    .get(&e.id)
                                    .is_some_and(|f| f.source.is_some() && f.pending.is_none())
                        }
                        _ => false,
                    }
            })
            .filter_map(|e| ProjectileTarget::new(e, &self.horses))
            .collect()
    }

    /// Compatibility entry for callers settling PvP separately. A regular
    /// world tick includes PvP in its shared sweep and handles shield use.
    pub fn hit_arrows(
        &mut self,
        world: &mut World,
        people: &[(u64, Point)],
    ) -> Vec<(u64, u8, Option<Stack>)> {
        if !self.rules.pvp {
            return Vec::new();
        }
        let targets = self.arrow_targets();
        let mut hits = Vec::new();
        for e in &mut self.entities {
            let Body::Thrown {
                item: 262,
                velocity,
            } = e.body
            else {
                continue;
            };
            let Some(owner) = self.throwers.get(&e.id).copied() else {
                continue;
            };
            if e.health == 0
                || self
                    .arrow_flights
                    .get(&e.id)
                    .is_some_and(|f| f.pending.is_some())
            {
                continue;
            }
            let wall = arrows::contact(world, e.at, velocity);
            let mut sweep = Sweep::new(e.at, velocity, e.age, wall.as_ref());
            let aboard = targets.iter().find_map(|target| target.riders_with(owner));
            let flight = self.arrow_flights.get(&e.id).copied().unwrap_or_default();
            for &(who, feet) in people {
                if (who == owner || !aboard.is_some_and(|r| r.contains(&Some(who))))
                    && (who != owner || flight.bounced.is_some())
                    && flight.deflected != Some(who)
                {
                    sweep.test(BodyHit::Player(who), feet, 0.3, 1.8);
                }
            }
            let trident = self.tridents.contains_key(&e.id);
            for target in &targets {
                target.arrow(&mut sweep, Some(owner), &flight, trident);
            }
            // A cart hit stays live for the ordinary projectile pass.
            if let Some(BodyHit::Player(who)) = sweep.hit
                && sweep.cart(&self.fleet).is_none()
            {
                if let Some(cast) = self.tridents.get_mut(&e.id) {
                    e.at = sweep.point();
                    cast.rebound(e);
                } else {
                    e.health = 0;
                }
                self.throwers.remove(&e.id);
                self.arrow_starts.remove(&e.id);
                let bow = self.arrow_flights.remove(&e.id).unwrap_or_default().bow;
                let critical = self.drawn_arrows.remove(&e.id).is_some_and(|arrow| arrow.0);
                hits.push((
                    who,
                    if self.tridents.contains_key(&e.id) {
                        8
                    } else {
                        bow.damage(velocity, critical, self.time ^ e.id)
                    },
                    self.alchemy.payloads.remove(&e.id),
                ));
            }
        }
        // This pass owns arrows only. Removing an unrelated victim here
        // would bypass the world's gear, cargo and death settlement.
        self.entities
            .retain(|e| e.health > 0 || !matches!(e.body, Body::Thrown { item: 262, .. }));
        hits
    }
    // A ticket alone is insufficient. The body must agree with the saved
    // seat, so a stale saddle cannot grant control of a converted animal.
    pub(super) fn pig_rider(&self, e: &Entity) -> Option<u64> {
        let &(rider, last) = match e.body {
            Body::Creature(Creature::Pig) => self.saddles.get(&e.id)?.as_ref()?,
            Body::Creature(Creature::Pigman) => self.pigman_riders.get(&e.id)?,
            _ => return None,
        };
        (e.health > 0 && self.time.checked_sub(last)? <= 5).then_some(rider)
    }

    pub(super) fn pig_mount(&self, id: u64, owner: u64) -> Option<&Entity> {
        self.entities
            .iter()
            .find(|e| e.id == id && self.pig_rider(e) == Some(owner))
    }

    pub(super) fn check_pig_ride(&self, a: &mut Explorer) {
        let Some(Ride::Pig(id)) = a.mount else { return };
        if a.vitals.health == 0 || self.pig_mount(id, a.owner).is_none() {
            a.mount = None;
            a.pig_peak = None;
        }
    }

    /// A dead pig still owes its saddle through normal loot. Recover a
    /// loose saddle from older checkpoints taken mid-conversion.
    pub(super) fn reconcile_saddles(&mut self) {
        self.pigman_riders.retain(|id, (_, last)| {
            self.time.checked_sub(*last).is_some_and(|n| n <= 5)
                && self.entities.iter().any(|e| {
                    e.id == *id
                        && e.health > 0
                        && matches!(e.body, Body::Creature(Creature::Pigman))
                })
        });
        if self.saddles.is_empty() {
            return;
        }
        let mut loose = Vec::new();
        self.saddles.retain(|id, seat| {
            // A disconnected rider cannot reserve a saddle forever, or
            // block an otherwise free pig from boarding a vehicle.
            if seat.is_some_and(|(_, last)| self.time.checked_sub(last).is_none_or(|n| n > 5)) {
                *seat = None;
            }
            let Some(e) = self.entities.iter().find(|e| e.id == *id) else {
                return false;
            };
            match e.body {
                Body::Creature(Creature::Pig) => true,
                Body::Creature(Creature::Pigman) => {
                    loose.push(e.at);
                    false
                }
                _ => false,
            }
        });
        for at in loose {
            self.drop_stack(at, Stack::one(329));
        }
    }

    pub(super) fn release_ride(&mut self, ride: Ride, owner: u64) {
        match ride {
            Ride::Horse(id) => {
                if let Some(h) = self.horses.get_mut(&id) {
                    h.dismount(owner);
                    if self.jockey_on(id).is_some() {
                        self.sync_jockeys();
                    }
                }
            }
            Ride::Cushion(p) => {
                if let Some(seat) = self.furnishings.cushions.get_mut(&p)
                    && seat.rider == Some(owner)
                {
                    seat.rider = None;
                }
            }
            Ride::Craft(ticket) => self.fleet.dismount(ticket),
            Ride::Pig(id) => {
                if self
                    .pigman_riders
                    .get(&id)
                    .is_some_and(|(r, _)| *r == owner)
                {
                    self.pigman_riders.remove(&id);
                }
                if let Some(seat) = self.saddles.get_mut(&id)
                    && seat.is_some_and(|(r, _)| r == owner)
                {
                    *seat = None;
                }
            }
        }
    }
    pub(super) fn follow_ride(&mut self, ride: Ride, a: &Explorer) -> Option<Point> {
        match ride {
            Ride::Horse(id) => self.follow_horse(id, a.owner),
            Ride::Cushion(p) => self.cushion_seat(p, a.owner),
            // Oars and cart controls were sampled before the fleet tick.
            // Renew this seat without turning the boat to face the camera.
            Ride::Craft(ticket) => self.fleet.steer(ticket, [0.; 3], false, self.time),
            Ride::Pig(id) => {
                let mount = self.pig_mount(id, a.owner)?;
                let mut at = mount.at;
                if matches!(mount.body, Body::Creature(Creature::Pigman)) {
                    self.pigman_riders.get_mut(&id)?.1 = self.time;
                    at[1] += 2.;
                } else {
                    self.saddles.get_mut(&id)?.as_mut()?.1 = self.time;
                    at[1] += 1.;
                }
                Some(at)
            }
        }
    }
    pub(super) fn play_note(&mut self, w: &mut World, p: Cell, pitch: u8) {
        let [x, y, z] = p;
        if at(w, p) != Block::NoteBlock {
            return;
        }
        let Some(instrument) = Instrument::for_blocks(w.get(x, y - 1, z), w.get(x, y + 1, z))
        else {
            return;
        };
        self.machines.vibrate(w, p, self.time, 10, false);
        self.hear_note(w, p);
        self.notes.push(Note {
            tick: self.time,
            at: p,
            pitch,
            instrument,
        });
    }

    #[cfg(test)]
    pub(super) fn step_machines(&mut self, w: &mut World, players: &[Point]) {
        let fittings = self.step_observed_machines(w, players, &[]);
        debug_assert!(fittings.is_empty());
    }

    pub(super) fn step_observed_machines(
        &mut self,
        w: &mut World,
        players: &[Point],
        observers: &[wildlife::Observer],
    ) -> Vec<outfitting::Fitting> {
        use rustcraft_voxel::machines::PressureBody;
        let mut fittings = Vec::new();
        // Every body must clear a piston stroke. Only active players
        // weigh down plates, trip wires or bend dripleaves.
        let bodies = players.iter().enumerate().map(|(i, &feet)| {
            observers
                .get(i)
                .map_or((PlayerBody::at(feet, false), true), |o| {
                    (o.body(), o.active)
                })
        });
        let active = bodies
            .clone()
            .filter_map(|(body, active)| active.then_some(body));
        if !self.machines.is_empty() {
            for body in active.clone() {
                self.machines
                    .press(w, body.feet, body.pressure_body(), self.time);
            }
            for e in self
                .entities
                .iter()
                .filter(|e| e.health > 0 && !matches!(e.body, Body::Creature(Creature::Bat)))
            {
                self.machines.press(w, e.at, e.pressure_body(), self.time);
            }
            // A lodged shot has left the active projectile list. Renew
            // only while it still touches the supporting surface.
            for shot in &self.lodged_arrows {
                self.machines
                    .lodged_arrow(w, shot.support, shot.arrow.at, self.time);
            }
        }
        self.prepare_boats(w);
        self.fleet.tick_with_limits(
            w,
            &mut self.machines,
            players,
            self.time,
            |w, p| self.environment.uproot(w, self.time, p, Block::LilyPad),
            |id| crate::item(id).map_or(1, |i| i.limit),
        );
        self.prepare_test(w);
        // Resolve record changes before sampling comparators and propagating dust.
        self.tick_playlists(w);
        self.refresh_sensors(w);
        self.machines.tick_with_bodies(
            w,
            self.time,
            bodies.map(|(body, _)| body),
            wildlife::piston_contacts(&mut self.entities),
        );
        self.step_logic(w);
        self.step_test(w);
        // Use this tick's sampled signal, including a lever toggled by hand.
        self.environment
            .advance_leaves(w, self.time, &mut self.machines);
        for body in active {
            let pos = w.pushed_feet(body);
            self.environment
                .leaf_contact(w, self.time, &self.machines, pos, body.pressure_body());
        }
        for v in self.fleet.views() {
            let body = if v.kind.boat() {
                PressureBody::Boat
            } else {
                PressureBody::Cart
            };
            self.environment
                .leaf_contact(w, self.time, &self.machines, v.at, body);
        }
        self.step_activators(w, players);
        for burst in self.fleet.tick_explosives(w, players, self.time) {
            let blast = self.machines.detonate_cart(w, burst, self.time);
            self.apply_blast(w, blast);
        }
        self.notes
            .retain(|n| self.time.wrapping_sub(n.tick) < Note::WINDOW);
        for event in self.machines.take_effects() {
            match event {
                Effect::RelayShriek { at, owner } => {
                    if self.listeners.iter().any(|p| p.owner == owner) {
                        self.try_warning(w, at, owner);
                    }
                }
                Effect::FinishShriek { at, rank } => self.finish_warning(w, at, rank),
                Effect::Automate { at } => self.automate(w, at),
                Effect::SignSupportMoved { at } => self.release_signs(w, at, true),
                Effect::RecheckCoral(at) => self.environment.recheck_coral(self.time, at),
                Effect::Unmounted { at, block, banner } => {
                    self.release_signs(w, at, true);
                    // The machine has already removed the old node. Editing
                    // here again could erase a later part of the same stroke.
                    self.environment.piston_displaced(w, self.time, at, block);
                    self.torches.remove(&at);
                    let drop = if let Some(design) = banner {
                        Some(Stack::site_banner(design))
                    } else if block.amethyst_facing().is_some() {
                        crate::mining::harvest_state(block, 0, false, true).and_then(|h| h.drop)
                    } else {
                        crate::placement::detached(block)
                    };
                    if let Some(stack) = drop {
                        let mut stack = self.furnishings.unmount(at, stack);
                        if let Some((_, true)) = block.shelf() {
                            stack.count = 2;
                        }
                        self.drop_stack(center(at), stack);
                    }
                }
                Effect::PistonDisplaced {
                    at,
                    site_pot,
                    block,
                    direction,
                } => {
                    if !block.is_fluid() {
                        self.release_signs(w, at, true);
                    }
                    if site_pot {
                        self.prepare_trial_pot(w, at);
                    }
                    self.displaced_harvest(w, at, block, direction);
                }
                Effect::Dispense {
                    at,
                    item: 259,
                    meta,
                    direction,
                } if direction != [0; 3] => {
                    let mut tool = Some(Stack {
                        meta,
                        ..Stack::one(259)
                    });
                    if tool.is_some_and(|s| s.valid()) && self.strike_flint(w, at) {
                        crate::use_tool(&mut tool, self.time);
                    }
                    let source = std::array::from_fn(|i| at[i] - direction[i]);
                    if let Some(tool) = tool
                        && !self
                            .machines
                            .load_dispenser(w, source, tool.id, tool.meta, 1)
                    {
                        self.drop_stack(loose_outlet(w, at, direction), tool);
                    }
                }
                Effect::Dispense {
                    at,
                    item: id @ (325..=327 | 519..=525 | 652),
                    direction,
                    meta,
                } if direction != [0; 3] => {
                    let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                    let bucket = Stack { id, meta, count: 1 };
                    let result = if id == 523 {
                        self.release_sulfur_cube(w, at, bucket)
                    } else if matches!(id, 524 | 525) {
                        self.release_pond(w, at, bucket)
                    } else if !bucket.valid() || !bucket.fish_item() && meta != 0 {
                        None
                    } else if bucket.fish_item() {
                        self.release_fish(w, at, bucket)
                    } else {
                        self.use_bucket(w, at, id)
                    };
                    let output = if let Some(result) = result {
                        let limit = crate::item(result).map_or(1, |d| d.limit);
                        if self.machines.load_dispenser(w, dispenser, result, 0, limit) {
                            continue;
                        }
                        Stack::one(result)
                    } else {
                        bucket
                    };
                    self.drop_stack(container_outlet(w, at, direction), output);
                }
                Effect::Dispense {
                    at,
                    item: item @ (262 | crate::alchemy::TIPPED | crate::alchemy::SPECTRAL),
                    direction,
                    meta,
                } if direction != [0; 3] => {
                    let stack = Stack {
                        id: item,
                        meta,
                        count: 1,
                    };
                    if stack.valid() {
                        let velocity =
                            self.projectile_velocity(direction.map(|n| n as f32), 1.1, 6., [0.; 3]);
                        let id = self.launch_projectile(nozzle(at, direction), velocity, 262, None);
                        if item != 262 {
                            self.alchemy.payloads.insert(id, stack);
                        }
                    }
                }
                Effect::Dispense {
                    at,
                    item: item @ (ICE_BALL | wind::CHARGE),
                    meta: 0,
                    direction,
                } if direction != [0; 3] => {
                    let dir = direction.map(|n| n as f32);
                    let start = nozzle(at, direction);
                    self.throw_item(start, dir, item, None);
                }
                Effect::Dispense {
                    at,
                    item: crate::fireworks::ROCKET,
                    meta,
                    direction,
                } if direction != [0; 3] => {
                    if let Some(s) = Stack::checked(crate::fireworks::ROCKET, meta, 1) {
                        let start = nozzle(at, direction);
                        let velocity =
                            self.projectile_velocity(direction.map(|i| i as f32), 0.5, 1., [0.; 3]);
                        self.fire_rocket(s, start, velocity, None);
                    }
                }
                Effect::Dispense {
                    at,
                    item: 385,
                    meta: 0,
                    direction,
                } if direction != [0; 3] => {
                    self.launch_fire_charge(center(at), direction.map(|v| v as f32));
                }
                Effect::Dispense {
                    at,
                    item: 841,
                    meta: 0,
                    direction,
                } if direction != [0; 3] => {
                    self.cast_bottle(
                        nozzle(at, direction),
                        direction.map(|n| n as f32),
                        Stack::one(841),
                        None,
                        [0.; 3],
                    );
                }
                Effect::Dispense {
                    at,
                    item: item @ (332 | 344),
                    direction,
                    meta,
                } if direction != [0, 0, 0] => {
                    let stack = Stack {
                        meta,
                        ..Stack::one(item)
                    };
                    if stack.valid() {
                        self.throw_stack(
                            nozzle(at, direction),
                            direction.map(|d| d as f32),
                            [0.; 3],
                            stack,
                            None,
                        );
                    }
                }
                Effect::Dispense {
                    at,
                    item: 816,
                    meta: 0,
                    direction,
                } if direction != [0; 3] => {
                    let yaw = (direction[0] as f32).atan2(-direction[2] as f32);
                    if self.place_display(
                        w,
                        at,
                        Creature::ArmorStand,
                        form::DisplayPose::Standing,
                        yaw + std::f32::consts::PI,
                        players.iter().copied(),
                    ) {
                        self.machines.vibrate(w, at, self.time, 14, false);
                    } else {
                        self.drop_stack(loose_outlet(w, at, direction), Stack::one(816));
                    }
                }
                Effect::Dispense {
                    at,
                    item: 383,
                    meta,
                    direction,
                } if direction != [0; 3] => {
                    let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                    if !self.machines.claim_egg_pulse(dispenser, direction, meta) {
                        continue;
                    }
                    let hatched = if meta == u64::from(crate::eggs::DRAGON) {
                        self.hatch_dragon(w, at)
                    } else {
                        crate::eggs::from_meta(meta)
                            .is_some_and(|egg| self.hatch_at(w, egg, at, direction))
                    };
                    if hatched {
                        let spent = self
                            .machines
                            .take_dispenser_if(dispenser, |id, data| id == 383 && data == meta);
                        debug_assert_eq!(spent, Some((383, meta)));
                    }
                }
                Effect::Dispense {
                    at,
                    item: 351,
                    meta: 15,
                    direction,
                } if direction != [0; 3] => {
                    let plant = super::at(w, at);
                    let occupants = super::farming::FarmOccupants {
                        players,
                        entities: &self.entities,
                        user: None,
                    };
                    if !self.environment.feed_water(w, self.time, at, None)
                        && !self.environment.seed_seagrass(w, self.time, at)
                        && !self.environment.feed_near(w, self.time, at, occupants)
                        && !self
                            .environment
                            .grow_tree(w, self.time, at, plant, occupants)
                    {
                        // A failed growth attempt must not destroy the meal.
                        let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                        if !self.machines.load_dispenser(w, dispenser, 351, 15, 64) {
                            self.drop_stack(
                                loose_outlet(w, at, direction),
                                Stack {
                                    meta: 15,
                                    ..Stack::one(351)
                                },
                            );
                        }
                    }
                }
                Effect::Dispense {
                    at,
                    item: id @ (373 | crate::alchemy::LINGERING),
                    meta,
                    direction,
                } if direction != [0, 0, 0] => {
                    let bottle = Stack {
                        meta,
                        ..Stack::one(id)
                    };
                    if id == 373
                        && meta == 0
                        && super::equipment::can_turn_to_mud(super::at(w, at))
                        && self.change(w, at, Block::Mud)
                    {
                        let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                        if !self.machines.load_dispenser(w, dispenser, 374, 0, 64) {
                            self.drop_stack(loose_outlet(w, at, direction), Stack::one(374));
                        }
                    } else if crate::alchemy::throwable(bottle) {
                        let p = nozzle(at, direction);
                        self.cast_bottle(p, direction.map(|n| n as f32), bottle, None, [0.; 3]);
                    } else {
                        self.drop_stack(loose_outlet(w, at, direction), bottle);
                    }
                }
                Effect::Dispense {
                    at,
                    item,
                    meta,
                    direction,
                } => {
                    let stack = Stack {
                        id: item,
                        meta,
                        count: 1,
                    };
                    if self.dispense_vehicle(w, at, direction, stack) {
                        continue;
                    }
                    if direction != [0; 3]
                        && Swallowed::of(stack).is_some()
                        && self.dispense_cube(at, stack)
                    {
                        continue;
                    }
                    if stack == Stack::one(46) && direction != [0; 3] && w.contains_y(at[1]) {
                        self.machines.dispense_tnt(w, at, self.time);
                        continue;
                    }
                    if item == 89 && meta == 0 && direction != [0; 3] && self.charge_anchor(w, at) {
                        continue;
                    }
                    if stack.is_shulker_box() && direction != [0; 3] {
                        let below = [at[0], at[1] - 1, at[2]];
                        let face = if super::at(w, below) == Block::Air {
                            direction
                        } else {
                            [0, 1, 0]
                        };
                        if self.exact_home(stack)
                            && w.contains_y(at[1])
                            && crate::placement::replaceable(super::at(w, at))
                            && let Some(block) = Block::from_launch_id(item)
                            && self.change(w, at, block.shulker_pose(face))
                        {
                            self.unpack_home(at, stack);
                        } else {
                            let device = std::array::from_fn(|i| at[i] - direction[i]);
                            if !self.machines.load_dispenser(w, device, item, meta, 1) {
                                self.drop_stack(loose_outlet(w, at, direction), stack);
                            }
                        }
                        continue;
                    }
                    if stack == Stack::one(374) && direction != [0; 3] {
                        // A dispenser samples the fluid, including flowing or
                        // waterlogged cells. Filling glass never drains water.
                        let id = if self.take_honey(w, at, None).is_some() {
                            620
                        } else if super::at(w, at).water_material().is_water() {
                            373
                        } else {
                            374
                        };
                        let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                        if id == 374
                            || !self.machines.load_dispenser(
                                w,
                                dispenser,
                                id,
                                0,
                                crate::item(id).unwrap().limit,
                            )
                        {
                            self.drop_stack(container_outlet(w, at, direction), Stack::one(id));
                        }
                        continue;
                    }
                    if matches!(stack.id, 359 | 679) && stack.valid() && direction != [0; 3] {
                        let mut tool = Some(stack);
                        if stack.id == 679 {
                            if self.brush_outlet(at) {
                                crate::equipment::spend_tool_points(&mut tool, 16, self.time);
                            }
                        } else if (super::at(w, at).bee_home() && self.shear_home(w, at, None))
                            || self.shear_outlet(w, at)
                        {
                            crate::use_tool(&mut tool, self.time);
                        }
                        let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                        if let Some(remaining) = tool
                            && !self.machines.load_dispenser(
                                w,
                                dispenser,
                                remaining.id,
                                remaining.meta,
                                1,
                            )
                        {
                            self.drop_stack(loose_outlet(w, at, direction), remaining);
                        }
                        continue;
                    }
                    if stack == Stack::one(603) && direction != [0; 3] {
                        let block = super::at(w, at);
                        if self.wax_copper(w, at, block) {
                            continue;
                        }
                    }
                    if stack == Stack::one(4256)
                        && direction != [0; 3]
                        && self.construct_golem(w, at, true)
                    {
                        continue;
                    }
                    if stack == Stack::one(4325)
                        && direction != [0; 3]
                        && self.construct_wither(w, at, true)
                    {
                        continue;
                    }
                    if direction != [0; 3]
                        && self.dispense_equipment(
                            &mut fittings,
                            observers,
                            w,
                            at,
                            direction,
                            stack,
                        )
                    {
                        self.machines.vibrate(w, at, self.time, 6, false);
                        continue;
                    }
                    self.drop_stack(loose_outlet(w, at, direction), stack);
                }
                Effect::Ring { at } => {
                    village::ring(&mut self.bells, &mut self.notes, self.time, at)
                }
                Effect::Note { at, pitch } => self.play_note(w, at, pitch),
                Effect::Blast(blast) => self.apply_blast(w, blast),
            }
        }
        self.drop_machine_contents();
        self.dispenser_flight(w, players, observers);
        fittings
    }

    pub(crate) fn crystal_blast(&mut self, w: &mut World, point: Point) {
        let owners = &mut self.encounter.crystal_owners;
        let player = owners
            .iter()
            .position(|(p, _)| *p == cell(point))
            .map(|i| owners.swap_remove(i).1);
        let blast = self
            .machines
            .detonate_at_from(w, point, 6, self.time, player);
        self.apply_blast_from(w, blast, BlastSource::BlockOrMob);
    }

    /// Resolve a primed TNT burst, including one lit by another blast.
    pub(super) fn apply_blast(&mut self, w: &mut World, blast: rustcraft_voxel::machines::Blast) {
        self.apply_blast_from(w, blast, BlastSource::Tnt);
    }

    pub(super) fn apply_blast_from(
        &mut self,
        w: &mut World,
        mut blast: rustcraft_voxel::machines::Blast,
        source: BlastSource,
    ) {
        // A fuse stores the primer across reloads. An absent primer must
        // not replace a still valid earlier hit or join a raid at detonation.
        let attacker = if blast.player.is_some() {
            // A returned fireball cannot revert to the ghast when its
            // deflector leaves the session.
            blast.player = self.combat_roster.resolve(blast.player);
            blast.player.map(BlastAttack::Player)
        } else {
            match source {
                BlastSource::Wither { direct, shooter } => Some(BlastAttack::Wither {
                    direct_player: match direct {
                        Some(BodyHit::Player(owner)) => Some(owner),
                        _ => None,
                    },
                    shooter,
                }),
                BlastSource::Charged(_) | BlastSource::OtherMob => Some(BlastAttack::Mob),
                _ => None,
            }
        };
        if let Some(hit) = attacker {
            self.blast_attacks.insert(self.blasts.len(), hit);
        }
        self.fleet.ignite_from_blast(w, &blast, self.time);
        let mut trophy = None;
        let seed = w.seed();
        let may_generate = blast.body_rays_may_generate(w);
        let mut impact = blast.impact_sampler(w);
        for entity in &mut self.entities {
            // A pending shot represents a contact already decided during this
            // tick. The resulting blast cannot cancel the defender's turn.
            if self
                .arrow_flights
                .get(&entity.id)
                .is_some_and(|flight| flight.pending.is_some())
                || matches!(entity.body, Body::Drop(s) if s.id == 689)
                || combat::storm_protected(&self.creature_recovery, entity, self.time)
            {
                continue;
            }
            if let BlastSource::Wither { direct: hit, .. } = source
                && (hit == Some(BodyHit::Creature(entity.id))
                    || matches!(entity.body, Body::Creature(Creature::Wither)))
            {
                continue;
            }
            // A drop destroyed by an earlier explosion in this tick still
            // occupies its slot until cleanup. Its only possible remaining
            // effect here is generating terrain along an exposure ray.
            if entity.health == 0
                && matches!(entity.body, Body::Drop(_))
                && !may_generate
                && entity.at.iter().all(|n| n.is_finite())
                && !self.horses.contains_key(&entity.id)
            {
                continue;
            }
            let (damage, _) = impact(entity.at);
            if damage > 0 && matches!(entity.body, Body::Creature(Creature::ArmorStand)) {
                // A blast shatters the frame. The ordinary death pass drops
                // each equipped stack once, including after a checkpoint.
                entity.health = 0;
                continue;
            }
            if damage > 0
                && self.families.launch_cube(
                    entity,
                    std::array::from_fn(|i| entity.at[i] - blast.origin()[i]),
                    f32::from(damage),
                    0.5,
                )
            {
                self.families.prime_cube(
                    entity.id,
                    15 + (crate::environment::mix(entity.id ^ self.time) % 30) as u8,
                );
                continue;
            }
            let damage = self
                .horses
                .get_mut(&entity.id)
                .map_or(damage, |h| h.physical_damage(damage));
            if damage == 0 {
                continue;
            }
            let before = entity.health;
            let (damage, landed) = self
                .alchemy
                .physical_hit(entity, damage, &mut self.recovery);
            rescue::hands!(self).injure(entity, damage, &mut self.alchemy);
            if before > 0
                && landed
                && matches!(entity.body, Body::Creature(_) | Body::Young(_))
                && let Some(hit) = attacker
            {
                if let BlastAttack::Player(owner) = hit {
                    // Settlement, including a totem save or later death,
                    // belongs to the ordinary creature death pass.
                    self.recent_hits
                        .credit(entity.id, self.time, owner, true, false);
                    if entity.health == 0 {
                        self.raids.killed(entity, owner);
                        self.families.assist(&self.brains, entity, owner, self.time);
                    }
                } else {
                    self.recent_hits.mob_hit(entity.id);
                }
                hit.record(&mut self.flowers.rose_mobs, entity.id, self.time);
            }
            // Select one newly killed victim per charged creeper. Rank by ID
            // and blast seed so entity iteration order cannot bias the drop.
            if let BlastSource::Charged(source) = source
                && before > 0
                && entity.health == 0
                && let Body::Creature(kind) | Body::Young(kind) = entity.body
                && let Some(head) = kind.head_item()
                && entity.zombie_villager().is_none()
            {
                let rank =
                    crate::environment::mix(seed ^ self.time ^ source.rotate_left(29) ^ entity.id);
                if trophy.is_none_or(|(best, _, _)| rank < best) {
                    trophy = Some((rank, entity.at, head));
                }
            }
        }
        self.blast_carts(impact);
        if let Some((_, at, head)) = trophy {
            self.drop_stack(at, Stack::one(head));
        }
        // A removed generated chest can have contents before its first
        // open. The world already contains the removal edit at this point.
        for (&p, &source) in &blast.site_chests {
            self.prepare_chest(w.seed(), w.generator(), p, Some(source));
        }
        for &p in &blast.site_pots {
            self.prepare_trial_pot(w, p);
        }
        let mut debris = debris::Debris::new(w.seed(), self.time, &blast, &source);
        for (&p, &block) in &blast.broken {
            self.torches.remove(&p);
            self.conduit_targets.remove(&p);
            self.environment.remove_pale_state(p, block);
            if block.heart().is_some() {
                self.sever_heart(p);
            }
            if block.infested_host().is_some() {
                self.release_silverfish(p);
            }
            self.split_chest(w, p, block);
            if block.is_banner() {
                let initial = if let Some(&design) = blast.site_banners.get(&p) {
                    Stack::site_banner(design)
                } else {
                    Stack::one(block.launch_id())
                };
                let stack = self.furnishings.unmount(p, initial);
                self.drop_stack(center(p), stack);
            } else if let Some(pot) = self.pot_item(p, block) {
                self.drop_pot(p, pot, block.pot_cracked());
            } else if block.is_head() || block.is_shulker_box() {
                if !block.is_shulker_box() || !self.shulker_filled(p) {
                    self.drop_stack(center(p), Stack::one(block.launch_id()));
                }
            } else {
                debris.collect(self, w.seed(), p, block);
            }
            if block.is_campfire() {
                self.release_campfire(p);
            }
            if block.bee_home() {
                self.release_lost_home(w, p, blast.wild_nests.contains(&p));
            }
            if matches!(block.launch_id(), 4318 | 4319) {
                self.relics.forget(p);
            }
            if matches!(block.launch_id(), 52 | 4318) {
                self.cages.remove(&p);
            }
            if super::storage::has_station_data(block) {
                self.reconcile_cell(w, p);
            }
            // Blasts bypass Environment::set and non-solid growth never
            // triggers support loss. Discard the destroyed coral's deadline.
            if block.coral().is_some() {
                self.environment.cancel_coral_visit(p);
            }
            if blast.loaded_only {
                self.environment.wake_loaded(w, self.time, p);
            } else {
                self.environment.wake_in(w.generator(), self.time, p);
            }
        }
        debris.spill(self);
        self.drop_machine_contents();
        if self.recent_blasts.len() == 32 {
            self.recent_blasts.pop_front();
        }
        self.machines.vibrate(w, blast.at, self.time, 15, false);
        self.recent_blasts.push_back((self.time, blast.at));
        // An emerging mob was absent when this burst hit the other bodies.
        for &(at, rank) in &blast.interrupted_shrieks {
            self.finish_warning(w, at, rank);
        }
        self.blasts.push(blast);
    }

    fn dispenser_flight(
        &mut self,
        w: &mut World,
        players: &[Point],
        observers: &[wildlife::Observer],
    ) {
        self.impacts.clear();
        self.alchemy.bottle_hits.clear();
        self.alchemy.clear_ice_hits();
        self.drawn_arrows
            .retain(|id, _| self.throwers.contains_key(id));
        self.creature_recovery
            .retain(|_, (last, damage)| combat::recovering(self.time, *last, *damage));
        self.arrow_starts
            .retain(|id, _| self.throwers.contains_key(id));
        self.throwers
            .retain(|id, _| self.entities.iter().any(|e| &e.id == id && e.health > 0));
        let mut impacts = Vec::new();
        let mut shattered = Vec::new();
        let mut cart_hits = Vec::new();
        let bodies = self.projectile_targets();
        self.step_rockets(w, players, observers, &bodies);
        let targets = self.arrow_targets();
        let mut returns = Vec::new();
        for projectile in &mut self.entities {
            let (mut velocity, item, dragon) = match projectile.body {
                Body::Thrown {
                    item: crate::fireworks::ROCKET,
                    ..
                } => continue,
                Body::Thrown { velocity, item } => (velocity, item, false),
                Body::Shot {
                    kind: ShotKind::DragonFireball,
                    velocity,
                } => (velocity, 373, true),
                _ => continue,
            };
            if projectile.health == 0
                || !players
                    .iter()
                    .any(|&p| dist(p, projectile.at) < 128. * 128.)
            {
                continue;
            }
            let cast = self.tridents.get(&projectile.id);
            // Ordinary throws age outside the active area. A returning
            // observer must not give an expired shot another contact.
            // Thrown tridents have their own paused lifetime and recovery.
            if projectile.age >= 120
                && !dragon
                && cast.is_none()
                && matches!(item, 262 | 332 | 344 | 368 | 373 | 841)
            {
                let id = projectile.id;
                projectile.health = 0;
                self.throwers.remove(&id);
                self.drawn_arrows.remove(&id);
                self.arrow_starts.remove(&id);
                self.arrow_flights.remove(&id);
                self.alchemy.payloads.remove(&id);
                self.alchemy.bottles.remove(&id);
                self.apiary.shooters.remove(&id);
                continue;
            }
            if let Some(spent) = cast.filter(|c| c.spent) {
                if let Some(shot) = spent.fall(w, projectile) {
                    self.lodged_arrows.push(shot);
                }
                continue;
            }
            let start = projectile.at;
            if projectile.age == 0 {
                self.machines.vibrate_from(
                    w,
                    cell(start),
                    self.time,
                    3,
                    self.throwers.get(&projectile.id).copied(),
                );
            }
            let payload = self.alchemy.payloads.get(&projectile.id);
            let bottle = payload.filter(|_| item == 373);
            let ice = item == 332 && payload.is_some_and(|s| s.id == ICE_BALL);
            let flight = self
                .arrow_flights
                .get(&projectile.id)
                .copied()
                .unwrap_or_default();
            let ball = ice || flight.thrown_ball && matches!(item, 332 | 344 | 368);
            // Typed throws accelerate, apply drag, then travel.
            // The dragon's fireball and legacy in-flight records use
            // their own trajectories.
            if dragon {
                if bottle != Some(&Stack::one(crate::alchemy::BREATH)) {
                    projectile.health = 0;
                    continue;
                }
                velocity = ShotKind::DragonFireball
                    .step(velocity, at(w, cell(start)).is_water())
                    .0;
            } else if ball
                || item == 841
                || bottle.is_some_and(|source| source.id != crate::alchemy::BREATH)
            {
                let drag = if at(w, cell(start)).is_water() {
                    0.8
                } else {
                    0.99
                };
                velocity[1] -= match item {
                    841 => 0.07,
                    _ if ball => 0.03,
                    _ => 0.05,
                };
                velocity = velocity.map(|n| n * drag);
            }
            let mut dest = std::array::from_fn(|i| start[i] + velocity[i]);
            let mut boss_hit = false;
            let mut wall = None;
            let arrow_damage = if cast.is_some() {
                8
            } else {
                flight.bow.damage(
                    velocity,
                    self.drawn_arrows
                        .get(&projectile.id)
                        .is_some_and(|arrow| arrow.0),
                    self.time ^ projectile.id,
                )
            };
            let mut arrow_target = None;
            let mut cart = None;
            let mut fire_surface = None;
            let burning = matches!(item, 51 | 377);
            if item == 262 {
                let shooter = self.throwers.get(&projectile.id).copied();
                if flight.pending.is_some() {
                    continue;
                }
                wall = arrows::contact(w, start, velocity);
                let mut sweep = Sweep::new(start, velocity, projectile.age, wall.as_ref());
                for target in &targets {
                    target.arrow(&mut sweep, shooter, &flight, cast.is_some());
                }
                let aboard = shooter
                    .and_then(|owner| targets.iter().find_map(|target| target.riders_with(owner)));
                for p in observers {
                    // Position-only simulations have no stable PvP owner.
                    if !p.vulnerable
                        || (p.position_only
                            && projectile.age == 0
                            && combat::contact(start, [0.; 3], p.feet, 0.3, p.height).is_some())
                        || flight.deflected == Some(p.owner)
                        || (shooter != Some(p.owner)
                            && aboard.is_some_and(|r| r.contains(&Some(p.owner))))
                        || shooter.is_some_and(|owner| {
                            p.position_only
                                || if p.owner == owner {
                                    flight.bounced.is_none()
                                } else {
                                    !self.rules.pvp
                                }
                        })
                    {
                        continue;
                    }
                    sweep.test(BodyHit::Player(p.owner), p.feet, 0.3, p.height);
                }
                cart = sweep.cart(&self.fleet);
                if cart.is_some() || sweep.hit.is_some() {
                    dest = sweep.point();
                    wall = None;
                    arrow_target = sweep.hit;
                } else if let Some(hit) = &wall {
                    dest = hit.at;
                }
                // The dragon has a multipart collision model. Clip its
                // existing samples at the first ordinary intersection.
                if self.encounter.dragon.is_some() || !self.encounter.summons.is_empty() {
                    let shooter = self.combat_roster.resolve(shooter);
                    let distance = velocity.iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
                    let steps = (distance * 4.).ceil().clamp(1., 24.) as usize;
                    for n in 1..=steps {
                        let t = n as f32 / steps as f32;
                        if t >= sweep.fraction()
                            && (wall.is_some() || arrow_target.is_some() || cart.is_some())
                        {
                            break;
                        }
                        let point = std::array::from_fn(|i| start[i] + velocity[i] * t);
                        if let Some(contact) = self.encounter.strike_dragon(
                            w.seed(),
                            point,
                            u16::from(arrow_damage),
                            true,
                            shooter,
                        ) {
                            self.achievements.dragon_projectile(
                                contact,
                                shooter,
                                cast.is_some(),
                                self.rules.difficulty,
                                observers,
                            );
                            dest = point;
                            boss_hit = true;
                            cart = None;
                            arrow_target = None;
                            wall = None;
                            break;
                        }
                    }
                }
                if let Some(BodyHit::Creature(id)) = arrow_target
                    && let Some(target) = targets.iter().find(|t| {
                        t.id == id
                            && matches!(
                                t.shape,
                                ProjectileShape::Breeze
                                    | ProjectileShape::Shell(None)
                                    | ProjectileShape::Fireball
                            )
                    })
                {
                    // The shaft rebounds even when its archer is gone. Only a
                    // live archer in this dimension can redirect the fireball.
                    if matches!(target.shape, ProjectileShape::Fireball)
                        && let Some(owner) = shooter
                        && let Some(archer) = observers
                            .iter()
                            .find(|p| p.active && !p.position_only && p.owner == owner)
                        && self
                            .arrow_flights
                            .get_mut(&id)
                            .is_some_and(|f| f.return_fireball(w, start, target.feet, owner))
                    {
                        returns.push((id, archer.gaze));
                    }
                    // Restart just outside the reflector on the return path.
                    let t = (sweep.fraction() - 0.001).max(0.);
                    dest = std::array::from_fn(|i| start[i] + velocity[i] * t);
                    let record = self.arrow_flights.entry(projectile.id).or_default();
                    velocity = if matches!(target.shape, ProjectileShape::Breeze) {
                        record.reflect(id, velocity)
                    } else {
                        record.shell = Some(id);
                        velocity.map(|d| -0.1 * d)
                    };
                    arrow_target = None;
                }
                cart_ignition::heat_arrow(w, self.environment.weather, projectile, dest);
            } else if burning {
                // Legacy in-flight ghast and blaze shots.
                fire_surface = arrows::contact(w, start, velocity);
                let mut sweep = Sweep::new(start, velocity, 0, fire_surface.as_ref());
                cart = sweep.cart(&self.fleet);
                if cart.is_some() {
                    dest = sweep.point();
                }
            }
            if let Some(view) = cart {
                projectile.health = 0;
                if let Some(cast) = self.tridents.get_mut(&projectile.id) {
                    projectile.at = dest;
                    cast.rebound(projectile);
                }
                let id = projectile.id;
                let owner = self.throwers.remove(&id);
                self.arrow_starts.remove(&id);
                self.arrow_flights.remove(&id);
                self.drawn_arrows.remove(&id);
                self.alchemy.payloads.remove(&id);
                if item == 262 {
                    let hit = cart_ignition::Hit::arrow(
                        view,
                        velocity,
                        projectile.form.fire_ticks() != 0,
                        arrow_damage,
                    );
                    cart_hits.push((start, dest, hit));
                } else if view.kind == VehicleKind::TntCart {
                    cart_hits.push((start, dest, cart_ignition::Hit::Ignite(view.id, None)));
                }
                self.machines
                    .vibrate_from(w, cell(dest), self.time, 2, owner);
                self.impacts.push(Impact {
                    projectile: id,
                    item,
                    at: dest,
                    owner,
                });
                continue;
            }
            let candidates = bodies
                .iter()
                .copied()
                .filter(|b| b.reflector.is_none() || b.reflector != flight.bounced);
            let ball_hit = if ball {
                splash::ice::Shot {
                    owner: self.throwers.get(&projectile.id).copied(),
                    age: projectile.age,
                    start,
                    velocity,
                }
                .strike(w, candidates.clone(), players, observers, self.rules.pvp)
            } else {
                None
            };
            if let Some(hit) = ball_hit {
                dest = hit.at;
            }
            // Untyped throws normally test only their endpoint. Sweep
            // both legs of a return so neither can cross a nearer wall.
            let sweep_throw = !ball
                && matches!(item, 332 | 344 | 368 | 841)
                && (item == 841
                    || flight.bounced.is_some()
                    || candidates
                        .clone()
                        .any(|b| b.reflector.is_some() && b.contact(start, velocity).is_some()));
            let contact = if bottle.is_some() || sweep_throw {
                let shooter = self.throwers.get(&projectile.id).copied();
                // Keep the release window for the thrower, not for a
                // second player standing directly in the path. Position-
                // only simulations can only identify the release body.
                let people = players.iter().copied().enumerate().filter_map(|(i, feet)| {
                    let observer = observers.get(i);
                    if observer.is_some_and(|o| !o.active || dragon && !o.vulnerable) {
                        return None;
                    }
                    let body = splash::flight::Bounds::player(feet, observer, None);
                    if let Some(owner) = shooter
                        && flight.bounced.is_none()
                        && projectile.age < 3
                    {
                        let same = match observer.map(|o| o.owner) {
                            Some(id) if id != 0 => id == owner,
                            _ => body.contact(start, [0.; 3]).is_some(),
                        };
                        if same {
                            return None;
                        }
                    }
                    Some(body)
                });
                let lingering =
                    bottle.is_some_and(|s| s.id == crate::alchemy::LINGERING && s.meta != 0);
                splash::flight::contact(w, start, velocity, candidates, people, shooter, lingering)
            } else {
                None
            };
            if let Some(hit) = contact {
                dest = hit.at;
                if sweep_throw {
                    // A nearer body still gets the normal thrown impact.
                    arrow_target = hit.creature.map(BodyHit::Creature);
                }
            }
            if projectile.age < 120
                && let Some(id) = contact
                    .and_then(|h| h.reflector)
                    .or_else(|| ball_hit.and_then(|h| h.reflector))
            {
                velocity = self
                    .arrow_flights
                    .entry(projectile.id)
                    .or_default()
                    .reflect(id, velocity);
                if sweep_throw && item != 841 {
                    velocity[1] -= 0.025;
                }
                projectile.at = dest;
                projectile.body = if dragon {
                    Body::Shot {
                        kind: ShotKind::DragonFireball,
                        velocity,
                    }
                } else {
                    Body::Thrown { velocity, item }
                };
                continue;
            }
            // Untyped shots can cross a leaf or a target between endpoints.
            // Keep the first solid face for fire shots. A fast shot can
            // otherwise pass a wall one tick before reaching the cart.
            let shatters_pot = matches!(item, 51 | 262 | 332 | 344 | 377 | 841)
                || bottle.is_some_and(|s| s.id == crate::alchemy::BREATH);
            let surface = if burning {
                fire_surface
            } else if item != 262 && !ball && bottle.is_none() && contact.is_none() {
                arrows::contact(w, start, velocity).filter(|h| {
                    w.loaded_block(h.support).is_some_and(|b| {
                        b.tilt().is_some()
                            || b.chorus_age().is_some()
                            || matches!(b.launch_id(), 4287 | 4288)
                            || (shatters_pot && b.launch_id() == 4328)
                    })
                })
            } else {
                None
            };
            if let Some(hit) = &surface {
                dest = hit.at;
            }
            // The sweep has removed walls hidden by a closer target and
            // heat_arrow has sampled the shaft only as far as the impact.
            if (burning || projectile.form.fire_ticks() > 0)
                && let Some(hit) = wall.as_ref().or(surface.as_ref())
                && leads::crossed_knot(&self.leads, w, start, dest).is_none()
            {
                let may_interact = !burning
                    || self.rules.mob_griefing
                    || self.throwers.contains_key(&projectile.id);
                self.environment.burning_impact(
                    w,
                    self.time,
                    hit.support,
                    &mut self.machines,
                    may_interact,
                );
            }
            let player_hit = bottle.is_none()
                && matches!(item, 51 | 377 | 373)
                && projectile.age > 2
                && players
                    .iter()
                    .any(|p| dist(dest, [p[0], p[1] + 0.9, p[2]]) < 1.1);
            let blocked = wall.is_some()
                || surface.is_some()
                || contact.is_some() && arrow_target.is_none()
                || ball_hit.is_some_and(|hit| hit.creature().is_none())
                || !ball && item != 262 && bottle.is_none() && {
                    let b = at(w, cell(dest));
                    player_hit
                        || b.is_solid()
                            && !(burning && (b.candle().is_some() || b.cake_candle().is_some()))
                };
            if let Some((p, face)) = wall
                .as_ref()
                .or(surface.as_ref())
                .map(|h| (h.support, h.at))
                .or_else(|| contact.and_then(|hit| hit.support))
                .or_else(|| ball_hit.and_then(|h| h.support))
                && !self.environment.hit_chorus(w, self.time, p)
            {
                village::projectile(
                    &mut self.bells,
                    &mut self.notes,
                    self.time,
                    w,
                    p,
                    dest,
                    velocity,
                );
                if w.loaded_block(p).is_some_and(|b| b.launch_id() == 4287) {
                    TargetHit {
                        block: p,
                        at: face,
                        arrow: item == 262,
                        owner: self.throwers.get(&projectile.id).copied(),
                        origin: self.arrow_starts.get(&projectile.id).copied(),
                    }
                    .apply(
                        w,
                        self.time,
                        &mut self.machines,
                        observers,
                        &mut self.achievements,
                    );
                } else if shatters_pot && at(w, p).launch_id() == 4328 {
                    shattered.push(p);
                    // Keep the stopped weapon through the impact. The normal
                    // support check releases it once the pot has shattered.
                    if cast.is_none() {
                        wall = None;
                    }
                } else {
                    self.environment
                        .leaf_impact(w, self.time, p, &mut self.machines);
                }
            }
            let lodged = wall.map(|hit| {
                let physical = self
                    .drawn_arrows
                    .get(&projectile.id)
                    .is_none_or(|arrow| arrow.1);
                hit.lodge(projectile, physical)
            });
            if blocked || boss_hit || projectile.age >= 120 {
                projectile.health = 0;
            } else {
                projectile.at = dest;
                if item == 262 {
                    if let Some(BodyHit::Player(owner)) = arrow_target {
                        let flight = self.arrow_flights.entry(projectile.id).or_default();
                        flight.pending = Some((self.time, owner));
                        flight.ready = true;
                    } else {
                        if !self.throwers.contains_key(&projectile.id)
                            && observers.iter().all(|p| p.position_only)
                        {
                            self.arrow_flights
                                .entry(projectile.id)
                                .or_default()
                                .anonymous = Some((self.time, velocity));
                        }
                        velocity = if cast.is_some() {
                            // Body hits integrate gravity after reversing the shaft.
                            if arrow_target.is_some() {
                                velocity
                            } else {
                                ShotKind::Trident.step(velocity, false).1
                            }
                        } else {
                            arrows::flight::advance(w, dest, velocity)
                        };
                    }
                } else if !ball && bottle.is_none() && !matches!(item, 51 | 377 | 841) {
                    velocity[1] -= 0.025;
                }
                projectile.body = if dragon {
                    Body::Shot {
                        kind: ShotKind::DragonFireball,
                        velocity,
                    }
                } else {
                    Body::Thrown { velocity, item }
                };
            }
            impacts.push((
                projectile.id,
                item,
                projectile.form,
                projectile.age,
                start,
                dest,
                blocked,
                boss_hit,
                arrow_damage,
                arrow_target,
                lodged,
                ice,
                ball,
                ball_hit,
            ));
        }
        // Resolve against the shared collision snapshot before spells advance.
        for (id, aim) in returns {
            if let Some(shot) = self.entities.iter_mut().find(|e| e.id == id)
                && let Body::Shot { velocity, .. } = &mut shot.body
            {
                *velocity = aim;
            }
        }
        for (start, dest, hit) in cart_hits {
            if let Some(post) = leads::crossed_knot(&self.leads, w, start, dest) {
                self.cut_knot(post);
            } else {
                hit.apply(self, w);
            }
        }
        for p in shattered {
            let pot = at(w, p);
            if let Some(shell) = self.pot_at(w, p, pot)
                && self.change(
                    w,
                    p,
                    if pot.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Air
                    },
                )
            {
                self.drop_pot(p, shell, true);
            }
        }
        for (
            id,
            item,
            payload,
            age,
            start,
            dest,
            blocked,
            boss_hit,
            arrow_damage,
            arrow_target,
            lodged,
            ice,
            ball,
            ball_hit,
        ) in impacts
        {
            // All balls stop at the first contact. Only a typed ice ball
            // delivers velocity-scaled damage and knockback.
            let ice_hit = ball_hit.filter(|_| ice);
            let mut alarm = None;
            let mut killed = None;
            let mut broken_stand = None;
            let mut resin = None;
            // Keep physical ownership for return, pickup and PvP rules.
            // Only a connected thrower can supersede the last combatant.
            let attacker = self.combat_roster.resolve(self.throwers.get(&id).copied());
            let cut = leads::crossed_knot(&self.leads, w, start, dest);
            if let Some(p) = cut {
                self.cut_knot(p);
            }
            let hit = boss_hit
                || cut.is_some()
                || !blocked
                    && (!ball || ball_hit.is_some())
                    && !(item == 373 && self.alchemy.payloads.contains_key(&id))
                    && self.entities.iter_mut().any(|e| {
                        if item == 262
                            && e.health > 0
                            && matches!(e.body, Body::ShulkerBullet { .. })
                            && arrow_target == Some(BodyHit::Creature(e.id))
                        {
                            e.health = 0;
                            return true;
                        }
                        let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                            return false;
                        };
                        if e.health == 0 {
                            return false;
                        }
                        if let Some(contact) = ball_hit {
                            if contact.creature() != Some(e.id) {
                                return false;
                            }
                        } else if item == 262 || arrow_target.is_some() {
                            if arrow_target != Some(BodyHit::Creature(e.id)) {
                                return false;
                            }
                        } else if self
                            .arrow_flights
                            .get(&id)
                            .is_some_and(|f| f.bounced == Some(e.id))
                            || !thrown_contact(e, kind, &self.horses, dest, self.throwers.get(&id))
                        {
                            return false;
                        }
                        if kind == Creature::ArmorStand {
                            // Arrows (including tridents) and fireballs split
                            // the frame on first contact. Other throws stop.
                            if matches!(item, 262 | 51 | 377) {
                                e.health = 0;
                                if !self.arrow_flights.get(&id).is_some_and(|f| f.creative_shot) {
                                    broken_stand = Some(e.at);
                                }
                            }
                            return true;
                        }
                        if kind == Creature::Allay
                            && self
                                .throwers
                                .get(&id)
                                .is_some_and(|&owner| self.families.liked_by(e.id, owner))
                        {
                            return true;
                        }
                        if e.linked_creaking() {
                            if self.throwers.contains_key(&id) {
                                resin = self.brains.get(&e.id).and_then(wildlife::Brain::heart);
                            }
                            return true;
                        }
                        if e.charging()
                            || self.recovery.emerging_warden(e)
                            || item == 262 && (e.closed_shell() || e.wither_armor())
                        {
                            return true;
                        }
                        if kind == Creature::Enderman
                            && matches!(item, 262 | 332 | 344)
                            && !self.passengers.contains_key(&e.id)
                        {
                            wildlife::Brain::dodge(&mut self.brains, e, self.time);
                            return true;
                        }
                        if self.families.launch_cube(
                            e,
                            std::array::from_fn(|i| dest[i] - start[i]),
                            f32::from(arrow_damage.max(1)),
                            dest[1] - e.at[1],
                        ) {
                            if matches!(item, 51 | 377) {
                                self.families.prime_cube(e.id, 120);
                            }
                            // A carrying cube accepts a trident's launch. It
                            // skips ordinary arrow damage and kill credit.
                            if self.tridents.contains_key(&id)
                                && let Some(owner) = attacker
                            {
                                self.achievements.award(owner, Goal::ThrowTrident);
                            }
                            return true;
                        }
                        let damage = match item {
                            332 if let Some(contact) = ice_hit => contact.damage,
                            // Old snowballs already in flight stay harmless.
                            332 if ball && kind == Creature::Blaze => 3,
                            332 => {
                                self.alchemy.infested_contact(e);
                                0
                            }
                            262 => arrow_damage,
                            51 if matches!(e.body, Body::Creature(Creature::Ghast))
                                && self.throwers.contains_key(&id) =>
                            {
                                100
                            }
                            _ => 0,
                        };
                        let accepted = self.alchemy.accepted_impact(
                            &mut self.creature_recovery,
                            e,
                            self.time,
                            damage,
                        );
                        // Recovery can reject a shaft outright. Armor and extra
                        // hearts can absorb an accepted shaft without a wound.
                        // Its coating and the shooter's credit still apply.
                        let accepted_shaft = item == 262 && accepted.is_some();
                        let (damage, fresh) = accepted.unwrap_or_default();
                        let damage = self
                            .horses
                            .get_mut(&e.id)
                            .map_or(damage, |h| h.physical_damage(damage));
                        let (damage, landed) =
                            self.alchemy.physical_hit(e, damage, &mut self.recovery);
                        if self.throwers.contains_key(&id)
                            && wildlife::Brain::axolotl_impact(
                                &mut self.brains,
                                w,
                                e,
                                self.time,
                                damage,
                            )
                        {
                            self.alchemy.grant_regeneration(e.id, 200);
                        }
                        let before_push = e.at;
                        let punch = self.arrow_flights.get(&id).map_or(0., |f| f.bow.punch());
                        if landed && let Some(contact) = ice_hit {
                            let scale = self
                                .horses
                                .get(&e.id)
                                .map_or(1., |h| h.tack.knockback_scale());
                            let to = std::array::from_fn(|i| e.at[i] + scale * contact.push[i]);
                            e.actor.knockback(w, to, damage >= e.actor.health);
                        } else if item == 262 && landed && (fresh || punch > 0.) {
                            let (dx, dz) = (dest[0] - start[0], dest[2] - start[2]);
                            let resistance = self
                                .horses
                                .get(&e.id)
                                .map_or(1., |h| h.tack.knockback_scale());
                            let scale = arrows::push(kind, fresh, punch, resistance)
                                / dx.hypot(dz).max(0.001);
                            wildlife::Brain::hit_motion(
                                &mut self.brains,
                                w,
                                e,
                                self.time,
                                [dx * scale, dz * scale],
                                damage >= e.health,
                            );
                        }
                        if item == 262
                            && landed
                            && payload.fire_ticks() > 0
                            && !kind.fireproof()
                            && !self.tridents.contains_key(&id)
                        {
                            let end = self.burning.entry(e.id).or_default();
                            *end = (*end).max(self.time + 100);
                        }
                        rescue::hands!(self).injure(e, damage, &mut self.alchemy);
                        // The coating can deal a second, magical hit. A death
                        // from that hit still earns ordinary kill credit.
                        let projectile_kill = landed && e.health == 0;
                        let damage = if accepted_shaft && self.alchemy.payloads.contains_key(&id) {
                            // The ordinary alarm runs after this impact. Let
                            // the animal curl up before a second magical hit.
                            if e.armadillo() && e.health > 0 && attacker.is_some() {
                                self.alchemy.shells.entry(e.id).or_default().brace(
                                    e,
                                    Some(w),
                                    &self.passengers,
                                    &self.leads,
                                    &self.burning,
                                );
                            }
                            let cap = splash::vitality_cap(
                                e,
                                kind,
                                &self.environment.owner,
                                &self.horses,
                            );
                            let magic = self.alchemy.tip_creature(id, e, self.horde.cap(e, cap));
                            let extra = self.alchemy.creature_hit(
                                &mut self.creature_recovery,
                                e,
                                self.time,
                                magic,
                            );
                            // Only the coating's excess escapes hurt recovery.
                            let extra = self.alchemy.magical_hit(e, extra).unwrap_or(0);
                            rescue::hands!(self).injure(e, extra, &mut self.alchemy);
                            damage.saturating_add(extra)
                        } else {
                            damage
                        };
                        self.captain_impacts.record(e, before_push);
                        if (landed || accepted_shaft)
                            && let Some(owner) = attacker
                        {
                            if accepted_shaft {
                                self.achievements
                                    .shaft_hit(owner, self.tridents.contains_key(&id));
                            }
                            self.horde.struck(
                                e,
                                self.brains.get(&e.id),
                                owner,
                                self.arrow_starts.get(&id).copied().unwrap_or(start),
                                self.rules,
                            );
                            self.flowers.rose_mobs.remove(&e.id);
                            self.recent_hits
                                .credit(e.id, self.time, owner, true, e.health == 0);
                            if e.glow_squid() {
                                e.squirt();
                            }
                            alarm = Some((
                                e.id,
                                owner,
                                e.villager().is_some().then_some(before_push),
                                self.arrow_starts.get(&id).copied().unwrap_or(start),
                            ));
                        }
                        if projectile_kill
                            && kind == Creature::Skeleton
                            && let Some(owner) = self.recent_hits.credited_player(e.id, self.time)
                        {
                            self.achievements.skeleton_shot(
                                owner,
                                observers,
                                before_push,
                                self.arrow_starts.get(&id),
                            );
                        }
                        if damage > 0
                            && e.health == 0
                            && let Some(owner) = attacker
                        {
                            killed = Some((e.clone(), owner, kind, projectile_kill));
                            if projectile_kill
                                && kind == Creature::Pillager
                                && item == 262
                                && self.arrow_flights.get(&id).is_some_and(|f| f.crossbow)
                            {
                                self.achievements.award(owner, Goal::PillagerShot);
                            }
                            if kind == Creature::Frostbite && ice {
                                self.achievements.award(owner, Goal::IceReturn);
                            }
                        }
                        true
                    });
            if let Some(at) = broken_stand {
                self.drop_stack(at, Stack::one(816));
            }
            if let Some((victim, owner, kind, direct)) = killed {
                self.ranged_loss(w, &victim, owner, observers, direct);
                if kind == Creature::Ghast && item == 51 {
                    self.ranged_kills.entry(owner).or_default().2 = true;
                }
            }
            if hit && (!self.horses.is_empty() || !self.jockeys.is_empty()) {
                self.sync_jockeys();
            }
            if let Some(root) = resin {
                self.environment
                    .linked_creaking_hit(w, self.time, self.world_time(), root);
            }
            // If another shot killed the first target in this same step,
            // the projectile still shatters at the recorded intersection.
            let hit =
                hit || ball_hit.is_some() || matches!(arrow_target, Some(BodyHit::Creature(_)));
            if cut.is_none()
                && let Some(contact) = ice_hit
            {
                self.alchemy.ice_impact(contact);
            }
            if let Some((id, owner, resident, origin)) = alarm {
                if let Some(at) = resident {
                    self.resident_harmed(w, id, owner, at);
                }
                self.alarm_at(Some(w), id, owner, origin);
            }
            if hit && (item == 262 || ice) {
                self.alchemy.payloads.remove(&id);
            }
            if hit || blocked {
                if item == 373 && age > 1 && self.alchemy.payloads.contains_key(&id) {
                    self.alchemy.bottle_hits.insert(id, (age, None));
                }
                let returned = self
                    .arrow_flights
                    .remove(&id)
                    .is_some_and(|f| f.bounced.is_some());
                let owner = self.throwers.remove(&id);
                self.machines
                    .vibrate_from(w, cell(dest), self.time, 2, owner);
                self.impacts.push(Impact {
                    projectile: id,
                    item: if ice { ICE_BALL } else { item },
                    at: if returned
                        || ball
                        || matches!(item, 262 | 841)
                        || self.alchemy.payloads.contains_key(&id)
                    {
                        dest
                    } else {
                        start
                    },
                    owner,
                });
                if item == 841 {
                    // A shattered bottle releases a single collectible orb.
                    // Make the two small rolls independent of traversal order.
                    let roll = crate::environment::mix(w.seed() ^ id.rotate_left(19) ^ self.time);
                    let xp = 3 + roll % 5 + (roll >> 32) % 5;
                    self.encounter.drop_experience(xp as u32, dest, self.time);
                }
                if item == 368
                    && let Some(owner) = owner
                    && let Some(feet) = pearl_arrival(w, start, dest, ball || returned)
                {
                    self.arrivals.insert(owner, feet);
                }
            }
            if hit && let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                if let Some(cast) = self.tridents.get_mut(&id) {
                    e.at = dest;
                    cast.rebound(e);
                } else {
                    e.health = 0;
                }
            }
            if !hit && let Some(shot) = lodged {
                self.lodged_arrows.push(shot);
            }
            if !hit && !blocked && self.entities.iter().any(|e| e.id == id && e.health == 0) {
                self.throwers.remove(&id);
                self.alchemy.payloads.remove(&id);
                self.alchemy.bottles.remove(&id);
            }
            if (hit || blocked) && item == 344 {
                self.hatch_egg(w, id, payload.egg_color(), start, dest, ball);
            }
        }
    }

    /// A peer may remove the vehicle or kill a mount after the rider's turn.
    pub fn validate_ride(&self, a: &mut Explorer) {
        self.check_pig_ride(a);
        if let Some(Ride::Cushion(p)) = a.mount
            && self.cushion_seat(p, a.owner).is_none()
        {
            a.mount = None;
            a.reset_fall();
        }
        if let Some(Ride::Horse(id)) = a.mount
            && self.mounted_at(id, a.owner).is_none()
        {
            a.mount = None;
            a.last_height = None;
        }
        if let Some(Ride::Craft(ticket)) = a.mount
            && self.fleet.rider_kind(ticket).is_none()
        {
            a.mount = None;
        }
    }

    /// Resolve a fresh press before any device behind the vehicle. Even
    /// a full cart or occupied seat consumes the press. Only a miss falls
    /// through to the background block.
    pub(super) fn vehicle_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<Outcome> {
        if !a.can_interact() || self.fleet.views().next().is_none() {
            return None;
        }
        let (eye, reach) = craft_ray(w, aim, player);
        let v = self
            .fleet
            .target_except(eye, aim.direction, reach, a.craft_ticket())?;
        let mut out = Outcome::default();
        let hand = a.held(aim.slot);
        let free = a.mode == crate::progress::Mode::Creative;
        if hand.is_some_and(|s| !s.valid())
            && !matches!(
                v.kind,
                VehicleKind::ChestCart | VehicleKind::HopperCart { .. }
            )
            && !(matches!(v.kind, VehicleKind::ChestBoat(_)) && player.is_some_and(|p| p.sneaking))
        {
            return Some(out);
        }
        match v.kind {
            VehicleKind::ChestBoat(_) if player.is_some_and(|p| p.sneaking) => {
                a.station = Station::HopperCart(v.id);
                a.window = Some([v.id, 0]);
                self.anger_piglins(w, a, aim.feet, player, true);
            }
            VehicleKind::Boat
            | VehicleKind::WoodBoat(_)
            | VehicleKind::ChestBoat(_)
            | VehicleKind::Cart
                if a.mount.is_some() => {}
            VehicleKind::Boat | VehicleKind::WoodBoat(_) | VehicleKind::ChestBoat(_) => {
                if let Some((ticket, seat)) = self.fleet.board_boat(w, v.id, self.time) {
                    a.mount = Some(Ride::Craft(ticket));
                    if self.entities.iter().any(|e| {
                        e.health > 0
                            && matches!(
                                e.body,
                                Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
                            )
                            && self
                                .passengers
                                .get(&e.id)
                                .and_then(|&t| self.fleet.rider_view(t))
                                .is_some_and(|boat| boat.id == v.id)
                    }) {
                        a.achieve(Goal::GoatBoat);
                    }
                    out.teleport = Some(seat);
                }
            }
            VehicleKind::Cart => {
                if let Some(ticket) = self.fleet.board_cart(w, v.id, self.time) {
                    a.mount = Some(Ride::Craft(ticket));
                    // A dismount and another boarding can share a player tick.
                    a.rail_origin = self.fleet.rider_position(ticket);
                }
            }
            VehicleKind::SpawnerCart { .. } => return None,
            VehicleKind::TntCart => {}
            VehicleKind::CommandCart => {
                if a.logic_access {
                    a.interaction.tell(
                        Feedback::CommandCart(self.logic.cart_status(v.id)),
                        self.time,
                    );
                }
            }
            VehicleKind::FurnaceCart => {
                if hand.is_some_and(|s| s.id == 263 && s.meta <= 1 && s.valid())
                    && self.fleet.fuel(v.id, aim.direction)
                {
                    a.journal.use_item(263);
                    if !free {
                        consume(a.held_mut(aim.slot));
                    }
                }
            }
            VehicleKind::HopperCart { .. } => {
                a.station = Station::HopperCart(v.id);
                a.window = Some([v.id, 0]);
            }
            VehicleKind::ChestCart => {
                // Opening storage never deposits the hand or withdraws a stack.
                if self
                    .freight_view(v.id)
                    .is_some_and(|slots| slots.iter().flatten().all(|s| s.valid()))
                {
                    a.station = Station::ChestCart(v.id);
                    a.window = Some([v.id, 0]);
                    self.anger_piglins(w, a, aim.feet, player, true);
                }
            }
        }
        if a.mount.is_some() {
            a.flying = false;
            a.reset_fall();
        }
        Some(out)
    }

    /// Resolve an ordinary hand throw only after the target has passed.
    /// A cooling item also passes, so the other hand can still act.
    pub(super) fn use_throwable(
        &mut self,
        a: &mut Explorer,
        aim: Aim,
        stack: Stack,
        player: Option<&Player>,
    ) -> bool {
        let potion = crate::alchemy::throwable(stack);
        if !potion && !matches!(stack.id, 332 | 344 | 368 | ICE_BALL | wind::CHARGE | 841) {
            return false;
        }
        if !stack.valid() {
            return true;
        }
        if (stack.id == wind::CHARGE && !a.wind_cooldown.start())
            || (stack.id == 368 && !a.pearl_cooldown.start())
        {
            return false;
        }

        // A stale player sample must not supply momentum. Potions also
        // use the command's origin in that case, as before menu dispatch.
        let moving = player.filter(|p| p.feet == a.aim_anchor(aim.feet));
        let view = if potion { moving } else { player };
        let mut source = view.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        let owner = Some(a.owner);
        if stack.id == wind::CHARGE {
            let id = self.cast_wind(source, aim.direction, owner);
            if a.mode == crate::progress::Mode::Creative {
                self.arrow_flights.entry(id).or_default().creative_shot = true;
            }
        } else {
            let motion = moving.map_or([0.; 3], Player::throw_motion);
            source[1] -= 0.1;
            if potion || stack.id == 841 {
                let bottle = Stack { count: 1, ..stack };
                self.cast_bottle(source, aim.direction, bottle, owner, motion);
            } else if stack.id == ICE_BALL {
                self.cast_ice(source, aim.direction, motion, owner);
            } else {
                self.throw_stack(source, aim.direction, motion, stack, owner);
            }
        }
        if a.mode != crate::progress::Mode::Creative {
            consume(a.held_mut(aim.slot));
        }
        // Preserve the journal's existing exclusion for free potions.
        if !potion || a.mode != crate::progress::Mode::Creative {
            a.journal.use_item(stack.id);
        }
        true
    }

    pub(super) fn travel(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
        out: &mut Outcome,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> bool {
        if let Some(destination) = self.arrivals.remove(&a.owner) {
            // Only the thrower can consume a safe landing. A mite stays
            // where that player stood on arrival, even after a moving throw.
            if self.rules.spawn_monsters
                && self.rules.difficulty != crate::Difficulty::Peaceful
                && a.vitals.health > 0
                && self.entities.len() < 256
                && w.loaded_block(cell(aim.feet)).is_some()
                && crate::environment::mix(
                    w.seed() ^ self.time.rotate_left(17) ^ a.owner.rotate_left(37) ^ 0x368,
                )
                .is_multiple_of(20)
            {
                self.spawn_creature(aim.feet, Creature::Endermite);
            }
            if let Some(ride) = a.mount.take() {
                self.release_ride_in(w, ride, a.owner);
            }
            if a.mode != crate::progress::Mode::Creative {
                a.hurt(5, 2, false);
            }
            a.last_height = None;
            out.teleport = Some(destination);
            return true;
        }
        self.check_pig_ride(a);
        if let Some(Ride::Horse(id)) = a.mount {
            out.teleport = self.follow_horse(id, a.owner);
            if out.teleport.is_none() {
                a.mount = None;
            }
            // A rider can still swing, fire, and use a held item.
            return false;
        }
        if matches!(a.mount, Some(Ride::Pig(_))) {
            // Use and Attack continue through the normal action handlers.
            // The common follow step renews the saddle after any early return.
            return false;
        }
        if !matches!(cmd, Some(Command::Use | Command::Attack)) {
            return false;
        }
        if matches!(cmd, Some(Command::Attack)) {
            let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
                p.eye().to_array()
            });
            let reach = aim
                .hit
                .map_or(5., |(p, _)| (dist(eye, center(p)).sqrt() + 0.4).min(5.));
            for e in &mut self.entities {
                let wind = matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::WindCharge,
                        ..
                    }
                );
                let fireball = matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::Fireball,
                        ..
                    }
                );
                if e.health > 0
                    && !self.arrow_flights.get(&e.id).is_some_and(|flight| {
                        flight.pending.is_some() || (wind && flight.wind.is_some() && e.age < 5)
                    })
                    && let Body::Thrown { velocity, item: 51 }
                    | Body::Shot {
                        velocity,
                        kind: ShotKind::Fireball | ShotKind::WindCharge,
                    } = &mut e.actor.body
                {
                    let delta: Point = std::array::from_fn(|i| e.actor.at[i] - eye[i]);
                    let t: f32 = delta.iter().zip(aim.direction).map(|(d, v)| d * v).sum();
                    if (0.0..reach).contains(&t)
                        && (0..3)
                            .map(|i| (delta[i] - t * aim.direction[i]).powi(2))
                            .sum::<f32>()
                            < 0.85
                    {
                        if fireball {
                            if self
                                .arrow_flights
                                .get_mut(&e.actor.id)
                                .is_some_and(|flight| {
                                    flight.return_fireball(w, eye, e.actor.at, a.owner)
                                })
                            {
                                *velocity = aim.direction;
                                return true;
                            }
                            continue;
                        }
                        if let Some(flight) = self.arrow_flights.get_mut(&e.actor.id) {
                            flight.deflected = Some(a.owner);
                            flight.bounced = None;
                            flight.shell = None;
                        }
                        if wind {
                            // Redirect in place. An extra move here could skip a thin wall.
                            *velocity = aim.direction;
                            return true;
                        }
                        *velocity = aim.direction.map(|d| d * 1.1);
                        e.actor.at =
                            std::array::from_fn(|i| e.actor.at[i] + aim.direction[i] * 0.6);
                        self.throwers.insert(e.actor.id, a.owner);
                        return true;
                    }
                }
            }
        }
        let ticket = a.craft_ticket();
        let (eye, reach) = craft_ray(w, aim, player);
        if matches!(cmd, Some(Command::Attack)) {
            let Some(v) = self.fleet.target_except(eye, aim.direction, reach, ticket) else {
                return false;
            };
            if !v.kind.boat() {
                let hand = a.held(aim.slot);
                let damage = a.contact_damage(
                    hand.map_or(0, |s| s.id),
                    self.time,
                    hand.map_or(0, |s| s.active_spells().level(16)),
                    false,
                );
                a.record_attack(self.time);
                self.damage_cart(v.id, damage, a.mode == crate::progress::Mode::Creative);
                self.machines
                    .vibrate_from(w, cell(v.at), self.time, 15, Some(a.owner));
                return true;
            }
            self.machines
                .vibrate_from(w, cell(v.at), self.time, 15, Some(a.owner));
            for (id, meta, count) in self.fleet.break_vehicle(v.id) {
                self.drop_stack(v.at, Stack { id, meta, count });
            }
            return true;
        }
        let hand = a.held(aim.slot);
        let Some((h, p)) = aim.hit else {
            return false;
        };
        let held = hand.map_or(0, |s| s.id);
        // A passenger can aim past their own hull. A second vehicle in
        // hand must not swallow Use on a workstation or launch on the
        // track beside it. Only a directly targeted surface can launch.
        if held == 836
            && (!a.logic_access
                || ticket.is_some()
                || player
                    .and_then(|view| view.target(w))
                    .is_none_or(|hit| hit.cell.to_array() != h)
                || !rustcraft_voxel::vehicles::rail(at(w, h)))
        {
            return true;
        }
        let launch = VehicleKind::from_item(held).filter(|kind| {
            ticket.is_none()
                || if kind.boat() {
                    rustcraft_voxel::vehicles::boat_surface(at(w, h))
                } else {
                    rustcraft_voxel::vehicles::rail(at(w, h))
                }
        });
        if let Some(kind) = launch
            && kind.boat()
        {
            // Only launch on the surface seen by the player, never the
            // neighboring cell behind a hit or under another passenger.
            if aim.can_place
                && hand.is_some_and(|s| s.meta == 0 && s.valid())
                && rustcraft_voxel::vehicles::boat_surface(at(w, h))
                && rustcraft_voxel::player::surface_distance(w, h, eye, aim.direction).is_some()
                && self.fleet.launch(w, kind, h, aim.direction).is_some()
            {
                self.machines
                    .vibrate_from(w, h, self.time, 14, Some(a.owner));
                a.journal.use_item(held);
                consume(a.held_mut(aim.slot));
            }
            return true;
        }
        if let Some(kind) = launch {
            if hand.is_some_and(|s| s.meta == 0 && s.valid())
                && self
                    .fleet
                    .launch(w, kind, h, aim.direction)
                    .or_else(|| {
                        if ticket.is_none() && kind != VehicleKind::CommandCart {
                            self.fleet.launch(w, kind, p, aim.direction)
                        } else {
                            None
                        }
                    })
                    .is_some()
            {
                self.machines
                    .vibrate_from(w, h, self.time, 14, Some(a.owner));
                a.journal.use_item(held);
                consume(a.held_mut(aim.slot));
            }
            return true;
        }
        // Secondary use leaves the face available for the item instead of
        // toggling machinery, tuning a note or opening a door.
        if a.sneaking_with_item(aim.slot, player) {
            return false;
        }
        // A head on the top face changes the voice through normal placement.
        // On the side, the same item still tunes the underlying note.
        if matches!(held, 4320..=4326)
            && p == [h[0], h[1].saturating_add(1), h[2]]
            && at(w, h) == Block::NoteBlock
        {
            return false;
        }
        if let Some(pitch) = self.machines.tune_note(w, h) {
            self.play_note(w, h, pitch);
            return true;
        }
        self.refresh_sun();
        self.machines.interact_from(w, h, self.time, Some(aim.feet))
    }
}

pub(super) fn craft_ray(
    w: &mut World,
    aim: Aim,
    player: Option<&rustcraft_voxel::player::Player>,
) -> (Point, f32) {
    let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
        p.eye().to_array()
    });
    let reach = aim
        .hit
        .and_then(|(cell, _)| {
            rustcraft_voxel::player::surface_distance(w, cell, eye, aim.direction)
        })
        .unwrap_or(5.)
        .min(5.);
    (eye, reach)
}

#[cfg(test)]
mod push_tests;

#[cfg(test)]
mod outlet_tests;

#[cfg(test)]
mod switch_tests;

#[cfg(test)]
mod debris_tests;

#[cfg(test)]
mod projectile_tests;
