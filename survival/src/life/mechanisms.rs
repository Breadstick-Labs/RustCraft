use super::*;
use crate::alchemy::ICE_BALL;
use arrows::flight::{BodyHit, Sweep};
use rustcraft_voxel::{
    machines::{Effect, Instrument, Note},
    vehicles::VehicleKind,
};

mod cart_damage;
mod cart_dispenser;
pub(super) mod cart_ignition;
mod debris;

pub(super) enum BlastSource {
    Tnt,
    BlockOrMob,
    Charged(u64),
    Skull(Option<BodyHit>),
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

// Keep both the swept arrow test and the final hit on the same bounds.
// The rider's projectile starts close enough to hit its own mount.
#[derive(Clone, Copy)]
struct ProjectileTarget {
    id: u64,
    feet: Point,
    horse: Option<([f32; 3], Option<u64>)>,
    glow_size: f32,
    shell: bool,
    breeze: bool,
    lid: Option<Point>,
    bullet: bool,
}

impl ProjectileTarget {
    fn new(e: &Entity, horses: &std::collections::BTreeMap<u64, horses::Horse>) -> Self {
        let horse = match e.body {
            Body::Creature(kind) | Body::Young(kind) if kind.horse_mount() => Some((
                kind.species().dimensions(matches!(e.body, Body::Young(_))),
                horses.get(&e.id).and_then(horses::Horse::rider),
            )),
            _ => None,
        };
        Self {
            id: e.id,
            feet: e.at,
            horse,
            shell: matches!(e.body, Body::Creature(Creature::Shulker)),
            breeze: matches!(e.body, Body::Creature(Creature::Breeze)),
            lid: e.lid(),
            bullet: matches!(e.body, Body::ShulkerBullet { .. }),
            glow_size: if e.glow_squid() { e.glow_size() } else { 0. },
        }
    }
    fn test(self, sweep: &mut Sweep, shooter: Option<u64>) {
        let who = BodyHit::Creature(self.id);
        if self.bullet {
            sweep.sphere(who, self.feet, wildlife::sentries::BULLET_RADIUS);
        } else if self.breeze {
            sweep.test(who, self.feet, 0.3, 1.77);
        } else if self.shell {
            for p in std::iter::once(self.feet).chain(self.lid) {
                sweep.test(who, p, 0.5, 1.);
            }
        } else if self.glow_size > 0. {
            sweep.test(who, self.feet, self.glow_size * 0.5, self.glow_size);
        } else if let Some(([width, height, _], rider)) = self.horse {
            if rider.is_none() || rider != shooter {
                sweep.test(who, self.feet, width * 0.5, height);
            }
        } else {
            // Preserve the spherical interaction volume of the existing bow.
            let [x, y, z] = self.feet;
            sweep.sphere(who, [x, y + 0.6, z], 0.95);
        }
    }

    fn touches(self, point: Point, shooter: Option<&u64>) -> bool {
        let mut sweep = Sweep::new(point, [0.; 3], 0, None);
        self.test(&mut sweep, shooter.copied());
        sweep.hit.is_some()
    }
}

impl Life {
    pub fn throw_item(
        &mut self,
        at: Point,
        direction: Point,
        item: u16,
        owner: Option<u64>,
    ) -> u64 {
        if item == ICE_BALL {
            return self.cast_ice(at, direction, [0.; 3], owner);
        }
        self.launch_projectile(at, direction.map(|d| d * 0.66), item, owner)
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
        if let Some(owner) = owner {
            self.throwers.insert(self.next_id, owner);
            if item == 262 {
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
                    && matches!(
                        e.body,
                        Body::Creature(_) | Body::Young(_) | Body::ShulkerBullet { .. }
                    )
            })
            .map(|e| ProjectileTarget::new(e, &self.horses))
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
            let mut sweep = Sweep::new(e.at, velocity, 0, wall.as_ref());
            for &(who, feet) in people {
                let flight = self.arrow_flights.get(&e.id);
                if (who != owner || flight.is_some_and(|f| f.bounced.is_some()))
                    && !flight.is_some_and(|f| f.deflected == Some(who))
                {
                    sweep.test(BodyHit::Player(who), feet, 0.3, 1.8);
                }
            }
            for target in &targets {
                if !self
                    .arrow_flights
                    .get(&e.id)
                    .is_some_and(|f| f.bounced == Some(target.id))
                {
                    target.test(&mut sweep, Some(owner));
                }
            }
            // A cart hit stays live for the ordinary projectile pass.
            if let Some(BodyHit::Player(who)) = sweep.hit
                && sweep.cart(&self.fleet).is_none()
            {
                e.health = 0;
                self.throwers.remove(&e.id);
                self.arrow_starts.remove(&e.id);
                self.arrow_flights.remove(&e.id);
                let critical = self.drawn_arrows.remove(&e.id).is_some_and(|arrow| arrow.0);
                hits.push((
                    who,
                    combat::arrow_damage(velocity, critical, self.time ^ e.id),
                    self.alchemy.payloads.remove(&e.id),
                ));
            }
        }
        self.entities.retain(|e| e.health > 0);
        hits
    }
    /// A transformed pig keeps its ID. Stop following it immediately and
    /// also handle saved rides whose animal or owner has since changed.
    pub(super) fn check_pig_ride(&self, a: &mut Explorer) {
        let Some(Ride::Pig(id)) = a.mount else { return };
        if a.vitals.health == 0
            || !self.saddles.get(&id).is_some_and(|seat| {
                seat.is_some_and(|(owner, last)| {
                    owner == a.owner && self.time.checked_sub(last).is_some_and(|n| n <= 5)
                })
            })
            || !self.entities.iter().any(|e| {
                e.id == id && e.health > 0 && matches!(e.body, Body::Creature(Creature::Pig))
            })
        {
            a.mount = None;
            a.pig_peak = None;
        }
    }

