//! Shared pair selection and births. Entity IDs survive saves and vector
//! reordering. Indices are used only within the current wildlife step.
use super::*;
use farming::TAMED_WOLF_HEALTH;
use std::collections::BTreeMap;

mod bucket;
mod companions;
mod gifts;
mod sulfur;
mod wolf_armor;

// The regional coat follows one parent. Voice is chosen separately.
pub(super) fn piglet(left: u8, right: u8, roll: u64) -> u8 {
    let coat = if roll & 1 == 0 { left } else { right };
    (coat & 15) | ((((roll >> 1) % 3) as u8) << 5)
}

const COURTSHIP_TICKS: u8 = 50;
const RECOVERY_TICKS: u64 = 6_000;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Families {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) shoulders: Vec<parrots::Perch>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) allays: BTreeMap<u64, allay::Courier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) caravan_attempts: Option<u8>,
    // Only natural encounters participate. An egg or a historical resident
    // has no timer, even if it shares the nearest trader's exact position.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) visitors: BTreeMap<u64, u32>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "trader::read_markets"
    )]
    pub(super) markets: BTreeMap<u64, trader::Market>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) hunt_pause: BTreeMap<u64, u64>,
    // Killer -> (hunting axolotl -> last eligible player tick). Pending
    // support survives the checkpoint between a hit and the owner's turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) assists: BTreeMap<u64, BTreeMap<u64, u64>>,
    // A harmless lightning visual can precede the player's tick in a save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::life) flash: Option<u64>,
    feeders: BTreeMap<u64, u64>,
    // Lower ID -> (higher ID, uninterrupted ticks spent approaching).
    pairs: BTreeMap<u64, (u64, u8)>,
    // Ocelot trust makes the animal approachable by anyone. A fox kit
    // remembers one or both of the players who fed its parents.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) trust: BTreeMap<u64, [u64; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) collars: BTreeMap<u64, u8>,
    // A cube's swallowed block or a copper golem's antenna flower. The
    // public coat only shows occupancy (bit 4) and the Swallowed category.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) carried: BTreeMap<u64, Stack>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) pickup_delay: BTreeMap<u64, u8>,
    // Active physics and fuses sleep with the owner. A stationary body
    // needs neither entry. Reuse the ID, never the volatile vector slot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    flight: BTreeMap<u64, Point>,
    #[serde(skip)]
    pub(in crate::life) rebounds: BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) primer: BTreeMap<u64, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) offers: BTreeMap<u64, (u64, u16)>,
    #[serde(skip)]
    births: BTreeSet<u64>,
}

impl Families {
    pub(in crate::life) fn fed(&mut self, id: u64, player: u64) {
        self.feeders.insert(id, player);
        self.pairs.retain(|&a, (b, _)| a != id && *b != id);
    }

    pub(in crate::life) fn forget(&mut self, id: u64) -> Option<u64> {
        self.pairs.retain(|&a, (b, _)| a != id && *b != id);
        self.feeders.remove(&id)
    }

    // Solo explorers acquire a persistent owner ID on the first tame.
    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        for courier in self.allays.values_mut() {
            courier.assign_solo(owner);
        }
        for feeder in self.trust.values_mut().flatten() {
            if *feeder == 0 {
                *feeder = owner;
            }
        }
        for feeder in self.feeders.values_mut() {
            if *feeder == 0 {
                *feeder = owner;
            }
        }
    }

    pub(in crate::life) fn take_birth(&mut self, owner: u64) -> bool {
        self.births.remove(&owner)
    }
}

fn offspring(a: Creature, b: Creature) -> Option<Creature> {
    use Creature::*;
    match (a, b) {
        (Horse, Donkey) | (Donkey, Horse) => Some(Mule),
        (Llama, TraderLlama) | (TraderLlama, Llama) => Some(a),
        (Mule | SkeletonHorse | ZombieHorse, _) => None,
        _ if a == b => Some(a),
        _ => None,
    }
}

