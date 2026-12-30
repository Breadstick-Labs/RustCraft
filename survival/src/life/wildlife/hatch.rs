//! Player and dispenser uses of spawn eggs. Ordinary chicken eggs keep
//! their projectile and chance-based hatching path.
use super::*;
use crate::eggs::{self, Egg, from_meta};
use rustcraft_voxel::machines::PressureBody;

pub(super) fn hatchling(life: &Life, egg: Egg, feet: Point, roll: u64) -> Mob {
    let occupant = SpawnSpec::from_egg(egg);
    if occupant == SpawnSpec::ZombieVillager {
        return recovery::infected(feet, roll);
    }
    let kind = egg.kind;
    if let Some(cubes) = egg.cubes() {
        return cubes.draw(life, feet, roll);
    }
    let small = matches!(occupant, SpawnSpec::Young(_));
    let mut mob = Mob::unowned(kind, feet, small);
    if let Some(fish) = crate::fish::Fish::draw(kind, mix(roll)) {
        mob.form = fish.into();
    }
    mob
}

impl Life {
    /// Ordinary undead eggs draw the same age and equipment in a hand,
    /// dispenser or cage. Fixed trial encounters keep their own loadouts.
    pub(super) fn spawn_from_egg(&mut self, w: &World, mob: Mob, roll: u64) {
        if !mob.infected && !mob.young && mob.kind.can_scavenge() {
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
                self.monster_enabled(kind)
            } else {
                self.rules.spawn_animals
            }
    }

    pub(super) fn spawn_room(&self, w: &mut World, mob: Mob) -> bool {
        self.spawn_room_with(w, mob, mob.terrain_read())
    }

    fn spawn_room_with(&self, w: &mut World, mob: Mob, read: terrain::TerrainRead) -> bool {
        mob.at[1] >= w.min_y() as f32
            && terrain::fits_read(w, mob, mob.at, read)
            && self.room_for(mob)
            && !self.growth_players.iter().any(|&player| {
                mob.pressure_body()
                    .overlaps(mob.at, PressureBody::Player, player)
            })
    }

