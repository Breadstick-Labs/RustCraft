//! Only adults can bond. A visitor can feed an existing pet without
//! changing either its owner or the owner inherited by a future offspring.
use super::*;
use crate::fish;

impl Creature {
    pub fn nautilus(self) -> bool {
        matches!(self, Self::Nautilus | Self::ZombieNautilus)
    }
}

impl Actor {
    pub(in crate::life) fn nautilus_accepts(&self, held: u16, bonded: bool) -> bool {
        matches!(held, fish::PUFFER | fish::PUFFER_BUCKET)
            || matches!(self.body, Body::Young(_))
            || bonded
    }
}

impl Life {
    // Eligible juveniles and healthy adults use the common growth,
    // cooldown and feeding path. Taming and healing each take one meal.
    pub(in crate::life) fn nautilus_meal(
        &mut self,
        actor: &mut Explorer,
        index: usize,
        held: u16,
    ) -> Option<Feedback> {
        let e = &mut self.entities[index];
        if matches!(e.body, Body::Young(_)) {
            return None;
        }
        let id = e.id;
        if !self.environment.owner.contains_key(&id) {
            self.wild_since.remove(&id);
            if !mix(self.time ^ id).is_multiple_of(3) {
                return Some(Feedback::Taming);
            }
            self.bond_to(id, actor);
            if let Some(brain) = self.brains.get_mut(&id) {
                brain.nautilus = None;
            }
            actor.achieve(crate::progress::Goal::Tame);
            return Some(Feedback::Tamed);
        }
        let max = Creature::Nautilus.max_hp();
        let mount = self.horses.get_mut(&id);
        if !mount
            .as_ref()
            .map_or(e.health < max, |h| h.injured(e.health))
        {
            return None;
        }
        let fish = match held {
            fish::COD_BUCKET => 349,
            fish::SALMON_BUCKET => fish::RAW_SALMON,
            fish::REEF_BUCKET => fish::REEF,
            fish::PUFFER_BUCKET => fish::PUFFER,
            _ => held,
        };
        let (nutrition, _) = food::nutrition(fish).expect("accepted fish");
        let amount = 2 * u16::from(nutrition);
        if let Some(mount) = mount {
            mount.heal(&mut e.health, amount);
        } else {
            e.health = (e.health + amount).min(max);
        }
        Some(Feedback::Healed)
    }
}
