//! Check a player crossing and suspend creature timers during the handoff.
//! This handoff is consumed within a tick, before saves or views are built.
use super::*;
use crate::travel::{Dimension, Travel};

#[must_use = "restore the frogs at the confirmed gate"]
pub struct MovingFrogs(Vec<Frog>);

struct Frog {
    entity: Entity,
    timers: GateTimers,
}

pub(super) struct GateTimers {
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

impl GateTimers {
    pub(super) fn take(src: &mut Life, id: u64) -> Self {
        let now = src.time;
        let remaining = |until: Option<u64>| until.unwrap_or_default().saturating_sub(now);
        Self {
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

    pub(super) fn resume(self, dest: &mut Life, id: u64) {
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
            })
            .collect();
        for entity in departing {
            let id = entity.id;
            self.brains.remove(&id);
            self.creature_recovery.remove(&id);
            self.forget_attacker(id);
            frogs.push(Frog {
                entity,
                timers: GateTimers::take(self, id),
            });
        }
        (!frogs.is_empty()).then_some(MovingFrogs(frogs))
    }

    pub fn bring_gate_frogs(&mut self, frogs: MovingFrogs, feet: Point) {
        for frog in frogs.0 {
            // Entity IDs and clocks are local to each dimension. Never
            // reuse an ID already issued here, even for a departed animal.
            let mut entity = frog.entity;
            let id = entity.id.max(self.next_id.wrapping_add(1));
            self.next_id = id;
            self.alchemy.clear_powder(id);
            entity.id = id;
            entity.at = feet;
            self.entities.push(entity);
            frog.timers.resume(self, id);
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
        source.entities[0].fleece = 2;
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
            (moved.health, moved.fleece, moved.age, moved.at),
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
