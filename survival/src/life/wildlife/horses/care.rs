use super::{Feed, Horse, TackSlot, clear_seat};
use crate::life::{
    Aim, Body, Cell, Creature, Explorer, Feedback, Life, Outcome, Point, Ride, Station, consume,
    dist,
    wildlife::terrain::{above, clear_line},
};
use crate::{Stack, progress::Mode, use_tool};
use rustcraft_voxel::{World, player::Player};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

// Reject malformed traits, tints and duplicate riders before they can
// reach a live simulation. The previous save format lacks this whole map.
pub(in crate::life) fn load<'de, D: Deserializer<'de>>(
    de: D,
) -> Result<BTreeMap<u64, Horse>, D::Error> {
    use serde::de::Error;
    let animals = BTreeMap::<u64, Horse>::deserialize(de)?;
    let mut owners = std::collections::BTreeSet::new();
    for horse in animals.values() {
        if !horse.valid(false)
            || horse
                .riders()
                .into_iter()
                .flatten()
                .any(|owner| !owners.insert(owner))
        {
            return Err(D::Error::custom("invalid horse traits, equipment or rider"));
        }
    }
    Ok(animals)
}

pub fn tack_in_reach(feet: Point, at: Point) -> bool {
    dist(feet, at) <= 25.
}

impl Life {
    // Keep the existing bond as the sole authority for aquatic mounts.
    // A pre-equipment save has no tack record until its first interaction.
    fn shell_gear(&mut self, id: u64, kind: Creature) -> Option<&mut Horse> {
        let owner = *self.environment.owner.get(&id)?;
        let h = self.horses.entry(id).or_insert_with(|| {
            let mut h = Horse::stock(kind, id);
            h.tamer = Some(owner);
            h
        });
        (h.tamer == Some(owner)).then_some(h)
    }