    /// A dead pig still owes its saddle through normal loot. A pigman
    /// owes only the saddle, including in older saves with a stale seat.
    pub(super) fn reconcile_saddles(&mut self) {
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
                }
            }
            Ride::Craft(ticket) => self.fleet.dismount(ticket),
            Ride::Pig(id) => {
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
            // Oars and cart controls were sampled before the fleet tick.
            // Renew this seat without turning the boat to face the camera.
            Ride::Craft(ticket) => self.fleet.steer(ticket, [0.; 3], false, self.time),
            Ride::Pig(id) => {
                let seat = self.saddles.get_mut(&id)?.as_mut()?;
                if seat.0 != a.owner {
                    return None;
                }
                seat.1 = self.time;
                self.entities
                    .iter()
                    .find(|e| e.id == id && e.health > 0)
                    .map(|e| [e.at[0], e.at[1] + 1., e.at[2]])
            }
        }
    }
    pub(super) fn play_note(&mut self, w: &mut World, p: Cell, pitch: u8) {
        let [x, y, z] = p;
        if at(w, p) != Block::NoteBlock || w.get(x, y + 1, z) != Block::Air {
            return;
        }
        self.machines.vibrate(w, p, self.time, 10, false);
        self.hear_note(w, p);
        self.notes.push(Note {
            tick: self.time,
            at: p,
            pitch,
            instrument: Instrument::above(w.get(x, y - 1, z)),
        });
    }

    #[cfg(test)]
    pub(super) fn step_machines(&mut self, w: &mut World, players: &[Point]) {
        self.step_observed_machines(w, players, players.iter().copied(), &[]);
    }

    pub(super) fn step_observed_machines(
        &mut self,
        w: &mut World,
        players: &[Point],
        active: impl Iterator<Item = Point> + Clone,
        observers: &[wildlife::Observer],
    ) {
        use rustcraft_voxel::machines::PressureBody;
        if !self.machines.is_empty() {
            for pos in active.clone() {
                self.machines.press(w, pos, PressureBody::Player, self.time);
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
        self.fleet.tick_with_limits(
            w,
            &mut self.machines,
            players,
            self.time,
            |w, p| self.environment.uproot(w, self.time, p, Block::LilyPad),
            |id| crate::item(id).map_or(1, |i| i.limit),
        );
        self.prepare_test(w);
        self.refresh_sensors(w);
        self.machines.tick_with_actors(
            w,
            self.time,
            players,
            wildlife::piston_contacts(&mut self.entities),
        );
        self.step_logic(w);
        self.step_test(w);
        // Use this tick's sampled signal, including a lever toggled by hand.
        self.environment
            .advance_leaves(w, self.time, &mut self.machines);
        for pos in active {
            let pos = w.after_push(pos);
            self.environment
                .leaf_contact(w, self.time, &self.machines, pos, PressureBody::Player);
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
        self.fleet.activators(w, players);
        for burst in self.fleet.tick_explosives(w, players, self.time) {
            let blast = self.machines.detonate_cart(w, burst, self.time);
            self.apply_blast(w, blast);
        }
        self.notes
            .retain(|n| self.time.wrapping_sub(n.tick) < Note::WINDOW);
        for event in self.machines.take_effects() {
            match event {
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
                        self.prepare_trial_pot(w.seed(), at);
                    }
                    self.displaced_harvest(w, at, block, direction);
                }
                Effect::Dispense {
                    at,
                    item: 259,
                    meta,
                    direction,
                } if direction != [0; 3]
                    && (super::at(w, at).is_campfire() || self.cube_outlet(at).is_some()) =>
                {
                    let fire = super::at(w, at);
                    let mut tool = Some(Stack {
                        meta,
                        ..Stack::one(259)
                    });
                    if tool.is_some_and(|s| s.valid())
                        && (self
                            .cube_outlet(at)
                            .is_some_and(|i| self.families.prime_cube(self.entities[i].id, 120))
                            || fire.is_campfire()
                                && !fire.is_waterlogged()
                                && !fire.campfire_lit()
                                && self.change(w, at, fire.with_campfire_lit(true)))
                    {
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
                    item: ICE_BALL,
                    meta: 0,
                    direction,
                } if direction != [0; 3] => {
                    let dir = direction.map(|n| n as f32);
                    let start = nozzle(at, direction);
                    self.throw_item(start, dir, ICE_BALL, None);
                }
                Effect::Dispense {
                    at,
                    item: item @ (332 | 344),
                    direction,
                    ..
                } if direction != [0, 0, 0] => {
                    self.throw_item(center(at), direction.map(|d| d as f32), item, None);
                }
                Effect::Dispense {
                    at,
                    item: 383,
                    meta,
                    direction,
                } if direction != [0; 3] => {
                    if let Some(egg) = crate::eggs::from_meta(meta) {
                        if !self.hatch_at(w, egg, at, direction)
                            && (egg.kind == Creature::Horse || egg.kind.fish())
                        {
                            self.drop_stack(
                                loose_outlet(w, at, direction),
                                Stack {
                                    meta,
                                    ..Stack::one(383)
                                },
                            );
                        }
                    } else {
                        self.drop_stack(
                            loose_outlet(w, at, direction),
                            Stack {
                                meta,
                                ..Stack::one(383)
                            },
                        );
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
                    if self.dispense_cart(w, at, direction, stack) {
                        continue;
                    }
                    if direction != [0; 3]
                        && Swallowed::of(stack).is_some()
                        && let Some(i) = self.cube_outlet(at)
                        && self.give_block(i, stack)
                    {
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
                    if direction == [0; 3] || !self.dispense_tack(at, stack) {
                        self.drop_stack(loose_outlet(w, at, direction), stack);
                    }
                }
                Effect::Ring { at } => village::ring(&mut self.notes, self.time, at),
                Effect::Note { at, pitch } => self.play_note(w, at, pitch),
                Effect::Blast(blast) => self.apply_blast(w, blast),
            }
        }
        self.drop_machine_contents();
        self.dispenser_flight(w, players, observers);
    }

    /// Resolve a primed TNT burst, including one lit by another blast.
    pub(super) fn apply_blast(&mut self, w: &mut World, blast: rustcraft_voxel::machines::Blast) {
        self.apply_blast_from(w, blast, BlastSource::Tnt);
    }

    pub(super) fn apply_blast_from(
        &mut self,
        w: &mut World,
        blast: rustcraft_voxel::machines::Blast,
        source: BlastSource,
    ) {
        if let BlastSource::Skull(Some(BodyHit::Player(id))) = source {
            self.direct_skulls.push((self.blasts.len(), id));
        }
        self.fleet.ignite_from_blast(w, &blast, self.time);
        let mut trophy = None;
        for entity in &mut self.entities {
            // A pending shot represents a contact already decided during this
            // tick. The resulting blast cannot cancel the defender's turn.
            if self
                .arrow_flights
                .get(&entity.id)
                .is_some_and(|flight| flight.pending.is_some())
                || matches!(entity.body, Body::Drop(s) if s.id == 689)
            {
                continue;
            }
            if let BlastSource::Skull(hit) = source
                && (hit == Some(BodyHit::Creature(entity.id))
                    || matches!(entity.body, Body::Creature(Creature::Wither)))
            {
                continue;
            }
            let damage = blast.damage(w, entity.at);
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
            let alive = entity.health > 0;
            entity.health = entity
                .health
                .saturating_sub(self.alchemy.damage(entity, entity.physical_damage(damage)));
            // Select one newly killed victim per charged creeper. Rank by ID
            // and blast seed so entity iteration order cannot bias the drop.
            if let BlastSource::Charged(source) = source
                && alive
                && entity.health == 0
                && let Body::Creature(kind) | Body::Young(kind) = entity.body
                && let Some(head) = kind.head_item()
                && entity.zombie_villager().is_none()
            {
                let rank = crate::environment::mix(
                    w.seed() ^ self.time ^ source.rotate_left(29) ^ entity.id,
                );
                if trophy.is_none_or(|(best, _, _)| rank < best) {
                    trophy = Some((rank, entity.at, head));
                }
            }
        }
        self.blast_carts(w, &blast);
        if let Some((_, at, head)) = trophy {
            self.drop_stack(at, Stack::one(head));
        }
        // A removed generated chest can have contents before its first
        // open. The world already contains the removal edit at this point.
        for (&p, &source) in &blast.site_chests {
            self.prepare_chest(w.seed(), w.generator(), p, Some(source));
        }
        for &p in &blast.site_pots {
            self.prepare_trial_pot(w.seed(), p);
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
            if block.configured_spawner() {
                self.spawner_ticks.remove(&p);
                self.recovery.cages.remove(&p);
            }
            if super::storage::has_station_data(block) {
                self.reconcile_cell(w, p);
            }
            // Blasts bypass Environment::set and non-solid growth never
            // triggers support loss. Discard the destroyed coral's deadline.
            if block.coral().is_some() {
                self.environment.cancel_coral_visit(p);
            }
            self.environment.wake_in(w.generator(), self.time, p);
        }
        debris.spill(self);
        self.drop_machine_contents();
        if self.recent_blasts.len() == 32 {
            self.recent_blasts.pop_front();
        }
        self.machines.vibrate(w, blast.at, self.time, 15, false);
        self.recent_blasts.push_back((self.time, blast.at));
        self.blasts.push(blast);
    }

    fn dispenser_flight(
        &mut self,
        w: &mut World,
        players: &[Point],
        observers: &[wildlife::Observer],
    ) {
        self.impacts.clear();
        self.alchemy.clear_ice_hits();
        self.drawn_arrows
            .retain(|id, _| self.throwers.contains_key(id));
        self.creature_recovery
            .retain(|_, (last, _)| self.time.saturating_sub(*last) < 10);
        self.arrow_starts
            .retain(|id, _| self.throwers.contains_key(id));
        self.throwers
            .retain(|id, _| self.entities.iter().any(|e| &e.id == id && e.health > 0));
        let mut impacts = Vec::new();
        let mut shattered = Vec::new();
        let mut cart_hits = Vec::new();
        let bodies = self.projectile_targets();
        let targets = self.arrow_targets();
        for projectile in &mut self.entities {
            let (mut velocity, item, dragon) = match projectile.body {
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
            let start = projectile.at;
            if projectile.age == 0 {
                self.machines.vibrate(
                    w,
                    cell(start),
                    self.time,
                    3,
                    self.throwers.contains_key(&projectile.id),
                );
            }
            let payload = self.alchemy.payloads.get(&projectile.id);
            let bottle = payload.filter(|_| item == 373);
            let ice = item == 332 && payload.is_some_and(|s| s.id == ICE_BALL);
            // Typed thrown bottles accelerate, apply drag, then travel.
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
            } else if ice || bottle.is_some_and(|source| source.id != crate::alchemy::BREATH) {
                let drag = if at(w, cell(start)).is_water() {
                    0.8
                } else {
                    0.99
                };
                velocity[1] -= if ice { 0.03 } else { 0.05 };
                velocity = velocity.map(|n| n * drag);
            }
            let mut dest = std::array::from_fn(|i| start[i] + velocity[i]);
            let mut boss_hit = false;
            let mut wall = None;
            let arrow_damage = combat::arrow_damage(
                velocity,
                self.drawn_arrows
                    .get(&projectile.id)
                    .is_some_and(|arrow| arrow.0),
                self.time ^ projectile.id,
            );
            let mut arrow_target = None;
            let mut cart = None;
            let mut fire_surface = None;
            let burning = matches!(item, 51 | 377);
            if item == 262 {
                let shooter = self.throwers.get(&projectile.id).copied();
                let flight = self
                    .arrow_flights
                    .get(&projectile.id)
                    .copied()
                    .unwrap_or_default();
                if flight.pending.is_some() {
                    continue;
                }
                wall = arrows::contact(w, start, velocity);
                let mut sweep = Sweep::new(start, velocity, 0, wall.as_ref());
                for target in &targets {
                    if flight.bounced != Some(target.id) {
                        target.test(&mut sweep, shooter);
                    }
                }
                for p in observers {
                    // Position-only simulations have no stable PvP owner.
                    if !p.vulnerable
                        || (p.position_only
                            && projectile.age == 0
                            && combat::contact(start, [0.; 3], p.feet, 0.3, 1.8).is_some())
                        || flight.deflected == Some(p.owner)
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
                    sweep.test(BodyHit::Player(p.owner), p.feet, 0.3, 1.8);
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
                if let Some(dragon) = self.encounter.dragon.as_mut() {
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
                        if dragon.hit_at(
                            w.seed(),
                            point,
                            if dragon.perched() {
                                0
                            } else {
                                u16::from(arrow_damage)
                            },
                        ) {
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
                    && let Some(target) = targets
                        .iter()
                        .find(|t| t.id == id && (t.breeze || t.shell && t.lid.is_none()))
                {
                    // Restart just outside the reflector on the return path.
                    let t = (sweep.fraction() - 0.001).max(0.);
                    dest = std::array::from_fn(|i| start[i] + velocity[i] * t);
                    velocity = if target.breeze {
                        self.arrow_flights.entry(projectile.id).or_default().bounced = Some(id);
                        velocity.map(|d| -d)
                    } else {
                        velocity.map(|d| -0.1 * d)
                    };
                    arrow_target = None;
                }
                cart_ignition::heat_arrow(w, projectile, dest);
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
                        projectile.fleece != 0,
                        arrow_damage,
                    );
                    cart_hits.push((start, dest, hit));
                } else if view.kind == VehicleKind::TntCart {
                    cart_hits.push((start, dest, cart_ignition::Hit::Ignite(view.id, None)));
                }
                self.machines
                    .vibrate(w, cell(dest), self.time, 2, owner.is_some());
                self.impacts.push(Impact {
                    projectile: id,
                    item,
                    at: dest,
                    owner,
                });
                continue;
            }
            let ice_hit = if ice {
                splash::ice::Shot {
                    owner: self.throwers.get(&projectile.id).copied(),
                    age: projectile.age,
                    start,
                    velocity,
                }
                .strike(w, &bodies, players, observers, self.rules.pvp)
            } else {
                None
            };
            if let Some(hit) = ice_hit {
                dest = hit.at;
            }
            let contact = bottle.and_then(|source| {
                let shooter = self.throwers.get(&projectile.id).copied();
                // Keep the release window for the thrower, not for a
                // second player standing directly in the path. Position-
                // only simulations can only identify the release body.
                let people = players.iter().copied().enumerate().filter_map(|(i, feet)| {
                    let observer = observers.get(i);
                    if observer.is_some_and(|o| !o.active || dragon && !o.vulnerable) {
                        return None;
                    }
                    if let Some(owner) = shooter
                        && projectile.age < 3
                    {
                        let same = match observer.map(|o| o.owner) {
                            Some(id) if id != 0 => id == owner,
                            _ => {
                                (feet[0] - start[0]).abs() <= 0.61
                                    && (feet[2] - start[2]).abs() <= 0.61
                                    && (feet[1] - 0.31..=feet[1] + 2.11).contains(&start[1])
                            }
                        };
                        if same {
                            return None;
                        }
                    }
                    Some(feet)
                });
                let lingering = source.id == crate::alchemy::LINGERING && source.meta != 0;
                splash::flight::contact(w, start, velocity, &bodies, people, shooter, lingering)
            });
            if let Some((point, _)) = contact {
                dest = point;
            }
            // Untyped shots can cross a leaf or a target between endpoints.
            // Keep the first solid face for fire shots. A fast shot can
            // otherwise pass a wall one tick before reaching the cart.
            let shatters_pot = matches!(item, 51 | 262 | 332 | 344 | 377)
                || bottle.is_some_and(|s| s.id == crate::alchemy::BREATH);
            let surface = if burning {
                fire_surface
            } else if item != 262 && !ice && bottle.is_none() {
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
                let b = at(w, hit.support);
                if burning && let Some(next) = b.ignite_candle() {
                    self.environment.set(w, self.time, hit.support, next);
                } else if burning && b.is_campfire() && !b.is_waterlogged() && !b.campfire_lit() {
                    self.environment
                        .set(w, self.time, hit.support, b.with_campfire_lit(true));
                }
            }
            let player_hit = bottle.is_none()
                && matches!(item, 51 | 377 | 373)
                && projectile.age > 2
                && players
                    .iter()
                    .any(|p| dist(dest, [p[0], p[1] + 0.9, p[2]]) < 1.1);
            let blocked = wall.is_some()
                || surface.is_some()
                || contact.is_some()
                || ice_hit.is_some_and(|hit| hit.creature().is_none())
                || !ice && item != 262 && bottle.is_none() && {
                    let b = at(w, cell(dest));
                    player_hit
                        || b.is_solid()
                            && !(burning && (b.candle().is_some() || b.cake_candle().is_some()))
                };
            if let Some(p) = wall
                .as_ref()
                .or(surface.as_ref())
                .map(|h| h.support)
                .or_else(|| contact.and_then(|(_, p)| p))
                .or_else(|| ice_hit.and_then(|h| h.support))
                && !self.environment.hit_chorus(w, self.time, p)
            {
                village::projectile(&mut self.notes, self.time, w, p, dest, velocity);
                if w.loaded_block(p).is_some_and(|b| b.launch_id() == 4287) {
                    self.machines.hit_target(w, p, dest, item == 262, self.time);
                } else if shatters_pot && at(w, p).launch_id() == 4328 {
                    shattered.push(p);
                    wall = None;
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
                        velocity = arrows::flight::advance(w, dest, velocity);
                    }
                } else if !ice && bottle.is_none() && !matches!(item, 51 | 377) {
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
                start,
                dest,
                blocked,
                boss_hit,
                arrow_damage,
                arrow_target,
                lodged,
                ice,
                ice_hit,
            ));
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
            if let Some(shell) = self.pot_item(p, pot)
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
            start,
            dest,
            blocked,
            boss_hit,
            arrow_damage,
            arrow_target,
            lodged,
            ice,
            ice_hit,
        ) in impacts
        {
            let mut alarm = None;
            let mut vegetable = None;
            let mut resin = None;
            let cut = leads::crossed_knot(&self.leads, w, start, dest);
            if let Some(p) = cut {
                self.cut_knot(p);
            }
            let hit = boss_hit
                || cut.is_some()
                || !blocked
                    && (!ice || ice_hit.is_some())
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
                        if let Some(contact) = ice_hit {
                            if contact.creature() != Some(e.id) {
                                return false;
                            }
                        } else if item == 262 {
                            if arrow_target != Some(BodyHit::Creature(e.id)) {
                                return false;
                            }
                        } else if !ProjectileTarget::new(e, &self.horses)
                            .touches(dest, self.throwers.get(&id))
                        {
                            return false;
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
                        if e.charging() || item == 262 && (e.closed_shell() || e.wither_armor()) {
                            return true;
                        }
                        if kind == Creature::Enderman && matches!(item, 262 | 332 | 344) {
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
                            return true;
                        }
                        let damage = match item {
                            332 if let Some(contact) = ice_hit => contact.damage,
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
                        let (damage, fresh) = combat::creature_impact(
                            &mut self.creature_recovery,
                            e.id,
                            self.time,
                            damage,
                        );
                        let damage = self.recovery.protect(e.id, damage);
                        let damage = self
                            .horses
                            .get_mut(&e.id)
                            .map_or(damage, |h| h.physical_damage(damage));
                        let damage = self.alchemy.damage(e, e.physical_damage(damage));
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
                        if damage > 0
                            && let Some(contact) = ice_hit
                        {
                            let scale = self
                                .horses
                                .get(&e.id)
                                .and_then(|h| h.tack.material())
                                .map_or(1., horses::Armor::knockback_scale);
                            let to = std::array::from_fn(|i| e.at[i] + scale * contact.push[i]);
                            e.knockback(w, to, damage >= e.health);
                        } else if item == 262 && damage > 0 && fresh {
                            let (dx, dz) = (dest[0] - start[0], dest[2] - start[2]);
                            let scale = 0.4 / dx.hypot(dz).max(0.001);
                            wildlife::Brain::hit_motion(
                                &mut self.brains,
                                w,
                                e,
                                self.time,
                                [dx * scale, dz * scale],
                                damage >= e.health,
                            );
                        }
                        e.health = e.health.saturating_sub(damage);
                        let damage = if item == 262 && self.alchemy.payloads.contains_key(&id) {
                            let cap = splash::vitality_cap(
                                e,
                                kind,
                                &self.environment.owner,
                                &self.horses,
                            );
                            let magic = self.alchemy.tip_creature(id, e, cap);
                            let extra = combat::creature_hit(
                                &mut self.creature_recovery,
                                e.id,
                                self.time,
                                magic,
                            );
                            let extra = self.alchemy.unarmored_damage(e, extra);
                            e.health = e.health.saturating_sub(extra);
                            damage.saturating_add(extra)
                        } else {
                            damage
                        };
                        if damage > 0
                            && let Some(owner) = self.throwers.get(&id)
                        {
                            if e.glow_squid() {
                                e.squirt();
                            }
                            alarm = Some((
                                e.id,
                                *owner,
                                self.arrow_starts.get(&id).copied().unwrap_or(start),
                            ));
                        }
                        if damage > 0
                            && e.health == 0
                            && let Some(&owner) = self.throwers.get(&id)
                        {
                            self.recovery.reward(&mut self.encounter, e, self.time);
                            self.families.assist(&self.brains, e, owner, self.time);
                        }
                        if damage > 0
                            && e.health == 0
                            && let Some(owner) = self.throwers.get(&id)
                            && let Body::Creature(kind) | Body::Young(kind @ Creature::Zombie) =
                                e.body
                            && kind.monster()
                        {
                            vegetable = super::loot::player_drop(e, self.time, 0, &self.burning);
                            let entry = self.ranged_kills.entry(*owner).or_default();
                            entry.0 += 1;
                            entry.1 |= kind == Creature::Skeleton
                                && self
                                    .arrow_starts
                                    .get(&id)
                                    .is_some_and(|p| (p[0] - e.at[0]).hypot(p[2] - e.at[2]) >= 50.);
                            entry.2 |= kind == Creature::Ghast && item == 51;
                        }
                        true
                    });
            if hit && !self.horses.is_empty() {
                self.sync_jockeys();
            }
            if let Some(root) = resin {
                self.environment
                    .linked_creaking_hit(w, self.time, self.world_time(), root);
            }
            // If another shot killed the first target in this same step,
            // the ice ball still shatters at the recorded intersection.
            let hit =
                hit || ice_hit.is_some() || matches!(arrow_target, Some(BodyHit::Creature(_)));
            if cut.is_none()
                && let Some(contact) = ice_hit
            {
                self.alchemy.ice_impact(contact);
            }
            if let Some((at, stack)) = vegetable {
                self.drop_stack(at, stack);
            }
            if let Some((id, owner, origin)) = alarm {
                self.alarm(id, owner, origin);
            }
            if hit && (item == 262 || ice) {
                self.alchemy.payloads.remove(&id);
            }
            if hit || blocked {
                self.arrow_flights.remove(&id);
                let owner = self.throwers.remove(&id);
                self.machines
                    .vibrate(w, cell(dest), self.time, 2, owner.is_some());
                self.impacts.push(Impact {
                    projectile: id,
                    item: if ice { ICE_BALL } else { item },
                    at: if ice || item == 262 || self.alchemy.payloads.contains_key(&id) {
                        dest
                    } else {
                        start
                    },
                    owner,
                });
                if item == 368
                    && let Some(owner) = owner
                {
                    self.arrivals.insert(owner, start);
                }
            }
            if hit && let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                e.health = 0;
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
                self.hatch_egg(w, id, start, dest);
            }
        }
    }

    /// A peer may remove the vehicle or kill a mount after the rider's turn.
    pub fn validate_ride(&self, a: &mut Explorer) {
        self.check_pig_ride(a);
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
        let hand = &mut a.pack.items.belt[aim.slot];
        let free = a.mode == crate::progress::Mode::Creative;
        match v.kind {
            VehicleKind::ChestBoat(_) if player.is_some_and(|p| p.sneaking) => {
                a.station = Station::HopperCart(v.id);
                a.window = Some([v.id, 0]);
            }
            VehicleKind::Boat
            | VehicleKind::WoodBoat(_)
            | VehicleKind::ChestBoat(_)
            | VehicleKind::Cart
                if a.mount.is_some() => {}
            VehicleKind::Boat | VehicleKind::WoodBoat(_) | VehicleKind::ChestBoat(_) => {
                if let Some((ticket, seat)) = self.fleet.board_boat(w, v.id, self.time) {
                    a.mount = Some(Ride::Craft(ticket));
                    out.teleport = Some(seat);
                }
            }
            VehicleKind::Cart => {
                a.mount = self.fleet.board_cart(w, v.id, self.time).map(Ride::Craft);
            }
            VehicleKind::TntCart => {}
            VehicleKind::FurnaceCart => {
                if hand.is_some_and(|s| s.id == 263 && s.meta <= 1 && s.valid())
                    && self.fleet.fuel(v.id, aim.direction)
                {
                    a.journal.use_item(263);
                    if !free {
                        consume(hand);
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
                }
            }
        }
        if a.mount.is_some() {
            a.flying = false;
            a.reset_fall();
        }
        Some(out)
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
            if let Some(ride) = a.mount.take() {
                self.release_ride(ride, a.owner);
            }
            if a.mode != crate::progress::Mode::Creative {
                a.vitals.hit(5);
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
                if e.health > 0
                    && !self
                        .arrow_flights
                        .get(&e.id)
                        .is_some_and(|flight| flight.pending.is_some())
                    && let Body::Thrown { velocity, item: 51 }
                    | Body::Shot {
                        velocity,
                        kind: ShotKind::Fireball | ShotKind::WindCharge,
                    } = &mut e.body
                {
                    let delta: Point = std::array::from_fn(|i| e.at[i] - eye[i]);
                    let t: f32 = delta.iter().zip(aim.direction).map(|(d, v)| d * v).sum();
                    if (0.0..reach).contains(&t)
                        && (0..3)
                            .map(|i| (delta[i] - t * aim.direction[i]).powi(2))
                            .sum::<f32>()
                            < 0.85
                    {
                        if let Some(flight) = self.arrow_flights.get_mut(&e.id) {
                            flight.deflected = Some(a.owner);
                            flight.bounced = None;
                        }
                        *velocity = aim.direction.map(|d| d * 1.1);
                        e.at = std::array::from_fn(|i| e.at[i] + aim.direction[i] * 0.6);
                        self.throwers.insert(e.id, a.owner);
                        return true;
                    }
                }
            }
        }
        let ticket = a.craft_ticket();
        let anchor = a.aim_anchor(aim.feet);
        let (eye, reach) = craft_ray(w, aim, player);
        if matches!(cmd, Some(Command::Attack)) {
            let Some(v) = self.fleet.target_except(eye, aim.direction, reach, ticket) else {
                return false;
            };
            if !v.kind.boat() {
                let hand = a.pack.items.belt[aim.slot];
                let damage = a.contact_damage(
                    hand.map_or(0, |s| s.id),
                    self.time,
                    hand.map_or(0, |s| s.spells().level(16)),
                    false,
                );
                a.record_attack(self.time);
                self.damage_cart(v.id, damage, a.mode == crate::progress::Mode::Creative);
                self.machines.vibrate(w, cell(v.at), self.time, 15, true);
                return true;
            }
            self.machines.vibrate(w, cell(v.at), self.time, 15, true);
            for (id, meta, count) in self.fleet.break_vehicle(v.id) {
                self.drop_stack(v.at, Stack { id, meta, count });
            }
            return true;
        }
        let hand = &mut a.pack.items.belt[aim.slot];
        if let Some(s) = *hand
            && s.id == ICE_BALL
        {
            if s.valid() {
                let motion = player
                    .filter(|p| p.feet == anchor)
                    .map_or([0.; 3], Player::throw_motion);
                let mut source = eye;
                source[1] -= 0.1;
                self.cast_ice(source, aim.direction, motion, Some(a.owner));
                a.journal.use_item(s.id);
                consume(hand);
            }
            return true;
        }
        if let Some(s) = *hand
            && matches!(s.id, 332 | 344 | 368)
        {
            let start = std::array::from_fn(|i| eye[i] + aim.direction[i] * 0.45);
            self.throw_item(start, aim.direction, s.id, Some(a.owner));
            a.journal.use_item(s.id);
            consume(hand);
            return true;
        }
        let Some((h, p)) = aim.hit else {
            return false;
        };
        let held = hand.map_or(0, |s| s.id);
        // A passenger can aim past their own hull. A second vehicle in
        // hand must not swallow Use on a workstation or launch on the
        // track beside it. Only a directly targeted surface can launch.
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
                self.machines.vibrate(w, h, self.time, 14, true);
                a.journal.use_item(held);
                consume(hand);
            }
            return true;
        }
        if let Some(kind) = launch {
            if hand.is_some_and(|s| s.meta == 0 && s.valid())
                && self
                    .fleet
                    .launch(w, kind, h, aim.direction)
                    .or_else(|| {
                        if ticket.is_none() {
                            self.fleet.launch(w, kind, p, aim.direction)
                        } else {
                            None
                        }
                    })
                    .is_some()
            {
                self.machines.vibrate(w, h, self.time, 14, true);
                a.journal.use_item(held);
                consume(hand);
            }
            return true;
        }
        if let Some(pitch) = self.machines.tune_note(w, h) {
            self.play_note(w, h, pitch);
            return true;
        }
        // The leaf takes ordinary Use. Crouching directs a finish tool
        // to the same material action as on solid copper.
        if player.is_some_and(|p| p.sneaking)
            && (held == 603 || crate::equipment(held).kind == crate::EquipmentKind::Axe)
            && at(w, h).copper_fixture().is_some()
        {
            return false;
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
