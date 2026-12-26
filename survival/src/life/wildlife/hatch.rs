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
    let small = egg.tadpole() || egg.spawner == Block::TrialBabyZombieSpawner;
    let mut mob = Mob::unowned(kind, feet, small);
    if let Some(fish) = crate::fish::Fish::draw(kind, mix(roll)) {
        mob.appearance = fish.appearance();
    }
    mob
}

impl Life {
    /// Ordinary undead eggs draw the same age and equipment in a hand,
    /// dispenser or cage. Fixed trial encounters keep their own loadouts.
    pub(super) fn spawn_from_egg(&mut self, w: &World, mob: Mob, roll: u64) {
        use Creature::*;
        if matches!(
            mob.kind,
            Husk | Stray | Bogged | Parched | Frostbite | Drowned
        ) {
            self.entity(mob.at, Body::Creature(mob.kind), mob.kind.max_hp());
            self.equip_raider(roll, mob.kind);
        } else {
            self.spawn_hatchling(w, mob, roll);
        }
    }

    pub(super) fn spawn_hatchling(&mut self, w: &World, mob: Mob, roll: u64) -> u64 {
        if mob.cube_size().is_some() {
            self.cube_arrival(mob);
        } else if let Some(fish) = crate::fish::Fish::draw(mob.kind, mix(roll)) {
            self.fish_arrival(mob.at, fish, 3, false);
        } else if mob.kind == Creature::Horse {
            self.wild_horse(mob.at, mob.young, roll);
        } else if mob.infected {
            self.infected_arrival(w, mob, roll);
        } else if mob.kind == Creature::Piglin {
            // Placement, dispensers and cages share the wild kit and age draw.
            // Bastion guards are equipped separately by their template.
            self.entity(mob.at, Body::Creature(mob.kind), mob.kind.max_hp());
            self.equip_raider(roll, mob.kind);
        } else if matches!(mob.kind, Creature::Hoglin | Creature::Zoglin)
            && mix(roll ^ 0x706c_6179) % 10000 < 2000
        {
            self.entity(mob.at, Body::Young(mob.kind), mob.kind.max_hp());
        } else if mob.young {
            self.entity(
                mob.at,
                Body::Young(mob.kind),
                match mob.kind {
                    Creature::Zombie => mob.kind.max_hp(),
                    Creature::Frog => 6,
                    _ => 2,
                },
            );
        } else {
            let [x, y, z] = cell(mob.at);
            self.hatch_adult(w, mob.at, mob.kind, roll, w.habitat(x, y, z));
            if mob.kind == Creature::Villager {
                villagers::arrival(w, self.entities.last_mut().unwrap(), false);
            }
        }
        self.roll_horde(roll);
        // Trial membership follows the creature requested by the cage.
        let primary = self.next_id;
        if mob.kind == Creature::Spider {
            self.try_spider_jockey(w, roll);
        }
        primary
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
            egg.kind == kind
                && egg.infected() == self.entities[index].zombie_villager().is_some()
                && egg.tadpole() == matches!(self.entities[index].body, Body::Young(Creature::Frog))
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
                Sheep
                    | Pig
                    | Cow
                    | Mooshroom
                    | Chicken
                    | Wolf
                    | Villager
                    | Horse
                    | GlowSquid
                    | Bee
                    | Armadillo
                    | Ocelot
                    | PolarBear
                    | Piglin
                    | Hoglin
                    | Zoglin
                    | Strider
                    | Sniffer
                    | Donkey
                    | Mule
                    | Llama
                    | TraderLlama
                    | Camel
                    | SkeletonHorse
                    | ZombieHorse
                    | HappyGhast
                    | Turtle
                    | Dolphin
                    | Axolotl
                    | Nautilus
                    | Fox
                    | Panda
                    | Rabbit
                    | Goat
                    | Cat
            ))
            && held.valid()
            && from_meta(held.meta)
                .is_some_and(|egg| egg.kind == kind && infected == egg.infected())
            && self.may_spawn(kind)
            && let Some(feet) = (if kind == GlowSquid {
                self.glow_baby_site(w, child)
            } else if kind == HappyGhast {
                // The adult is four blocks across. Give the ghastling
                // space beside it in midair, including above a crowded pen.
                [
                    [2.5, 0., 0.],
                    [-2.5, 0., 0.],
                    [0., 0., 2.5],
                    [0., 0., -2.5],
                    [0., 4., 0.],
                    [0., -1., 0.],
                ]
                .into_iter()
                .find_map(|offset| {
                    let at = std::array::from_fn(|i| child.at[i] + offset[i]);
                    (child.clear_slide(w, at, true) && self.spawn_room(w, Mob { at, ..child }))
                        .then_some(at)
                })
            } else if kind == Bee {
                self.bee_baby_site(w, child)
            } else if matches!(kind, Turtle | Axolotl | Dolphin | Nautilus) {
                self.pond_baby_site(w, child)
                    .or_else(|| self.newborn_landing(w, child, [parent.at; 2]))
            } else {
                self.newborn_landing(w, child, [parent.at; 2])
            })
        {
            let fleece = if kind == Villager || infected {
                villagers::Outfit::from_code(parent.fleece, true).code()
            } else if matches!(kind, Pig | Goat | Rabbit | Cat | Wolf) {
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
                family::offspring_coat(w, kind, parent, parent.fleece, roll)
            } else {
                parent.fleece & 15
            };
            let genes = (kind == Panda).then(|| {
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
                self.families.cub(parent, parent, roll)
            });
            let parent_id = parent.id;
            if kind == Horse {
                let roll = w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11);
                self.wild_horse(feet, true, roll);
            } else if kind.inherits_horse_traits() {
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
                let animal = horses::Horse::with_stock_movement(horses::Traits::wild_health(roll));
                self.equine_arrival(feet, Body::Young(kind), fleece, animal);
            } else if kind == Rabbit && fleece == rabbits::KILLER {
                self.killer_rabbit_arrival(feet, true);
            } else {
                let owner = self.environment.owner.get(&parent_id).copied();
                let health = if kind == Wolf && owner.is_some() {
                    farming::TAMED_WOLF_HEALTH
                } else {
                    kind.max_hp()
                };
                self.entity(feet, Body::Young(kind), health);
                if kind == Piglin {
                    let baby = self.entities.last_mut().unwrap();
                    baby.kit = baby.kit.with_weapon(Weapon::Bare);
                }
                if infected
                    || matches!(
                        kind,
                        Cow | Chicken
                            | Sheep
                            | Pig
                            | Villager
                            | Goat
                            | Rabbit
                            | Cat
                            | Wolf
                            | Fox
                            | Axolotl
                    )
                {
                    self.entities.last_mut().unwrap().fleece = fleece;
                }
                if let Some(genes) = genes {
                    self.families
                        .newborn_panda(self.entities.last_mut().unwrap(), genes);
                }
                // An egg used by a visitor does not transfer a pet to them.
                if matches!(kind, Cat | Wolf)
                    && let Some(owner) = owner
                {
                    self.environment.owner.insert(self.next_id, owner);
                    if let Some(&dye) = self.families.collars.get(&parent_id) {
                        self.families.collars.insert(self.next_id, dye);
                    }
                }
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
        let egg = from_meta(held.meta);
        let dragon = held.meta == u64::from(crate::eggs::DRAGON);
        if !dragon && egg.is_none() {
            return;
        }
        if dist(center(hit), aim.feet) > 36. || !w.contains_y(hit[1]) {
            return;
        }
        let block = at(w, hit);
        if block.launch_id() == 52 {
            if dragon {
                if self.dragon_cage(hit, block)
                    || (block != Block::PigSpawner && !self.change(w, hit, Block::PigSpawner))
                {
                    return;
                }
                self.spawner_ticks.insert(
                    hit,
                    Countdown::Assigned {
                        egg: crate::eggs::DRAGON,
                        ticks: 20,
                    },
                );
                self.recovery.cages.remove(&hit);
            } else if let Some(egg) = egg {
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
                if egg.shared_cage() || egg.kind == Creature::Horse || egg.kind.aquatic_cage() {
                    self.spawner_ticks.insert(hit, Countdown::for_egg(egg, 20));
                }
                if egg.infected() {
                    self.recovery.cages.insert(hit);
                } else {
                    self.recovery.cages.remove(&hit);
                }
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
            // A fluid source is itself the destination. It has no solid
            // face for a wider mob to clear, even on a horizontal ray.
            let face = if matches!(block, Block::Water | Block::Lava) {
                p = hit;
                [0; 3]
            } else {
                face
            };
            let hatched = match egg {
                Some(egg) => self.hatch_at(w, egg, p, face),
                None => self.hatch_dragon(w, p),
            };
            if !hatched {
                return;
            }
        }
        consume(&mut actor.pack.items.belt[aim.slot]);
        actor.journal.use_item(383);
    }

    pub(in crate::life) fn hatch_dragon(&mut self, w: &mut World, [x, y, z]: Cell) -> bool {
        w.contains_y(y)
            && self.rules.spawn_monsters
            && self
                .encounter
                .summon(w.seed(), [x as f32 + 0.5, y as f32, z as f32 + 0.5])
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
            self.spawn_from_egg(w, mob, roll);
        }
        true
    }
}
