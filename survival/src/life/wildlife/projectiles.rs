//! Resolve creature interactions after every member of the group has decided.
use super::*;
use crate::life::mechanisms::{TargetHit, cart_ignition};
use brain::Focus;
use rustcraft_voxel::machines::Blast;

pub(super) enum Action {
    Rally(u64, Cell),
    CallPigmen(Mob, u64, Point),
    Engage(u64, Focus),
    Snow(Point),
    Sneeze(Point),
    Summon(Mob),
    Awaken(u64, Cell),
    Sunder(Cell, bool),
    Roar(Point, u64),
    Ravage(Point, bool),
    Fangs(Mob, Point),
    Dye(u64),
    Mirror(u64),
    Blind(u64),
    Nest(u64),
    Wake(Cell, u64),
    Hiss(u64),
    Burrow(u64, Cell),
    Drop(Point, Stack),
    Blast(u64, Point, u8),
    Strike(u64, Mob),
    Eat(u64, u64),
    Sting(Mob, Mob),
    Missile(Point, Point, bool, u64),
    Shot(Point, Point, ShotKind, u64),
    BeeSting(u64, u64),
    Bullet(Point, Observer, u64),
    Potion(Point, Point, Stack, u64),
}

impl Brain {
    pub(super) fn attack(
        &mut self,
        w: &mut World,
        s: &Senses,
        actions: &mut Vec<Action>,
        mounted: bool,
    ) {
        use Creature::*;
        let me = s.me;
        if self.spear_strikes(s, actions) || s.now < self.next_attack {
            return;
        }
        match self.plan.focus {
            Some(Focus::Creature(id)) => {
                let Some(other) = s.neighbors().find(|m| m.id == id) else {
                    return;
                };
                if matches!(me.kind, IronGolem | PolarBear | Panda) {
                    let reaches = if me.kind != IronGolem {
                        me.bite_reaches(other.at, other.height(), other.radius())
                    } else {
                        me.reaches(other.at, other.height(), other.radius() * 2.)
                    };
                    if (!me.young || me.kind == Panda)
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
                        if me.kind == Panda {
                            self.finish_panda_bite(me.form.coat());
                        }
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
                if me.kind == Fox {
                    self.fox_bite(w, s, other, actions);
                    return;
                }
                if matches!(me.kind, Cat | Ocelot) {
                    if self.plan.goal == Goal::Pursue && me.claw_contact(w, other) {
                        actions.push(Action::Strike(id, me));
                        self.release = Some((s.now, other.at));
                        self.next_attack = s.now + 20;
                    }
                    return;
                }
                if me.kind == Wolf || me.killer_rabbit() && other.kind == Wolf {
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
                    let hit = if me.kind == Vex {
                        self.plan.goal == Goal::Pursue
                            && me.vex_reaches(other.at, other.radius(), other.height())
                    } else {
                        // The seat alone puts the two sets of feet farther
                        // apart than the on-foot limit. Require body overlap in Y.
                        let reaches = if mounted && me.kind == Vindicator {
                            me.mounted_reach(other.at, other.height(), other.radius())
                        } else {
                            dist(me.at, other.at) < 2.3
                        };
                        reaches && clear_line(w, above(me.at, 0.65), above(other.at, 0.65))
                    };
                    if hit {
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

// Raider arrows still inflict damage and knockback. Intercepting an
// ally's shot must not replace the victim's target with the shooter.
fn raider_crossfire(shooter: Creature, victim: Creature) -> bool {
    use Creature::*;
    matches!(shooter, Pillager | Illusioner)
        && matches!(
            victim,
            Pillager | Vindicator | Evoker | Illusioner | Witch | Ravager
        )
}

impl arrows::flight::Flight {
    // Keep the original caster for the flight record. A player's return
    // takes over attack attribution without turning this into a thrown item.
    pub(in crate::life) fn return_fireball(
        &mut self,
        w: &mut World,
        from: Point,
        at: Point,
        owner: u64,
    ) -> bool {
        if self.pending.is_some() || !terrain::loaded_sight(w, from, at) {
            return false;
        }
        self.deflected = Some(owner);
        self.bounced = None;
        self.shell = None;
        true
    }

    pub(in crate::life) fn spell_owner(self, shot: Option<ShotKind>) -> Option<u64> {
        match shot {
            Some(ShotKind::Fireball) => self.deflected,
            Some(ShotKind::WindCharge) => self.wind_owner(),
            _ => None,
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
        enum ImpactEffect {
            Fireball(Point, Option<u64>),
            Flame(Point, bool),
            Wind(wind::Burst),
        }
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
            let portable = flight.wind.is_some()
                && shot == Some(ShotKind::WindCharge)
                && flight.source.is_none();
            let mechanical = flight.mechanical_fire
                && shot == Some(ShotKind::SmallFireball)
                && flight.source.is_none();
            if (flight.mechanical_fire && !mechanical)
                || e.age > lifetime
                || e.health == 0
                || ((spells || spit || !hostile)
                    && !portable
                    && !mechanical
                    && self.rules.difficulty == Difficulty::Peaceful)
                || (flight.wind.is_some() && !portable)
                || flight.pending.is_some()
                || (flight.crossed.is_some()
                    && (shot != Some(ShotKind::WindCharge) || flight.source.is_some()))
                || (shot.is_some()
                    && flight.source.is_none()
                    && !portable
                    && !mechanical
                    && flight.crossed.is_none())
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
            if !(active(e.at, players) || visible_and_loaded(w, e.at, players)) {
                if hostile || flight.source.is_some() || flight.bounced.is_some() {
                    self.arrow_flights.insert(e.id, flight);
                }
                continue;
            }
            let start = e.at;
            let fireball = matches!(shot, Some(ShotKind::SmallFireball | ShotKind::Fireball));
            // Active shots can restore their own column after a restart.
            // Their projected segment must not bring in the next one.
            let in_water = at(w, cell(start)).is_water();
            let shot_step = shot.map(|kind| {
                let (segment, next) = kind.step(velocity, in_water);
                velocity = segment;
                (kind, next)
            });
            if !hostile {
                velocity = ShotKind::IceBall.step(velocity, in_water).0;
            }
            let gate = if shot == Some(ShotKind::WindCharge) {
                flight.wind_gate(w, e, velocity)
            } else {
                None
            };
            let segment = gate.as_ref().map_or(velocity, |(_, v)| *v);
            let wall = if spit {
                arrows::spit_contact(w, start, velocity)
            } else if arrow || fireball {
                arrows::loaded_contact(w, start, velocity)
            } else {
                arrows::contact(w, start, segment)
            };
            let mut sweep = Sweep::new(start, segment, e.age, wall.as_ref());
            if !hostile || spit {
                sweep.thrown();
            }
            if hostile || flight.source.is_some() {
                for p in players
                    .iter()
                    .filter(|p| p.active && p.vulnerable && flight.deflected != Some(p.owner))
                {
                    if flight
                        .spell_owner(shot)
                        .is_some_and(|owner| p.position_only || p.owner == owner || !self.rules.pvp)
                    {
                        continue;
                    }
                    // Older checkpoints could begin a nameless shot inside
                    // the source. Leave the launch volume before contact.
                    if flight.source.is_none()
                        && !portable
                        && !mechanical
                        && e.age == 0
                        && combat::contact(start, [0.; 3], p.feet, 0.3, p.height).is_some()
                    {
                        continue;
                    }
                    sweep.test(BodyHit::Player(p.owner), p.feet, 0.3, p.height);
                }
            }
            for &(m, lid) in &bodies {
                if hostile || flight.bounced.is_some() {
                    if flight.bounced == Some(m.id)
                        || (flight.bounced.is_none()
                            && flight.source.is_some_and(|(id, kind)| {
                                id == m.id
                                    || self
                                        .jockeys
                                        .iter()
                                        .any(|j| j.rider == id && j.mount == m.id)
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
                        && !portable
                        && !mechanical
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
            let cart = if arrow || fireball {
                sweep.cart(&self.fleet)
            } else {
                None
            };
            if let Some((departure, _)) = gate
                && wall.is_none()
                && sweep.hit.is_none()
            {
                self.wind_departures.push(departure);
                self.apiary.shooters.remove(&e.id);
                e.health = 0;
                continue;
            }
            let dest = sweep.point();
            if !spells {
                // The swept shaft can clip a loop on the last loaded fence.
                // Rechecking that post's connections would fetch neighbors.
                let knot = if arrow {
                    leads::knot_hit(&self.leads, start, segment, sweep.fraction()).map(|(p, _)| p)
                } else {
                    leads::crossed_knot(&self.leads, w, start, dest)
                };
                if let Some(post) = knot {
                    knots.push(post);
                    e.at = dest;
                    e.health = 0;
                    continue;
                }
            }
            if (arrow || fireball) && cart.is_none() && sweep.hit.is_none() {
                // An unobstructed endpoint can round into the next column
                // even when the ray reaches that face just beyond this step.
                let stop = wall.as_ref().map_or_else(|| cell(dest), |hit| hit.support);
                if w.loaded_block(stop).is_none() {
                    self.apiary.shooters.remove(&e.id);
                    e.health = 0;
                    continue;
                }
            }
            if arrow {
                cart_ignition::heat_arrow(w, self.environment.weather, e, dest);
            }
            e.at = dest;
            if let Some(view) = cart {
                if arrow {
                    cart_hits.push(cart_ignition::Hit::arrow(
                        view,
                        velocity,
                        e.form.fire_ticks() != 0,
                        flight.bow.damage(velocity, false, 0),
                    ));
                } else {
                    if view.kind == rustcraft_voxel::vehicles::VehicleKind::TntCart {
                        cart_hits.push(cart_ignition::Hit::Ignite(view.id, None));
                    }
                    if shot == Some(ShotKind::Fireball) {
                        effects.push(ImpactEffect::Fireball(e.at, flight.deflected));
                    }
                }
                self.apiary.shooters.remove(&e.id);
                e.health = 0;
                continue;
            }
            if (fireball || arrow && e.form.fire_ticks() > 0)
                && sweep.hit.is_none()
                && let Some(hit) = &wall
            {
                // Resolve the face before a direct hit can remove TNT.
                if shot == Some(ShotKind::SmallFireball)
                    && let Some(site) = hit.adjacent(w, velocity)
                {
                    // Keep the exact neighboring cell even near the world limit.
                    effects.push(ImpactEffect::Flame(site.map(|v| v as f32), mechanical));
                }
                self.environment.burning_impact(
                    w,
                    self.time,
                    hit.support,
                    &mut self.machines,
                    mechanical || self.rules.mob_griefing || flight.spell_owner(shot).is_some(),
                );
            }
            // Return the whole shot before exploding, igniting, shattering
            // or applying the payload. Wind charges are not reflected.
            if shot != Some(ShotKind::WindCharge)
                && let Some(BodyHit::Creature(id)) = sweep.hit
                && bodies
                    .iter()
                    .any(|(m, _)| m.id == id && m.kind == Creature::Breeze)
            {
                let mut velocity = flight.reflect(id, velocity);
                // Arrows and tridents integrate gravity after travelling.
                // Other shots already integrated it before the sweep.
                if arrow {
                    velocity = arrows::flight::advance(w, e.at, velocity);
                } else if shot == Some(ShotKind::Trident) {
                    velocity = ShotKind::Trident.step(velocity, false).1;
                }
                e.body = match shot {
                    Some(kind) => Body::Shot { kind, velocity },
                    None => Body::Missile { velocity, arrow },
                };
                self.arrow_flights.insert(e.id, flight);
                continue;
            }
            if sweep.hit.is_none()
                && let Some(hit) = &wall
                && w.loaded_block(hit.support)
                    .is_some_and(|b| b.launch_id() == 4287)
            {
                TargetHit {
                    block: hit.support,
                    at: hit.at,
                    arrow,
                    owner: flight.spell_owner(shot),
                    origin: Some(flight.wind_start(hit.at)),
                }
                .apply(
                    w,
                    self.time,
                    &mut self.machines,
                    players,
                    &mut self.achievements,
                );
            }
            if spells && (wall.is_some() || sweep.hit.is_some()) {
                match shot {
                    Some(ShotKind::Potion) => {
                        let witch = flight
                            .source
                            .and_then(|(id, kind)| (kind == Creature::Witch).then_some(id));
                        self.alchemy.bottle_hits.insert(e.id, (e.age, witch));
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
                        let shooter = flight
                            .source
                            .and_then(|(id, kind)| (kind == Creature::Wither).then_some(id));
                        skulls.push((e.at, shot == Some(ShotKind::BlueSkull), sweep.hit, shooter))
                    }
                    Some(ShotKind::Fireball) => {
                        effects.push(ImpactEffect::Fireball(e.at, flight.deflected))
                    }
                    Some(ShotKind::WindCharge) => {
                        let origin = wall
                            .as_ref()
                            .filter(|_| sweep.hit.is_none())
                            .map_or(e.at, |hit| hit.wind_origin(w, velocity));
                        effects.push(ImpactEffect::Wind(wind::Burst::new(
                            origin, flight, e.id, self.time,
                        )));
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
                    hits.push((
                        id,
                        arrow,
                        shot,
                        flight,
                        velocity,
                        arrow && e.form.fire_ticks() != 0,
                    ));
                    e.health = 0;
                }
                None if wall.is_some() => {
                    if (arrow || shot == Some(ShotKind::Trident))
                        && let Some(hit) = wall
                    {
                        crate::life::village::projectile(
                            &mut self.bells,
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
                        velocity = arrows::flight::velocity_after_step(velocity, in_water);
                    } else if flight.source.is_some() || flight.bounced.is_some() {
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
        for (id, arrow, shot, flight, velocity, lit) in hits {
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
            if me.kind == Creature::ArmorStand {
                if arrow
                    || matches!(
                        shot,
                        Some(
                            ShotKind::Trident
                                | ShotKind::WindCharge
                                | ShotKind::SmallFireball
                                | ShotKind::Fireball
                                | ShotKind::Skull
                                | ShotKind::BlueSkull
                        )
                    )
                {
                    let at = e.at;
                    e.health = 0;
                    if !flight.creative_shot {
                        self.drop_stack(at, Stack::one(816));
                    }
                }
                continue;
            }
            if e.linked_creaking() {
                continue;
            }
            if me.kind == Creature::Enderman && !self.passengers.contains_key(&id) {
                Brain::dodge(&mut self.brains, e, self.time);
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
            if shot == Some(ShotKind::SmallFireball)
                && (me.kind.fireproof() || self.alchemy.fireproof(id))
            {
                continue;
            }
            let amount = if shot == Some(ShotKind::Fireball) && me.kind == Creature::Ghast {
                // Ghasts resist ordinary fireballs. The blast still runs below.
                if flight.deflected.is_none() {
                    continue;
                }
                u8::MAX
            } else if let Some(kind) = shot {
                kind.damage(velocity)
            } else if arrow {
                flight.bow.damage(velocity, false, 0)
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
            let (raw, fresh) = self
                .alchemy
                .accepted_impact(&mut self.creature_recovery, e, self.time, amount)
                .unwrap_or_default();
            let raw = self
                .horses
                .get_mut(&id)
                .map_or(raw, |h| h.physical_damage(raw));
            let (damage, landed) = self.alchemy.physical_hit(e, raw, &mut self.recovery);
            if hostile && Brain::axolotl_impact(&mut self.brains, w, e, self.time, damage) {
                self.alchemy.grant_regeneration(e.id, 200);
            }
            let before_push = e.at;
            let punch = if arrow { flight.bow.punch() } else { 0. };
            if hostile && (fresh || punch > 0.) && landed {
                let [x, _, z] = velocity;
                let base = if fresh { 0.4 } else { 0. };
                let resistance = self
                    .horses
                    .get(&id)
                    .map_or(1., |h| h.tack.knockback_scale());
                let force = if arrow {
                    arrows::push(me.kind, fresh, punch, resistance)
                } else {
                    base
                };
                let scale = force / x.hypot(z).max(0.001);
                Brain::hit_motion(
                    &mut self.brains,
                    w,
                    e,
                    self.time,
                    [x * scale, z * scale],
                    damage >= e.health,
                );
            }
            if matches!(shot, Some(ShotKind::SmallFireball | ShotKind::Fireball)) {
                rescue::hands!(self).burn(e, damage, &mut self.alchemy, self.time);
            } else {
                rescue::hands!(self).injure(e, damage, &mut self.alchemy);
            }
            self.captain_impacts.record(e, before_push);
            if landed && flight.source.is_some() && flight.spell_owner(shot).is_none() {
                self.recent_hits.mob_hit(id);
            }
            if !hostile || !landed {
                continue;
            }
            if shot != Some(ShotKind::WindCharge) || !flight.unclaimed_charge() {
                self.flowers.rose_mobs.remove(&id);
            }
            let attacker = self.combat_roster.resolve(flight.spell_owner(shot));
            if e.health == 0
                && me.kind == Creature::Skeleton
                && let Some(owner) =
                    attacker.or_else(|| self.recent_hits.credited_player(id, self.time))
            {
                self.achievements
                    .skeleton_shot(owner, players, before_push, None);
            }
            if let Some(owner) = attacker {
                let player = players
                    .iter()
                    .find(|p| !p.position_only && p.owner == owner)
                    .map_or(before_push, |p| p.feet);
                let origin = if shot == Some(ShotKind::WindCharge) {
                    flight.wind_start(player)
                } else {
                    player
                };
                self.horde
                    .struck(e, self.brains.get(&id), owner, origin, self.rules);
                self.recent_hits
                    .credit(e.id, self.time, owner, true, e.health == 0);
                if e.glow_squid() {
                    e.squirt();
                }
                if e.health == 0 {
                    if shot == Some(ShotKind::WindCharge)
                        && flight.wind.is_none()
                        && me.kind == Creature::Breeze
                    {
                        self.achievements
                            .award(owner, crate::progress::Goal::Blowback);
                    }
                    let victim = e.clone();
                    self.ranged_loss(w, &victim, owner, players, true);
                    if shot == Some(ShotKind::Fireball) && me.kind == Creature::Ghast {
                        self.ranged_kills.entry(owner).or_default().2 = true;
                        self.drop_stack(victim.at, Stack::one(crate::furnishings::Record::TEARS));
                    }
                }
                if me.kind == Creature::Villager {
                    self.resident_harmed(w, id, owner, before_push);
                }
                if shot == Some(ShotKind::Fireball) {
                    self.alarm_at(Some(w), id, owner, origin);
                } else {
                    self.alarm(id, owner, origin);
                }
                continue;
            }
            if shot == Some(ShotKind::SmallFireball) || lit && !me.kind.fireproof() {
                let until = self.burning.entry(id).or_default();
                *until = (*until).max(self.time + 100);
            }
            let point = e.at;
            if matches!(shot, Some(ShotKind::Skull | ShotKind::BlueSkull)) {
                if let Some((source, Creature::Wither)) = flight.source {
                    self.flowers.rose_mobs.insert(id, (source, self.time));
                    if e.health == 0 {
                        self.heal_crown(source);
                        continue;
                    }
                }
                if e.health > 0 && !matches!(me.kind, Creature::Wither | Creature::WitherSkeleton) {
                    self.flowers
                        .skull_mobs
                        .skull(id, self.time, self.rules.difficulty);
                }
            }
            if e.health == 0 {
                if me.kind == Creature::Creeper
                    && let Some((_, killer)) = flight.source
                {
                    self.creeper_record(w, id, point, killer);
                }
                continue;
            }
            if let Some(dose) = flight.coating() {
                self.alchemy.apply_coating(id, me.kind, dose);
            }
            if let Some((source, shooter)) = flight.source
                && !(arrow && raider_crossfire(shooter, me.kind))
            {
                if me.kind == Creature::Panda {
                    self.warn_pandas(me, brain::Focus::Creature(source), point);
                } else if me.kind == Creature::PolarBear {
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
                } else if me.kind.nautilus() {
                    self.provoke_nautilus(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::Dolphin {
                    self.warn_pod(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::IronGolem {
                    self.provoke_guardian(me, brain::Focus::Creature(source));
                } else if me.kind == Creature::Armadillo {
                    self.startle_shell(Some(w), me.id, brain::Focus::Creature(source));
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
            if fresh
                && (self.in_jockey_pair(me.id)
                    || matches!(me.kind, Creature::Skeleton | Creature::SkeletonHorse))
            {
                self.sync_jockeys();
            }
        }
        for (point, blue, direct, shooter) in skulls {
            let blast = self.mob_blast(w, cell(point).map(|n| n as f32 + 0.5), 1);
            self.apply_blast_from(
                w,
                blast,
                mechanisms::BlastSource::Wither { direct, shooter },
            );
            if blue {
                self.sunder(w, cell(point), true);
            }
        }
        for effect in effects {
            match effect {
                ImpactEffect::Wind(burst) => self.wind_impact(w, burst, players),
                ImpactEffect::Fireball(point, owner) => self.large_fireball_impact(w, point, owner),
                ImpactEffect::Flame(point, mechanical) => {
                    self.ignite_fireball(w, cell(point), mechanical)
                }
            }
        }
    }

    // Suppress terrain rays before they can remove blocks or light TNT.
    // Exposure, knockback, entity damage and kill credit still use the burst.
    fn mob_blast(&mut self, w: &mut World, point: Point, power: u8) -> Blast {
        if self.rules.mob_griefing {
            self.machines.detonate_at(w, point, power, self.time)
        } else {
            Blast {
                at: cell(point),
                center: point,
                power: f32::from(power),
                ..Default::default()
            }
        }
    }

    fn large_fireball_impact(&mut self, w: &mut World, point: Point, owner: Option<u64>) {
        let (blast, reached) = if self.rules.mob_griefing {
            self.machines
                .detonate_fireball_from(w, point, self.time, owner)
        } else {
            let mut blast = self.mob_blast(w, point, 1);
            blast.loaded_only = true;
            blast.player = owner;
            (blast, Default::default())
        };
        self.apply_blast_from(w, blast, mechanisms::BlastSource::OtherMob);
        for site @ [x, y, z] in reached {
            let roll = crate::environment::mix(
                w.seed()
                    ^ self.time
                    ^ (x as u64).rotate_left(13)
                    ^ (y as u64).rotate_left(23)
                    ^ (z as u64).rotate_left(37),
            );
            if roll.is_multiple_of(3)
                && w.loaded_block([x, y - 1, z]).is_some_and(|floor| {
                    rustcraft_voxel::lighting::opacity(floor) == 15
                        && rustcraft_voxel::shape::at(floor, [Block::Air; 4], true).full()
                })
            {
                self.ignite_fireball(w, site, false);
            }
        }
    }

    fn ignite_fireball(&mut self, w: &mut World, site @ [x, y, z]: Cell, mechanical: bool) {
        // Both the initial edit and the next fire update inspect neighbors.
        // Do not start a fire whose spread would stream unknown terrain.
        if (mechanical || self.rules.mob_griefing)
            && w.contains_y(y)
            && w.loaded_block(site) == Some(Block::Air)
            && [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]]
                .into_iter()
                .all(|[a, b]| w.loaded_block([a, y, b]).is_some())
        {
            self.change(w, site, Block::Fire);
        }
    }

    pub(super) fn resolve_actions(
        &mut self,
        w: &mut World,
        actions: Vec<Action>,
    ) -> std::collections::BTreeMap<u64, u8> {
        // Drops are emitted after the turn. Keep only lethal enchantments
        // until then, independent of whether the attacker survived.
        let mut looting = std::mem::take(&mut self.ranged_looting);
        let mob_griefing = self.rules.mob_griefing;
        for action in actions {
            match action {
                Action::Rally(id, next) => self.rally(id, next),
                Action::CallPigmen(caller, owner, origin) => {
                    self.warn_zombies(caller, owner, origin, false)
                }
                Action::Engage(id, focus) => self.engage(id, focus),
                Action::Roar(at, id) => self.waves.roar(at, id),
                Action::Ravage(at, hit) => self.ravage(w, at, hit, mob_griefing),
                Action::Summon(me) => self.summon(w, me),
                Action::Fangs(me, target) => {
                    self.waves.fangs(w, self.time, me.at, target, Some(me.id))
                }
                Action::Dye(id) => {
                    if let Some(e) = self.entities.iter_mut().find(|e| {
                        e.id == id
                            && e.health > 0
                            && matches!(
                                e.body,
                                Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
                            )
                            && e.form.coat() == 11
                    }) {
                        e.paint(14);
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
                Action::Bullet(origin, target, source) => {
                    self.launch_bullet(origin, target);
                    // Launch immunity expires as soon as the shot clears
                    // the shell. The original attacker lasts until impact.
                    self.arrow_flights.entry(self.next_id).or_default().source =
                        Some((source, Creature::Shulker));
                    self.sentries
                        .launching
                        .get_or_insert_default()
                        .insert(self.next_id, source);
                }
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
                    let spear = self
                        .brains
                        .get(&attacker.id)
                        .and_then(|b| b.creature_spear(id, self.time));
                    if spear.is_some()
                        && let Some(seat) = self.jockeys.iter().find(|j| j.rider == attacker.id)
                        && self
                            .jockeys
                            .iter()
                            .any(|j| j.mount == seat.mount && j.rider == id)
                    {
                        continue;
                    }
                    let mut impact = recovery::WeaponImpact::default();
                    if spear.is_none_or(|hit| hit.damage > 0) {
                        self.resolve_strike(w, id, attacker, &mut impact);
                        if impact.piglin_gored {
                            self.scatter_piglins(w, id, attacker);
                        }
                        if impact.looting > 0 {
                            looting.insert(id, impact.looting);
                        }
                    }
                    // Defeated riders keep their seat until the death pass rolls loot.
                    if spear.is_some_and(|hit| hit.unseat)
                        && self.entities.iter().any(|e| e.id == id && e.health > 0)
                    {
                        self.unseat_creature(id);
                    }
                    if (spear.is_some_and(|hit| hit.push) || impact.knockback > 0)
                        && let Some(e) = self
                            .entities
                            .iter_mut()
                            .find(|e| e.id == id && e.health > 0)
                    {
                        let dx = e.at[0] - attacker.at[0];
                        let dz = e.at[2] - attacker.at[2];
                        let push = if impact.knockback > 0 {
                            f32::from(impact.knockback) * 0.5
                        } else {
                            0.35
                        };
                        let factor = push / dx.hypot(dz).max(0.001);
                        Brain::hit_motion(
                            &mut self.brains,
                            w,
                            e,
                            self.time,
                            [dx * factor, dz * factor],
                            false,
                        );
                    }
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
                Action::Wake(at, draw) => self.wake_hosts(w, at, draw, mob_griefing),
                Action::Burrow(id, at) => {
                    if mob_griefing
                        && self.entities.iter().any(|e| e.id == id && e.health > 0)
                        && let Some(occupied) = w.loaded_block(at).and_then(Block::infested)
                        && self.change(w, at, occupied)
                    {
                        self.entities.retain(|e| e.id != id);
                    }
                }
                Action::Snow(feet) => self.trail_snow(w, feet),
                Action::Awaken(id, point) => {
                    let blast = self.mob_blast(w, point.map(|n| n as f32 + 0.5), 7);
                    self.apply_blast_from(
                        w,
                        blast,
                        mechanisms::BlastSource::Wither {
                            direct: None,
                            shooter: Some(id),
                        },
                    );
                    if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                        e.health = Creature::Wither.max_hp();
                        e.form = Form::Natural;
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
                    let blast = self.mob_blast(w, point, power);
                    let charged = self.creepers.remove(&id).filter(|c| c.powered).map(|_| id);
                    use mechanisms::BlastSource;
                    self.apply_blast_from(
                        w,
                        blast,
                        charged.map_or(BlastSource::OtherMob, BlastSource::Charged),
                    );
                }
                Action::Sneeze(point) => self.startled_pandas(w, point),
                Action::Drop(point, stack) => self.drop_stack(point, stack),
                Action::BeeSting(bee, target) => self.sting_attacker(w, bee, target),
                Action::Missile(point, velocity, _, shooter)
                | Action::Potion(point, velocity, _, shooter)
                | Action::Shot(point, velocity, _, shooter) => {
                    let Some(source) = self
                        .entities
                        .iter_mut()
                        .find(|e| e.id == shooter && e.health > 0)
                    else {
                        continue;
                    };
                    let (Body::Creature(kind) | Body::Young(kind)) = source.body else {
                        continue;
                    };
                    // Only an actual release costs durability. The final
                    // arrow still leaves the weapon on its breaking shot.
                    if kind == Creature::Pillager
                        && matches!(action, Action::Missile(_, _, true, _))
                    {
                        if source.weapon() != Weapon::Crossbow {
                            continue;
                        }
                        let Some(mut me) = source.collision_body() else {
                            continue;
                        };
                        me.id = shooter;
                        let shooter_brain = self
                            .brains
                            .entry(shooter)
                            .or_insert_with(|| Brain::new(me, self.time));
                        let wear = shooter_brain.crossbow_wear.unwrap_or(0).saturating_add(1);
                        if wear >= brain::CROSSBOW_USES {
                            source.kit = source.kit.with_weapon(Weapon::Bare);
                            shooter_brain.crossbow_wear = None;
                            shooter_brain.barrage = None;
                        } else {
                            shooter_brain.crossbow_wear = Some(wear);
                        }
                    }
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
                    let bow = match action {
                        Action::Missile(_, _, true, _) => self
                            .recovery
                            .worn_hand(shooter)
                            .map(|bow| {
                                arrows::flight::BowShot::capture(
                                    bow,
                                    self.entities.last_mut().unwrap(),
                                )
                            })
                            .unwrap_or_default(),
                        _ => Default::default(),
                    };
                    self.arrow_flights.insert(
                        id,
                        arrows::flight::Flight {
                            bow,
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
        looting
    }
}
