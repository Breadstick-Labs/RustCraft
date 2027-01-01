//! A worker handles one nearby plot at a time. Harvests are ordinary drops,
//! available to players and collection systems before a later pickup.
use super::*;
use crate::alchemy::CARROT;
use crate::mining::{HarvestRoll, extra_drop, harvest_state};
use crate::orchard::{BEETROOT, BEETROOT_SEEDS, PITCHER_POD, POTATO, TORCHFLOWER_SEEDS};

mod meals;
#[cfg(test)]
mod tests;

const SEEDS: u16 = 295;
const WHEAT: u16 = 296;
const SECOND: u64 = 20;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Farm {
    #[serde(deserialize_with = "load_slots")]
    slots: [Option<Stack>; 8],
    #[serde(default, deserialize_with = "meals::load_remainder")]
    remainder: u8,
    next: u64,
    return_at: u64,
    next_feed: u64,
    fed: u8,
    // Always check the current block again after walking or reloading.
    #[serde(skip)]
    pub(super) destination: Option<Point>,
}

fn load_slots<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[Option<Stack>; 8], D::Error> {
    let slots = <[Option<Stack>; 8]>::deserialize(de)?;
    if !slots.iter().flatten().all(|&s| accepts(s)) {
        return Err(serde::de::Error::custom("Invalid farmer inventory"));
    }
    Ok(slots)
}

fn seed(s: Stack) -> Option<Block> {
    if s.meta != 0
        || !matches!(
            s.id,
            SEEDS | CARROT | POTATO | BEETROOT_SEEDS | TORCHFLOWER_SEEDS | PITCHER_POD
        )
    {
        return None;
    }
    crate::placement::block(s)
}

fn accepts(s: Stack) -> bool {
    s.valid()
        && (s.matches(BONE_MEAL)
            || s.meta == 0 && matches!(s.id, WHEAT | BREAD | BEETROOT)
            || seed(s).is_some())
}

impl Life {
    fn villager_interrupted(&self, id: u64) -> bool {
        self.brains.get(&id).is_some_and(|b| {
            b.alarm.is_some()
                || b.plan.goal == Goal::Flee
                || b.bell_refuge.is_some_and(|(_, until)| until > self.time)
        })
    }
}

impl Farm {
    pub(super) fn has_items(&self) -> bool {
        self.remainder != 0 || self.slots.iter().any(Option::is_some)
    }

