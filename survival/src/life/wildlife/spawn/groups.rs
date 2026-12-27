//! Validate the whole body and the actual biome for each member. A valid
//! leader is never a clearance certificate for the rest of the group.
use super::*;
use crate::fish::{Fish, Puff};
use Creature::*;
use rustcraft_voxel::climate::Habitat;

#[derive(Clone, Copy)]
pub(super) struct Pack {
    pub(super) category: Category,
    pub(super) group: habitat::Group,
    pub(super) site: Cell,
    pub(super) roll: u64,
}

fn fortress(w: &World, site @ [x, y, z]: Cell) -> bool {
    w.generator().has_fortresses()
        && w.loaded_block([x, y - 1, z]).is_some_and(|support| {
            rustcraft_voxel::realms::in_nether_fortress(w.generator(), w.seed(), site, support)
        })
}

fn density_allows(life: &Life, w: &World, region: Habitat, kind: Creature, pos: Point) -> bool {
    let Some((charge, limit)) = habitat::density(region, kind) else {
        return true;
    };
    let mut energy = 0.;
    for e in &life.entities {
        let (Body::Creature(other) | Body::Young(other)) = e.body else {
            continue;
        };
        let [x, y, z] = cell(e.at);
        if e.health == 0 || w.loaded_block([x, y, z]).is_none() {
            continue;
        }
        if let Some((source, _)) = habitat::density(w.habitat(x, y, z), other) {
            energy += source * charge / dist(pos, e.at).sqrt();
            if energy > limit {
                return false;
            }
        }
    }
    true
}

fn farm_animal(kind: Creature) -> bool {
    matches!(kind, Pig | Chicken | Cow | Mooshroom | Sheep)
}

pub(in crate::life::wildlife) fn soil(
    kind: Creature,
    support: Block,
    y: i32,
    region: Habitat,
) -> bool {
    match kind {
        Mooshroom => support == Block::Mycelium,
        Frog => matches!(
            support,
            Block::Grass | Block::Mud | Block::MangroveRoots | Block::MuddyMangroveRoots
        ),
        Armadillo => matches!(
            support,
            Block::Grass
                | Block::CoarseDirt
                | Block::RedSand
                | Block::Terracotta
                | Block::WhiteTerracotta
                | Block::OrangeTerracotta
                | Block::YellowTerracotta
                | Block::RedTerracotta
                | Block::BrownTerracotta
                | Block::LightGrayTerracotta
        ),
        Camel => incubation::sand(support),
        Goat => matches!(
            support,
            Block::Grass
                | Block::Stone
                | Block::Snow
                | Block::SnowLayer
                | Block::PackedIce
                | Block::Gravel
        ),
        PolarBear if matches!(region, Habitat::FrozenOcean | Habitat::DeepFrozenOcean) => {
            support == Block::Ice
        }
        Rabbit => matches!(
            support,
            Block::Grass | Block::Sand | Block::Snow | Block::SnowLayer
        ),
        Parrot => {
            matches!(support, Block::Grass | Block::Air) || matches!(support.launch_id(), 17 | 18)
        }
        Ocelot => y >= 63 && (support == Block::Grass || support.launch_id() == 18),
        Fox | Wolf => matches!(
            support,
            Block::Grass | Block::CoarseDirt | Block::Podzol | Block::Snow | Block::SnowLayer
        ),
        Turtle => y <= 66 && incubation::sand(support),
        _ => support == Block::Grass,
    }
}

// The water and lava cases have no dry, full block at the foot of
// the body. The caller still checks the entire volume and prior members.
pub(in crate::life::wildlife) fn open_water(
    w: &mut World,
    [x, y, z]: Cell,
    kind: Creature,
) -> bool {
    let submerged = |h| {
        w.loaded_block([x, h, z])
            .is_some_and(terrain::breathable_water)
    };
    match kind {
        // The water placement check needs a clear ceiling. A one-block
        // clay pool has air above it and is a viable axolotl nursery.
        Axolotl | Drowned => {
            let base = if kind == Axolotl {
                w.loaded_block([x, y - 1, z]) == Some(Block::Clay)
            } else {
                submerged(y - 1)
            };
            base && submerged(y) && w.loaded_block([x, y + 1, z]).is_some_and(|b| !b.is_solid())
        }
        Nautilus => {
            (38..=58).contains(&y)
                // Both lower cells need water fluid. Only the upper cell
                // requires an actual water block, including flowing water.
                && [y - 1, y].into_iter().all(|h| {
                    w.loaded_block([x, h, z])
                        .is_some_and(|b| b.water_material().is_water())
                })
                && submerged(y + 1)
        }
        _ => Life::water_column(w, [x, y, z], kind),
    }
}

