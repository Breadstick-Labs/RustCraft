//! Only living adult frogs sharing a player's active Nether field cross.
//! This handoff is consumed within a tick, before saves or views are built.
use super::*;
use crate::travel::{Dimension, Travel};

#[must_use = "restore the frogs at the confirmed gate"]
pub struct MovingFrogs(Vec<Frog>);

struct Frog {
    entity: Entity,
    love: u64,
    feeder: Option<u64>,
    cooldown: u64,
    burning: u64,
    wither: Option<u8>,
    effects: splash::Suspended,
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
        use Dimension::{Nether, Overworld};
        if travel.return_home
            || actor.vitals.health == 0
            || actor.item_set != crate::ItemSet::Current
            || actor.journey.dimension != travel.dest
            || !matches!(
                (Dimension::of(w), travel.dest),
                (Overworld, Nether) | (Nether, Overworld)
            )
        {
            return None;
        }
        let field = rustcraft_voxel::portals::active_field_at(w, travel.from)?;
        let now = self.time;
        let remaining = |until: Option<u64>| until.unwrap_or_default().saturating_sub(now);
        let mut frogs = Vec::new();
        for entity in self.entities.extract_if(.., |e| {
            e.health > 0
                && matches!(e.body, Body::Creature(Creature::Frog))
                && field.contains(&cell(e.at))
        }) {
            let id = entity.id;
            // Navigation and pair commitments refer to the old layer.
            self.brains.remove(&id);
            self.creature_recovery.remove(&id);
            frogs.push(Frog {
                entity,
                love: remaining(self.environment.love.remove(&id)),
                feeder: self.families.forget(id),
                cooldown: remaining(self.environment.cooldown.remove(&id)),
                burning: remaining(self.burning.remove(&id)),
                wither: self.flowers.mobs.suspend(id, now),
                effects: self.alchemy.suspend_creature(id),
            });
        }
        for frog in &frogs {
            self.forget_attacker(frog.entity.id);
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
            entity.id = id;
            entity.at = feet;
            self.entities.push(entity);
            if frog.love > 0 {
                self.environment
                    .love
                    .insert(id, self.time.saturating_add(frog.love));
                if let Some(owner) = frog.feeder {
                    self.families.fed(id, owner);
                }
            }
            if frog.cooldown > 0 {
                self.environment
                    .cooldown
                    .insert(id, self.time.saturating_add(frog.cooldown));
            }
            if frog.burning > 0 {
                self.burning
                    .insert(id, self.time.saturating_add(frog.burning));
            }
            if let Some(ticks) = frog.wither {
                self.flowers.mobs.expose(id, self.time, u64::from(ticks));
            }
            self.alchemy.resume_creature(id, frog.effects);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ItemSet;
    use rustcraft_voxel::portals;

    #[test]
    fn frog_gates_require_live_current_travelers_and_an_intact_source() {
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
        for (dest, home, health, items) in [
            (Dimension::Nether, true, 20, ItemSet::Current),
            (Dimension::End, false, 20, ItemSet::Current),
            (Dimension::Nether, false, 0, ItemSet::Current),
            (Dimension::Nether, false, 20, ItemSet::Chest),
        ] {
            actor.journey.dimension = dest;
            trip.dest = dest;
            trip.return_home = home;
            actor.vitals.health = health;
            actor.item_set = items;
            assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        }
        actor.item_set = ItemSet::Current;
        world.set(1, 98, 2, Block::Air);
        assert!(source.take_gate_frogs(&mut world, &actor, trip).is_none());
        assert_eq!(source.entities.len(), 1);
    }

    #[test]
    fn frog_gates_move_only_live_adults_in_the_same_field_and_rebase_timers() {
        use Creature::{Cow, Frog};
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
