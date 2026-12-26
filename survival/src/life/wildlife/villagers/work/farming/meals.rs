//! Villagers share loose provisions. Only a completed breeding attempt
//! consumes a meal, and food points left over carry into the next attempt.
use super::*;

#[cfg(test)]
mod tests;

const MEAL: u16 = 12;

pub(super) fn load_remainder<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u8, D::Error> {
    let points = u8::deserialize(de)?;
    // Bread is the largest single bite at four points.
    if points >= 4 {
        return Err(serde::de::Error::custom("Invalid villager meal remainder"));
    }
    Ok(points)
}

fn nutrition(item: u16) -> u16 {
    match item {
        BREAD => 4,
        CARROT | POTATO | BEETROOT => 1,
        _ => 0,
    }
}

impl Farm {
    fn food(&self) -> u16 {
        self.slots
            .iter()
            .flatten()
            .map(|s| nutrition(s.id) * u16::from(s.count))
            .sum()
    }

    fn eat(&mut self) {
        let mut points = u16::from(self.remainder);
        for slot in &mut self.slots {
            let Some(s) = *slot else { continue };
            let value = nutrition(s.id);
            if value == 0 {
                continue;
            }
            while points < MEAL && slot.is_some() {
                points += value;
                consume(slot);
            }
            if points >= MEAL {
                self.remainder = (points - MEAL) as u8;
                return;
            }
        }
        unreachable!("both meals checked before eating");
    }
}

impl Career {
    pub(in crate::life::wildlife) fn willing(&self) -> bool {
        self.farm
            .as_ref()
            .is_some_and(|f| f.food() + u16::from(f.remainder) >= MEAL)
    }
}

impl Life {
    // A direct feeding has already taken the player's bread. Validate
    // both inventories before changing either, including on a reload.
    pub(in crate::life::wildlife) fn pay_villager_meals(&mut self, pair: [u64; 2]) -> bool {
        let prepaid = pair.map(|id| {
            self.environment
                .love
                .get(&id)
                .is_some_and(|&end| end > self.time)
        });
        if pair[0] == pair[1]
            || pair
                .into_iter()
                .zip(prepaid)
                .any(|(id, paid)| !paid && !self.careers.get(&id).is_some_and(Career::willing))
        {
            return false;
        }
        for (id, paid) in pair.into_iter().zip(prepaid) {
            if !paid {
                self.careers
                    .get_mut(&id)
                    .unwrap()
                    .farm
                    .as_mut()
                    .unwrap()
                    .eat();
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
struct Neighbor {
    at: Point,
    needs_food: bool,
    job: Profession,
}

impl Farm {
    fn gifts(&self, job: Profession, to: Neighbor) -> impl Iterator<Item = (usize, Stack)> + use<> {
        // The sharing threshold counts inventory food only. Look for one
        // sufficiently large stack, even when the total spans many slots.
        let find = |accept: fn(Stack) -> bool| {
            self.slots.iter().enumerate().find_map(|(i, slot)| {
                let s = (*slot)?;
                if !accept(s) {
                    return None;
                }
                let count = if s.count > crate::item(s.id)?.limit / 2 {
                    s.count / 2
                } else {
                    s.count.saturating_sub(24)
                };
                (count > 0).then_some((i, Stack { count, ..s }))
            })
        };
        let farmer = job == Profession::Farmer;
        // Food and job supplies are independent, disjoint categories.
        // A single visit may send one stack from each.
        let meal = if (farmer || to.needs_food) && self.food() >= 2 * MEAL {
            find(|s| nutrition(s.id) > 0)
        } else {
            None
        };
        let supplies = if farmer && self.count(WHEAT) > 32 {
            find(|s| s.id == WHEAT)
        } else if !farmer && to.job == Profession::Farmer {
            find(|s| matches!(s.id, WHEAT | SEEDS | BEETROOT_SEEDS) || s.matches(BONE_MEAL))
        } else {
            None
        };
        meal.into_iter().chain(supplies)
    }

    fn share(
        &mut self,
        l: &mut Life,
        w: &mut World,
        mobs: &[(usize, Mob)],
        m: Mob,
        job: Profession,
    ) {
        if !self.slots.iter().flatten().any(|s| s.count > 24) {
            return;
        }
        let mut best = (5., u64::MAX);
        let mut neighbor = None;
        for &(i, other) in mobs {
            if other.kind != Creature::Villager || other.id == m.id || other.young {
                continue;
            }
            let rank = (dist(m.at, other.at), other.id);
            if rank >= best
                || l.mill
                    .as_ref()
                    .is_some_and(|mill| mill.trader == Some(other.id))
                || w.loaded_block(cell(other.at)).is_none()
                || l.villager_interrupted(other.id)
            {
                continue;
            }
            let to = Neighbor {
                at: other.at,
                needs_food: l
                    .careers
                    .get(&other.id)
                    .and_then(|c| c.farm.as_ref())
                    .is_none_or(|f| f.food() < MEAL),
                job: l.entities[i].villager().unwrap().profession,
            };
            if self.gifts(job, to).next().is_some()
                && clear_line(w, above(m.at, 1.2), above(other.at, 1.2))
            {
                best = rank;
                neighbor = Some(to);
            }
        }
        let Some(to) = neighbor else { return };
        // Aim for the recipient's feet when the pickup delay expires.
        // These remain regular drops that a hopper or player can intercept.
        let mut velocity = std::array::from_fn(|i| (to.at[i] - m.at[i]) * 0.1);
        velocity[1] += 0.1;
        for (i, s) in self.gifts(job, to) {
            self.slots[i].as_mut().unwrap().count -= s.count;
            l.drop_stack(above(m.at, 1.2), s);
            l.pickups.deliver(l.next_id, velocity);
        }
    }
}

impl Life {
    pub(in crate::life::wildlife::villagers::work) fn villager_meals(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        players: &[Observer],
        index: usize,
        m: Mob,
    ) {
        if self.world_time() % DAY >= 12_000
            || self.villager_interrupted(m.id)
            || w.loaded_block(cell(m.at)).is_none()
        {
            return;
        }
        let job = self.entities[index].villager().unwrap().profession;
        let mut saved = self.careers.get_mut(&m.id).and_then(|c| c.farm.take());
        let mut fresh = Farm::default();
        let inventory = saved.as_deref_mut().unwrap_or(&mut fresh);
        // Active farmers already collected on the way to their plot.
        if job != Profession::Farmer || self.time >= inventory.next {
            inventory.collect(self, w, m.at, players, job);
        }
        inventory.share(self, w, mobs, m, job);
        if saved.is_some() || fresh.has_items() {
            self.careers.entry(m.id).or_default().farm =
                Some(saved.unwrap_or_else(|| Box::new(fresh)));
        }
    }
}