impl Life {
    pub(in crate::life::wildlife) fn natural_position(
        &self,
        kind: Creature,
        w: &mut World,
        site: Cell,
        draw: u64,
    ) -> Option<Point> {
        let [x, y, z] = site;
        if !(w.min_y() + 1..w.max_y() - 1).contains(&y) {
            return None;
        }
        let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        if kind == Guardian {
            return (self.may_spawn(kind) && monument::water(w, site, draw)).then_some(feet);
        }
        let floor = w.get(x, y - 1, z);
        let sky = (self.daylight() * 15.).round() as u8;
        match Category::of(kind)? {
            Category::Ambient => {
                if !self.rules.spawn_animals
                    || !bat::admitted(w, site, floor, sky, draw)
                    || !bat::covered(w, site)
                {
                    return None;
                }
            }
            Category::Underground => return None, // Separate dark-water schools.
            Category::Monster => {
                if kind == ZombieHorse && floor != Block::Grass
                    || !self.monster_site(w, kind, site, draw)
                {
                    return None;
                }
                if kind == Drowned {
                    return open_water(w, site, kind).then_some(feet);
                }
            }
            Category::Animal if kind == Strider => {
                return (self.rules.spawn_animals
                    && matches!(floor, Block::Lava | Block::FlowingLava)
                    && w.get(x, y, z) == Block::Air)
                    .then_some(feet);
            }
            Category::Animal => {
                if !self.rules.spawn_animals
                    || !soil(kind, floor, y, w.habitat(x, y, z))
                    || if kind == Ocelot {
                        draw.is_multiple_of(3)
                    } else {
                        // These spawn checks use raw skylight, even after sunset.
                        let sky = if farm_animal(kind) || matches!(kind, Camel | Frog | Turtle) {
                            15
                        } else {
                            sky
                        };
                        w.light_at(site, sky) < 9
                    }
                {
                    return None;
                }
                if matches!(kind, Parrot | Ocelot) && matches!(floor.launch_id(), 0 | 17 | 18) {
                    return (w.get(x, y, z) == Block::Air).then_some(feet);
                }
            }
            Category::Fish | Category::Squid | Category::Axolotl => {
                return (self.rules.spawn_animals && open_water(w, site, kind)).then_some(feet);
            }
        }
        if matches!(kind, Slime | MagmaCube) {
            let mut mob = self.wild_cube(kind, feet, draw);
            mob.at = terrain::spawn_point_for(w, site, mob)?;
            return self.room_for(mob).then_some(mob.at);
        }
        self.spawn_position(w, site, kind)
    }

    pub(in crate::life::wildlife) fn admit_natural(
        &mut self,
        w: &World,
        pos: Point,
        kind: Creature,
        draw: u64,
    ) {
        let [x, y, z] = cell(pos);
        let region = w.habitat(x, y, z);
        self.spawn_with_fleece(pos, kind, draw, region);
        self.equip_raider(draw, kind);
        let resident = self.entities.last_mut().unwrap();
        // Like Piglins, each Hoglin rolls its own age after admission.
        // A herd's first accepted member can also be a calf.
        if kind == Hoglin && mix(draw ^ 0x706c_6179) % 10000 < 2000 {
            resident.body = Body::Young(Hoglin);
        }
        regional::paint(resident, kind, region, draw);
        if kind == Pillager && mix(draw ^ 0x5ca7_0a11) % 100 < 6 {
            resident.lead_patrol();
        }
        if matches!(kind, Ocelot | Cat) || Category::of(kind).is_some_and(Category::can_despawn) {
            self.wild_since.insert(self.next_id, self.time);
        }
    }

