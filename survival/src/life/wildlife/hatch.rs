//! Player and dispenser uses of spawn eggs. Ordinary chicken eggs keep
//! their projectile and chance-based hatching path.
use super::*;
use crate::eggs::{EGGS, Egg, from_meta};
use rustcraft_voxel::machines::PressureBody;

pub(super) fn hatchling(life: &Life, egg: Egg, feet: Point, roll: u64) -> Mob {
    if egg.infected() {
        return recovery::infected(feet, roll);
    }
    let kind = egg.kind;
    if egg.spawner == Block::TrialSlimeSpawner {
        // Both trial modes favor medium slimes 3:1 over size three.
        let units = if mix(roll).is_multiple_of(4) { 3 } else { 2 };
        return Mob::sized_cube(kind, feet, units);
    }
    if matches!(kind, Creature::Slime | Creature::MagmaCube) {
        return life.wild_cube(kind, feet, roll);
    }
    let small = egg.spawner == Block::TrialBabyZombieSpawner;
    let mut mob = Mob::unowned(kind, feet, small);
    if let Some(fish) = crate::fish::Fish::draw(kind, mix(roll)) {
        mob.appearance = fish.appearance();
    }
    mob
}

impl Life {
    pub(super) fn spawn_hatchling(&mut self, w: &World, mob: Mob, roll: u64) {
        if mob.cube_size().is_some() {
            self.cube_arrival(mob);
        } else if let Some(fish) = crate::fish::Fish::draw(mob.kind, mix(roll)) {
            self.fish_arrival(mob.at, fish, 3, false);
        } else if mob.kind == Creature::Horse {
            self.wild_horse(mob.at, mob.young, roll);
        } else if mob.infected {
            self.infected_arrival(w, mob, roll);
        } else if mob.young {
            self.entity(
                mob.at,
                Body::Young(mob.kind),
                if matches!(mob.kind, Creature::Zombie | Creature::Fox) {
                    mob.kind.max_hp()
                } else {
                    2
                },
            );
        } else {
            self.spawn_with_fleece(mob.at, mob.kind, roll);
            if mob.kind == Creature::Villager {
                villagers::arrival(w, self.entities.last_mut().unwrap(), false);
            }
        }
        if mob.kind == Creature::Fox {
            if mob.young {
                self.fox_arrival(roll);
            }
            let [x, y, z] = cell(mob.at);
            self.entities.last_mut().unwrap().fleece =
                spawn::regional_coat(mob.kind, w.habitat(x, y, z), roll);
        }
    }

    pub(super) fn may_spawn(&self, kind: Creature) -> bool {
        self.entities.len() < 256
            && if kind.monster() {
                self.rules.allows_monsters()
            } else {
                self.rules.spawn_animals
            }
    }

    pub(super) fn spawn_room(&self, w: &mut World, mob: Mob) -> bool {
        mob.at[1] >= w.min_y() as f32
            && terrain::fits(w, mob, mob.at)
            && self.room_for(mob)
            && !self.growth_players.iter().any(|&player| {
                mob.pressure_body()
                    .overlaps(mob.at, PressureBody::Player, player)
            })
    }

    pub(in crate::life) fn pick_egg(&self, index: usize) -> Option<Stack> {
        let kind = match self.entities[index].body {
            Body::Creature(k) | Body::Young(k) => k,
            Body::SaddledPig => Creature::Pig,
            Body::ChargedCreeper => Creature::Creeper,
            _ => return None,
        };
        let egg = EGGS.iter().find(|egg| {
            egg.kind == kind && egg.infected() == self.entities[index].zombie_villager().is_some()
        })?;
        Some(Stack {
            meta: u64::from(egg.meta),
            ..Stack::one(383)
        })
    }

