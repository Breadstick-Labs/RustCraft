use super::*;
use crate::environment::mix;

pub(super) const TAMED_WOLF_HEALTH: u8 = 20;

impl Creature {
    /// The same species rules drive lures and a direct feeding attempt.
    /// Ownership, health and cooldown are checked on the individual.
    pub fn accepts_food(self, id: u16) -> bool {
        use Creature::*;
        match self {
            Sheep => matches!(id, 296 | 124),
            Chicken => matches!(id, 296 | 295 | 361 | 362),
            Pig | Cow | Mooshroom => id == 296,
            Wolf => matches!(id, 319 | 320 | 363..=366),
            _ => false,
        }
    }
}

impl Life {
    /// Return the container left after a successful pour or source pickup.
    /// Hands and powered dispensers must agree on what can be collected.
    pub(super) fn use_bucket(&mut self, w: &mut World, p: Cell, id: u16) -> Option<u16> {
        if !(0..HEIGHT as i32).contains(&p[1]) {
            return None;
        }
        let old = at(w, p);
        let (next, result) = match id {
            325 if old == Block::Water => (Block::Air, 326),
            325 if old == Block::Lava => (Block::Air, 327),
            326 if old == Block::Air || old.is_fluid() || crate::environment::washable(old) => {
                if w.generator() == rustcraft_voxel::Generator::Nether {
                    return Some(325);
                }
                (Block::Water, 325)
            }
            327 if old == Block::Air || old.is_fluid() => (Block::Lava, 325),
            _ => return None,
        };
        self.change(w, p, next).then_some(result)
    }