    fn monster_site(&self, w: &mut World, kind: Creature, p: Cell, roll: u64) -> bool {
        let [x, y, z] = p;
        if !self.rules.allows_monsters() && !(kind == ZombieHorse && self.rules.spawn_monsters) {
            return false;
        }
        if kind == Pillager {
            // Outpost packs ignore daylight. The group selector already
            // restricted this single-member entry to the tower's volume.
            return self.may_spawn(kind) && w.light_at(p, 0) <= 8;
        }
        if w.generator().is_end() {
            return kind == Enderman && w.light_at(p, 0) == 0;
        }
        if w.generator().is_nether() {
            return match kind {
                MagmaCube | Blaze => true,
                Ghast => roll.is_multiple_of(20),
                Pigman | Piglin | Hoglin => w.get(x, y - 1, z) != Block::NetherWartBlock,
                _ => w.light_at(p, 0) <= 7,
            };
        }
        if kind == SulfurCube {
            return true;
        }
        if kind == Drowned {
            let common = matches!(w.habitat(x, y, z), Habitat::River | Habitat::FrozenRiver);
            if !(if common {
                roll.is_multiple_of(15)
            } else {
                y < 58 && roll.is_multiple_of(40)
            }) {
                return false;
            }
        }
        if kind == Slime {
            let pocket = mix((x.div_euclid(16) as u64)
                ^ w.seed()
                ^ (z.div_euclid(16) as u64).rotate_left(17))
            .is_multiple_of(10);
            if y < 40 && pocket {
                return roll.is_multiple_of(10);
            }
            let moon = [4, 3, 2, 1, 0, 1, 2, 3][(self.world_time() / DAY % 8) as usize];
            return (51..=69).contains(&y)
                && matches!(w.habitat(x, y, z), Habitat::Swamp | Habitat::MangroveSwamp)
                && roll % 8 < moon
                && w.light_at(p, (self.daylight() * 15.).round() as u8) <= ((roll >> 8) % 8) as u8;
        }
        if (matches!(kind, Husk | Parched)
            || matches!(kind, Stray | Frostbite) && w.habitat(x, y, z) != Habitat::IceCaves)
            && !terrain::exposed(w, center(p))
        {
            return false;
        }
        if w.light_at(p, 0) != 0 || self.illuminated(w, p) {
            return false;
        }
        let sky = (self.daylight() * 15.).round() as u8;
        let light_roll = if kind == Drowned { roll >> 12 } else { roll };
        w.light_at(p, sky) <= (light_roll % 8) as u8
    }
}

/// A biome entry gives the number of attempts. A species can stop the
/// cluster earlier, even when a biome requests a larger pack.
fn cluster_limit(kind: Creature) -> usize {
    match kind {
        Ghast | HappyGhast | Pillager => 1,
        Salmon => 5,
        Camel | CamelHusk | Donkey | Horse | Llama | Mule | SkeletonHorse | TraderLlama
        | ZombieHorse => 6,
        Cod | Pufferfish | TropicalFish | Wolf => 8,
        _ => 4,
    }
}

impl Pack {
    fn outpost(w: &World, site: Cell, category: Category) -> bool {
        category == Category::Monster
            && rustcraft_voxel::structures::in_pillager_outpost(w.generator(), w.seed(), site)
    }

    fn region(w: &World, site: Cell, category: Category) -> Option<Habitat> {
        let [x, y, z] = site;
        let mut region = w.habitat(x, y, z);
        if category == Category::Fish && region == Habitat::Ocean && !w.generator().has_watersheds()
        {
            // Earlier worlds share one ocean surface key across four
            // regional schools. Keep those waters fishable on reload.
            region = match rustcraft_voxel::climate::ocean_zone(w.seed(), x.into(), z.into()) {
                0 => Habitat::ColdOcean,
                1 => Habitat::Ocean,
                2 => Habitat::LukewarmOcean,
                _ => Habitat::WarmOcean,
            };
        }
        if region == Habitat::Beach
            && w.generator() != rustcraft_voxel::Generator::Trials
            && !w.generator().has_watersheds()
            && category == Category::Animal
        {
            return None;
        }
        Some(region)
    }