    /// A valid birth record belongs to exactly one body in this dimension.
    /// Check the joined data before opening either a solo or hosted world.
    pub fn valid_horses(&self) -> bool {
        if self
            .shell_breath
            .values()
            .any(|&until| until > self.time.saturating_add(60))
        {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut mounted = std::collections::BTreeSet::new();
        let mut riders = std::collections::BTreeSet::new();
        for e in &self.entities {
            let (kind, young) = match e.body {
                Body::Young(k) if k.horse_mount() => (k, true),
                Body::Creature(k) if k.tack_mount() => (k, false),
                _ if self.horses.contains_key(&e.id) => return false,
                _ => continue,
            };
            if e.id == 0
                || e.id > self.next_id
                || !e.at.into_iter().all(f32::is_finite)
                || !seen.insert(e.id)
            {
                return false;
            }
            let Some(h) = self.horses.get(&e.id) else {
                if kind == Creature::Horse || e.health > kind.max_hp() {
                    return false;
                }
                continue;
            };
            if !h.valid(young)
                || (kind == Creature::Strider) != (h.traits == Horse::STRIDER)
                || (kind == Creature::HappyGhast) != (h.traits == Horse::HAPPY_GHAST)
                || (kind == Creature::HappyGhast
                    && (h.tamer.is_some()
                        || h.threshold.is_some()
                        || h.temper != 0
                        || h.airborne()))
                || !h.valid_swim(kind)
                || (kind == Creature::Strider
                    && (h.tamer.is_some()
                        || h.threshold.is_some()
                        || h.temper != 0
                        || h.airborne()
                        || (h.rider().is_some() && h.tack.saddle.is_none())))
                || !h.valid_camel(kind)
                || h.riders()
                    .into_iter()
                    .flatten()
                    .any(|owner| !riders.insert(owner))
                || h.seats().into_iter().flatten().any(|s| s.last > self.time)
                || (kind.nautilus()
                    && (h.tamer.is_none()
                        || h.tamer != self.environment.owner.get(&e.id).copied()
                        || h.threshold.is_some()
                        || h.temper != 0
                        || h.airborne()))
                || ((h.trap_age.is_some() || h.jockey.is_some())
                    && (kind != Creature::SkeletonHorse || e.health == 0))
                || h.jockey.is_some_and(|id| {
                    id > self.next_id
                        || self.vehicle_passenger(id)
                        || !mounted.insert(id)
                        || !super::storm::linked(e, id, &self.entities)
                })
                || e.health > h.traits.health
                || !h.tack.fits(kind)
                || (h.strength.is_some() && !kind.llama())
                || (!h.cargo.is_empty() && h.cargo.len() != usize::from(h.capacity(kind)))
                || h.temper > super::temper_limit(kind)
                || h.threshold.is_some_and(|t| t >= super::temper_limit(kind))
                || (kind == Creature::Horse && super::Coat::from_code(e.fleece).is_none())
                || (kind == Creature::SkeletonHorse && h.tamer.is_none() && h.rider().is_some())
                || (!kind.inherits_horse_traits() && h.traits != Horse::stock(kind, e.id).traits)
            {
                return false;
            }
        }
        self.horses.keys().all(|id| seen.contains(id)) && self.valid_jockeys(&mut mounted)
    }

    pub(in crate::life) fn horse_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        index: usize,
        player: Option<&Player>,
    ) -> Option<Outcome> {
        let e = &self.entities[index];
        let (kind, young) = match e.body {
            Body::Young(k) if k.horse_mount() => (k, true),
            Body::Creature(k) if k.tack_mount() => (k, false),
            _ => return None,
        };
        let mut out = Outcome::default();
        let id = e.id;
        let hand = a.pack.items.belt[aim.slot];
        // Spawn eggs for the same species are handled by egg_on_mob.
        if e.health == 0 || a.vitals.health == 0 || hand.is_some_and(|s| !s.valid()) {
            return Some(out);
        }
        // An adult riding its parent still has its own seat and saddle.
        let occupied = if kind == Creature::Strider {
            self.jockey_on(id).is_some()
        } else {
            self.in_jockey_pair(id)
        };
        let rear = if kind == Creature::CamelHusk && occupied {
            let mut seats = self.jockeys.iter().filter(|j| j.mount == id);
            let first = seats.next();
            // An occupied camel can still take a saddle. Never shear one
            // or give a third passenger the rear seat.
            if hand.is_none_or(|s| s.id != 329)
                && (seats.next().is_some()
                    || self.horses.get(&id).is_some_and(|h| h.rider().is_some())
                    || hand.is_some_and(|s| s.id == 359))
            {
                return Some(out);
            }
            first
                .and_then(|j| self.entities.iter().find(|e| e.id == j.rider))
                .and_then(|e| e.collision_body())
        } else {
            None
        };
        if matches!(
            kind,
            Creature::ZombieNautilus | Creature::ZombieHorse | Creature::CamelHusk
        ) {
            self.wild_since.remove(&id);
        }
        if hand.is_some_and(|s| s.id == 383) {
            return None;
        }
        if (kind == Creature::Strider
            || (kind.nautilus() || kind.camel()) && !player.is_some_and(|p| p.sneaking))
            && hand.is_some_and(|s| kind.accepts_food_stack(s))
        {
            return None;
        }
        if kind == Creature::HappyGhast
            && hand.is_none_or(|s| s.id != 359 && TackSlot::accepts_for(kind, s).is_none())
            && self.horse_tack(id).and_then(|t| t.harness()).is_none()
        {
            return None;
        }
        if kind.nautilus() {
            self.shell_gear(id, kind)?;
        } else if kind != Creature::Horse {
            self.horses
                .entry(id)
                .or_insert_with(|| Horse::stock(kind, id));
        }
        let e = &self.entities[index];
        let horse = self.horses.get_mut(&id)?;
        if kind.llama() && horse.strength.is_none() {
            horse.strength = Some(super::llama_strength(None, w.seed(), id));
        }
        if horse.jockey.is_some()
            || horse.trap_age.is_some()
            // The parent may wear tack but cannot be sheared while occupied.
            || kind == Creature::Strider && occupied && hand.is_none_or(|s| s.id != 329)
        {
            return Some(out);
        }
        if !young
            && kind.tack_station()
            && horse.can_equip(false, None)
            && player.is_some_and(|p| p.sneaking)
        {
            a.station = Station::Horse(id);
        } else if let Some(s) = hand.filter(|s| {
            kind.horse_mount()
                || s.id == 359
                || TackSlot::accepts_for(kind, *s).is_some()
                    && (kind != Creature::HappyGhast || horse.tack.harness().is_none())
        }) {
            if super::food(kind, s.id) {
                self.feed_horse(a, aim.slot, index, young, kind, s.id);
            } else if young {
                a.interaction.tell(Feedback::NeedsAdult, self.time);
            } else if horse.attach_chest(kind, s)
                || (TackSlot::accepts_for(kind, Stack { count: 1, ..s }).is_some()
                    && horse.equip(Stack { count: 1, ..s }, false))
            {
                if a.mode != Mode::Creative {
                    consume(&mut a.pack.items.belt[aim.slot]);
                }
                a.journal.use_item(s.id);
            } else if s.id == 359
                && let Some(piece) = horse.shear()
            {
                if a.mode != Mode::Creative {
                    use_tool(&mut a.pack.items.belt[aim.slot], self.time);
                }
                a.interaction.tell(Feedback::Sheared, self.time);
                self.drop_stack(e.at, piece);
            }
        } else if young {
            a.interaction.tell(Feedback::NeedsAdult, self.time);
        } else if !player.is_some_and(|p| p.sneaking)
            && a.mount.is_none()
            && (kind != Creature::SkeletonHorse || horse.tamer.is_some())
            && (kind != Creature::Strider || horse.tack.saddle.is_some())
            && !self.passengers.contains_key(&id)
            && (!occupied || rear.is_some())
            && if kind == Creature::HappyGhast {
                horse.flight_room(w, e.at)
            } else if kind.camel() {
                horse.camel_room(w, e.at, horse.rider().is_some(), rear)
            } else {
                clear_seat(w, e.at, kind)
            }
            && horse.board(
                kind,
                a.owner,
                self.time,
                false,
                w.seed() ^ self.time.rotate_left(29) ^ id,
            )
        {
            a.mount = Some(Ride::Horse(id));
            a.last_height = None;
            a.flying = false;
            out.teleport = Some(horse.anchor(kind, e.at, a.owner));
            if rear.is_some() {
                self.sync_jockeys();
            }
        }
        Some(out)
    }