    /// These two adults have no egg or natural group. Check the whole
    /// body before admitting one, including the giant's twelve-block height.
    pub(in crate::life) fn summon_monster(
        &mut self,
        w: &mut World,
        [x, y, z]: Cell,
        kind: Creature,
        mut visitors: impl Iterator<Item = Point>,
    ) -> Result<String, &'static str> {
        if !matches!(kind, Creature::Giant | Creature::Illusioner) || !self.may_spawn(kind) {
            return Err("Monster spawning is disabled or the entity limit is full");
        }
        let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        let mob = Mob::unowned(kind, feet, false);
        let read = terrain::TerrainRead::Loaded;
        if !self.spawn_room_with(w, mob, read)
            || terrain::surface_contact_read(w, feet, mob.radius(), feet[1], feet[1], read)
                .is_none()
            || !self.clear_of_travelers(w, mob, &[])
            || visitors.any(|p| {
                mob.pressure_body()
                    .overlaps(feet, PressureBody::Player, w.after_push(p))
            })
        {
            return Err("Aim at a flat block with clear space around and above it");
        }
        self.spawn_creature(feet, kind);
        Ok(format!("Summoned {}", kind.species().name))
    }

    pub(in crate::life) fn pick_egg(&self, index: usize) -> Option<Stack> {
        let resident = &self.entities[index];
        let egg = match resident.body {
            Body::Creature(Creature::ArmorStand) => return Some(Stack::one(816)),
            Body::Young(Creature::Frog) => eggs::TADPOLE,
            _ if resident.zombie_villager().is_some() => eggs::ZOMBIE_VILLAGER,
            Body::Creature(k) | Body::Young(k)
                if matches!(k.species().egg, eggs::Access::Creative(..)) =>
            {
                k.egg()?
            }
            _ => return None,
        };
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
        let Some(held) = actor.held(slot).filter(|s| s.id == 383) else {
            return false;
        };
        // A mob in front of a cage or wall gets first refusal. Never apply
        // a mismatched egg through that body to the block behind it.
        let parent = &self.entities[index];
        let kind = match parent.body {
            Body::Creature(k) | Body::Young(k) => k,
            _ => return true,
        };
        let infected = parent.zombie_villager().is_some();
        let child = Mob {
            infected,
            ..Mob::unowned(kind, parent.at, true)
        };
        // A tadpole needs its own egg. Slime and magma cube bounds encode
        // size rather than age, and wandering traders have no offspring.
        if parent.health > 0
            && kind.species().young.is_some()
            && !matches!(kind, Frog | Slime | MagmaCube | WanderingTrader)
            && held.valid()
            && from_meta(held.meta)
                .is_some_and(|egg| egg.kind == kind && infected == egg.infected())
            && self.may_spawn(kind)
            && let Some(feet) = (if matches!(kind, Squid | GlowSquid) {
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
            } else if matches!(kind, Turtle | Axolotl | Dolphin | Nautilus | Drowned) {
                self.pond_baby_site(w, child)
                    .or_else(|| self.newborn_landing(w, child, [parent.at; 2]))
            } else {
                self.newborn_landing(w, child, [parent.at; 2])
            })
        {
            let seed = w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11);
            let roll = mix(seed);
            let form = if kind == Villager || infected {
                let origin = parent
                    .villager()
                    .or_else(|| parent.zombie_villager())
                    .expect("eligible resident")
                    .origin;
                let outfit = villagers::Outfit::newcomer(origin);
                if infected {
                    Form::Infected(outfit)
                } else {
                    Form::Villager {
                        outfit,
                        exhausted: false,
                    }
                }
            } else if matches!(kind, Pig | Goat | Cat | Wolf | Mooshroom) {
                family::offspring_coat(w, kind, parent, parent.form, roll)
            } else {
                // An egg copies the rabbit variant, including the hostile coat.
                // Only a courting pair can draw a new coat from the biome.
                Form::breed(kind, parent.form.coat(), 0)
            };
            let genes = (kind == Panda).then(|| self.families.cub(parent, parent, roll));
            let parent_id = parent.id;
            if kind == Horse {
                // Coat colour is inherited. Markings and tack belong to
                // the parent, and this foal has its own birth traits.
                let coat = horses::Coat {
                    color: parent.form.horse().expect("horse coat").color,
                    marking: horses::Marking::Plain,
                };
                self.horse_arrival(feet, true, coat, horses::Traits::wild(seed));
            } else if kind.inherits_horse_traits() {
                let animal = horses::Horse::with_stock_movement(horses::Traits::wild_health(roll));
                self.equine_arrival(feet, Body::Young(kind), form, animal);
            } else if kind == Rabbit && form.coat() == rabbits::KILLER {
                self.killer_rabbit_arrival(feet, true);
            } else {
                let owner = self.environment.owner.get(&parent_id).copied();
                let health = if kind == Wolf && owner.is_some() {
                    farming::TAMED_WOLF_HEALTH
                } else if kind == SulfurCube {
                    4 // Size one, as for the two halves of a defeated adult.
                } else {
                    kind.max_hp()
                };
                self.entity(feet, Body::Young(kind), health);
                if matches!(kind, Piglin | Pigman) {
                    let baby = self.entities.last_mut().unwrap();
                    baby.kit = baby.kit.with_weapon(Weapon::Bare);
                }
                if infected
                    || matches!(
                        kind,
                        Cow | Mooshroom
                            | Chicken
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
                    self.entities.last_mut().unwrap().form = form;
                }
                if let Some(genes) = genes {
                    self.families
                        .newborn_panda(self.entities.last_mut().unwrap(), genes);
                }
                if kind == Fox {
                    self.families.trust.insert(self.next_id, [actor.owner; 2]);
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
                self.recovery.admit_egg_child(self.next_id, roll);
            } else if kind.zombie_family() || kind == Pigman {
                // A baby rolls its own chance to scavenge, without the
                // equipment, jockey or age rolls of a natural spawn.
                self.recovery.roll_scavenger(
                    self.next_id,
                    kind,
                    roll,
                    self.rules.difficulty,
                    self.time,
                );
            }
            consume(actor.held_mut(slot));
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
        let Some(held) = actor.held(aim.slot).filter(|s| s.valid()) else {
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
            let occupant = egg.map_or(SpawnSpec::Dragon, SpawnSpec::from_egg);
            // Chamber presets can share a species but use special birth
            // rules. A regular egg replaces those rules as well as the timer.
            if !block.trial_spawner()
                && self.cage_choice(w, hit, block, 0).is_some_and(|choice| {
                    !matches!(choice, cages::Choice::Site(_)) && choice.occupant() == occupant
                })
                || block != Block::EmptySpawner && !self.change(w, hit, Block::EmptySpawner)
            {
                return;
            }
            self.cages.insert(
                hit,
                cages::Cage::Timed {
                    occupant,
                    ticks: 20,
                },
            );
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
        consume(actor.held_mut(aim.slot));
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
        let peaceful = !kind.allowed_in_peaceful()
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
