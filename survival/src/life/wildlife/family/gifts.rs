//! Antenna flowers and swallowed items travel with their owners across
//! unloaded cells. Only residents in this step can give or retrieve one.
use super::*;
use Creature::{CopperGolem, Fox, IronGolem, SulfurCube, Villager};

fn near(iron: Mob, target: Mob) -> bool {
    let [width, height, _] = IronGolem.species().dimensions(false);
    let [other, tall, _] = target.kind.species().dimensions(target.young);
    target.at[1] < iron.at[1] + height + 2.
        && target.at[1] + tall > iron.at[1] - 2.
        && [0, 2]
            .iter()
            .all(|&i| (iron.at[i] - target.at[i]).abs() < 6. + (width + other) * 0.5)
}

pub(in crate::life::wildlife) fn visible(w: &mut World, a: Point, b: Point) -> bool {
    // Both ranges are shorter than a column. Check all four corners,
    // since a diagonal sight line may cross a third column at a seam.
    [a, b].into_iter().all(|p| {
        [a, b]
            .into_iter()
            .all(|q| w.loaded_block(cell([p[0], p[1], q[2]])).is_some())
    }) && clear_line(w, a, b)
}

impl Life {
    pub(super) fn gifts(&mut self, w: &mut World, mobs: &[(usize, Mob)]) {
        self.families.rebounds.retain(|id, tick| {
            self.time.checked_sub(*tick).is_some_and(|a| a < 3)
                && self.families.carried.contains_key(id)
        });
        if !self.families.carried.is_empty()
            || !self.families.fox_chew.is_empty()
            || !self.families.pickup_delay.is_empty()
            || !self.families.offers.is_empty()
            || !self.families.flight.is_empty()
            || !self.families.primer.is_empty()
        {
            // Include inactive entities and pending deaths. Loot settlement
            // takes the real stack before the defeated body is discarded.
            let owners: BTreeMap<_, _> = self
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Creature(k @ (IronGolem | CopperGolem | SulfurCube | Villager | Fox)) => {
                        Some((e.id, k))
                    }
                    Body::Young(Fox) if self.families.fox_chew.contains_key(&e.id) => {
                        Some((e.id, Fox))
                    }
                    Body::Young(Villager) => Some((e.id, Villager)),
                    _ => None,
                })
                .collect();
            self.families
                .carried
                .retain(|id, item| match owners.get(id) {
                    Some(Fox) if self.families.fox_chew.contains_key(id) => {
                        item.count == 1 && item.valid()
                    }
                    Some(Fox) => item.fox_treasure(),
                    Some(CopperGolem) => *item == farming::POPPY,
                    Some(SulfurCube) => item.count == 1 && Swallowed::of(*item).is_some(),
                    _ => false,
                });
            self.families.fox_chew.retain(|id, _| {
                owners.get(id) == Some(&Fox) && self.families.carried.contains_key(id)
            });
            self.families
                .pickup_delay
                .retain(|id, _| owners.get(id) == Some(&SulfurCube));
            self.families.offers.retain(|id, (target, _)| {
                owners.get(id) == Some(&IronGolem)
                    && matches!(owners.get(target), Some(CopperGolem | Villager))
            });
            self.families.flight.retain(|id, _| {
                owners.get(id) == Some(&SulfurCube) && self.families.carried.contains_key(id)
            });
            self.families.primer.retain(|id, left| {
                owners.get(id) == Some(&SulfurCube)
                    && self.families.carried.get(id) == Some(&Stack::one(46))
                    && (1..=120).contains(left)
            });
        }
        for &(index, mob) in mobs {
            if mob.young
                || !matches!(mob.kind, IronGolem | SulfurCube)
                || w.loaded_block(cell(mob.at)).is_none()
            {
                continue;
            }
            if mob.kind == IronGolem {
                self.offer_flower(w, mob, mobs);
            } else if !self.families.carried.contains_key(&mob.id) {
                self.swallow_drop(w, index, mob);
            }
        }
    }

    fn swallow_drop(&mut self, w: &mut World, index: usize, mob: Mob) {
        if let Some(ticks) = self.families.pickup_delay.get_mut(&mob.id) {
            *ticks = ticks.saturating_sub(1);
            if *ticks != 0 {
                return;
            }
            self.families.pickup_delay.remove(&mob.id);
        }
        // The search and post-shearing clock continue while the actual
        // transfer from a loose stack is disabled.
        if !self.rules.mob_griefing {
            return;
        }
        let picked = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let Body::Drop(item) = e.body else {
                    return None;
                };
                (e.health != 0
                    && self.pickups.can_collect(e, mob.at)
                    && Swallowed::of(item).is_some()
                    && visible(w, above(mob.at, 0.5), e.at))
                .then_some((i, e.id, item))
            })
            .min_by_key(|&(_, id, _)| id);
        if let Some((i, id, item)) = picked
            && self.give_block(index, item)
        {
            if Swallowed::of(item) == Some(Swallowed::Tnt)
                && let Some(owner) = self.pickups.thrower(id)
            {
                self.achievements
                    .award(owner, crate::progress::Goal::ExplosiveCube);
            }
            if item.count == 1 {
                self.entities[i].health = 0;
                self.pickups.remove(id);
            } else {
                self.entities[i].body = Body::Drop(Stack {
                    count: item.count - 1,
                    ..item
                });
            }
        }
    }

    fn offer_flower(&mut self, w: &mut World, iron: Mob, mobs: &[(usize, Mob)]) {
        if self
            .brains
            .get(&iron.id)
            .is_some_and(|b| b.plan.goal == Goal::Pursue)
            || self
                .environment
                .angry
                .get(&iron.id)
                .is_some_and(|&until| until > self.time)
        {
            self.families.offers.remove(&iron.id);
            return;
        }
        if let Some((id, left)) = self.families.offers.get_mut(&iron.id) {
            *left = left.saturating_sub(1);
            if *left != 0 {
                return;
            }
            let id = *id;
            self.families.offers.remove(&iron.id);
            if let Some(&(i, other)) = mobs.iter().find(|(_, m)| m.id == id)
                && other.kind == CopperGolem
                && !other.young
                && near(iron, other)
                && w.loaded_block(cell(other.at)).is_some()
                && visible(
                    w,
                    above(iron.at, iron.eye_height()),
                    above(other.at, other.eye_height()),
                )
                && !self.families.carried.contains_key(&id)
            {
                self.families.carried.insert(id, farming::POPPY);
                self.entities[i].carry_copper(true);
            }
            return;
        }
        if self.night()
            || !w.generator().is_overworld()
            || !mix(w.seed() ^ iron.id.rotate_left(31) ^ self.time).is_multiple_of(8000)
        {
            return;
        }
        let nearest = mobs
            .iter()
            .map(|&(_, m)| m)
            .filter(|&m| {
                matches!(m.kind, CopperGolem | Villager)
                    && near(iron, m)
                    && dist(iron.at, m.at) <= 36.
                    && visible(
                        w,
                        above(iron.at, iron.eye_height()),
                        above(m.at, m.eye_height()),
                    )
            })
            .min_by(|a, b| {
                dist(iron.at, a.at)
                    .total_cmp(&dist(iron.at, b.at))
                    .then(a.id.cmp(&b.id))
            });
        if let Some(target) = nearest {
            self.families.offers.insert(iron.id, (target.id, 400));
        }
    }
}
