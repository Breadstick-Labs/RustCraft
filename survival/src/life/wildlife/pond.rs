//! Amphibians keep age, health and the breeding and hunting delays in their
//! water bucket. A new release receives a new ID, never the prior courtship.
use super::*;
use Creature::{Axolotl, Frog};

impl Mob {
    pub(super) fn amphibian(self) -> bool {
        self.kind == Axolotl || self.kind == Frog && self.young
    }

    // Probe both sides of a seam before a detailed collision test. The
    // center of a small swimmer can still be in the previous chunk.
    pub(super) fn loaded_footprint(self, w: &World, [x, y, z]: Point) -> bool {
        let r = self.radius();
        [x - r, x + r].into_iter().all(|x| {
            [z - r, z + r]
                .into_iter()
                .all(|z| w.loaded_block(cell([x, y, z])).is_some())
        })
    }
}

impl Life {
    pub(super) fn pond_baby_site(&self, w: &mut World, young: Mob) -> Option<Point> {
        let [x, y, z] = young.at;
        [[0., 0.], [0., 1.], [0., -1.], [1., 0.], [-1., 0.]]
            .into_iter()
            .map(|[dx, dz]| [x + dx, y, z + dz])
            .find(|&p| {
                young.loaded_footprint(w, p)
                    && w.loaded_block(cell(p)).is_some_and(terrain::water)
                    && terrain::fits(w, young, p)
                    && clear_line(w, young.at, p)
                    && self.room_for_young(Mob { at: p, ..young })
            })
    }
}

impl Brain {
    pub(super) fn pond_turn(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        wet: bool,
        rain: bool,
    ) {
        if wet || rain {
            self.pond_air = None;
        } else {
            let spent = self.pond_air.get_or_insert(0);
            *spent = spent.saturating_add(1);
            let supply = if self.kind == Axolotl { 6000 } else { 300 };
            if *spent >= supply + 20 {
                e.health = e.health.saturating_sub(2);
                *spent = supply;
            }
        }
        self.plan = self.pond_plan(w, s, wet);
    }

    fn pond_plan(&self, w: &mut World, s: &Senses, wet: bool) -> Plan {
        if !wet {
            return self.bank(w, s);
        }
        if let Some(mate) = s.mate {
            return herd::court(s.me, mate);
        }
        if let Some(p) = s.visible_player(w, 10., |p| {
            let item = Stack {
                meta: p.held_meta,
                ..Stack::one(p.held)
            };
            s.me.kind.accepts_food_stack(item) && item.valid()
        }) {
            return Plan::go(Goal::Follow, p.feet, 0.10).within(1.35);
        }
        if self.kind == Axolotl
            && s.me.young
            && let Some(adult) = s.closest(16., |m| m.kind == Axolotl && !m.young)
            && dist(adult.at, s.me.at) > 4.
        {
            return Plan::go(Goal::Follow, adult.at, 0.09).within(1.4);
        }
        self.squid(w, s)
    }

    fn bank(&self, w: &World, s: &Senses) -> Plan {
        let pool = |p: Cell| {
            let [x, y, z] = p;
            w.loaded_block(p).is_some_and(terrain::water)
                && (self.kind != Axolotl
                    || [y - 1, y + 1]
                        .into_iter()
                        .any(|h| w.loaded_block([x, h, z]).is_some_and(terrain::water)))
        };
        // Retry a failed search once a second. Never hydrate a new column
        // just to check if there might be water there.
        if self.plan.until > s.now
            && (self.plan.goal == Goal::Shelter && pool(cell(self.plan.destination))
                || self.plan.goal == Goal::Rest && self.plan.until != u64::MAX)
        {
            return self.plan;
        }
        let [x, y, z] = cell(s.me.at);
        let reach = if self.kind == Axolotl { 16 } else { 8 };
        for d in 1..=reach {
            for n in -d..d {
                for [dx, dz] in [[d, n], [-n, d], [-d, -n], [n, -d]] {
                    if dx * dx + dz * dz > reach * reach {
                        continue;
                    }
                    for h in [y, y - 1, y + 1] {
                        let p = [x + dx, h, z + dz];
                        if pool(p) {
                            return Plan::go(Goal::Shelter, center(p), 0.065).until(s.now + 40);
                        }
                    }
                }
            }
        }
        Plan::wait(Goal::Rest, s.me.at).until(s.now + 20)
    }
}

struct Specimen {
    body: Body,
    health: u16,
    coat: u8,
    age: u32,
    locked: bool,
    breeding: u64,
    hunting: u64,
}

impl Stack {
    pub(crate) fn valid_pond_bucket(self) -> bool {
        Specimen::read(self).is_some()
    }
}