    fn feed_horse(
        &mut self,
        a: &mut Explorer,
        slot: usize,
        index: usize,
        young: bool,
        kind: Creature,
        item: u16,
    ) {
        let e = &mut self.entities[index];
        let id = e.id;
        let env = &mut self.environment;
        let ready = [&env.love, &env.cooldown]
            .into_iter()
            .all(|m| m.get(&id).is_none_or(|t| *t <= self.time));
        let Some(h) = self.horses.get_mut(&id) else {
            return;
        };
        let previous = e.age;
        // A locked foal can still be healed or trained, but cannot grow.
        let mut full_age = crate::life::DAY as u32;
        let age = if young && self.flowers.locked(id) {
            &mut full_age
        } else {
            &mut e.age
        };
        match h.feed(kind, item, &mut e.actor.health, age, young, ready) {
            Feed::Refused => return,
            Feed::Court => {
                env.cooldown.remove(&id);
                env.love.insert(id, self.time + 600);
                self.families.fed(id, a.owner);
                a.interaction.tell(Feedback::Fed, self.time);
            }
            Feed::Ate if e.age > previous => a.interaction.tell(Feedback::Grew, self.time),
            Feed::Ate => {}
        }
        self.affection.insert(id, self.time + 16);
        self.wild_since.remove(&id);
        if a.mode != Mode::Creative {
            consume(&mut a.pack.items.belt[slot]);
        }
        a.journal.use_item(item);
    }