    pub(super) fn choose(w: &World, site: Cell, category: Category, roll: u64) -> Option<Self> {
        let region = Self::region(w, site, category)?;
        let group = if monument::overrides(w, site, category) {
            (category == Category::Monster).then_some(habitat::MONUMENT)?
        } else if Self::outpost(w, site, category) {
            habitat::OUTPOST
        } else {
            habitat::select(region, category, fortress(w, site), roll)?
        };
        let site = schedule::crown(w, site, group.kind)
            .filter(|&p| Self::region(w, p, category) == Some(region))
            .unwrap_or(site);
        Some(Self {
            category,
            group,
            site,
            roll,
        })
    }

    pub(super) fn place(self, life: &mut Life, w: &mut World, area: &Area) -> bool {
        area.room(life, w, self.site, self.category) && self.place_members(life, w, area)
    }

    pub(super) fn place_members(self, life: &mut Life, w: &mut World, area: &Area) -> bool {
        let kind = self.group.kind;
        // Peaceful still permits riderless zombie horses. Filter the table
        // here so enabling this turn cannot admit other monster-table draws.
        if self.category == Category::Monster
            && !life.rules.allows_monsters()
            && kind != ZombieHorse
        {
            return false;
        }
        // Ocelots share the monster table but use animal placement rules.
        let category = Category::of(kind).unwrap_or(self.category);
        let herd = horses::Herd::new(self.roll);
        // Only the common reef variants arrive as matching schools.
        let solitary = kind == TropicalFish && self.roll.is_multiple_of(10);
        let count = if kind == Horse {
            usize::from(herd.size)
        } else if solitary {
            1
        } else {
            self.group.count(mix(self.roll))
        };
        let [x, y, z] = self.site;
        let mut seats = Vec::with_capacity(count);
        let mut llama_coat = None;
        let mut draw = self.roll;
        // A failed first monster or bat does not end a pack. Continue
        // the horizontal walk at the selected Y, counting failed attempts
        // against the pack's budget even when clearance or lighting fails.
        let patrol = matches!(self.category, Category::Monster | Category::Ambient);
        let attempts = if patrol {
            count
        } else if kind == Turtle {
            // Explore both directions along a narrow shoreline.
            25
        } else {
            count * 4
        };
        let limit = count.min(cluster_limit(kind));
        let mut cursor = [x, z];
        for n in 0..attempts {
            if !patrol && n == 1 && seats.is_empty() {
                return false;
            }
            draw = mix(draw.wrapping_add(1));
            let shift = |i: u32| {
                if n == 0 {
                    0
                } else {
                    ((draw >> i) % 6) as i32 - ((draw >> (i + 8)) % 6) as i32
                }
            };
            let (sx, sz) = if patrol {
                cursor[0] += shift(0);
                cursor[1] += shift(16);
                (cursor[0], cursor[1])
            } else if kind == Turtle && n != 0 {
                let i = (n - 1) as i32;
                let along = if i % 6 < 3 { 2 + i / 12 } else { -2 - i / 12 };
                let across = [-1, 0, 1][n % 3];
                if i % 12 < 6 {
                    (x + along, z + across)
                } else {
                    (x + across, z + along)
                }
            } else {
                (x + shift(0), z + shift(16))
            };
            if !population::ready(w, sx, sz) {
                continue;
            }
            let site = if n == 0
                || patrol
                || matches!(
                    self.category,
                    Category::Fish | Category::Squid | Category::Axolotl
                )
                || matches!(kind, Drowned | Strider)
            {
                [sx, y, sz]
            } else {
                let Some(p) = support(w, sx, sz, y - 2, y + 2, kind == Parrot) else {
                    continue;
                };
                p
            };
            // Regular packs cannot cross into a structure override.
            // Every Guardian checks the monument bounds with its water.
            if n != 0
                && kind != Guardian
                && (monument::overrides(w, site, self.category)
                    || Self::outpost(w, site, self.category)
                    || Self::region(w, site, self.category).is_none_or(|region| {
                        !habitat::allows(region, self.category, fortress(w, site), self.group)
                    }))
            {
                continue;
            }
            if !area.allows_site(site, category) {
                continue;
            }
            let Some(pos) = life.natural_position(kind, w, site, draw) else {
                continue;
            };
            if !area.allows(pos, category) {
                continue;
            }
            let region = w.habitat(sx, site[1], sz);
            if !density_allows(life, w, region, kind, pos) {
                continue;
            }
            // Only accepted members count toward the group. Roll age
            // independently of coat and voice after the adult leader.
            let young = !seats.is_empty()
                && match kind {
                    Ocelot | PolarBear => true,
                    Axolotl => seats.len() >= 2,
                    Squid => mix(draw ^ 0xa9ed_6a11).is_multiple_of(20),
                    Dolphin => mix(draw ^ 0xfee1).is_multiple_of(10),
                    Donkey => mix(draw ^ 0xfa49).is_multiple_of(5),
                    _ if kind == Llama || farm_animal(kind) => {
                        mix(draw ^ 0xfa49).is_multiple_of(20)
                    }
                    _ => false,
                };
            let mut mob = if matches!(kind, Slime | MagmaCube) {
                life.wild_cube(kind, pos, draw)
            } else {
                // Water animals check clearance before receiving their age.
                Mob::unowned(kind, pos, young && !matches!(kind, Squid | Dolphin))
            };
            let variant = match kind {
                TropicalFish if solitary => draw - draw % 10,
                TropicalFish => self.roll,
                _ => draw,
            };
            let fish = Fish::draw(kind, variant);
            if let Some(fish) = fish {
                mob.appearance = if kind == Pufferfish {
                    Puff::Full as u8
                } else {
                    fish.appearance()
                };
            }
            if !life.spawn_room(w, mob)
                || mob.cube_size().is_none()
                    && seats
                        .iter()
                        .any(|&q| mob.overlaps(Mob::unowned(kind, q, false)))
            {
                continue;
            }
            if kind == ZombieHorse {
                return life.admit_horseman(w, pos, draw);
            }
            if matches!(kind, Horse | Turtle) {
                seats.push(pos);
                if seats.len() < count {
                    continue;
                }
                break;
            }
            if let Some(fish) = fish {
                life.fish_arrival(pos, fish, 3, false);
            } else if self.group.infected {
                life.spawn_hatchling(w, recovery::infected(pos, draw), draw);
            } else {
                // Each axolotl picks independently from the same two common
                // coat draws. The two slots may match, even for both adults.
                let draw = if kind == Axolotl {
                    let palette = mix(self.roll ^ 0xa401);
                    let slot = draw >> 63;
                    (draw & !3) | ((palette >> (2 * slot)) & 3)
                } else {
                    draw
                };
                life.admit_natural(w, pos, kind, draw);
                let member = life.entities.last_mut().unwrap();
                if kind == Llama {
                    // Only the leader's coat is shared. The other attributes
                    // and any voice bits still belong to each individual.
                    let coat = *llama_coat.get_or_insert(member.fleece & 3);
                    member.fleece = (member.fleece & !3) | coat;
                }
                if young {
                    member.body = Body::Young(kind);
                }
            }
            if kind == Strider {
                life.try_strider_jockey(w, draw);
            } else if category == Category::Monster {
                if kind == Spider {
                    life.try_spider_jockey(w, draw);
                } else if kind == Drowned {
                    life.try_nautilus_jockey(w, draw);
                } else if kind == Husk {
                    life.try_camel_jockey(w, draw);
                }
                life.try_chicken_jockey(w, draw);
            }
            seats.push(pos);
            if seats.len() == limit {
                break;
            }
        }
        if matches!(kind, Horse | Turtle) {
            // A narrow beach can still keep its first accepted adult.
            if kind == Horse && (seats.len() < 2 || seats.len() < count) {
                return false;
            }
            for (i, pos) in seats.iter().copied().enumerate() {
                let roll = mix(self.roll ^ (i as u64 + 1).rotate_left(27));
                if kind == Horse {
                    let (coat, young) = herd.member(roll);
                    life.horse_arrival(pos, young, coat, horses::Traits::wild(roll));
                } else {
                    let body = if i != 0 && roll.is_multiple_of(20) {
                        Body::Young(kind)
                    } else {
                        Body::Creature(kind)
                    };
                    life.entity(pos, body, kind.max_hp());
                }
            }
        }
        !seats.is_empty()
    }
}

#[cfg(test)]
mod tests;
