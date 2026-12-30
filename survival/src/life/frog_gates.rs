//! Check a player crossing and suspend creature timers during the handoff.
//! This handoff is consumed within a tick, before saves or views are built.
use super::*;
use crate::travel::{Dimension, Travel};

#[must_use = "restore the frogs at the confirmed gate"]
pub struct MovingFrogs {
    from: Dimension,
    travelers: Vec<Frog>,
}

struct Frog {
    entity: Entity,
    state: GateState,
}

/// Connections to the old terrain and targets stay in that layer.
/// Ownership, names, damage credit and remaining durations move together.
pub(super) struct GateState {
    intent: wildlife::GateIntent,
    name: Option<String>,
    wild: bool,
    wound: Option<(u64, u8)>,
    last_hit: Option<(u64, loot::LastHit)>,
    love: u64,
    feeder: Option<u64>,
    cooldown: u64,
    burning: u64,
    wither: [u16; 3],
    effects: splash::Suspended,
}

pub(super) fn departure_field(
    w: &mut World,
    actor: &Explorer,
    travel: Travel,
) -> Option<[Cell; 6]> {
    use Dimension::{Nether, Overworld};
    if travel.return_home
        || actor.vitals.health == 0
        || actor.journey.dimension != travel.dest
        || !matches!(
            (Dimension::of(w), travel.dest),
            (Overworld, Nether) | (Nether, Overworld)
        )
    {
        return None;
    }
    rustcraft_voxel::portals::active_field_at(w, travel.from)
}

impl GateState {
    pub(super) fn take(src: &mut Life, id: u64) -> Self {
        let now = src.time;
        let remaining = |until: Option<u64>| until.unwrap_or_default().saturating_sub(now);
        Self {
            intent: wildlife::GateIntent::take(src, id),
            name: src.names.remove(&id),
            wild: src.wild_since.remove(&id).is_some(),
            wound: src
                .creature_recovery
                .remove(&id)
                .filter(|&(last, amount)| combat::recovering(now, last, amount))
                .map(|(last, amount)| (now.wrapping_sub(last), amount)),
            last_hit: src.recent_hits.transfer(id, now),
            love: remaining(src.environment.love.remove(&id)),
            feeder: src.families.forget(id),
            cooldown: remaining(src.environment.cooldown.remove(&id)),
            burning: remaining(src.burning.remove(&id)),
            wither: [
                src.flowers.mobs.pause(id, now),
                src.flowers.struck_mobs.pause(id, now),
                src.flowers.skull_mobs.pause(id, now),
            ],
            effects: src.alchemy.suspend_creature(id),
        }
    }

    pub(super) fn resume(self, dest: &mut Life, guest: &Entity) {
        let id = guest.id;
        self.intent.resume(dest, guest);
        if let Some(name) = self.name {
            dest.names.insert(id, name);
        } else if self.wild {
            // An arrival is a new proximity sample in the destination.
            dest.wild_since.insert(id, dest.time);
        }
        if let Some((elapsed, amount)) = self.wound {
            dest.creature_recovery
                .insert(id, (dest.time.wrapping_sub(elapsed), amount));
        }
        if let Some((elapsed, hit)) = self.last_hit {
            dest.recent_hits
                .resume(id, dest.time.wrapping_sub(elapsed), hit);
        }
        if self.love > 0 {
            dest.environment
                .love
                .insert(id, dest.time.saturating_add(self.love));
            if let Some(owner) = self.feeder {
                dest.families.fed(id, owner);
            }
        }
        if self.cooldown > 0 {
            dest.environment
                .cooldown
                .insert(id, dest.time.saturating_add(self.cooldown));
        }
        if self.burning > 0 {
            dest.burning
                .insert(id, dest.time.saturating_add(self.burning));
        }
        for (timer, ticks) in [
            &mut dest.flowers.mobs,
            &mut dest.flowers.struck_mobs,
            &mut dest.flowers.skull_mobs,
        ]
        .into_iter()
        .zip(self.wither)
        {
            if ticks != 0 {
                timer.expose(id, dest.time, u64::from(ticks));
            }
        }
        dest.alchemy.resume_creature(id, self.effects);
    }
}

