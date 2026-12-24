//! The mouth owns one real stack unit. A visible copy must never hold
//! authority over that unit or over packed inventories referenced by it.
use super::*;
use crate::alchemy::{Dose, Effect};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Mouth {
    pub(super) item: Stack,
    pub(super) held: u16,
    chewing: bool,
}

impl Mouth {
    fn new(item: Stack) -> Self {
        Self {
            item,
            held: 0,
            chewing: false,
        }
    }
}

fn edible(item: Stack) -> bool {
    item.id == 650 || food::nutrition(item.id).is_some()
}

fn prize(roll: u64) -> Option<Stack> {
    Some(Stack::one(match roll % 100 {
        0 => 388,
        1..=2 => 586,
        3..=4 => 415,
        5..=7 => 344,
        8..=11 => 296,
        12..=15 => 334,
        16..=19 => 288,
        _ => return None,
    }))
}

impl Life {
    pub(super) fn fox_arrival(&mut self, roll: u64) {
        if let Some(item) = prize(mix(roll ^ self.next_id.rotate_left(15) ^ 0xf071)) {
            self.families.mouths.insert(self.next_id, Mouth::new(item));
        }
    }

    pub(in crate::life) fn mouth_stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.families.mouths.values().map(|m| m.item)
    }

    pub(in crate::life) fn valid_mouths(&self) -> bool {
        let saved = &self.families.mouths;
        if saved.is_empty() {
            return true;
        }
        let mut seen = BTreeSet::new();
        for e in &self.entities {
            if let Some(m) = saved.get(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || !matches!(
                        e.body,
                        Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                    )
                    || !seen.insert(e.id)
                    || m.item.count != 1
                    || !m.item.valid()
                    || m.chewing && (m.held <= 560 || !edible(m.item)))
            {
                return false;
            }
        }
        seen.len() == saved.len()
    }

    pub(in crate::life) fn fox_pose(&self, id: u64) -> FoxPose {
        if self.families.mouths.get(&id).is_some_and(|m| m.chewing) {
            FoxPose::Chew
        } else {
            FoxPose::Ordinary
        }
    }

    fn swallow(&mut self, w: &mut World, index: usize, s: &Senses, meal: Stack) {
        let id = s.me.id;
        let roll = s.draw(w);
        let mut dose = |effect, ticks, amplifier| {
            self.alchemy.absorb(
                id,
                Dose {
                    effect,
                    ticks,
                    amplifier,
                    splash: false,
                },
                true,
            )
        };
        match meal.id {
            322 => dose(Effect::Regeneration, 100, 1),
            701 => {
                dose(Effect::Regeneration, 400, 1);
                dose(Effect::FireResistance, 6000, 0);
                dose(Effect::Resistance, 6000, 0);
            }
            375 => dose(Effect::Poison, 100, 0),
            crate::orchard::POISONOUS_POTATO if roll % 10 < 6 => dose(Effect::Poison, 100, 0),
            crate::fish::PUFFER => {
                dose(Effect::Poison, 1200, 1);
                dose(Effect::Hunger, 300, 2);
                dose(Effect::Nausea, 300, 0);
            }
            365 if roll % 10 < 3 => dose(Effect::Hunger, 600, 0),
            367 if roll % 10 < 8 => dose(Effect::Hunger, 600, 0),
            650 => {
                for trial in 0..16 {
                    let draw = mix(roll ^ trial);
                    let mut at = s.me.at;
                    for (i, v) in at.iter_mut().enumerate() {
                        *v += ((draw >> (i * 8)) & 15) as f32 - 8.;
                    }
                    if terrain::loaded_space(w, at, s.me.radius(), s.me.height())
                        && let Some(dest) = terrain::landing(w, s.me, at, 8., 0.)
                        && dist(dest, s.me.at) > 1.
                        && !s
                            .players
                            .iter()
                            .any(|p| p.active && dist(dest, p.feet) < 1.)
                        && terrain::loaded_space(w, dest, s.me.radius(), s.me.height())
                        && !s.others.iter().any(|&(_, other)| {
                            if other.id == id {
                                return false;
                            }
                            let mut me = s.me;
                            me.at = dest;
                            me.overlaps(other)
                        })
                    {
                        self.entities[index].at = dest;
                        self.brains.remove(&id);
                        return;
                    }
                }
            }
            _ => {}
        }
        if let Some(dose) = meal.stew_effect() {
            self.alchemy.absorb(id, dose, true);
        }
        let container = match meal.id {
            282 | 413 | 682 | crate::orchard::BEETROOT_SOUP => 281,
            620 => 374,
            _ => return,
        };
        self.families
            .mouths
            .insert(id, Mouth::new(Stack::one(container)));
    }

    /// Search with an empty mouth. A fox carrying an object can still
    /// exchange it for food at its feet. Two foods never displace each other.
    pub(super) fn fox_scavenge(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
        piles: &[usize],
        collected: &mut BTreeSet<u64>,
    ) -> Option<Point> {
        let me = s.me;
        let busy = self
            .brains
            .get(&me.id)
            .is_some_and(|b| matches!(b.plan.goal, Goal::Pursue | Goal::Skirmish | Goal::Sit));
        let held = self.families.mouths.get_mut(&me.id);
        let occupied = held.is_some();
        if let Some(mouth) = held {
            mouth.held = mouth.held.saturating_add(1);
            mouth.chewing = false;
            if edible(mouth.item) {
                if !busy && mouth.held > 560 && terrain::landing(w, me, me.at, 0.06, 0.01).is_some()
                {
                    if mouth.held > 600 {
                        let meal = mouth.item;
                        self.families.mouths.remove(&me.id);
                        self.swallow(w, index, s, meal);
                    } else {
                        mouth.chewing = true;
                    }
                }
                return None;
            }
        }
        if busy || s.mate.is_some() {
            return None;
        }
        let mut best = None;
        let mut rank = (u32::MAX, u64::MAX);
        for &i in piles {
            let e = &self.entities[i];
            let Body::Drop(item) = e.body else {
                continue;
            };
            if e.health == 0 || !self.pickups.available(e) || !item.valid() {
                continue;
            }
            let close = [0, 2]
                .into_iter()
                .all(|k| (me.at[k] - e.at[k]).abs() < me.radius() + 1.125)
                && e.at[1] > me.at[1] - 0.25
                && e.at[1] < me.at[1] + me.height();
            let key = (dist(me.at, e.at).to_bits(), e.id);
            if key >= rank
                || occupied && (!close || !edible(item))
                || (0..3).any(|k| (me.at[k] - e.at[k]).abs() > 8.25)
                || w.loaded_block(cell(e.at)).is_none()
                || !self.exact_home(item)
                || !clear_line(w, above(me.at, me.eye_height()), above(e.at, 0.125))
            {
                continue;
            }
            best = Some((i, item, close));
            rank = key;
        }
        let (i, item, close) = best?;
        let pile = &mut self.entities[i];
        if !close {
            return Some(pile.at);
        }
        if item.count == 1 {
            self.pickups.remove(pile.id);
            pile.health = 0;
            collected.insert(pile.id);
        } else {
            pile.body = Body::Drop(Stack {
                count: item.count - 1,
                ..item
            });
        }
        let unit = Mouth::new(Stack { count: 1, ..item });
        if let Some(old) = self.families.mouths.insert(me.id, unit) {
            self.drop_stack(above(me.at, me.eye_height() * 0.75), old.item);
            self.pickups.deliver(self.next_id, [0., 0.1, 0.1]);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fox_prizes_leave_eighty_empty_mouths_per_hundred() {
        let mut counts = std::collections::BTreeMap::new();
        for roll in 0..100 {
            let id = prize(roll).map_or(0, |s| {
                assert!(s.valid());
                s.id
            });
            *counts.entry(id).or_insert(0) += 1;
        }
        assert_eq!(
            counts,
            [
                (0, 80),
                (388, 1),
                (586, 2),
                (415, 2),
                (344, 3),
                (296, 4),
                (334, 4),
                (288, 4)
            ]
            .into()
        );
    }
}