    pub(super) fn farm_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        (h, p): (Cell, Cell),
        id: u16,
        out: &mut Outcome,
    ) -> bool {
        let soil = at(w, h);
        if (290..=294).contains(&id)
            && matches!(soil, Block::Grass | Block::Dirt)
            && at(w, [h[0], h[1] + 1, h[2]]) == Block::Air
        {
            self.change(w, h, Block::Farmland);
            wear_tool(&mut a.pack.items.belt[aim.slot], 1);
            out.changed = Some(h);
            return true;
        }
        if matches!(id, 295 | 361 | 362)
            && soil == Block::Farmland
            && p == [h[0], h[1] + 1, h[2]]
            && at(w, p) == Block::Air
        {
            let crop = match id {
                295 => Block::Wheat,
                361 => Block::PumpkinStem,
                _ => Block::MelonStem,
            };
            if self.environment.plant(w, self.time, p, crop) {
                consume(&mut a.pack.items.belt[aim.slot]);
                out.changed = Some(p);
            }
            return true;
        }
        if id == 351
            && a.pack.items.belt[aim.slot].is_some_and(|s| s.meta == 15)
            && (self.environment.fertilize(w, h)
                || self.environment.grow_tree(w, self.time, h, soil))
        {
            consume(&mut a.pack.items.belt[aim.slot]);
            if matches!(soil.launch_id(), 6 | 59) {
                out.changed = Some(h);
            }
            return true;
        }
        let bucket_at = if id == 325 { h } else { p };
        if matches!(id, 325..=327)
            && let Some(result) = self.use_bucket(w, bucket_at, id)
        {
            a.pack.items.belt[aim.slot] = Some(Stack::one(result));
            out.changed = Some(bucket_at);
            return true;
        }
        false
    }

    /// Expose only a public courtship cue for visible animals. Feeding
    /// credits, owners and the two parents' timers stay on the host.
    pub fn courting_animals(&self, visible: &[Entity]) -> Vec<u64> {
        if self.environment.love.is_empty() {
            return Vec::new();
        }
        let mut ids: Vec<_> = visible
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(_) | Body::SaddledPig)
                    && self
                        .environment
                        .love
                        .get(&e.id)
                        .is_some_and(|&until| until > self.time)
            })
            .map(|e| e.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The HUD uses the same eye height, reach and occlusion test as Use.
    pub fn feeding_target(
        &self,
        w: &mut World,
        player: &rustcraft_voxel::player::Player,
        target: Option<Cell>,
        held: u16,
    ) -> Option<Creature> {
        use Creature::*;
        if ![Chicken, Cow, Sheep, Pig, Mooshroom, Wolf]
            .into_iter()
            .any(|k| k.accepts_food(held))
        {
            return None;
        }
        let i = self.nearest_animal(
            w,
            player.eye().to_array(),
            player.forward().to_array(),
            target,
        )?;
        let kind = match self.entities[i].body {
            Body::Young(k) | Body::Creature(k) => k,
            Body::SaddledPig => Creature::Pig,
            _ => return None,
        };
        kind.accepts_food(held).then_some(kind)
    }

    /// Pick the nearest body before considering the held item. A different
    /// species in front must not let the player feed through it.
    pub fn animal_target(
        &self,
        w: &mut World,
        aim: Aim,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<usize> {
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        self.nearest_animal(w, eye, aim.direction, aim.hit.map(|(cell, _)| cell))
    }

    fn nearest_animal(
        &self,
        w: &mut World,
        eye: Point,
        direction: Point,
        hit: Option<Cell>,
    ) -> Option<usize> {
        let limit = hit
            .and_then(|cell| rustcraft_voxel::player::surface_distance(w, cell, eye, direction))
            .unwrap_or(4.)
            .min(4.);
        let mut closest = self.creature_target(eye, direction, limit);
        // Short animals have a raised head above their ordinary body
        // bounds. Include it for care, along with the smaller young models.
        for (index, e) in self.entities.iter().enumerate() {
            use Creature::*;
            let (kind, scale) = match e.body {
                Body::Young(k) => (k, 0.58),
                Body::Creature(k @ (Chicken | Pig | Wolf)) => (k, 1.),
                Body::SaddledPig => (Pig, 1.),
                _ => continue,
            };
            let (radius, height) = match kind {
                Chicken => (0.25, 0.75),
                Wolf => (0.4, 1.15),
                Pig => (0.45, 1.1),
                Cow | Sheep | Mooshroom => (0.45, 1.4),
                _ => continue,
            };
            if e.health > 0
                && let Some(d) = combat::contact(
                    eye,
                    direction,
                    e.at,
                    radius * scale + 0.1,
                    height * scale + 0.1,
                )
                && d < closest.map_or(limit, |(_, distance)| distance)
            {
                closest = Some((index, d));
            }
        }
        closest.map(|(index, _)| index)
    }

    fn feed(&mut self, a: &mut Explorer, slot: usize, i: usize, kind: Creature, held: u16) {
        let e = &mut self.entities[i];
        let id = e.id;
        let env = &mut self.environment;
        let note = if kind == Creature::Wolf && env.owner.get(&id) != Some(&a.owner) {
            Feedback::NotOwner
        } else if kind == Creature::Wolf && e.health < TAMED_WOLF_HEALTH {
            let (points, _) = food::nutrition(held).expect("wolf food has a nutrition value");
            e.health = (e.health + points).min(TAMED_WOLF_HEALTH);
            Feedback::Healed
        } else if matches!(e.body, Body::Young(_)) {
            let remaining = (DAY as u32).saturating_sub(e.age);
            if remaining == 0 {
                Feedback::Recovering
            } else {
                e.age += remaining.div_ceil(10);
                Feedback::Grew
            }
        } else if kind == Creature::Wolf && env.sitting.contains(&id) {
            Feedback::WolfFull
        } else if env
            .cooldown
            .get(&id)
            .is_some_and(|&until| until > self.time)
        {
            Feedback::Recovering
        } else if env.love.get(&id).is_some_and(|&until| until > self.time) {
            Feedback::Ready
        } else {
            env.cooldown.remove(&id);
            env.love.insert(id, self.time + 600);
            self.families.fed(id, a.owner);
            Feedback::Fed
        };
        if matches!(note, Feedback::Healed | Feedback::Grew | Feedback::Fed) {
            consume(&mut a.pack.items.belt[slot]);
            *a.journal.used.entry(held).or_default() += 1;
        }
        a.interaction.tell(note, self.time);
    }

    pub(super) fn pet_use(&mut self, a: &mut Explorer, slot: usize, i: usize, held: u16) -> bool {
        let e = &self.entities[i];
        let (kind, young) = match e.body {
            Body::Creature(k) => (k, false),
            Body::Young(k) => (k, true),
            _ => return false,
        };
        if kind.accepts_food(held) {
            self.feed(a, slot, i, kind, held);
            return true;
        }
        if young && kind != Creature::Wolf {
            return false;
        }
        let id = e.id;
        let at = e.at;
        match (kind, held) {
            (Creature::Pig, 329) if !self.saddles.contains_key(&id) => {
                self.saddles.insert(id, None);
                consume(&mut a.pack.items.belt[slot]);
                true
            }
            (Creature::Pig, _) if self.saddles.contains_key(&id) && held != 296 => {
                if let Some(occupant) = self.saddles.get_mut(&id)
                    && occupant.is_none_or(|(_, t)| self.time.saturating_sub(t) > 5)
                {
                    *occupant = Some((a.owner, self.time));
                    a.mount = Some(Ride::Pig(id));
                }
                true
            }
            (Creature::Wolf, 352) => {
                if let Some(&owner) = self.environment.owner.get(&id) {
                    if owner != a.owner {
                        a.interaction.tell(Feedback::NotOwner, self.time);
                    }
                    return true;
                }
                consume(&mut a.pack.items.belt[slot]);
                *a.journal.used.entry(held).or_default() += 1;
                if mix(self.time ^ id).is_multiple_of(3) {
                    if a.owner == 0 {
                        a.owner = mix(self.time ^ id ^ 49311).max(1);
                        self.families.assign_solo_owner(a.owner);
                    }
                    self.entities[i].health = TAMED_WOLF_HEALTH;
                    self.environment.owner.insert(id, a.owner);
                    self.environment.angry.remove(&id);
                    self.brains.remove(&id);
                    a.interaction.tell(Feedback::Tamed, self.time);
                } else {
                    a.interaction.tell(Feedback::Taming, self.time);
                }
                true
            }
            (Creature::Wolf, 0) if self.environment.owner.contains_key(&id) => {
                if self.environment.owner[&id] != a.owner {
                    a.interaction.tell(Feedback::NotOwner, self.time);
                } else if !self.environment.sitting.insert(id) {
                    self.environment.sitting.remove(&id);
                }
                true
            }
            (Creature::Cow | Creature::Mooshroom, 325) => {
                if a.mode == crate::progress::Mode::Creative {
                    if let Some(s) = a.pack.items.insert(Stack::one(335)) {
                        self.drop_stack(at, s);
                    }
                } else {
                    a.pack.items.belt[slot] = Some(Stack::one(335));
                }
                true
            }
            (Creature::Mooshroom, 281) => {
                if a.mode != crate::progress::Mode::Creative {
                    consume(&mut a.pack.items.belt[slot]);
                }
                if let Some(s) = a.pack.items.insert(Stack::one(282)) {
                    self.drop_stack(at, s);
                }
                true
            }
            (Creature::Sheep, 351) => {
                let dye = a.pack.items.belt[slot].map_or(0, |s| s.meta as u8);
                if dye < 16
                    && !self.environment.shorn.contains(&id)
                    && self.entities[i].fleece != 15 - dye
                {
                    self.entities[i].fleece = 15 - dye;
                    consume(&mut a.pack.items.belt[slot]);
                }
                true
            }
            (Creature::Sheep | Creature::Mooshroom, 359) => {
                if kind == Creature::Sheep && !self.environment.shorn.insert(id) {
                    return false;
                }
                if kind == Creature::Sheep {
                    self.entities[i].fleece |= 16;
                }
                if kind == Creature::Mooshroom {
                    self.environment.love.remove(&id);
                    self.entities[i].body = Body::Creature(Creature::Cow);
                }
                self.drop_stack(
                    at,
                    Stack {
                        id: if kind == Creature::Sheep { 35 } else { 40 },
                        meta: if kind == Creature::Sheep {
                            u64::from(self.entities[i].fleece & 15)
                        } else {
                            0
                        },
                        count: if kind == Creature::Sheep {
                            1 + (mix(id ^ self.time) % 3) as u8
                        } else {
                            5
                        },
                    },
                );
                wear_tool(&mut a.pack.items.belt[slot], 1);
                true
            }
            _ => false,
        }
    }
}
