use super::*;
use crate::environment::mix;

pub(super) const TAMED_WOLF_HEALTH: u8 = 20;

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

    pub(super) fn pet_use(&mut self, a: &mut Explorer, aim: Aim, held: u16) -> bool {
        let eye = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        let Some(i) = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if e.health == 0 || !matches!(e.body, Body::Creature(_)) {
                    return None;
                }
                let d = [e.at[0] - eye[0], e.at[1] + 0.7 - eye[1], e.at[2] - eye[2]];
                let along = (0..3).map(|i| d[i] * aim.direction[i]).sum::<f32>();
                let radius = (0..3)
                    .map(|i| (d[i] - along * aim.direction[i]).powi(2))
                    .sum::<f32>();
                ((0.0..4.).contains(&along)
                    && radius < 0.75
                    && aim
                        .hit
                        .is_none_or(|(p, _)| along < dist(eye, center(p)).sqrt()))
                .then_some((i, along))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
        else {
            return false;
        };
        let e = &self.entities[i];
        let Body::Creature(kind) = e.body else {
            return false;
        };
        let id = e.id;
        let at = e.at;
        match (kind, held) {
            (Creature::Pig, 329) if !self.saddles.contains_key(&id) => {
                self.saddles.insert(id, None);
                consume(&mut a.pack.items.belt[aim.slot]);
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
                if self.environment.owner.contains_key(&id) {
                    return false;
                }
                consume(&mut a.pack.items.belt[aim.slot]);
                if mix(self.time ^ id).is_multiple_of(3) {
                    if a.owner == 0 {
                        a.owner = mix(self.time ^ id ^ 49311).max(1)
                    }
                    self.entities[i].health = TAMED_WOLF_HEALTH;
                    self.environment.owner.insert(id, a.owner);
                    self.environment.angry.remove(&id);
                    self.brains.remove(&id);
                }
                true
            }
            (Creature::Wolf, 319 | 320 | 363..=366)
                if self.environment.owner.get(&id) == Some(&a.owner) =>
            {
                if self.entities[i].health < TAMED_WOLF_HEALTH
                    && let Some((points, _)) = food::nutrition(held)
                {
                    self.entities[i].health =
                        (self.entities[i].health + points).min(TAMED_WOLF_HEALTH);
                    consume(&mut a.pack.items.belt[aim.slot]);
                }
                true
            }
            (Creature::Wolf, 0) if self.environment.owner.get(&id) == Some(&a.owner) => {
                if !self.environment.sitting.insert(id) {
                    self.environment.sitting.remove(&id);
                }
                true
            }
            (Creature::Cow | Creature::Mooshroom, 325) => {
                a.pack.items.belt[aim.slot] = Some(Stack::one(335));
                true
            }
            (Creature::Mooshroom, 281) => {
                consume(&mut a.pack.items.belt[aim.slot]);
                if let Some(s) = a.pack.items.insert(Stack::one(282)) {
                    self.drop_stack(at, s);
                }
                true
            }
            (Creature::Sheep, 351) => {
                let dye = a.pack.items.belt[aim.slot].map_or(0, |s| s.meta as u8);
                if dye < 16
                    && !self.environment.shorn.contains(&id)
                    && self.entities[i].fleece != 15 - dye
                {
                    self.entities[i].fleece = 15 - dye;
                    consume(&mut a.pack.items.belt[aim.slot]);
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
                wear_tool(&mut a.pack.items.belt[aim.slot], 1);
                true
            }
            (
                Creature::Sheep
                | Creature::Cow
                | Creature::Mooshroom
                | Creature::Chicken
                | Creature::Pig,
                296,
            )
            | (Creature::Sheep, 124) => {
                if self
                    .environment
                    .cooldown
                    .get(&id)
                    .is_some_and(|&until| until > self.time)
                {
                    return false;
                }
                if self
                    .environment
                    .love
                    .get(&id)
                    .is_some_and(|&until| until > self.time)
                {
                    return false;
                }
                consume(&mut a.pack.items.belt[aim.slot]);
                let mate = self
                    .entities
                    .iter()
                    .find(|e| {
                        e.id != id
                            && e.health > 0
                            && matches!(e.body,Body::Creature(k) if k==kind)
                            && dist(at, e.at) <= 64.
                            && self
                                .environment
                                .love
                                .get(&e.id)
                                .is_some_and(|&until| until > self.time)
                    })
                    .map(|e| (e.id, e.at, e.fleece));
                if let Some((other, pos, fleece)) = mate {
                    self.environment.love.remove(&other);
                    for k in [id, other] {
                        self.environment.cooldown.insert(k, self.time + 6000);
                    }
                    self.entity(
                        std::array::from_fn(|d| (at[d] + pos[d]) * 0.5),
                        Body::Young(kind),
                        kind.max_hp(),
                    );
                    if kind == Creature::Sheep {
                        // Either parent can pass on the color. The shorn
                        // flag belongs to the adult and is never inherited.
                        let color = if mix(id ^ other ^ self.time) & 1 == 0 {
                            self.entities[i].fleece
                        } else {
                            fleece
                        };
                        self.entities.last_mut().unwrap().fleece = color & 15;
                    }
                } else {
                    self.environment.love.insert(id, self.time + 600);
                }
                true
            }
            _ => false,
        }
    }
}
