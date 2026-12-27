//! A pickup moves one real item. The clock advances only for a simulated
//! fox. Its mouth stays occupied during a hunt, even after the meal is due.
use super::*;

fn food_item(s: Stack) -> bool {
    crate::life::food::nutrition(s.id).is_some()
}

impl Families {
    // A natural spawn find has no pickup clock. Only one real, valid
    // item can empower either a hunt or a defensive bite.
    pub(in crate::life) fn fox_weapon(&self, id: u64) -> Option<Stack> {
        self.fox_chew.get(&id)?;
        self.carried
            .get(&id)
            .copied()
            .filter(|s| s.count == 1 && s.valid())
    }
}

impl Life {
    pub(in crate::life) fn valid_fox_mouths(&self) -> bool {
        let clocks = &self.families.fox_chew;
        if clocks.is_empty() {
            return true;
        }
        let mut owners = BTreeSet::new();
        for e in &self.entities {
            if let Some(&age) = clocks.get(&e.id)
                && (e.id == 0
                    || e.id > self.next_id
                    || age > 600
                    || !matches!(
                        e.body,
                        Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                    )
                    || self.carried(e).is_none()
                    || !owners.insert(e.id))
            {
                return false;
            }
        }
        owners.len() == clocks.len()
            && !self
                .lodged_arrows
                .iter()
                .any(|shot| owners.contains(&shot.arrow.id))
    }

    pub(in crate::life::wildlife) fn fox_turn(
        &mut self,
        w: &mut World,
        index: usize,
        me: &mut Mob,
        collected: &mut BTreeSet<u64>,
    ) -> Option<Point> {
        if self.entities[index].health == 0 || w.loaded_block(cell(me.at)).is_none() {
            return None;
        }
        let mut held = self.carried(&self.entities[index]);
        if let Some(item) = held.filter(|&s| food_item(s))
            && let Some(ticks) = self.families.fox_chew.get_mut(&me.id)
        {
            // The pickup turn starts at zero. Eat on the turn after 600.
            if *ticks < 600 {
                *ticks += 1;
            } else if !self
                .brains
                .get(&me.id)
                .is_some_and(|b| b.plan.goal == Goal::Pursue)
                && terrain::floor_here(w, *me).is_some_and(|y| (me.at[1] - y).abs() < 0.001)
            {
                self.families.eject(me.id);
                self.alchemy.fox_meal(
                    me.id,
                    item,
                    mix(w.seed() ^ self.time ^ me.id.rotate_left(19)),
                );
                if item.id == 650
                    && !self.passengers.contains_key(&me.id)
                    && let Some(dest) = self.chorus_destination(w, me.at, me.id)
                {
                    me.at = dest;
                    self.entities[index].at = dest;
                    self.brains.remove(&me.id);
                }
                let remainder = match item.id {
                    282 | 413 | 682 | crate::orchard::BEETROOT_SOUP => Some(281),
                    620 => Some(374),
                    _ => None,
                };
                if let Some(id) = remainder {
                    // The container stays in the mouth until another meal
                    // displaces it on a subsequent turn.
                    self.fox_equip(me.id, Stack::one(id));
                    return None;
                }
                held = None;
            }
        }
        if !self.rules.mob_griefing || held.is_some_and(food_item) {
            return None;
        }

        // Only look for a distant destination periodically. Always notice
        // a reachable item, including one offered to a fox holding a tool.
        let search = held.is_none() && me.id.wrapping_add(self.time).is_multiple_of(10);
        let mut target = None;
        let mut best = (f32::INFINITY, u64::MAX);
        for (i, e) in self.entities.iter().enumerate() {
            let Body::Drop(stack) = e.body else { continue };
            if e.health == 0 || !self.pickups.available(e) || held.is_some() && !food_item(stack) {
                continue;
            }
            let d = dist(me.at, e.at);
            let close = e.at[1] + 0.25 > me.at[1]
                && e.at[1] < me.at[1] + me.height()
                && [0, 2]
                    .iter()
                    .all(|&a| (e.at[a] - me.at[a]).abs() < 1.125 + me.radius());
            if !close && (!search || d > 64.) || !stack.valid() {
                continue;
            }
            let score = (if close { 0. } else { d }, e.id);
            if score >= best || !gifts::visible(w, above(me.at, me.eye_height()), e.at) {
                continue;
            }
            best = score;
            target = Some((i, stack, close));
        }
        let (i, stack, close) = target?;
        if !close {
            return Some(self.entities[i].at);
        }
        if stack.count == 1 {
            collected.insert(self.entities[i].id);
            self.pickups.remove(self.entities[i].id);
            self.entities[i].health = 0;
        } else {
            self.entities[i].body = Body::Drop(Stack {
                count: stack.count - 1,
                ..stack
            });
        }
        if let Some(old) = held {
            self.drop_stack(above(me.at, 0.2), old);
            self.machines.fox_spit(self.time, cell(me.at));
        }
        self.fox_equip(me.id, Stack { count: 1, ..stack });
        None
    }

    pub(in crate::life::wildlife) fn fox_equip(&mut self, id: u64, item: Stack) {
        self.families.carried.insert(id, item);
        self.families.fox_chew.insert(id, 0);
    }
}
