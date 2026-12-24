//! Amphibians keep age, health and the breeding and hunting delays in their
//! water bucket. A new release receives a new ID, never the prior courtship.
use super::*;
use Creature::{Axolotl, Frog};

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