impl Life {
    /// Call only after the destination has confirmed a return gate. Recheck
    /// the source frame since a later action may have broken it this tick.
    pub fn take_gate_frogs(
        &mut self,
        w: &mut World,
        actor: &Explorer,
        travel: Travel,
    ) -> Option<MovingFrogs> {
        let field = departure_field(w, actor, travel)?;
        let mut frogs = Vec::new();
        let departing: Vec<_> = self
            .entities
            .extract_if(.., |e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Frog))
                    && field.contains(&cell(e.at))
                    && !self.passengers.contains_key(&e.id)
                    && !self
                        .leads
                        .iter()
                        .any(|link| link.holds(e.id) || link.resident_holder() == Some(e.id))
            })
            .collect();
        for entity in departing {
            let id = entity.id;
            self.forget_attacker(id);
            frogs.push(Frog {
                entity,
                state: GateState::take(self, id),
            });
        }
        (!frogs.is_empty()).then_some(MovingFrogs {
            from: Dimension::of(w),
            travelers: frogs,
        })
    }

    pub fn bring_gate_frogs(&mut self, frogs: MovingFrogs, feet: Point) {
        for frog in frogs.travelers {
            // Entity IDs and clocks are local to each dimension. Never
            // reuse an ID already issued here, even for a departed animal.
            let mut entity = frog.entity;
            let id = entity
                .id
                .max(self.next_handle().expect("validated actor counter"));
            self.next_id = id;
            self.alchemy.clear_powder(id);
            entity.relocate(frogs.from, id);
            entity.at = feet;
            frog.state.resume(self, &entity);
            self.entities.push(entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::portals;

    #[test]
    fn frog_gates_require_live_travelers_and_an_intact_source() {
        let mut world = World::new(17);
        let from = portals::build_gate(&mut world, [1, 99, 2]);
        let mut source = Life::default();
        source.entity(center(from), Body::Creature(Creature::Frog), 10);
        let mut actor = Explorer::default();
        let mut trip = Travel {
            from,
            dest: Dimension::Nether,
            return_home: false,
        };
        assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        for (dest, home, health) in [
            (Dimension::Nether, true, 20),
            (Dimension::End, false, 20),
            (Dimension::Nether, false, 0),
        ] {
            actor.journey.dimension = dest;
            trip.dest = dest;
            trip.return_home = home;
            actor.vitals.health = health;
            assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        }
        actor.vitals.health = 20;
        world.set(1, 98, 2, Block::Air);
        assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        assert_eq!(source.entities.len(), 1);
    }

    #[test]
    fn named_traveler_returns_after_a_restart_without_stealing_a_local_identity() {
        let mut a = Life::default();
        let mut b = Life::default();
        let mut home = World::new(12);
        let mut away = World::with_generator(12, rustcraft_voxel::Generator::Nether);
        let entry = portals::build_gate(&mut home, [1, 99, 2]);
        let exit = portals::build_gate(&mut away, [1, 65, 2]);
        a.next_id = 9_007_199_254_740_994;
        b.next_id = a.next_id;
        a.entity(center(entry), Body::Creature(Creature::Frog), 7);
        b.entity(center(exit), Body::Creature(Creature::Pig), 8);
        let old = a.next_id;
        let key = a.entities[0].identity(Dimension::Overworld);
        a.names.insert(old, "Skipper".into());
        b.names.insert(old, "Fern".into());
        b.saddles.insert(old, Some((33, 0)));
        a.time = 850;
        a.creature_recovery.insert(old, (846, 3));
        let mut owner = Explorer::default();
        owner.journey.dimension = Dimension::Nether;
        let trip = Travel {
            from: entry,
            dest: Dimension::Nether,
            return_home: false,
        };
        let moving = a.take_gate_frogs(&mut home, &owner, trip).unwrap();
        b.bring_gate_frogs(moving, center(exit));
        assert_eq!(a.name_for(old), None);
        a.entity(center(entry), Body::Creature(Creature::Pig), 10);
        a.names.insert(a.next_id, "Rill".into());
        for _ in 0..2 {
            let bytes = serde_json::to_vec(&(&a, &b)).unwrap();
            (a, b) = serde_json::from_slice(&bytes).unwrap();
            Life::check_actors([(Dimension::Nether, &b), (Dimension::Overworld, &a)].into_iter())
                .unwrap();
            assert_eq!(b.entities[1].identity(Dimension::Nether), key);
            assert_eq!(b.name_for(old + 1), Some("Skipper"));
            assert_eq!(b.time.wrapping_sub(b.creature_recovery[&(old + 1)].0), 4);
            assert_eq!(b.name_for(old), Some("Fern"));
            assert_eq!(b.saddles[&old], Some((33, 0)));
        }
        owner.journey.dimension = Dimension::Overworld;
        let trip = Travel {
            from: exit,
            dest: Dimension::Overworld,
            return_home: false,
        };
        let moving = b.take_gate_frogs(&mut away, &owner, trip).unwrap();
        a.bring_gate_frogs(moving, center(entry));
        assert_eq!(a.entities[1].identity(Dimension::Overworld), key);
        assert_eq!(a.name_for(old + 2), Some("Skipper"));
        assert_eq!(a.name_for(old + 1), Some("Rill"));
        assert_eq!(b.name_for(old), Some("Fern"));
        assert_eq!(b.name_for(old + 1), None);
        assert_eq!(a.creature_recovery[&(old + 2)], (846, 3));
        Life::check_actors([(Dimension::Overworld, &a), (Dimension::Nether, &b)].into_iter())
            .unwrap();
    }

    #[test]
    fn frog_gates_move_only_live_adults_in_the_same_field_and_rebase_timers() {
        use Creature::{Cow, Frog};
        use serde_json::{from_value, json, to_value};
        let mut world = World::new(17);
        let mut source = Life {
            time: 500,
            ..Life::default()
        };
        let first = portals::build_gate(&mut world, [-16, 101, -1]);
        let other = portals::build_gate(&mut world, [-16, 101, 3]);
        let mut actor = Explorer::default();
        actor.journey.dimension = Dimension::Nether;
        let trip = Travel {
            from: [-15, 103, -1],
            dest: Dimension::Nether,
            return_home: false,
        };
        source.entity(center(first), Body::Creature(Frog), 7);
        source.entities[0].paint(2);
        source.entities[0].age = 172;
        source.environment.love.insert(1, 521);
        source.families.fed(1, 27);
        source.alchemy.absorb(
            1,
            crate::alchemy::Dose {
                effect: crate::alchemy::Effect::FireResistance,
                ticks: 40,
                amplifier: 0,
                splash: false,
            },
            true,
        );
        source.burning.insert(1, 515);
        source.entity(center(first), Body::Young(Frog), 6);
        source.entity(center(first), Body::Creature(Cow), 10);
        source.entity(center(first), Body::Creature(Frog), 0);
        source.entity(center(other), Body::Creature(Frog), 10);
        source.entity(center([-16, 101, -2]), Body::Creature(Frog), 10);
        source.entity(center(trip.from), Body::Creature(Frog), 8);
        source.environment.cooldown.insert(7, 5_500);
        let mut dest = Life {
            time: 17,
            ..Life::default()
        };
        let feet = [0.5, 40., 0.5];
        dest.entity(feet, Body::Creature(Cow), 5);
        // The cow has a live clock. An edited save also names both
        // future arrivals, one with a remapped ID and one unchanged.
        dest.alchemy.powder_phase.extend([(1, 9), (2, 20), (7, 30)]);
        let mut saved = to_value(&dest).unwrap();
        saved["alchemy"][1]["powder"] = json!({"1": 9, "2": 140, "7": 118});
        let mut dest: Life = from_value(saved).unwrap();
        let frogs = source.take_gate_frogs(&mut world, &actor, trip).unwrap();
        assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        assert_eq!(
            source.entities.iter().map(|e| e.id).collect::<Vec<_>>(),
            [2, 3, 4, 5, 6]
        );
        assert!(source.environment.love.is_empty() && source.environment.cooldown.is_empty());
        assert_eq!(source.families.forget(1), None);
        dest.bring_gate_frogs(frogs, feet);
        dest.entity(feet, Body::Creature(Cow), 6);
        let mut dest: Life = serde_json::from_slice(&serde_json::to_vec(&dest).unwrap()).unwrap();
        assert_eq!(
            dest.entities.iter().map(|e| e.id).collect::<Vec<_>>(),
            [1, 2, 7, 8]
        );
        assert_eq!(dest.alchemy.powder_phase, [(1, 9)].into());
        assert_eq!(
            to_value(&dest).unwrap()["alchemy"][1]["powder"],
            json!({"1": 9})
        );
        let moved = &dest.entities[1];
        assert_eq!(
            (moved.health, moved.form.coat(), moved.age, moved.at),
            (7, 2, 172, feet)
        );
        assert_eq!(dest.environment.love[&2], 38);
        assert_eq!(dest.families.forget(2), Some(27));
        assert_eq!(dest.environment.cooldown[&7], 5_017);
        assert_eq!(dest.burning[&2], 32);
        assert!(dest.alchemy.fireproof(2));
        assert!(!source.alchemy.fireproof(1));
    }
}