    fn count(&self, id: u16) -> u16 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| u16::from(s.count))
            .sum()
    }

    fn store(&mut self, mut s: Stack) -> Option<Stack> {
        let Some(item) = crate::item(s.id) else {
            return Some(s);
        };
        let capacity = item.limit;
        for held in self.slots.iter_mut().flatten() {
            if !held.matches(s) {
                continue;
            }
            let n = s.count.min(capacity.saturating_sub(held.count));
            held.count += n;
            s.count -= n;
            if s.count == 0 {
                return None;
            }
        }
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(s);
            return None;
        }
        Some(s)
    }

    fn collect(
        &mut self,
        l: &mut Life,
        w: &mut World,
        feet: Point,
        players: &[Observer],
        profession: Profession,
    ) -> Option<Point> {
        if !l.rules.mob_griefing {
            return None;
        }
        let mut closest = None;
        let mut best = 16.;
        for e in &mut l.entities {
            let Body::Drop(s) = e.body else { continue };
            let d = dist(e.at, feet);
            if e.health == 0
                || d > 16.
                || !l.pickups.available(e)
                || !accepts(s)
                || (profession != Profession::Farmer && s.matches(BONE_MEAL))
                || w.loaded_block(cell(e.at)).is_none()
                || players
                    .iter()
                    .any(|p| p.active && l.pickups.can_collect(e, p.feet))
                || !clear_line(w, above(feet, 1.), above(e.at, 0.2))
            {
                continue;
            }
            if !l.pickups.can_collect(e, feet) {
                if d <= best
                    && self.slots.iter().any(|slot| {
                        slot.is_none_or(|held| {
                            held.matches(s)
                                && crate::item(s.id).is_some_and(|item| held.count < item.limit)
                        })
                    })
                {
                    closest = Some(e.at);
                    best = d;
                }
                continue;
            }
            if let Some(left) = self.store(s) {
                e.body = Body::Drop(left);
            } else {
                // Keep indices stable for the rest of the wildlife step.
                e.health = 0;
                l.pickups.remove(e.id);
            }
        }
        closest
    }

    fn bake(&mut self, l: &mut Life, feet: Point) {
        if self.count(BREAD) > 36 {
            return;
        }
        let loaves = (self.count(WHEAT) / 3).min(3) as u8;
        if loaves == 0 {
            return;
        }
        let mut flour = loaves * 3;
        for slot in &mut self.slots {
            while flour > 0 && slot.is_some_and(|s| s.id == WHEAT) {
                consume(slot);
                flour -= 1;
            }
        }
        if let Some(left) = self.store(stack(BREAD, loaves)) {
            l.drop_stack(feet, left);
        }
    }

    fn compost(&mut self, l: &mut Life, w: &mut World, site: Cell) {
        l.empty_composter(w, site);
        // Count the reserve across stacks, separately for each seed.
        let mut wheat = self.count(SEEDS).saturating_sub(10);
        let mut beet = self.count(BEETROOT_SEEDS).saturating_sub(10);
        let mut budget = 20;
        for slot in self.slots.iter_mut().rev() {
            let Some(s) = *slot else { continue };
            let available = match s.id {
                SEEDS => &mut wheat,
                BEETROOT_SEEDS => &mut beet,
                _ => continue,
            };
            for _ in 0..u16::from(s.count).min(*available) {
                if budget == 0 || !l.fill_compost(w, site, s) {
                    return;
                }
                consume(slot);
                *available -= 1;
                budget -= 1;
            }
        }
    }

    pub(super) fn work(
        &mut self,
        l: &mut Life,
        w: &mut World,
        m: Mob,
        site: Cell,
        players: &[Observer],
    ) {
        if l.time < self.next {
            return;
        }
        self.next = l.time.saturating_add(SECOND);
        self.destination = None;
        if l.villager_interrupted(m.id) {
            return;
        }
        let pickup = self.collect(l, w, m.at, players, Profession::Farmer);
        // Return to the post between ten-second visits to the fields.
        if l.time >= self.return_at {
            if !reachable(w, m.at, site) {
                return;
            }
            self.bake(l, m.at);
            self.compost(l, w, site);
            self.return_at = l.time.saturating_add(10 * SECOND);
        }

        let planting = self
            .slots
            .iter()
            .enumerate()
            .find_map(|(i, s)| Some((i, seed((*s)?)?)));
        let meal = (l.time >= self.next_feed)
            .then(|| {
                self.slots
                    .iter()
                    .position(|s| s.is_some_and(|s| s.matches(BONE_MEAL)))
            })
            .flatten();
        // Harvesting and sowing obey mob griefing. Fertilizing a growing
        // crop with a stored meal is a separate job.
        let harvest = l.rules.mob_griefing;
        if !harvest && meal.is_none() {
            return;
        }
        // A nearer plot may be dark, fully grown or blocked overhead.
        // Try the next candidate only if no work was done on this one.
        for (p, b) in plots(w, m, harvest, planting.is_some(), meal.is_some()) {
            if !near(cell(m.at), p) {
                self.destination = Some(center(p));
                return;
            }
            self.destination = Some(m.at);
            if b != Block::Air && !ripe(b) {
                if let Some(i) = meal
                    && l.environment.fertilize_at(w, l.time, p)
                {
                    consume(&mut self.slots[i]);
                    self.fed = self.fed.wrapping_add(1) % 4;
                    self.next_feed = l.time.saturating_add(if self.fed == 0 {
                        8 * SECOND
                    } else {
                        2 * SECOND
                    });
                    return;
                }
                continue;
            }

            if b != Block::Air {
                let age = l.environment.crop_age(p, b);
                if !l.change(w, p, Block::Air) {
                    return;
                }
                let roll = HarvestRoll::new(w.seed(), l.time, p);
                let base = harvest_state(b, 0, false, true).and_then(|info| info.drop);
                for drop in [
                    extra_drop(b, age, roll),
                    roll.product(b, age, Default::default(), base),
                ]
                .into_iter()
                .flatten()
                {
                    l.drop_stack(center(p), drop);
                }
            }
            if let Some((i, crop)) = planting
                && l.environment.plant(w, l.time, p, crop)
            {
                consume(&mut self.slots[i]);
                return;
            }
            if b != Block::Air {
                return;
            }
        }
        self.destination = pickup;
    }
}

fn ripe(b: Block) -> bool {
    b.wheat_age() == Some(7)
        || b.carrot_age() == Some(7)
        || b.potato_age() == Some(7)
        || b.beetroot_age() == Some(3)
}

fn near(a: Cell, b: Cell) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= 1)
}

// Only inspect loaded cells. A distant plot can become a walking goal,
// but it cannot be edited until the farmer reaches it.
fn plots(
    w: &mut World,
    m: Mob,
    harvest: bool,
    planting: bool,
    feeding: bool,
) -> impl Iterator<Item = (Cell, Block)> + use<> {
    let [x, y, z] = cell(m.at);
    let mut choices = Vec::new();
    let mut distant = None;
    let mut best = i32::MAX;
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in -2..=2 {
                let p = [x + dx, y + dy, z + dz];
                let d = dx * dx + dy * dy + dz * dz;
                if d >= best || w.loaded_block([p[0], p[1] - 1, p[2]]) != Some(Block::Farmland) {
                    continue;
                }
                let Some(b) = w.loaded_block(p) else { continue };
                let available = if ripe(b) {
                    harvest
                } else if b == Block::Air {
                    harvest && planting
                } else {
                    feeding && b.crop_age().is_some()
                };
                if available {
                    // All adjacent plots have d <= 3. Beyond that only
                    // the nearest walking destination can be used.
                    if !near([x, y, z], p) {
                        // Navigation stops on horizontal arrival. Walking
                        // cannot reach another floor in this same column.
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        best = d;
                        distant = Some((p, b));
                    } else if clear_line(w, above(m.at, 1.), center(p)) {
                        choices.push((d, p, b));
                    }
                }
            }
        }
    }
    choices.sort_by_key(|&(d, _, _)| d);
    choices.into_iter().map(|(_, p, b)| (p, b)).chain(distant)
}
