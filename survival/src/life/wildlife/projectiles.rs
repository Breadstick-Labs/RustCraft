//! Resolve creature interactions after every member of the group has decided.
use super::*;
use crate::life::mechanisms::cart_ignition;
use brain::Focus;

pub(super) enum Action {
    Snow(Point),
    Summon(Mob, Focus),
    Awaken(u64, Cell),
    Sunder(Cell, bool),
    Roar(Point),
    Fangs(Point, Point),
    Dye(u64),
    Mirror(u64),
    Blind(u64),
    Nest(u64),
    Wake(Cell),
    Hiss(u64),
    Burrow(u64, Cell),
    Drop(Point, Stack),
    Blast(u64, Cell, u8),
    Strike(u64, Mob),
    Eat(u64, u64),
    Sting(Mob, Mob),
    Missile(Point, Point, bool, u64),
    Shot(Point, Point, ShotKind, u64),
    BeeSting(u64, u64),
    Bullet(Point, Observer),
    Potion(Point, Point, Stack, u64),
}

impl Brain {
    pub(super) fn attack(&mut self, w: &mut World, s: &Senses, actions: &mut Vec<Action>) {
        use Creature::*;
        let me = s.me;
        if s.now < self.next_attack {
            return;
        }
        match self.plan.focus {
            Some(Focus::Creature(id)) => {
                let Some(other) = s.neighbors().find(|m| m.id == id) else {
                    return;
                };
                if matches!(me.kind, IronGolem | PolarBear) {
                    let reaches = if me.kind == PolarBear {
                        me.bite_reaches(other.at, other.height(), other.radius())
                    } else {
                        me.reaches(other.at, other.height(), other.radius() * 2.)
                    };
                    if !me.young
                        && self.plan.goal == Goal::Pursue
                        && self.plan.until == s.now + 1
                        && reaches
                        && terrain::archer_sight(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.release = Some((s.now, above(other.at, other.eye_height() - 1.62)));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if me.cube_size().is_some() {
                    if me.cube_damage() > 0
                        && other.kind == IronGolem
                        && me.overlaps(other)
                        && terrain::archer_sight(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.release = Some((s.now, other.at));
                        self.next_attack = s.now + 10;
                    }
                    return;
                }
                if me.tusked() {
                    if me.reaches(other.at, other.height(), other.radius() * 2.)
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.tusk_hit(s.now, me.young, other.at);
                    }
                    return;
                }
                if me.kind == Axolotl {
                    let reach = me.radius() + other.radius() + 0.83;
                    if dist(me.at, other.at) <= reach * reach
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height() * 0.75),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.strike = Some((s.now, other.at));
                        self.next_attack = s.now + 21;
                    }
                    return;
                }
                if me.kind == Frog {
                    if !me.young
                        && frogs::prey(&other)
                        && dist(me.at, other.at) < 2.5 * 2.5
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Eat(me.id, id));
                        self.strike = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if matches!(me.kind, Cat | Ocelot) {
                    if self.plan.goal == Goal::Pursue
                        && me.claw_reaches(other)
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.release = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if me.kind == Wolf {
                    if self.plan.goal == Goal::Pursue
                        && me.bite_reaches(other.at, other.height(), other.radius())
                        && clear_line(
                            w,
                            above(me.at, me.eye_height()),
                            above(other.at, other.eye_height()),
                        )
                    {
                        actions.push(Action::Strike(id, me));
                        self.release = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if self.pursuit.is_some() {
                    if !self
                        .pursuit
                        .as_ref()
                        .is_some_and(|h| h.permits_contact(s.now))
                    {
                        return;
                    }
                    if dist(me.at, other.at) < 2.3
                        && clear_line(w, above(me.at, 0.65), above(other.at, 0.65))
                    {
                        actions.push(Action::Strike(id, me));
                        self.strike = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                        self.record_contact(s.now);
                    }
                }
            }
            Some(Focus::Player(_)) | None => {}
        }
    }
}

impl Life {
    pub(super) fn step_missiles(&mut self, w: &mut World, players: &[Observer]) {
        self.flights(w, players, false);
    }
    // Spells resolve before the world's splash and blast pass. Ordinary
    // missiles remain in the wildlife pass with the usual collision snapshot.
    pub(in crate::life) fn step_spells(&mut self, w: &mut World, players: &[Observer]) {
        self.flights(w, players, true);
    }
    fn flights(&mut self, w: &mut World, players: &[Observer], spells: bool) {
        use arrows::flight::{BodyHit, Flight, Sweep};
        let selected = |e: &Entity| match e.body {
            Body::Shot {
                kind: ShotKind::Fangs | ShotKind::DragonFireball,
                ..
            } => false,
            Body::Shot {
                kind:
                    ShotKind::WindCharge
                    | ShotKind::SmallFireball
                    | ShotKind::Fireball
                    | ShotKind::Skull
                    | ShotKind::BlueSkull
                    | ShotKind::Potion,
                ..
            } => spells,
            Body::Shot { .. } | Body::Missile { .. } => !spells,
            _ => false,
        };
        if !self.entities.iter().any(selected) {
            return;
        }
        let night = self.night();
        let bodies: Vec<_> = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| {
                Some((
                    Mob::snapshot(e, &self.environment, night, self.time)?,
                    e.lid(),
                ))
            })
            .collect();
        let mut hits = Vec::new();
        let mut knots = Vec::new();
        let mut cart_hits = Vec::new();
        let mut skulls = Vec::new();
        let mut effects = Vec::new();
        for e in self.entities.iter_mut().filter(|e| selected(e)) {
            let (mut velocity, arrow, shot) = match e.body {
                Body::Missile { velocity, arrow } => (velocity, arrow, None),
                Body::Shot { kind, velocity } => (velocity, false, Some(kind)),
                _ => continue,
            };
            let hostile = arrow || shot.is_some();
            let spit = shot == Some(ShotKind::Spit);
            let mut flight = self.arrow_flights.remove(&e.id).unwrap_or_else(|| Flight {
                source: self
                    .apiary
                    .shooters
                    .get(&e.id)
                    .map(|&id| (id, Creature::Skeleton)),
                ..Flight::default()
            });
            // An unconsumed contact means its avatar left before taking
            // its turn. Never replay the shot on a later actor or tick.
            let lifetime = if hostile { 1200 } else { 100 };
            if e.age > lifetime
                || e.health == 0
                || ((spells || spit || !hostile) && self.rules.difficulty == Difficulty::Peaceful)
                || flight.pending.is_some()
                || (shot.is_some() && flight.source.is_none())
                || (spit
                    && !flight.source.is_some_and(|(id, kind)| {
                        matches!(kind, Creature::Llama | Creature::TraderLlama)
                            && bodies.iter().any(|(m, _)| m.id == id && m.kind == kind)
                    }))
                || (shot == Some(ShotKind::Potion)
                    && !self.alchemy.payloads.get(&e.id).is_some_and(|s| {
                        matches!(
                            crate::alchemy::Formula::read(*s),
                            Some((_, crate::alchemy::Delivery::Splash))
                        )
                    }))
                || velocity.iter().any(|d| !d.is_finite() || d.abs() > 8.)
            {
                self.alchemy.payloads.remove(&e.id);
                e.health = 0;
                continue;
            }
            if !active(e.at, players) {
                if hostile || flight.source.is_some() {
                    self.arrow_flights.insert(e.id, flight);
                }
                continue;
            }
            let start = e.at;
            let shot_step = shot.map(|kind| {
                let (segment, next) = kind.step(velocity, at(w, cell(start)).is_water());
                velocity = segment;
                (kind, next)
            });
            let wall = if spit {
                arrows::spit_contact(w, start, velocity)
            } else {
                if !hostile {
                    velocity = ShotKind::IceBall
                        .step(velocity, at(w, cell(start)).is_water())
                        .0;
                }
                arrows::contact(w, start, velocity)
            };
            let mut sweep = Sweep::new(start, velocity, e.age, wall.as_ref());
            if !hostile || spit {
                sweep.thrown();
            }
            if hostile || flight.source.is_some() {
                for p in players
                    .iter()
                    .filter(|p| p.active && p.vulnerable && flight.deflected != Some(p.owner))
                {
                    // Older checkpoints could begin a nameless shot inside
                    // the source. Leave the launch volume before contact.
                    if flight.source.is_none()
                        && e.age == 0
                        && combat::contact(start, [0.; 3], p.feet, 0.3, 1.8).is_some()
                    {
                        continue;
                    }
                    sweep.test(BodyHit::Player(p.owner), p.feet, 0.3, 1.8);
                }
            }
            for &(m, lid) in &bodies {
                if hostile {
                    if flight.bounced == Some(m.id)
                        || (flight.bounced.is_none()
                            && flight.source.is_some_and(|(id, kind)| {
                                id == m.id
                                    || (kind == Creature::Skeleton
                                        && m.kind == Creature::SkeletonHorse
                                        && self
                                            .horses
                                            .get(&m.id)
                                            .is_some_and(|h| h.jockey == Some(id)))
                            })
                            && !(spells && flight.deflected.is_some()))
                    {
                        continue;
                    }
                    if m.kind == Creature::Bee
                        && !bodies
                            .iter()
                            .any(|(b, _)| flight.source.is_some_and(|(id, _)| b.id == id))
                    {
                        continue;
                    }
                } else if flight.source.map_or(!m.threat, |(id, _)| id == m.id) {
                    continue;
                }
                sweep.test(BodyHit::Creature(m.id), m.at, m.radius(), m.height());
                if let Some(lid) = lid {
                    sweep.test(BodyHit::Creature(m.id), lid, 0.5, 1.);
                }
            }
            let cart =
                if arrow || matches!(shot, Some(ShotKind::Fireball | ShotKind::SmallFireball)) {
                    sweep.cart(&self.fleet)
                } else {
                    None
                };
            let dest = sweep.point();
            if arrow {
                cart_ignition::heat_arrow(w, e, dest);
            }
            e.at = dest;
            if !spells && let Some(post) = leads::crossed_knot(&self.leads, w, start, e.at) {
                knots.push(post);
                e.health = 0;
                continue;
            }
            if let Some(view) = cart {
                if arrow {
                    cart_hits.push(cart_ignition::Hit::arrow(
                        view,
                        velocity,
                        e.fleece != 0,
                        combat::arrow_damage(velocity, false, 0),
                    ));
                } else {
                    if view.kind == rustcraft_voxel::vehicles::VehicleKind::TntCart {
                        cart_hits.push(cart_ignition::Hit::Ignite(view.id, None));
                    }
                    if shot == Some(ShotKind::Fireball) {
                        effects.push((shot, e.at));
                    }
                }
                self.apiary.shooters.remove(&e.id);
                e.health = 0;
                continue;
            }
            // Return the whole shot before exploding, igniting, shattering
            // or applying the payload. Wind charges are not reflected.
            if hostile
                && shot != Some(ShotKind::WindCharge)
                && let Some(BodyHit::Creature(id)) = sweep.hit
                && bodies
                    .iter()
                    .any(|(m, _)| m.id == id && m.kind == Creature::Breeze)
            {
                flight.bounced = Some(id);
                e.body = match shot {
                    Some(kind) => Body::Shot {
                        kind,
                        velocity: velocity.map(|v| -v),
                    },
                    None => Body::Missile {
                        velocity: velocity.map(|v| -v),
                        arrow,
                    },
                };
                self.arrow_flights.insert(e.id, flight);
                continue;
            }
            if spells && (wall.is_some() || sweep.hit.is_some()) {
                match shot {
                    Some(ShotKind::Potion) => {
                        self.impacts.push(Impact {
                            projectile: e.id,
                            item: 373,
                            at: e.at,
                            owner: None,
                        });
                        e.health = 0;
                        continue;
                    }
                    Some(ShotKind::Skull | ShotKind::BlueSkull) => {
                        skulls.push((e.at, shot == Some(ShotKind::BlueSkull), sweep.hit))
                    }
                    Some(ShotKind::Fireball | ShotKind::WindCharge) => effects.push((shot, e.at)),
                    Some(ShotKind::SmallFireball) if sweep.hit.is_none() => {
                        let impact = std::array::from_fn(|i| e.at[i] - velocity[i] * 0.01);
                        effects.push((shot, impact));
                    }
                    _ => {}
                }
            }
            match sweep.hit {
                Some(BodyHit::Player(_)) if !hostile => e.health = 0,
                Some(BodyHit::Player(owner)) => {
                    if let Some(kind) = shot {
                        e.body = Body::Shot { kind, velocity };
                    }
                    flight.ready = true;
                    flight.pending = Some((self.time, owner));
                    self.arrow_flights.insert(e.id, flight);
                }
                Some(BodyHit::Creature(id))
                    if (arrow || shot == Some(ShotKind::Trident))
                        && bodies.iter().any(|(m, lid)| {
                            m.id == id && m.kind == Creature::Shulker && lid.is_none()
                        }) =>
                {
                    // Leave room for the next tick's widening contact margin.
                    let speed = velocity
                        .iter()
                        .map(|v| v.abs())
                        .fold(0.0_f32, f32::max)
                        .max(0.001);
                    let before = (sweep.fraction() - 0.051 / speed).max(0.);
                    e.at = std::array::from_fn(|i| start[i] + velocity[i] * before);
                    let velocity = arrows::flight::advance(w, e.at, velocity.map(|v| -0.1 * v));
                    e.body = match shot {
                        Some(kind) => Body::Shot { kind, velocity },
                        None => Body::Missile { velocity, arrow },
                    };
                    self.arrow_flights.insert(e.id, flight);
                }
                Some(BodyHit::Creature(id)) => {
                    hits.push((id, arrow, shot, flight, velocity));
                    e.health = 0;
                }
                None if wall.is_some() => {
                    if (arrow || shot == Some(ShotKind::Trident))
                        && let Some(hit) = wall
                    {
                        crate::life::village::projectile(
                            &mut self.notes,
                            self.time,
                            w,
                            hit.support,
                            hit.at,
                            velocity,
                        );
                        self.environment.hit_chorus(w, self.time, hit.support);
                        self.lodged_arrows.push(hit.lodge(e, false));
                    }
                    e.health = 0;
                }
                None => {
                    if let Some((kind, next)) = shot_step {
                        self.arrow_flights.insert(e.id, flight);
                        e.body = Body::Shot {
                            kind,
                            velocity: next,
                        };
                        continue;
                    }
                    if arrow {
                        self.arrow_flights.insert(e.id, flight);
                        velocity = arrows::flight::advance(w, start, velocity);
                    } else if flight.source.is_some() {
                        self.arrow_flights.insert(e.id, flight);
                    }
                    e.body = Body::Missile { velocity, arrow };
                }
            }
        }
        for hit in cart_hits {
            hit.apply(self, w);
        }
        for post in knots {
            self.cut_knot(post);
        }
        for (id, arrow, shot, flight, velocity) in hits {
            let hostile = arrow || shot.is_some();
            let Some(e) = self
                .entities
                .iter_mut()
                .find(|e| e.id == id && e.health > 0)
            else {
                continue;
            };
            let Some(me) = Mob::snapshot(e, &self.environment, night, self.time) else {
                continue;
            };
            if e.linked_creaking() {
                continue;
            }
            if !hostile {
                if self.families.launch_cube(e, velocity, 1., 0.5) {
                    continue;
                }
                if me.kind == Creature::Shulker {
                    continue;
                }
                let [x, y, z] = e.at;
                let push = 0.35 / velocity[0].hypot(velocity[2]).max(0.5);
                e.displace(
                    w,
                    [x + velocity[0] * push, y, z + velocity[2] * push],
                    false,
                );
                if let Some((source, Creature::SnowGolem)) = flight.source
                    && (me.archer() || me.hunter() || me.salvo() || me.kind == Creature::Creeper)
                {
                    self.brains
                        .entry(id)
                        .or_insert_with(|| Brain::new(me, self.time))
                        .defend = Some((source, self.time + 200));
                }
                if me.kind != Creature::Blaze {
                    continue;
                }
            }
            if e.charging()
                || (e.wither_armor()
                    && (arrow || matches!(shot, Some(ShotKind::WindCharge | ShotKind::Trident))))
                || me.kind == Creature::Wither
                    && flight
                        .source
                        .is_some_and(|(_, k)| splash::conditions::undead(k))
            {
                continue;
            }
            if hostile && me.kind == Creature::Enderman {
                Brain::dodge(&mut self.brains, e, self.time);
                continue;
            }
            if shot == Some(ShotKind::SmallFireball)
                && (me.kind.fireproof() || self.alchemy.fireproof(id))
            {
                continue;
            }
            let amount = if shot == Some(ShotKind::Fireball)
                && me.kind == Creature::Ghast
                && flight.deflected.is_some()
            {
                u8::MAX
            } else if let Some(kind) = shot {
                kind.damage(velocity)
            } else if arrow {
                combat::arrow_damage(velocity, false, 0)
            } else {
                3
            };
            if self
                .families
                .launch_cube(e, velocity, f32::from(amount.max(1)), 0.5)
            {
                if matches!(shot, Some(ShotKind::SmallFireball | ShotKind::Fireball)) {
                    self.families.prime_cube(id, 120);
                }
                continue;
            }
            let (raw, fresh) =
                combat::creature_impact(&mut self.creature_recovery, id, self.time, amount);
            let raw = self.recovery.protect(id, raw);
            let raw = self
                .horses
                .get_mut(&id)
                .map_or(raw, |h| h.physical_damage(raw));
            let damage = self.alchemy.damage(e, e.physical_damage(raw));
            if hostile && Brain::axolotl_impact(&mut self.brains, w, e, self.time, damage) {
                self.alchemy.grant_regeneration(e.id, 200);
            }
            if hostile && fresh && damage > 0 {
                let [x, _, z] = velocity;
                let scale = 0.4 / x.hypot(z).max(0.001);
                Brain::hit_motion(
                    &mut self.brains,
                    w,
                    e,
                    self.time,
                    [x * scale, z * scale],
                    damage >= e.health,
                );
            }
            e.health = e.health.saturating_sub(damage);
            if !hostile || damage == 0 {
                continue;
            }
            if shot == Some(ShotKind::SmallFireball) {
                let until = self.burning.entry(id).or_default();
                *until = (*until).max(self.time + 100);
            }
            let point = e.at;
            if matches!(shot, Some(ShotKind::Skull | ShotKind::BlueSkull)) {
                if e.health == 0 {
                    if let Some((source, Creature::Wither)) = flight.source {
                        self.heal_crown(source);
                    }
                    self.rose(w, point);
                    continue;
                } else if !matches!(me.kind, Creature::Wither | Creature::WitherSkeleton) {
                    self.flowers
                        .skull_mobs
                        .skull(id, self.time, self.rules.difficulty);
                }
            }
            if e.health == 0 {
                if arrow && me.kind == Creature::Creeper {
                    let disc = 2256 + (mix(w.seed() ^ self.time ^ id) % 11) as u16;
                    self.drop_stack(point, Stack::one(disc));
                }
                continue;
            }
            if let Some(dose) = flight.coating() {
                self.alchemy.apply_coating(id, me.kind, dose);
            }
            if let Some((source, _)) = flight.source {
                if me.kind == Creature::PolarBear {
                    self.warn_bears(me, brain::Focus::Creature(source), point);
                } else if me.kind == Creature::Wolf {
                    self.warn_pack(me, brain::Focus::Creature(source), point);
                } else if me.kind == Creature::Bee {
                    self.alarmed_by_mob(point, source);
                } else if matches!(
                    me.kind,
                    Creature::Llama | Creature::TraderLlama | Creature::WanderingTrader
                ) {
                    self.protect_caravan(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::Dolphin {
                    self.warn_pod(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::IronGolem {
                    self.provoke_guardian(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::Armadillo {
                    self.startle_shell(me.id, brain::Focus::Creature(source));
                } else if me.kind == Creature::Hoglin {
                    self.warn_herd(me, source);
                } else if me.archer() || me.hunter() || me.salvo() || me.kind == Creature::Creeper {
                    let brain = self
                        .brains
                        .entry(id)
                        .or_insert_with(|| Brain::new(me, self.time));
                    brain.defend = Some((source, self.time + 200));
                }
            }
            if fresh && matches!(me.kind, Creature::Skeleton | Creature::SkeletonHorse) {
                self.sync_jockeys();
            }
        }
        for (point, blue, hit) in skulls {
            let blast = self.machines.detonate(w, cell(point), 1, self.time);
            self.apply_blast_from(w, blast, mechanisms::BlastSource::Skull(hit));
            if blue {
                self.sunder(w, cell(point), true);
            }
        }
        for (kind, point) in effects {
            match kind {
                Some(ShotKind::WindCharge) => self.burst(w, point, players),
                Some(ShotKind::Fireball) => {
                    let blast = self.machines.detonate(w, cell(point), 1, self.time);
                    self.apply_blast_from(w, blast, mechanisms::BlastSource::BlockOrMob);
                }
                Some(ShotKind::SmallFireball) if at(w, cell(point)) == Block::Air => {
                    self.change(w, cell(point), Block::Fire);
                }
                _ => {}
            }
        }
    }

    pub(super) fn resolve_actions(&mut self, w: &mut World, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Roar(at) => self.waves.roar(at),
                Action::Summon(me, focus) => self.summon(w, me, focus),
                Action::Fangs(origin, target) => self.waves.fangs(w, self.time, origin, target),
                Action::Dye(id) => {
                    if let Some(e) = self.entities.iter_mut().find(|e| {
                        e.id == id
                            && e.health > 0
                            && matches!(
                                e.body,
                                Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
                            )
                            && e.fleece & 15 == 11
                    }) {
                        e.fleece = (e.fleece & !15) | 14;
                    }
                }
                Action::Mirror(id) => self.alchemy.apply_coating(
                    id,
                    Creature::Illusioner,
                    crate::alchemy::Dose {
                        effect: crate::alchemy::Effect::Invisibility,
                        ticks: 1200,
                        amplifier: 0,
                        splash: false,
                    },
                ),
                Action::Blind(id) => self.afflictions.blind(id, self.time),
                Action::Nest(id) => self.lay_clutch(w, id),
                Action::Bullet(origin, target) => self.launch_bullet(origin, target),
                Action::Eat(frog, prey) => self.eat_cube(w, frog, prey),
                Action::Sting(target, source) => self.sting(target, source),
                Action::Strike(id, attacker) => {
                    if attacker.kind == Creature::Wolf
                        && attacker.owner.is_some()
                        && let Some(root) = self.brains.get(&id).and_then(Brain::heart)
                    {
                        self.environment
                            .linked_creaking_hit(w, self.time, self.world_time(), root);
                    }
                    self.creature_strike(w, id, attacker)
                }
                Action::Hiss(id) => {
                    if let Some(brain) = self.brains.get_mut(&id)
                        && brain.kind == Creature::Cat
                    {
                        brain
                            .attention
                            .get_or_insert_with(Default::default)
                            .hiss_until = Some(self.time + 8);
                    }
                }
                Action::Wake([x, y, z]) => {
                    // Search loaded stone only. A group alarm must not trigger
                    // one terrain search per ally or recursively wake a cave.
                    for radius in 0_i32..=10 {
                        let mut woke = false;
                        for dx in -radius..=radius {
                            for dz in -radius..=radius {
                                if dx.abs().max(dz.abs()) != radius {
                                    continue;
                                }
                                for dy in -5..=5 {
                                    let p = [x + dx, y + dy, z + dz];
                                    if w.loaded_block(p).and_then(Block::infested_host).is_some()
                                        && self.change(w, p, Block::Air)
                                    {
                                        self.release_silverfish(p);
                                        woke = true;
                                    }
                                }
                            }
                        }
                        if woke {
                            break;
                        }
                    }
                }
                Action::Burrow(id, [x, y, z]) => {
                    if self.entities.iter().any(|e| e.id == id && e.health > 0) {
                        for p in [
                            [x + 1, y, z],
                            [x - 1, y, z],
                            [x, y, z + 1],
                            [x, y, z - 1],
                            [x, y - 1, z],
                            [x, y + 1, z],
                        ] {
                            if let Some(occupied) = w.loaded_block(p).and_then(Block::infested)
                                && self.change(w, p, occupied)
                            {
                                self.entities.retain(|e| e.id != id);
                                break;
                            }
                        }
                    }
                }
                Action::Snow(feet) => self.trail_snow(w, feet),
                Action::Awaken(id, point) => {
                    let blast = self.machines.detonate(w, point, 7, self.time);
                    self.apply_blast_from(w, blast, mechanisms::BlastSource::BlockOrMob);
                    if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                        e.health = Creature::Wither.max_hp();
                        e.fleece = 0;
                    }
                }
                Action::Sunder(point, blue) => self.sunder(w, point, blue),
                Action::Blast(id, point, power) => {
                    // Self-detonation consumes the source without a combat drop.
                    self.entities.retain(|e| {
                        if e.id == id {
                            self.alchemy.detonation(e);
                            false
                        } else {
                            true
                        }
                    });
                    let blast = self.machines.detonate(w, point, power, self.time);
                    let charged = self.charged_creepers.contains(&id).then_some(id);
                    use mechanisms::BlastSource;
                    self.apply_blast_from(
                        w,
                        blast,
                        charged.map_or(BlastSource::BlockOrMob, BlastSource::Charged),
                    );
                }
                Action::Drop(point, stack) => self.drop_stack(point, stack),
                Action::BeeSting(bee, target) => self.sting_attacker(w, bee, target),
                Action::Missile(point, velocity, _, shooter)
                | Action::Potion(point, velocity, _, shooter)
                | Action::Shot(point, velocity, _, shooter) => {
                    let Some(Body::Creature(kind) | Body::Young(kind)) = self
                        .entities
                        .iter()
                        .find(|e| e.id == shooter && e.health > 0)
                        .map(|e| e.body)
                    else {
                        continue;
                    };
                    let body = match action {
                        Action::Missile(_, _, arrow, _) => Body::Missile { velocity, arrow },
                        Action::Potion(..) => Body::Shot {
                            velocity,
                            kind: ShotKind::Potion,
                        },
                        Action::Shot(_, _, kind, _) => Body::Shot { velocity, kind },
                        _ => unreachable!(),
                    };
                    self.entity(point, body, 1);
                    let id = self.entities.last().unwrap().id;
                    if let Action::Potion(_, _, stack, _) = action {
                        self.alchemy.payloads.insert(id, stack);
                    }
                    self.arrow_flights.insert(
                        id,
                        arrows::flight::Flight {
                            source: Some((shooter, kind)),
                            ..Default::default()
                        },
                    );
                    if kind == Creature::Skeleton && !self.apiary.flight.is_empty() {
                        self.apiary.shooters.insert(id, shooter);
                    }
                }
            }
        }
    }
}
