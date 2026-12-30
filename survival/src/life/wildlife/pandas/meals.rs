//! A panda picks up the whole loose stack. The host retains custody until
//! the last bite, an interruption, or ordinary death settlement.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life) enum Meal {
    Biting { food: Stack, left: u8 },
    Cooling(u16),
}

impl Meal {
    pub(in crate::life) fn food(&self) -> Option<Stack> {
        match *self {
            Meal::Biting { food, .. } => Some(food),
            Meal::Cooling(_) => None,
        }
    }

    fn valid(self) -> bool {
        match self {
            Meal::Biting { food, left } => edible(food) && (1..=120).contains(&left),
            Meal::Cooling(left) => (1..=3180).contains(&left),
        }
    }
}

fn edible(item: Stack) -> bool {
    matches!(item.id, 203 | 354) && item.valid()
}

// Index only edible drops, once and only if a free adult is active. A
// second panda may see a stale index, so check eligibility again at take.
type Columns = BTreeMap<(i32, i32), Vec<usize>>;

#[derive(Default)]
pub(in crate::life::wildlife) struct Forage(Option<Columns>);

fn column(at: Point) -> (i32, i32) {
    let [x, _, z] = cell(at);
    (x >> 4, z >> 4)
}

impl Forage {
    fn find(&mut self, life: &Life, w: &mut World, me: Mob, range: f32) -> Option<(usize, bool)> {
        let food = self.0.get_or_insert_with(|| {
            let mut drops = Columns::new();
            for (i, e) in life.entities.iter().enumerate() {
                if let Body::Drop(stack) = e.body
                    && e.health > 0
                    && edible(stack)
                    && life.pickups.available(e)
                {
                    drops.entry(column(e.at)).or_default().push(i);
                }
            }
            drops
        });
        if food.is_empty() {
            return None;
        }
        let (x, z) = column(me.at);
        let mut best = None;
        let mut limit = (true, u64::MAX);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(entries) = food.get(&(x + dx, z + dz)) else {
                    continue;
                };
                for &i in entries {
                    let e = &life.entities[i];
                    if e.health == 0
                        || !matches!(e.body, Body::Drop(s) if edible(s))
                        || !life.pickups.available(e)
                    {
                        continue;
                    }
                    let overlaps = |d: f32, h: f32| {
                        e.at[1] + 0.25 > me.at[1] - h
                            && e.at[1] < me.at[1] + me.height() + h
                            && [0, 2]
                                .into_iter()
                                .all(|a| (e.at[a] - me.at[a]).abs() < me.radius() + 0.125 + d)
                    };
                    if !overlaps(range, range) {
                        continue;
                    }
                    let close = overlaps(1., 0.);
                    // A reachable meal wins. Stable drop IDs break ties across
                    // columns, independent of actor order after a checkpoint.
                    let score = (!close, e.id);
                    if score < limit
                        && family::gifts::visible(w, above(me.at, me.eye_height()), e.at)
                    {
                        best = Some((i, close));
                        limit = score;
                    }
                }
            }
        }
        best
    }
}

impl Life {
    pub(in crate::life) fn valid_panda_meals(&self) -> bool {
        let meals = &self.families.panda_meals;
        if meals.is_empty() {
            return true;
        }
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            if let Some(meal) = meals.get(&e.id)
                && (!matches!(e.body, Body::Creature(Creature::Panda))
                    || !meal.valid()
                    || e.id == 0
                    || e.id > self.next_id
                    || !seen.insert(e.id))
            {
                return false;
            }
        }
        seen.len() == meals.len()
    }

    pub(in crate::life::wildlife) fn panda_turn(
        &mut self,
        w: &mut World,
        s: &Senses,
        forage: &mut Forage,
        collected: &mut BTreeSet<u64>,
    ) -> Option<Point> {
        let me = s.me;
        let id = me.id;
        let meal = self.families.panda_meals.get(&id).copied();
        let block = w.loaded_block(cell(me.at))?;
        if let Some(Meal::Cooling(left)) = meal {
            if left > 1 {
                self.families
                    .panda_meals
                    .insert(id, Meal::Cooling(left - 1));
            } else {
                self.families.panda_meals.remove(&id);
            }
            return None;
        }
        if meal.is_none() && !self.rules.mob_griefing {
            return None;
        }
        let brain = self.brains.get(&id);
        let found = if meal.is_none() {
            let range = if brain.is_some_and(|b| b.plan.goal == Goal::Gather) {
                8.
            } else {
                6.
            };
            Some(forage.find(self, w, me, range)?)
        } else {
            None
        };
        let busy = s.mate.is_some()
            || terrain::water(block)
            || s.lead.is_some_and(|end| dist(end, me.at) > 3.5 * 3.5)
            || self.affection.contains_key(&id)
            || self.burning.contains_key(&id)
            || brain.is_some_and(|b| {
                b.alarm.is_some()
                    || b.defend.is_some()
                    || matches!(b.panda, Some(Activity::OnBack | Activity::Rolling { .. }))
            })
            || me.form.coat() == Worried as u8
                && (s.sitting
                    || s.visible_player(w, 8., |_| true).is_some()
                    || s.visible_mob(w, 4., |m| m.kind.monster()).is_some());
        if let Some(Meal::Biting { food, left }) = meal {
            if busy {
                let delay = if me.form.coat() == Lazy as u8 {
                    50
                } else {
                    150
                };
                let ticks = 20 * (10 + s.draw(w) % delay);
                self.families
                    .panda_meals
                    .insert(id, Meal::Cooling(ticks as u16));
                self.drop_stack(above(me.at, 0.2), food);
                return None;
            }
            if left <= 1 {
                self.families.panda_meals.remove(&id);
                return None;
            }
            self.families.panda_meals.insert(
                id,
                Meal::Biting {
                    food,
                    left: left - 1,
                },
            );
            return Some(me.at);
        }
        if busy {
            return None;
        }
        let (i, close) = found?;
        let drop = &mut self.entities[i];
        if !close {
            return Some(drop.at);
        }
        let Body::Drop(food) = drop.body else {
            return None;
        };
        self.pickups.remove(drop.id);
        collected.insert(drop.id);
        drop.health = 0;
        // A full meal takes just over five seconds of active simulation.
        let left = 101 + (s.draw(w) % 20) as u8;
        self.families
            .panda_meals
            .insert(id, Meal::Biting { food, left });
        Some(me.at)
    }
}