impl Specimen {
    // 0..2 coat, 3..6 missing health, 7..21 age, 22 locked,
    // 23..35 breeding delay, 36..47 time before hunting passive prey.
    // Axolotl age counts down from a day. Tadpole age counts up from
    // zero so that an unmarked bucket yields a newly hatched tadpole.
    fn read(bucket: Stack) -> Option<Self> {
        let Stack { id, meta, count } = bucket;
        if count != 1 || meta >> 48 != 0 {
            return None;
        }
        let coat = (meta & 7) as u8;
        let damage = ((meta >> 3) & 15) as u16;
        let ticks = (meta >> 7) & 32767;
        let locked = meta & (1 << 22) != 0;
        let breeding = (meta >> 23) & 8191;
        let hunting = meta >> 36;
        let (body, max, age) = match id {
            524 if coat <= 4 && ticks <= DAY && breeding <= 6000 && hunting <= 2400 => {
                if ticks == 0 {
                    if locked {
                        return None;
                    }
                    (Body::Creature(Axolotl), 14, 0)
                } else {
                    if breeding != 0 {
                        return None;
                    }
                    (Body::Young(Axolotl), 14, DAY - ticks)
                }
            }
            525 if coat == 0 && ticks < DAY && breeding == 0 && hunting == 0 => {
                (Body::Young(Frog), 6, ticks)
            }
            _ => return None,
        };
        if damage >= max || locked && age != 0 {
            return None;
        }
        Some(Self {
            body,
            health: max - damage,
            coat,
            age: age as u32,
            locked,
            breeding,
            hunting,
        })
    }
}

impl Life {
    pub(in crate::life) fn capture_pond(
        &mut self,
        actor: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        if actor.pack.items.belt.get(slot) != Some(&Some(Stack::one(326))) {
            return false;
        }
        let e = &self.entities[index];
        let id = e.id;
        // A young body that grew into insufficient space is still a juvenile.
        // Retry maturation on the first tick after it is released.
        let age = u64::from(e.age).min(DAY - 1);
        let (item, max, ticks, coat) = match e.body {
            Body::Creature(Axolotl) => (524, 14, 0, e.fleece & 15),
            Body::Young(Axolotl) => (524, 14, DAY - age, e.fleece & 15),
            Body::Young(Frog) => (525, 6, age, 0),
            _ => return false,
        };
        if e.health == 0 || e.health > max || coat > 4 {
            return true;
        }
        let delay =
            |until: Option<&u64>| until.copied().unwrap_or_default().saturating_sub(self.time);
        let breeding = delay(self.environment.cooldown.get(&id));
        let hunting = delay(self.families.hunt_pause.get(&id));
        if breeding > 6000 || hunting > 2400 {
            return true;
        }
        let bucket = Stack {
            meta: u64::from(coat)
                | u64::from(max - e.health) << 3
                | ticks << 7
                | u64::from(self.flowers.locked(id)) << 22
                | breeding << 23
                | hunting << 36,
            ..Stack::one(item)
        };
        if !bucket.valid() {
            return true;
        }
        self.unclip_resident(id);
        self.wild_since.remove(&id);
        self.families.forget(id);
        self.families.hunt_pause.remove(&id);
        self.flowers.growth.remove(&id);
        self.affection.remove(&id);
        self.environment.cooldown.remove(&id);
        self.environment.love.remove(&id);
        self.brains.remove(&id);
        self.burning.remove(&id);
        self.creature_recovery.remove(&id);
        self.alchemy.clear_creature(id);
        self.entities.remove(index);
        if actor.mode == crate::progress::Mode::Creative {
            actor.pack.items.insert(bucket);
        } else {
            actor.pack.items.belt[slot] = Some(bucket);
        }
        actor.journal.use_item(326);
        actor.interaction.tell(Feedback::DrewWater, self.time);
        true
    }

    pub(in crate::life) fn release_pond(
        &mut self,
        w: &mut World,
        p: Cell,
        bucket: Stack,
    ) -> Option<u16> {
        let s = Specimen::read(bucket)?;
        let feet = [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5];
        let kind = if bucket.id == 524 { Axolotl } else { Frog };
        let mob = Mob::unowned(kind, feet, matches!(s.body, Body::Young(_)));
        let block = w.loaded_block(p)?;
        if !self.spawn_room(w, mob) {
            return None;
        }
        if block != Block::Water {
            self.use_bucket(w, p, 326)?;
        }
        self.entity(feet, s.body, s.health);
        let e = self.entities.last_mut().unwrap();
        e.fleece = s.coat;
        e.age = s.age;
        if s.locked {
            self.flowers.restore_lock(e.id);
        }
        if s.breeding != 0 {
            self.environment
                .cooldown
                .insert(e.id, self.time.saturating_add(s.breeding));
        }
        if s.hunting != 0 {
            self.families
                .hunt_pause
                .insert(e.id, self.time.saturating_add(s.hunting));
        }
        Some(325)
    }
}