fn compatible(w: &mut World, a: Mob, b: Mob) -> bool {
    offspring(a.kind, b.kind).is_some()
        && (a.owner == b.owner || matches!(a.kind, Creature::Wolf | Creature::Cat))
        && dist(a.at, b.at) <= 8. * 8.
        && clear_line(w, above(a.at, 0.5), above(b.at, 0.5))
}

// Check once per interested parent, before considering pair combinations.
// A stalk level with the animal or up to two blocks above it is enough.
fn near_bamboo(w: &World, feet: Point) -> bool {
    let [x, y, z] = cell(feet);
    (-7..=7).any(|dx| {
        (-7..=7).any(|dz| {
            (0..=2).any(|dy| w.loaded_block([x + dx, y + dy, z + dz]) == Some(Block::Bamboo))
        })
    })
}

// Collars use dye order, the reverse of the fleece palette.
fn mix_wool(a: u8, b: u8, roll: u64) -> u8 {
    let parent = if roll & 1 == 0 { a } else { b };
    // Two-dye recipes only. Other pairs select one parent's wool.
    match (a.min(b), a.max(b)) {
        (0, 7) => 8,
        (0, 11) => 3,
        (0, 13) => 5,
        (0, 14) => 6,
        (0, 15) => 7,
        (4, 14) => 1,
        (6, 10) => 2,
        (11, 13) => 9,
        (11, 14) => 10,
        _ => parent & 15,
    }
}

fn family_coat(kind: Creature, left: u8, right: u8, roll: u64) -> u8 {
    use Creature::*;
    let parent = if roll & 1 == 0 { left } else { right };
    match kind {
        Pig => piglet(left, right, roll),
        Sheep => mix_wool(left & 15, right & 15, roll),
        Axolotl if (roll >> 1).is_multiple_of(1200) => 4,
        Axolotl | Chicken | Cow | Fox | Rabbit => parent & 15,
        Cat | Wolf => (parent & 15) | (((roll >> 1) % kind.voices().len() as u64) as u8) << 5,
        Llama | TraderLlama => parent & 3,
        // A mutation can only reverse a shared mushroom coat.
        Mooshroom if (left ^ right) & 1 == 0 && roll.is_multiple_of(1024) => (parent ^ 1) & 1,
        Mooshroom => parent & 1,
        // Horn loss is not inherited.
        Goat if (roll >> 1).is_multiple_of(50) => 32,
        Goat => parent & 32,
        _ => 0,
    }
}

