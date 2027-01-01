//! Grazers choose a loaded crop, approach it and recheck the plant at contact.
//! Never hold a mutable block or entity reference across the movement phase.
use super::*;

fn edible(kind: Creature, block: Block) -> bool {
    match kind {
        Creature::Rabbit => block.carrot_age() == Some(7),
        Creature::Fox => matches!(block.sweet_berry_age(), Some(2..=3)) || block.berries(),
        _ => false,
    }
}

impl Brain {
    pub(super) fn find_crop(&self, w: &World, s: &Senses) -> Option<Plan> {
        let [x, y, z] = cell(s.me.at);
        let site = neighborhood(x, z, if self.kind == Creature::Fox { 12 } else { 16 })
            .map(|[x, z]| [x, y, z])
            .filter(|&p| w.loaded_block(p).is_some_and(|b| edible(self.kind, b)))
            .min_by_key(|&[a, _, b]| (a - x).pow(2) + (b - z).pow(2))?;
        let mut aim = center(site);
        aim[1] = y as f32;
        let stride = if self.kind == Creature::Fox {
            0.09
        } else {
            0.07
        };
        let walk = (dist(s.me.at, aim).sqrt() / stride) as u64;
        Some(
            Plan::go(Goal::Forage, aim, stride)
                .within(0.65)
                .until(s.now + walk + 100),
        )
    }

    pub(in crate::life::wildlife) fn bite_site(
        &mut self,
        w: &mut World,
        e: &Entity,
        now: u64,
    ) -> Option<Cell> {
        let site = cell(self.plan.destination);
        if e.health == 0
            || self.plan.goal != Goal::Forage
            || now < self.next_growth_bonus
            || !self.plan.reached(e.at)
            || cell(e.at)[1] != site[1]
            || !w.loaded_block(site).is_some_and(|b| edible(self.kind, b))
            || !clear_line(w, above(e.at, 0.3), center(site))
        {
            self.grazing = 0;
            return None;
        }
        self.grazing = self.grazing.saturating_add(1);
        if self.kind == Creature::Fox && self.grazing < 40 {
            return None;
        }
        self.grazing = 0;
        // The saved grazing timer is exclusive to grazers. A second animal
        // reaching the same plant must still compete for the actual crop.
        self.next_growth_bonus = now + if self.kind == Creature::Fox { 100 } else { 40 };
        self.plan.until = now;
        Some(site)
    }
}

impl Life {
    pub(in crate::life::wildlife) fn forage_bite(
        &mut self,
        w: &mut World,
        kind: Creature,
        site: Cell,
        id: u64,
    ) {
        if !self.rules.mob_griefing {
            return;
        }
        let Some(plant) = w.loaded_block(site).filter(|&b| edible(kind, b)) else {
            return;
        };
        let next = if kind == Creature::Rabbit {
            Block::carrots(6)
        } else if plant.berries() {
            Block::cave_vine(plant.cave_age(), false)
        } else {
            Block::sweet_berry_bush(1)
        };
        if self.change(w, site, next) {
            if let Some(age) = plant.sweet_berry_age() {
                let mut harvest =
                    crate::mining::HarvestRoll::new(w.seed(), self.time, site).berries(age, 0);
                // A full mouth leaves the entire harvest on the ground.
                if !self.families.carried.contains_key(&id) {
                    self.fox_equip(id, Stack::one(harvest.id));
                    harvest.count -= 1;
                }
                if harvest.count > 0 {
                    self.drop_stack(center(site), harvest);
                }
            } else if plant.berries() {
                // A cave vine releases one loose berry. Even a fox with
                // an empty mouth must pick it up like any other find.
                self.drop_stack(center(site), Stack::one(199));
            }
            self.machines.vibrate(w, site, self.time, 8, false);
        }
    }
}
