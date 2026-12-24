use super::*;
use crate::alchemy::ICE_BALL;
pub(super) mod cart_ignition;
use rustcraft_voxel::{
    machines::{Effect, Instrument, Note},
    vehicles::VehicleKind,
};

mod cart_damage;
mod cart_dispenser;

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

// Keep both the swept arrow test and the final hit on the same bounds.
// The rider's projectile starts close enough to hit its own mount.
#[derive(Clone, Copy)]
struct ProjectileTarget {
    feet: Point,
    horse: Option<(bool, Option<u64>)>,
    glow_size: f32,
    shell: bool,
    lid: Option<Point>,
    bullet: bool,
}

impl ProjectileTarget {
    fn new(e: &Entity, horses: &std::collections::BTreeMap<u64, horses::Horse>) -> Self {
        let horse = matches!(
            e.body,
            Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
        )
        .then(|| {
            (
                matches!(e.body, Body::Young(_)),
                horses.get(&e.id).and_then(horses::Horse::rider),
            )
        });
        Self {
            feet: e.at,
            horse,
            shell: matches!(e.body, Body::Creature(Creature::Shulker)),
            lid: e.lid(),
            bullet: matches!(e.body, Body::ShulkerBullet { .. }),
            glow_size: if e.glow_squid() { e.glow_size() } else { 0. },
        }
    }
    fn touches(self, point: Point, shooter: Option<&u64>) -> bool {
        if self.bullet {
            return dist(self.feet, point) <= wildlife::sentries::BULLET_RADIUS.powi(2);
        }
        if self.shell {
            return std::iter::once(self.feet).chain(self.lid).any(|p| {
                (p[1]..=p[1] + 1.).contains(&point[1])
                    && [0, 2].into_iter().all(|i| (point[i] - p[i]).abs() <= 0.5)
            });
        }
        if self.glow_size > 0. {
            return (self.feet[1]..=self.feet[1] + self.glow_size).contains(&point[1])
                && [0, 2]
                    .into_iter()
                    .all(|i| (self.feet[i] - point[i]).abs() <= self.glow_size * 0.5);
        }
        if let Some((young, rider)) = self.horse {
            return (rider.is_none() || rider.as_ref() != shooter)
                && (self.feet[1]..=self.feet[1] + horses::height(young)).contains(&point[1])
                && [0, 2]
                    .into_iter()
                    .all(|axis| (self.feet[axis] - point[axis]).abs() <= horses::radius(young));
        }
        dist([self.feet[0], self.feet[1] + 0.6, self.feet[2]], point) <= 0.95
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
    /// Remove a player-fired arrow on its first intersected live player this tick.
    /// The first wall or cart hull occludes players farther along the ray.
    pub fn hit_arrows(
        &mut self,
        world: &mut World,
        people: &[(u64, Point)],
    ) -> Vec<(u64, u8, Option<Stack>)> {
        if !self.rules.pvp {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for e in &mut self.entities {
            let Body::Thrown {
                item: 262,
                velocity,
            } = e.body
            else {
                continue;
            };
            if e.health == 0 {
                continue;
            }
            let Some(owner) = self.throwers.get(&e.id).copied() else {
                continue;
            };
            let mut nearest: Option<(f32, u64)> = None;
            for &(who, feet) in people {
                if who == owner {
                    continue;
                }
                let mut enter = 0f32;
                let mut leave = 1f32;
                for i in 0..3 {
                    let low = feet[i] - if i == 1 { 0. } else { 0.3 };
                    let high = feet[i] + if i == 1 { 1.8 } else { 0.3 };
                    if velocity[i].abs() < 0.00001 {
                        if !(low..=high).contains(&e.at[i]) {
                            leave = -1.;
                            break;
                        }
                    } else {
                        let a = (low - e.at[i]) / velocity[i];
                        let b = (high - e.at[i]) / velocity[i];
                        enter = enter.max(a.min(b));
                        leave = leave.min(a.max(b));
                    }
                }
                if enter <= leave && nearest.is_none_or(|(best, _)| enter < best) {
                    nearest = Some((enter, who));
                }
            }
            if let Some((along, who)) = nearest {
                let blocked = arrows::contact(world, e.at, velocity)
                    .is_some_and(|hit| hit.fraction <= along)
                    || self
                        .fleet
                        .cart_intercept(e.at, velocity)
                        .is_some_and(|(_, t)| t <= along);
                if !blocked {
                    e.health = 0;
                    self.throwers.remove(&e.id);
                    let critical = self.drawn_arrows.remove(&e.id).is_some_and(|arrow| arrow.0);
                    hits.push((
                        who,
                        combat::arrow_damage(velocity, critical, self.time ^ e.id),
                        self.alchemy.payloads.remove(&e.id),
                    ));
                }
            }
        }
        self.entities.retain(|e| e.health > 0);
        hits
    }
    /// A transformed pig keeps its ID. Stop following it immediately and
    /// also handle saved rides whose animal or owner has since changed.
    pub(super) fn check_pig_ride(&self, a: &mut Explorer) {
        let Some(Ride::Pig(id)) = a.mount else { return };
        if !self
            .saddles
            .get(&id)
            .is_some_and(|seat| seat.is_some_and(|(owner, _)| owner == a.owner))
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
        self.saddles.retain(|id, _| {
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
            for e in self.entities.iter().filter(|e| e.health > 0) {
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
                } if direction != [0; 3] && super::at(w, at).is_campfire() => {
                    let fire = super::at(w, at);
                    let mut tool = Some(Stack {
                        meta,
                        ..Stack::one(259)
                    });
                    if tool.is_some_and(|s| s.valid())
                        && !fire.is_waterlogged()
                        && !fire.campfire_lit()
                        && self.change(w, at, fire.with_campfire_lit(true))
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
                    item: id @ (325..=327 | 519..=522 | 652),
                    direction,
                    meta,
                } if direction != [0; 3] => {
                    let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                    let bucket = Stack { id, meta, count: 1 };
                    let result = if !bucket.valid() || !bucket.fish_item() && meta != 0 {
                        None
                    } else if bucket.fish_item() {
                        self.release_fish(w, at, bucket)
                    } else {
                        self.use_bucket(w, at, id)
                    };
                    if let Some(result) = result {
                        let limit = crate::item(result).map_or(1, |d| d.limit);
                        if !self.machines.load_dispenser(w, dispenser, result, 0, limit) {
                            self.drop_stack(center(at), Stack::one(result));
                        }
                    } else {
                        // A blocked nozzle must leave the failed bucket
                        // somewhere the player can actually pick it up.
                        let eject = [
                            at,
                            [dispenser[0], dispenser[1] + 1, dispenser[2]],
                            std::array::from_fn(|i| dispenser[i] - direction[i]),
                        ]
                        .into_iter()
                        .find(|q| w.contains_y(q[1]) && !super::at(w, *q).is_solid())
                        .unwrap_or(dispenser);
                        self.drop_stack(center(eject), bucket);
                    }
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
                    if stack == Stack::one(374)
                        && direction != [0; 3]
                        && self.take_honey(w, at, None).is_some()
                    {
                        let dispenser = std::array::from_fn(|i| at[i] - direction[i]);
                        let honey = Stack::one(620);
                        let limit = crate::item(honey.id).unwrap().limit;
                        if !self
                            .machines
                            .load_dispenser(w, dispenser, honey.id, 0, limit)
                        {
                            self.drop_stack(loose_outlet(w, at, direction), honey);
                        }
                        continue;
                    }
                    if stack.id == 359
                        && stack.valid()
                        && direction != [0; 3]
                        && super::at(w, at).bee_home()
                    {
                        let mut tool = Some(stack);
                        if self.shear_home(w, at, None) {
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

    pub(super) fn apply_blast(&mut self, w: &mut World, blast: rustcraft_voxel::machines::Blast) {
        self.apply_blast_from(w, blast, None);
    }

    pub(super) fn apply_blast_from(
        &mut self,
        w: &mut World,
        blast: rustcraft_voxel::machines::Blast,
        charged_creeper: Option<u64>,
    ) {
        self.fleet.ignite_from_blast(w, &blast, self.time);
        let mut trophy = None;
        for entity in &mut self.entities {
            if matches!(entity.body, Body::Drop(s) if s.id == 689) {
                continue;
            }
            let damage = blast.damage(w, entity.at);
            let damage = self
                .horses
                .get_mut(&entity.id)
                .map_or(damage, |h| h.physical_damage(damage));
            let alive = entity.health > 0;
            entity.health = entity
                .health
                .saturating_sub(self.alchemy.damage(entity, entity.shell_damage(damage)));
            // Select one newly killed victim per charged creeper. Rank by ID
            // and blast seed so entity iteration order cannot bias the drop.
            if let Some(source) = charged_creeper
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
        for (&p, &block) in &blast.broken {
            self.conduit_targets.remove(&p);
            self.environment.remove_pale_state(p, block);
            if block.heart().is_some() {
                let roll = crate::mining::HarvestRoll::new(w.seed(), self.time, p);
                if let Some(stack) =
                    roll.product(block, 0, Default::default(), Some(Stack::one(653)))
                {
                    self.drop_stack(center(p), stack);
                }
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
            } else if block.is_campfire() {
                self.release_campfire(p);
            } else if let Some(pot) = self.pot_item(p, block) {
                self.drop_pot(p, pot, block.pot_cracked());
            } else if block.is_head()
                || matches!(block.launch_id(), 4380 | 4381)
                || block.is_shulker_box() && !self.shulker_filled(p)
            {
                self.drop_stack(center(p), Stack::one(block.launch_id()));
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
        self.alchemy.dispenser_damage.clear();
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
        let targets: Vec<_> = if self
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
        {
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
        } else {
            Vec::new()
        };
        for projectile in &mut self.entities {
            let Body::Thrown { mut velocity, item } = projectile.body else {
                continue;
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
            if ice || bottle.is_some_and(|source| source.id != crate::alchemy::BREATH) {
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
            let mut cart = None;
            let mut fire_surface = None;
            let burning = matches!(item, 51 | 377);
            if item == 262 || burning {
                let block = arrows::contact(w, start, velocity);
                cart = cart_ignition::intercept(&self.fleet, start, velocity, block.as_ref());
                if item == 262 {
                    wall = block;
                } else {
                    fire_surface = block;
                }
            }
            if item == 262 {
                // Neither a target behind the cart nor the dragon should
                // take damage before we resolve the nearer hull.
                let distance = velocity.iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
                let steps = (distance * 4.).ceil().clamp(1., 24.) as usize;
                for n in 1..=steps {
                    let t = n as f32 / steps as f32;
                    if cart.is_some_and(|(_, entry)| t >= entry) {
                        break;
                    }
                    if let Some(hit) = &wall
                        && t >= hit.fraction
                    {
                        dest = hit.at;
                        break;
                    }
                    let point = std::array::from_fn(|i| start[i] + velocity[i] * t);
                    if let Some(target) = targets
                        .iter()
                        .find(|p| p.touches(point, self.throwers.get(&projectile.id)))
                    {
                        if target.shell && target.lid.is_none() {
                            // Bounce from the last clear sample. Keep the
                            // arrow's identity, payload and pickup rights.
                            let prior = (n - 1) as f32 / steps as f32;
                            dest = std::array::from_fn(|i| start[i] + velocity[i] * prior);
                            velocity = velocity.map(|d| -0.1 * d);
                        } else {
                            dest = point;
                        }
                        cart = None;
                        wall = None;
                        break;
                    }
                    if self.encounter.dragon.as_mut().is_some_and(|d| {
                        d.hit_at(
                            w.seed(),
                            point,
                            if d.perched() {
                                0
                            } else {
                                u16::from(arrow_damage)
                            },
                        )
                    }) {
                        dest = point;
                        boss_hit = true;
                        cart = None;
                        wall = None;
                        break;
                    }
                }
            }
            if let Some((_, t)) = cart {
                dest = std::array::from_fn(|i| start[i] + velocity[i] * t);
            }
            if item == 262 {
                cart_ignition::heat_arrow(w, projectile, dest);
            }
            if let Some((view, _)) = cart {
                projectile.health = 0;
                let id = projectile.id;
                let owner = self.throwers.remove(&id);
                self.arrow_starts.remove(&id);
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
                    if observer.is_some_and(|o| !o.active) {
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
                    if !self.throwers.contains_key(&projectile.id) {
                        self.alchemy
                            .dispenser_damage
                            .push((projectile.id, arrow_damage));
                    }
                    let drag = if at(w, cell(dest)).is_water() {
                        0.6
                    } else {
                        0.99
                    };
                    velocity = velocity.map(|v| v * drag);
                    velocity[1] -= 0.05;
                } else if !ice && bottle.is_none() && !matches!(item, 51 | 377) {
                    velocity[1] -= 0.025;
                }
                projectile.body = Body::Thrown { velocity, item };
            }
            impacts.push((
                projectile.id,
                item,
                start,
                dest,
                blocked,
                boss_hit,
                arrow_damage,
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
        for (id, item, start, dest, blocked, boss_hit, arrow_damage, lodged, ice, ice_hit) in
            impacts
        {
            let mut alarm = None;
            let mut vegetable = None;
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
                            && ProjectileTarget::new(e, &self.horses).touches(dest, None)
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
                        } else if !ProjectileTarget::new(e, &self.horses)
                            .touches(dest, self.throwers.get(&id))
                        {
                            return false;
                        }
                        if item == 262 && e.closed_shell() {
                            return true;
                        }
                        if kind == Creature::Enderman && matches!(item, 262 | 332 | 344) {
                            wildlife::Brain::dodge(&mut self.brains, e, self.time);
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
                        let damage = self.alchemy.damage(e, e.shell_damage(damage));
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
                            let extra = self.alchemy.damage(e, extra);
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
                        if damage > 0 && e.health == 0 && self.throwers.contains_key(&id) {
                            self.recovery.reward(&mut self.encounter, e, self.time);
                        }
                        if damage > 0
                            && e.health == 0
                            && let Some(owner) = self.throwers.get(&id)
                            && let Body::Creature(kind) | Body::Young(kind @ Creature::Zombie) =
                                e.body
                            && kind.monster()
                        {
                            vegetable = super::loot::vegetable_loot(e, self.time, 0, &self.burning);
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
            // If another shot killed the first target in this same step,
            // the ice ball still shatters at the recorded intersection.
            let hit = hit || ice_hit.is_some();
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

    /// A peer may remove the vehicle after this passenger's own tick.
    pub fn validate_ride(&self, a: &mut Explorer) {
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
                if let Body::Thrown { velocity, item: 51 } = &mut e.body {
                    let delta: Point = std::array::from_fn(|i| e.at[i] - eye[i]);
                    let t: f32 = delta.iter().zip(aim.direction).map(|(d, v)| d * v).sum();
                    if (0.0..reach).contains(&t)
                        && (0..3)
                            .map(|i| (delta[i] - t * aim.direction[i]).powi(2))
                            .sum::<f32>()
                            < 0.85
                    {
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