    pub(in crate::life) fn can_access_tack(
        &self,
        w: &mut World,
        actor: &Explorer,
        feet: Point,
        id: u64,
    ) -> bool {
        if actor.vitals.health == 0 {
            return false;
        }
        let Some(horse) = self.horses.get(&id) else {
            return false;
        };
        let Some(e) = self.entities.iter().find(|e| {
            e.id == id && e.health > 0 && matches!(e.body, Body::Creature(k) if k.tack_station())
        }) else {
            return false;
        };
        if !horse.can_equip(false, Some(actor.owner)) || !tack_in_reach(feet, e.at) {
            return false;
        }
        match actor.mount {
            Some(Ride::Horse(seat)) => seat == id && horse.rider() == Some(actor.owner),
            None => horse.rider().is_none() && clear_line(w, above(feet, 1.5), above(e.at, 1.)),
            _ => false,
        }
    }

    /// Invoked after revalidating the open station on this command.
    pub(in crate::life) fn exchange_tack(
        &mut self,
        a: &mut Explorer,
        id: u64,
        slot: TackSlot,
        expected: Option<Stack>,
    ) {
        if a.station == Station::Horse(id)
            && let Some(kind) = self.entities.iter().find_map(|e| match e.body {
                Body::Creature(k) if e.id == id && e.health > 0 && k.tack_station() => Some(k),
                _ => None,
            })
            && (slot.allowed(kind) || slot == TackSlot::Armor && TackSlot::can_decorate(kind))
            && let Some(horse) = self.horses.get_mut(&id)
            && horse.can_equip(false, Some(a.owner))
        {
            if let Some(stack) = a.pack.cursor {
                let one = Stack { count: 1, ..stack };
                if !stack.valid() || TackSlot::accepts_for(kind, one) != Some(slot) {
                    return;
                }
                if stack.count > 1 {
                    if expected.is_none() && horse.tack.exchange(slot, None, &mut Some(one)) {
                        consume(&mut a.pack.cursor);
                    }
                    return;
                }
            }
            if horse.tack.exchange(slot, expected, &mut a.pack.cursor)
                && kind.nautilus()
                && horse.tack.saddle.is_none()
            {
                horse.stop_swim();
            }
        }
    }

    pub(in crate::life) fn dispense_tack(&mut self, at: Cell, stack: Stack) -> bool {
        if TackSlot::payload(stack).is_none() {
            return false;
        }
        let center = at.map(|v| v as f32 + 0.5);
        let mut choices = self
            .entities
            .iter()
            .filter_map(|e| {
                let Body::Creature(kind) = e.body else {
                    return None;
                };
                TackSlot::accepts_for(kind, stack)?;
                let body = e.collision_body()?;
                (e.health > 0
                    && [0, 2]
                        .into_iter()
                        .all(|i| (e.at[i] - center[i]).abs() < 0.5 + body.radius())
                    && e.at[1] < center[1] + 0.5
                    && e.at[1] + body.height() > center[1] - 0.5)
                    .then_some((e.id, kind))
            })
            .collect::<Vec<_>>();
        choices.sort_unstable_by_key(|&(id, _)| id);
        choices.into_iter().any(|(id, kind)| {
            let record = if kind.nautilus() {
                self.shell_gear(id, kind)
            } else if kind.camel() || matches!(kind, Creature::Strider | Creature::HappyGhast) {
                self.wild_since.remove(&id);
                Some(
                    self.horses
                        .entry(id)
                        .or_insert_with(|| Horse::stock(kind, id)),
                )
            } else {
                self.horses.get_mut(&id)
            };
            record.is_some_and(|h| h.equip(stack, false))
        })
    }
}
