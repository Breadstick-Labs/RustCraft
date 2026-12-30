//! A spyglass magnifies the view without increasing melee or block reach.
use super::*;
use crate::{
    dragon::Phase,
    life::arrows::flight::{BodyHit, Sweep},
    progress::Goal as Achievement,
};
use rustcraft_voxel::player::Player;

impl Life {
    /// Called for the initial press and each subsequent held camera sample.
    /// A client cannot nominate an entity or claim an unobstructed view.
    pub fn observe_spyglass(
        &self,
        world: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
    ) {
        use Achievement::{SpyDragon, SpyGhast, SpyParrot};
        if a.vitals.health == 0
            || a.station != Station::Closed
            || a.interaction.resting()
            || a.journey.ending == crate::encounter::Ending::Reading
            || self.arrivals.contains_key(&a.owner)
            || !a
                .targeting_stack(aim.slot)
                .is_some_and(|s| s.id == 840 && s.valid())
            || [SpyDragon, SpyGhast, SpyParrot]
                .into_iter()
                .all(|g| a.journal.has(g))
        {
            return;
        }
        let eye = player.map_or_else(
            || terrain::above(aim.feet, a.eye_height(false)),
            |p| a.aiming_player(p).eye().to_array(),
        );
        // Use unpadded body bounds. Indices span both ordinary bodies and
        // encounters in this snapshot, including separately summoned dragons.
        let mut ray = Sweep::new(eye, aim.direction.map(|v| v * 100.), 0, None);
        for (i, entity) in self.entities.iter().enumerate() {
            if entity.health > 0
                && let Some(body) = entity.collision_body()
            {
                ray.test(
                    BodyHit::Creature(i as u64),
                    body.at,
                    body.radius(),
                    body.height(),
                );
            }
        }
        for (i, dragon) in self.encounter.dragons().enumerate() {
            if dragon.phase == Phase::Flying && dragon.health > 0 {
                let key = BodyHit::Creature((self.entities.len() + i) as u64);
                ray.sphere(key, dragon.position, 3.);
                ray.sphere(key, dragon.head(), 2.5_f32.sqrt());
            }
        }
        for &(owner, index) in &self.growth_slots {
            if owner != a.owner
                && let Some(i) = index
            {
                ray.test(BodyHit::Player(owner), self.growth_players[i], 0.3, 1.8);
            }
        }
        ray.cart(&self.fleet);
        let Some(BodyHit::Creature(index)) = ray.hit else {
            return;
        };
        let index = index as usize;
        let (goal, at) = if let Some(entity) = self.entities.get(index) {
            let Some(body) = entity.collision_body() else {
                return;
            };
            let goal = match body.kind {
                Creature::Parrot => SpyParrot,
                Creature::Ghast => SpyGhast,
                _ => return,
            };
            (goal, terrain::above(body.at, body.eye_height()))
        } else {
            let Some(dragon) = self.encounter.dragons().nth(index - self.entities.len()) else {
                return;
            };
            (SpyDragon, dragon.head())
        };
        if !a.journal.has(goal) && terrain::loaded_sight(world, eye, at) {
            a.achieve(goal);
        }
    }
}

#[cfg(test)]
mod tests;