impl Life {
    pub(in crate::life) fn hatch_egg(&mut self, w: &mut World, id: u64, start: Point, end: Point) {
        // Avoid a repeating low-bit pattern when successive throws advance
        // the entity ID and clock together.
        let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ id);
        if !roll.is_multiple_of(8) {
            return;
        }
        let chick = Mob::unowned(Creature::Chicken, start, true);
        // Back away from the impact on the incoming side. The previous
        // projectile position can still leave a chick overlapping a wall.
        let Some(pos) = (0..=4)
            .map(|step| {
                std::array::from_fn(|i| start[i] + (start[i] - end[i]) * 0.25 * step as f32)
            })
            .find(|&p: &Point| {
                p[1] >= w.min_y() as f32 && clear_line(w, start, p) && terrain::fits(w, chick, p)
            })
        else {
            return;
        };
        let mut remaining = if roll.is_multiple_of(256) { 4 } else { 1 };
        if remaining == 4 {
            // Keep the brood in the incoming cell. A single egg can hit a
            // partial block, so check the path as well as the destination.
            let [x, y, z] = pos;
            let chick = Mob { at: pos, ..chick };
            for [dx, dz] in [[0.25, 0.25], [0.75, 0.75], [0.25, 0.75], [0.75, 0.25]] {
                let place = [x.floor() + dx, y, z.floor() + dz];
                if self.room_for_young(Mob { at: place, ..chick })
                    && terrain::fits(w, chick, place)
                    && chick.clear_slide(w, place, true)
                {
                    self.entity(
                        place,
                        Body::Young(Creature::Chicken),
                        Creature::Chicken.max_hp(),
                    );
                    remaining -= 1;
                }
            }
        }
        // A blocked corner must not reduce the size of the brood. Keep
        // any remaining chicks at the original, terrain-checked impact.
        for _ in 0..remaining {
            self.entity(
                pos,
                Body::Young(Creature::Chicken),
                Creature::Chicken.max_hp(),
            );
        }
    }

    pub(super) fn partners(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
    ) -> BTreeMap<u64, (usize, Mob)> {
        self.gifts(w, mobs);
        let mut result = BTreeMap::new();
        self.families.births.clear();
        let env = &mut self.environment;
        env.love.retain(|_, until| *until > self.time);
        self.families
            .feeders
            .retain(|id, _| env.love.contains_key(id));
        if env.love.len() < 2 && !self.careers.values().any(villagers::Career::willing) {
            self.families.pairs.clear();
            return result;
        }
        let env = &self.environment;
        let ready: BTreeMap<_, _> =
            mobs.iter()
                .copied()
                .filter(|&(index, m)| {
                    use Creature::*;
                    !m.young
                        && !(m.kind == Frog
                            && self
                                .brains
                                .get(&m.id)
                                .is_some_and(|b| b.nest_wait.is_some()))
                        && !m.feigning()
                        && (env.love.contains_key(&m.id)
                            || (m.kind == Villager
                                && self
                                    .careers
                                    .get(&m.id)
                                    .is_some_and(villagers::Career::willing)))
                        && !env.cooldown.get(&m.id).is_some_and(|&t| t > self.time)
                        && !self.saddles.get(&m.id).is_some_and(|seat| {
                            seat.is_some_and(|(_, last)| self.time.saturating_sub(last) <= 5)
                        })
                        && match m.kind {
                            Sheep | Cow | Chicken | Mooshroom | Pig | Bee | Frog | Turtle
                            | Sniffer | Armadillo | Camel | Fox | Goat | Hoglin | Ocelot
                            | Rabbit | Strider => true,
                            Axolotl => w.loaded_block(cell(m.at)).is_some_and(terrain::water),
                            Panda => near_bamboo(w, m.at),
                            Horse | Donkey | Llama | TraderLlama => {
                                self.horses.get(&m.id).is_some_and(|h| {
                                    h.tamer.is_some()
                                        && h.rider().is_none()
                                        && self.entities[index].health == h.traits.health
                                })
                            }
                            Villager => self.may_court(m),
                            Cat => m.owner.is_some(),
                            Wolf => {
                                m.owner.is_some()
                                    && !env.sitting.contains(&m.id)
                                    && self.entities[index].health >= TAMED_WOLF_HEALTH
                            }
                            _ => false,
                        }
                })
                .map(|(i, m)| (m.id, (i, m)))
                .collect();

        // Keep valid commitments. A closer arrival cannot steal a partner
        // mid-approach, and no animal can be in two pairs.
        self.families.pairs.retain(|&id, &mut (other, _)| {
            if id < other
                && !result.contains_key(&id)
                && !result.contains_key(&other)
                && let Some(&(i, a)) = ready.get(&id)
                && let Some(&(j, b)) = ready.get(&other)
                && compatible(w, a, b)
            {
                result.insert(id, (j, b));
                result.insert(other, (i, a));
                true
            } else {
                false
            }
        });
        for (&id, &(i, a)) in &ready {
            if result.contains_key(&id) {
                continue;
            }
            // Stable ID order for the chooser and for equal-distance ties.
            let mut best = None;
            let mut limit = 8. * 8.;
            for (&other, &(j, b)) in
                ready.range((std::ops::Bound::Excluded(id), std::ops::Bound::Unbounded))
            {
                let d = dist(a.at, b.at);
                if d <= limit
                    && (d < limit || best.is_none())
                    && !result.contains_key(&other)
                    && compatible(w, a, b)
                {
                    best = Some((other, j, b));
                    limit = d;
                }
            }
            if let Some((other, j, b)) = best {
                result.insert(id, (j, b));
                result.insert(other, (i, a));
                self.families.pairs.insert(id, (other, 0));
            }
        }
        result
    }

    pub(super) fn room_for_young(&self, child: Mob) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        self.room_for(child)
            && !self.growth_players.iter().any(|&feet| {
                child
                    .pressure_body()
                    .overlaps(child.at, PressureBody::Player, feet)
            })
    }

    // Mark a pair complete only when the youngster has a clear landing.
    // A narrow pen can still use the midpoint. A full pen can free up
    // on a later tick of the same courtship.
    pub(super) fn newborn_landing(
        &self,
        w: &mut World,
        young: Mob,
        [a, b]: [Point; 2],
    ) -> Option<Point> {
        let center = terrain::landing(w, young, young.at, 0.6, 0.6)?;
        let young = Mob {
            at: center,
            ..young
        };
        let available = |w: &mut World, child: Mob| {
            // At an exact cell edge the opposite lip of a hole can satisfy
            // the footprint test. Require support at the center as well.
            at(w, cell(above(child.at, -0.01))).is_solid() && self.room_for_young(child)
        };
        let [x, y, z] = center;
        let beside = |w: &mut World, dx, dz| {
            let at = [x + dx, y, z + dz];
            (available(w, Mob { at, ..young })
                && terrain::landing(w, young, at, 0., 0.).is_some()
                && young.clear_slide(w, at, true))
            .then_some(at)
        };

        if young.kind.horse_mount() {
            return horses::FOAL_SITES
                .into_iter()
                .find_map(|[dx, dz]| beside(w, dx, dz));
        }

        // The parents' models extend beyond their feet. Give larger
        // youngsters room beside both adults, perpendicular to their
        // approach. Stay within one block of the midpoint.
        let dx = b[0] - a[0];
        let dz = b[2] - a[2];
        let gap = dx.hypot(dz);
        if young.kind != Creature::Chicken && gap > 0. {
            let offset = (1.1_f32.powi(2) - (gap * 0.5).powi(2)).sqrt().min(1.);
            for sign in [1., -1.] {
                let scale = sign * offset / gap;
                if let Some(at) = beside(w, -dz * scale, dx * scale) {
                    return Some(at);
                }
            }
        }

        if available(w, young) {
            return Some(center);
        }
        [
            [0., 0.5],
            [0., -0.5],
            [0.5, 0.],
            [-0.5, 0.],
            [0.5, 0.5],
            [-0.5, -0.5],
            [0.5, -0.5],
            [-0.5, 0.5],
            [0., 1.],
            [0., -1.],
            [1., 0.],
            [-1., 0.],
        ]
        .into_iter()
        .find_map(|[dx, dz]| beside(w, dx, dz))
        .or_else(|| {
            // A wide pair may fill a single-file lane. Try just beyond
            // either parent, keeping the same swept terrain and body checks.
            if gap <= 0.
                || !matches!(
                    young.kind,
                    Creature::Cow
                        | Creature::Sheep
                        | Creature::Mooshroom
                        | Creature::Pig
                        | Creature::Camel
                        | Creature::Panda
                        | Creature::Hoglin
                )
            {
                return None;
            }
            let reach = gap * 0.5
                + young.radius()
                + Mob::unowned(young.kind, center, false).radius()
                + 0.02;
            [1., -1.].into_iter().find_map(|side| {
                let scale = side * reach / gap;
                beside(w, dx * scale, dz * scale)
            })
        })
    }

    pub(super) fn lay_clutch(&mut self, w: &mut World, id: u64) {
        let Some(parent) = self.entities.iter().find(|e| e.id == id && e.health > 0) else {
            return;
        };
        if matches!(parent.body, Body::Creature(Creature::Frog)) {
            if self.brains[&id].nest_wait.is_some()
                && let Some(site) = frogs::spawn_site(w, parent.at)
                && let Some(me) = parent.collision_body()
                && me.loaded_footprint(w, me.at)
                && terrain::floor_here(w, me) == Some(me.at[1])
                && self.change(w, site, Block::Frogspawn)
            {
                let brain = self.brains.get_mut(&id).unwrap();
                brain.nest_wait = None;
                brain.next_thought = self.time;
            }
            return;
        }
        let home = self.brains[&id].home;
        if w.generator().has_trials()
            && dist(parent.at, home) <= 9. * 9.
            && !terrain::water(at(w, cell(parent.at)))
            && let Some(site) = incubation::turtle_nest(w, parent.at)
            && dist(site, home) <= 9. * 9.
            && dist(site, parent.at) <= 2.5 * 2.5
            && clear_line(w, above(parent.at, 0.2), site)
        {
            let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ id);
            if self.change(w, cell(site), Block::turtle_egg(1 + (roll % 4) as u8, 0)) {
                self.brains.get_mut(&id).unwrap().nest_wait = None;
            }
        }
    }

    pub(super) fn advance_pairs(&mut self, w: &mut World, partners: &BTreeMap<u64, (usize, Mob)>) {
        for (id, (other, mut ticks)) in std::mem::take(&mut self.families.pairs) {
            // A world action can remove an unrelated entity after the plans
            // were made. Only reuse an index while it still names this parent.
            let parent = |mate| {
                let &(index, expected) = partners.get(&mate)?;
                self.entities
                    .get(index)
                    .filter(|e| e.id == expected.id)
                    .or_else(|| self.entities.iter().find(|e| e.id == expected.id))
            };
            let (Some(a), Some(b)) = (parent(other), parent(id)) else {
                continue;
            };
            let (Body::Creature(left), Body::Creature(right)) = (&a.body, &b.body) else {
                continue;
            };
            let Some(kind) = offspring(*left, *right) else {
                continue;
            };
            if [a, b].into_iter().any(|e| {
                e.health == 0
                    || (kind.horse_mount()
                        && self
                            .horses
                            .get(&e.id)
                            .is_none_or(|h| h.rider().is_some() || e.health != h.traits.health))
                    || (kind == Creature::Wolf && e.health < TAMED_WOLF_HEALTH)
                    || !(kind == Creature::Cat && self.environment.sitting.contains(&e.id))
                        && self
                            .brains
                            .get(&e.id)
                            .is_none_or(|brain| brain.plan.goal != Goal::Court)
            }) {
                continue;
            }
            ticks = ticks.saturating_add(1).min(COURTSHIP_TICKS);
            let middle = std::array::from_fn(|i| (a.at[i] + b.at[i]) * 0.5);
            let mut young = Mob::unowned(kind, middle, true);
            // A sitting cat can be approached, but cannot initiate.
            let initiator = if kind == Creature::Cat && self.environment.sitting.contains(&id) {
                if self.environment.sitting.contains(&other) {
                    continue;
                }
                other
            } else {
                id
            };
            young.owner = self.environment.owner.get(&initiator).copied();
            // The parents may have moved or a simulation action may have
            // changed the floor since target selection. Never spawn in a wall.
            let return_home = kind == Creature::Turtle && w.generator().has_trials();
            let landing = if ticks == COURTSHIP_TICKS
                && dist(a.at, b.at)
                    <= if matches!(kind, Creature::Sniffer | Creature::Camel) {
                        2.5 * 2.5
                    } else {
                        1.5 * 1.5
                    }
                && clear_line(w, above(a.at, 0.5), above(b.at, 0.5))
            {
                match kind {
                    Creature::Bee => self.bee_baby_site(w, young),
                    Creature::Axolotl => self.pond_baby_site(w, young),
                    Creature::Turtle if return_home => Some(middle),
                    Creature::Turtle => incubation::turtle_nest(w, middle),
                    Creature::Frog | Creature::Sniffer => Some(middle),
                    _ => self.newborn_landing(w, young, [a.at, b.at]),
                }
            } else {
                None
            };
            let Some(at) = landing else {
                self.families.pairs.insert(id, (other, ticks));
                continue;
            };
            let foal = if kind == Creature::Horse {
                let (Some(first), Some(second), Some(left), Some(right)) = (
                    self.horses.get(&id),
                    self.horses.get(&other),
                    horses::Coat::from_code(a.fleece),
                    horses::Coat::from_code(b.fleece),
                ) else {
                    continue;
                };
                let roll = mix(w.seed() ^ id.rotate_left(31) ^ other.rotate_left(17) ^ self.time);
                Some((
                    left.foal(right, roll),
                    first.traits.foal(second.traits, roll),
                ))
            } else {
                None
            };
            let fleece = if kind == Creature::Villager {
                // A pair fed directly can still wait for a bed. A completed
                // attempt using stored food spends both meals even if full.
                if !self.time.is_multiple_of(20) {
                    self.families.pairs.insert(id, (other, ticks));
                    continue;
                }
                let housed = self.spare_bed(w, at);
                let parents = [id, other];
                if !housed
                    && parents
                        .iter()
                        .all(|p| self.environment.love.contains_key(p))
                {
                    self.families.pairs.insert(id, (other, ticks));
                    continue;
                }
                let outfit = villagers::child(w, at, a, b, self.time);
                if !self.pay_villager_meals(parents) {
                    continue;
                }
                if !housed {
                    // A mixed attempt also spends the meal fed by hand.
                    // Discard the feeder credit without granting a birth.
                    for parent in parents {
                        self.environment.love.remove(&parent);
                        self.families.feeders.remove(&parent);
                    }
                    continue;
                }
                outfit
            } else {
                let roll = mix(w.seed() ^ id.rotate_left(31) ^ other.rotate_left(17) ^ self.time);
                family_coat(kind, a.fleece, b.fleece, roll)
            };
            // A frog or returning turtle carries the clutch until it finds
            // a bank. Earlier turtle worlds still require immediate space.
            if return_home || kind == Creature::Frog {
                let Some(parent) = self.brains.get_mut(&id) else {
                    self.families.pairs.insert(id, (other, ticks));
                    continue;
                };
                parent.nest_wait = Some(if return_home { 40 } else { 0 });
            } else if kind == Creature::Turtle {
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ id);
                let spawn = Block::turtle_egg(1 + (roll % 4) as u8, 0);
                if !self.change(w, cell(at), spawn) {
                    self.families.pairs.insert(id, (other, ticks));
                    continue;
                }
            }
            let mut feeders = [None; 2];
            for (index, parent) in [id, other].into_iter().enumerate() {
                self.environment.love.remove(&parent);
                self.environment
                    .cooldown
                    .insert(parent, self.time + RECOVERY_TICKS);
                if let Some(owner) = self.families.feeders.remove(&parent) {
                    feeders[index] = Some(owner);
                    self.families.births.insert(owner);
                }
            }
            if matches!(kind, Creature::Frog | Creature::Turtle | Creature::Sniffer) {
                if kind == Creature::Sniffer {
                    self.drop_stack(at, Stack::one(Block::SnifferEgg.launch_id()));
                }
                let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ id);
                self.encounter
                    .drop_experience(1 + (roll % 7) as u32, at, self.time);
                continue;
            }
            if let Some((coat, traits)) = foal {
                self.horse_arrival(at, true, coat, traits);
            } else {
                let health = if kind == Creature::Wolf {
                    TAMED_WOLF_HEALTH
                } else {
                    kind.max_hp()
                };
                self.entity(at, Body::Young(kind), health);
                self.entities.last_mut().unwrap().fleece = fleece;
            }
            // Keep one shared pickup per birth, even if two players fed the
            // parents. A saved pair rolls the same amount after a restart.
            let roll = mix(w.seed() ^ self.time.rotate_left(29) ^ self.next_id.rotate_left(11));
            self.encounter
                .drop_experience(1 + (roll % 7) as u32, at, self.time);
            if let Some(owner) = young.owner {
                self.environment.owner.insert(self.next_id, owner);
                if matches!(kind, Creature::Wolf | Creature::Cat) {
                    let [a, b] = [id, other].map(|parent| {
                        15 - self
                            .families
                            .collars
                            .get(&parent)
                            .copied()
                            .filter(|dye| *dye < 16)
                            .unwrap_or(1)
                    });
                    let dye = 15 - mix_wool(a, b, mix(roll));
                    if dye != 1 {
                        self.families.collars.insert(self.next_id, dye);
                    }
                }
            }
            if kind == Creature::Fox
                && let Some(first) = feeders[0].or(feeders[1])
            {
                self.families
                    .trust
                    .insert(self.next_id, [first, feeders[1].unwrap_or(first)]);
            }
        }
    }
}