    pub(in crate::life) fn egg_on_mob(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        use Creature::*;
        let Some(held) = actor.pack.items.belt[slot].filter(|s| s.id == 383) else {
            return false;
        };
        // A mob in front of a cage or wall gets first refusal. Never apply
        // a mismatched egg through that body to the block behind it.
        let parent = &self.entities[index];
        let kind = match parent.body {
            Body::SaddledPig => Pig,
            Body::Creature(k) | Body::Young(k) => k,
            _ => return true,
        };
        let infected = parent.zombie_villager().is_some();
        let child = Mob {
            infected,
            ..Mob::unowned(kind, parent.at, true)
        };
        if (infected
            || matches!(
                kind,
                Sheep | Pig | Cow | Mooshroom | Chicken | Wolf | Villager | Horse | GlowSquid | Bee
            ))
            && held.valid()
            && from_meta(held.meta)
                .is_some_and(|egg| egg.kind == kind && infected == egg.infected())
            && self.may_spawn(kind)
            && let Some(feet) = (if kind == GlowSquid {
                self.glow_baby_site(w, child)
            } else if kind == Bee {
                self.bee_baby_site(w, child)
            } else {
                self.newborn_landing(w, child, [parent.at; 2])
            })
        {
            let fleece = if kind == Villager || infected {
                villagers::Outfit::from_code(parent.fleece, true).code()
            } else if kind == Pig {
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
                family::piglet(parent.fleece, parent.fleece, roll)
            } else {
                parent.fleece & 15
            };
            if kind == Horse {
                let roll = w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11);
                self.wild_horse(feet, true, roll);
            } else {
                self.entity(feet, Body::Young(kind), kind.max_hp());
            }
            if infected || matches!(kind, Sheep | Pig | Villager) {
                self.entities.last_mut().unwrap().fleece = fleece;
            }
            if infected {
                self.recovery.admit(self.entities.last().unwrap().id);
            }
            consume(&mut actor.pack.items.belt[slot]);
            actor.journal.use_item(383);
        }
        true
    }

    pub(in crate::life) fn egg_on_surface(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        out: &mut Outcome,
    ) {
        let Some((hit, mut p)) = aim.hit else { return };
        let Some(held) = actor.pack.items.belt[aim.slot].filter(|s| s.valid()) else {
            return;
        };
        let Some(egg) = from_meta(held.meta) else {
            return;
        };
        if dist(center(hit), aim.feet) > 36. || !w.contains_y(hit[1]) {
            return;
        }
        let block = at(w, hit);
        if block.launch_id() == 52 {
            if block == egg.spawner {
                if self
                    .configured_egg(hit, block)
                    .is_some_and(|current| current.meta == egg.meta)
                {
                    return;
                }
                self.spawner_ticks.remove(&hit);
            } else if !self.change(w, hit, egg.spawner) {
                return;
            }
            if egg.kind == Creature::Horse || egg.kind.aquatic_cage() {
                self.spawner_ticks.insert(hit, Countdown::set(egg.kind, 20));
            }
            if egg.infected() {
                self.recovery.cages.insert(hit);
            } else {
                self.recovery.cages.remove(&hit);
            }
            out.changed = Some(hit);
        } else {
            let face = std::array::from_fn(|i| p[i].saturating_sub(hit[i]));
            if block == Block::Air
                || face
                    .iter()
                    .map(|i| u64::from(i.unsigned_abs()))
                    .sum::<u64>()
                    != 1
                || !aim.can_place
            {
                return;
            }
            if matches!(block, Block::Water | Block::Lava) {
                p = hit;
            }
            if !self.hatch_at(w, egg, p, face) {
                return;
            }
        }
        consume(&mut actor.pack.items.belt[aim.slot]);
        actor.journal.use_item(383);
    }

    pub(in crate::life) fn hatch_at(
        &mut self,
        w: &mut World,
        egg: Egg,
        [x, y, z]: Cell,
        face: Cell,
    ) -> bool {
        let kind = egg.kind;
        let peaceful = kind.monster()
            && self.rules.spawn_monsters
            && self.rules.difficulty == Difficulty::Peaceful;
        if !w.contains_y(y) || !(peaceful || self.may_spawn(kind)) {
            return false;
        }
        let roll = w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11);
        let mut mob = hatchling(self, egg, [x as f32 + 0.5, y as f32, z as f32 + 0.5], roll);
        if face[1] > 0 {
            // Let partial supports (slabs, snow and fences) set the actual height.
            if let Some(top) =
                terrain::surface(w, mob.at, mob.radius(), mob.at[1] - 1., mob.at[1] + 0.5)
            {
                mob.at[1] = top;
            }
        } else if face[1] < 0 {
            mob.at[1] += 1. - mob.height();
        } else {
            // Wider creatures must clear the side that was clicked.
            for axis in [0, 2] {
                mob.at[axis] += face[axis] as f32 * (mob.radius() - 0.5).max(0.);
            }
        }
        if !self.spawn_room(w, mob) {
            return false;
        }
        // Peaceful removes hostile hatches immediately, before a host can
        // advertise them to peers. A successful use still costs an egg.
        if !peaceful {
            self.machines.vibrate(w, cell(mob.at), self.time, 14, true);
            self.spawn_hatchling(w, mob, roll);
        }
        true
    }
}
