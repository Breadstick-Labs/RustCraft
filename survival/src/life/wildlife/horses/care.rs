use super::{Feed, Horse, SEAT, TackSlot, room_for_rider};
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
        if !horse.valid(false) || horse.rider().is_some_and(|owner| !owners.insert(owner)) {
            return Err(D::Error::custom("invalid horse traits, equipment or rider"));
        }
    }
    Ok(animals)
}

impl Life {
    /// A valid birth record belongs to exactly one body in this dimension.
    /// Check the joined data before opening either a solo or hosted world.
    pub fn valid_horses(&self) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.entities {
            let young = match e.body {
                Body::Young(Creature::Horse) => true,
                Body::Creature(Creature::Horse) => false,
                _ if self.horses.contains_key(&e.id) => return false,
                _ => continue,
            };
            let Some(h) = self.horses.get(&e.id) else {
                return false;
            };
            if !seen.insert(e.id)
                || e.id == 0
                || e.id > self.next_id
                || !h.valid(young)
                || e.health > h.traits.health
                || super::Coat::from_code(e.fleece).is_none()
                || !e.at.into_iter().all(f32::is_finite)
                || h.seat.is_some_and(|s| s.last > self.time)
            {
                return false;
            }
        }
        seen.len() == self.horses.len()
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
        let young = match e.body {
            Body::Young(Creature::Horse) => true,
            Body::Creature(Creature::Horse) => false,
            _ => return None,
        };
        let mut out = Outcome::default();
        let id = e.id;
        let hand = a.pack.items.belt[aim.slot];
        // Spawn eggs for the same species are handled by egg_on_mob.
        if hand.is_some_and(|s| !s.valid()) {
            return Some(out);
        }
        if hand.is_some_and(|s| s.id == 383) {
            return None;
        }
        let Some(horse) = self.horses.get_mut(&id) else {
            return Some(out);
        };
        if !young && horse.can_equip(false, None) && player.is_some_and(|p| p.sneaking) {
            a.station = Station::Horse(id);
        } else if let Some(s) = hand {
            if super::food(s.id) {
                self.feed_horse(a, aim.slot, index, young, s.id);
            } else if young {
                a.interaction.tell(Feedback::NeedsAdult, self.time);
            } else if horse.equip(s, false) {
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
            && !self.passengers.contains_key(&id)
            && room_for_rider(w, e.at)
            && horse.board(
                a.owner,
                self.time,
                false,
                w.seed() ^ self.time.rotate_left(29) ^ id,
            )
        {
            a.mount = Some(Ride::Horse(id));
            a.last_height = None;
            a.flying = false;
            out.teleport = Some(above(e.at, SEAT));
        }
        Some(out)
    }

    fn feed_horse(&mut self, a: &mut Explorer, slot: usize, index: usize, young: bool, item: u16) {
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
        match h.feed(item, &mut e.health, age, young, ready) {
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
            e.id == id && e.health > 0 && matches!(e.body, Body::Creature(Creature::Horse))
        }) else {
            return false;
        };
        if !horse.can_equip(false, Some(actor.owner)) || dist(feet, e.at) > 25. {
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
            && let Some(horse) = self.horses.get_mut(&id)
        {
            horse.tack.exchange(slot, expected, &mut a.pack.cursor);
        }
    }

    pub(in crate::life) fn dispense_tack(&mut self, at: Cell, stack: Stack) -> bool {
        if TackSlot::accepts(stack).is_none() {
            return false;
        }
        let center = at.map(|v| v as f32 + 0.5);
        let mut choices = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Horse))
                    && [0, 2]
                        .into_iter()
                        .all(|i| (e.at[i] - center[i]).abs() < 0.5 + super::radius(false))
                    && e.at[1] < center[1] + 0.5
                    && e.at[1] + super::height(false) > center[1] - 0.5
            })
            .map(|e| e.id)
            .collect::<Vec<_>>();
        choices.sort_unstable();
        choices.into_iter().any(|id| {
            self.horses
                .get_mut(&id)
                .is_some_and(|h| h.equip(stack, false))
        })
    }
}