#[cfg(test)]
mod coats {
    use super::{Creature::*, family_coat};

    #[test]
    fn wolf_pups_use_both_coats_and_all_voices_independently() {
        let voices = Wolf.voices().len();
        for roll in 0..2 * voices {
            let pup = family_coat(Wolf, 1 | 16 | 96, 8 | 16 | 96, roll as u64);
            assert_eq!(pup & 31, if roll % 2 == 0 { 1 } else { 8 });
            assert_eq!(usize::from(pup >> 5), roll / 2);
        }
    }
    #[test]
    fn blue_only_mutates_on_one_in_twelve_hundred_births_but_is_also_inherited() {
        let mut count = [0; 5];
        for roll in 0..2400 {
            count[family_coat(Axolotl, 1, 3, roll) as usize] += 1;
        }
        assert_eq!(count, [0, 1199, 0, 1199, 2]);
        assert_eq!(family_coat(Axolotl, 4, 2, 2), 4);
        assert_eq!(family_coat(Axolotl, 1, 4, 3), 4);
    }

    #[test]
    fn paired_dyes_mix_after_shearing_and_other_wool_stays_in_the_family() {
        for (a, b, result) in [
            (0, 7, 8),
            (0, 11, 3),
            (0, 13, 5),
            (14, 0, 6),
            (15, 0, 7),
            (4, 14, 1),
            (6, 10, 2),
            (13, 11, 9),
            (14, 11, 10),
        ] {
            for roll in [0, 1] {
                assert_eq!(family_coat(Sheep, a | 16, b, roll), result);
                assert_eq!(family_coat(Sheep, b, a, roll), result);
            }
        }
        assert_eq!(family_coat(Sheep, 16 | 6, 14, 0), 6);
        assert_eq!(family_coat(Sheep, 16 | 6, 14, 1), 14);
    }

    #[test]
    fn mutations_respect_mushroom_coats_and_goats_keep_both_horns() {
        for coat in 0..=1 {
            let changes = (0..1024)
                .filter(|&roll| family_coat(Mooshroom, coat, coat, roll) != coat)
                .count();
            assert_eq!(changes, 1);
            assert_eq!(family_coat(Mooshroom, coat, 1 - coat, 0), coat);
        }
        assert_eq!(
            (0..100)
                .filter(|&roll| family_coat(Goat, 1, 3, roll) == 32)
                .count(),
            2
        );
        assert_eq!(family_coat(Goat, 3 | 32, 2, 8), 32);
        assert_eq!(family_coat(Goat, 3 | 32, 2, 9), 0);
    }
}
