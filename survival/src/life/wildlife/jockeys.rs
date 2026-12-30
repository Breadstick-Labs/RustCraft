//! Creature passengers keep both ordinary entity IDs, bodies and health.
//! Trap horsemen already have a seat on the horse record.
use super::*;
use Creature::*;
use std::collections::BTreeMap;

mod piglets;
mod spiders;
pub(super) use piglets::{Play, clear_stack, nursery};

const RAVAGER_SEAT_BACK: f32 = 0.0625;
const RAVAGER_SEAT_HEIGHT: f32 = 1.6625;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jockey {
    pub mount: u64,
    pub rider: u64,
}

fn chicken_rider(e: &Actor) -> bool {
    let kind = match e.body {
        Body::Young(kind @ (Zombie | Husk | Drowned | Pigman | Frostbite)) => kind,
        // An infected passenger can be cured and grow up in the same seat.
        Body::Young(Villager) | Body::Creature(Villager) => Villager,
        _ => return false,
    };
    (1..=kind.max_hp()).contains(&e.health)
}

fn chicken(e: &Actor) -> bool {
    (1..=Chicken.max_hp()).contains(&e.health)
        && matches!(e.body, Body::Creature(Chicken) | Body::Young(Chicken))
}

fn passenger(mount: Mob, rider: &Actor) -> bool {
    match mount.kind {
        Chicken => chicken_rider(rider),
        // Exposure may finish independently for each member. Conversion
        // changes species but never rearranges the occupied levels.
        Hoglin | Zoglin | Piglin | Pigman => {
            mount.young
                && matches!(
                    rider.body,
                    Body::Young(kind @ (Piglin | Pigman))
                        if (1..=kind.max_hp()).contains(&rider.health)
                )
        }
        // A mounted Skeleton can finish freezing without losing its seat.
        Spider => matches!(
            rider.body,
            Body::Creature(kind @ (Skeleton | Stray))
                if (1..=kind.max_hp()).contains(&rider.health)
        ),
        Ravager => matches!(
            rider.body,
            Body::Creature(kind @ (Pillager | Evoker | Vindicator))
                if (1..=kind.max_hp()).contains(&rider.health)
        ),
        Strider => match rider.body {
            Body::Creature(Strider) | Body::Young(Strider) => {
                (1..=Strider.max_hp()).contains(&rider.health)
            }
            Body::Creature(Pigman) | Body::Young(Pigman) => {
                (1..=5 * Pigman.max_hp()).contains(&rider.health)
                    && rider.weapon() == Weapon::FungusRod
            }
            _ => false,
        },
        ZombieHorse | ZombieNautilus | CamelHusk => {
            let (kind, hand) = match (mount.kind, rider.body) {
                (ZombieNautilus, Body::Creature(Drowned)) => (Drowned, Weapon::Trident),
                (CamelHusk, Body::Creature(Husk) | Body::Young(Husk)) => (Husk, Weapon::IronSpear),
                (CamelHusk, Body::Creature(Parched)) => (Parched, Weapon::Bow),
                (ZombieHorse, Body::Creature(Zombie) | Body::Young(Zombie)) => {
                    (Zombie, Weapon::IronSpear)
                }
                _ => return false,
            };
            // Regional leaders can have up to five times the usual health.
            rider.weapon() == hand && (1..=5 * kind.max_hp()).contains(&rider.health)
        }
        _ => false,
    }
}

fn vehicle(e: &Actor) -> Option<Mob> {
    match e.body {
        Body::Creature(ZombieNautilus)
            if (1..=ZombieNautilus.max_hp()).contains(&e.health)
                && e.form.coat() <= 1
                && e.valid_form() =>
        {
            e.collision_body()
        }
        Body::Creature(k @ (ZombieHorse | CamelHusk | Ravager | Strider | Spider))
            if (1..=k.max_hp()).contains(&e.health) && e.form == Form::Natural =>
        {
            e.collision_body()
        }
        Body::Young(k @ (Hoglin | Zoglin | Piglin | Pigman))
            if (1..=k.max_hp()).contains(&e.health) =>
        {
            e.collision_body()
        }
        _ if chicken(e) => e.collision_body(),
        _ => None,
    }
}

fn seat_at(mount: Mob, rider: Mob, rear: bool) -> Point {
    if mount.kind == CamelHusk {
        // The world stores no creature yaw. Both seats share the same
        // canonical forward axis across saves, idle ticks and observers.
        let mut point = above(mount.at, if rider.young { 1.8125 } else { 1.3 });
        point[2] += if rear { -0.7 } else { 0.5 };
        return point;
    }
    seat(mount, rider)
}

pub(super) fn seat(mount: Mob, rider: Mob) -> Point {
    if mount.kind == Spider {
        // The attachment is on the back, but the entity origin is at the
        // rider's feet, 0.7 below the sitting position.
        return above(mount.at, spiders::SEAT);
    }
    if mount.kind == Ravager {
        // Use the same canonical axis as the two camel seats.
        let mut at = above(mount.at, RAVAGER_SEAT_HEIGHT);
        at[2] -= RAVAGER_SEAT_BACK;
        return at;
    }
    if mount.kind == ZombieHorse {
        return above(mount.at, if rider.young { 1.13125 } else { 0.61875 });
    }
    if mount.kind == Strider {
        return above(
            mount.at,
            if rider.kind == Strider {
                1.7
            } else if rider.young {
                1.5125
            } else {
                1.
            },
        );
    }
    if mount.kind == ZombieNautilus {
        return above(mount.at, 0.4375);
    }
    // The simulation owns no yaw. Center horizontally in the mount's body.
    let height = if mount.young { 0.1875 } else { 0.5125 };
    let lift = if rider.kind == Villager {
        0.1875
    } else if rider.infected {
        0.0625
    } else {
        0.
    };
    above(mount.at, height + lift)
}

fn unique<T: std::ops::Deref<Target = Actor>>(entities: &[T], id: u64) -> Option<&T> {
    let mut found = entities
        .iter()
        .filter(|e| e.id == id && !matches!(e.body, Body::Vehicle(..)));
    let e = found.next()?;
    (id != 0 && found.next().is_none() && e.at.iter().all(|v| v.is_finite())).then_some(e)
}

impl Jockey {
    pub(in crate::life) fn contains(self, id: u64) -> bool {
        id == self.mount || id == self.rider
    }

    pub(super) fn requires_saddle(self, entities: &[impl std::ops::Deref<Target = Actor>]) -> bool {
        unique(entities, self.mount).is_some_and(|e| matches!(e.body, Body::Creature(Strider)))
            && unique(entities, self.rider)
                .is_some_and(|e| matches!(e.body, Body::Creature(Pigman) | Body::Young(Pigman)))
    }

    pub(super) fn linked(self, entities: &[impl std::ops::Deref<Target = Actor>]) -> bool {
        self.linked_at(entities, 0)
    }

    fn linked_at(self, entities: &[impl std::ops::Deref<Target = Actor>], level: usize) -> bool {
        let Some(mount) = unique(entities, self.mount).and_then(|e| vehicle(e)) else {
            return false;
        };
        let Some(rider) = unique(entities, self.rider).filter(|e| passenger(mount, e)) else {
            return false;
        };
        if nursery(mount) {
            return piglets::position(mount.kind, mount.at, level) == Some(rider.at);
        }
        let rear = level == 1;
        (level == 0
            || rear && mount.kind == CamelHusk && matches!(rider.body, Body::Creature(Parched)))
            && seat_at(mount, rider.collision_body().unwrap(), rear) == rider.at
    }

    // A driver supplies the heading for the rear seat. Frames do not carry
    // the vehicle yaw, so check the radius here and exact direction on disk.
    fn behind_driver(self, entities: &[impl std::ops::Deref<Target = Actor>]) -> bool {
        let Some(m) = unique(entities, self.mount)
            .and_then(|e| vehicle(e))
            .filter(|m| m.kind == CamelHusk)
        else {
            return false;
        };
        let Some(e) = unique(entities, self.rider).filter(|e| passenger(m, e)) else {
            return false;
        };
        let [x, y, z] = e.at;
        // Each component of the seat position rounds by at most half
        // a unit in its last place when added to the mount coordinates.
        let ulp = |v: f32| v.abs().next_up() - v.abs();
        let tolerance = 0.5 * ulp(x).hypot(ulp(z)) + 3. * f32::EPSILON;
        y == m.at[1]
            + if matches!(e.body, Body::Young(_)) {
                1.8125
            } else {
                1.3
            }
            && ((x - m.at[0]).hypot(z - m.at[2]) - 0.7).abs() <= tolerance
    }

    pub(super) fn valid(
        links: &[Self],
        entities: &[impl std::ops::Deref<Target = Actor>],
        taken: &mut BTreeSet<u64>,
        driven: impl Fn(u64) -> bool,
    ) -> bool {
        links.len() <= entities.len()
            && links.chunk_by(|a, b| a.mount == b.mount).all(|group| {
                let front = group[0];
                if !taken.insert(front.mount) || !taken.insert(front.rider) {
                    return false;
                }
                if driven(front.mount) {
                    return group.len() == 1 && front.behind_driver(entities);
                }
                if unique(entities, front.mount).is_some_and(|e| {
                    matches!(e.body, Body::Young(Hoglin | Zoglin | Piglin | Pigman))
                }) {
                    return group.iter().enumerate().all(|(i, j)| {
                        (i == 0 || taken.insert(j.rider)) && j.linked_at(entities, i)
                    });
                }
                front.linked(entities)
                    && match group {
                        [_] => true,
                        [_, rear] => {
                            taken.insert(rear.rider)
                                && rear.linked_at(entities, 1)
                                && unique(entities, front.rider).is_some_and(|e| {
                                    matches!(e.body, Body::Creature(Husk) | Body::Young(Husk))
                                })
                        }
                        _ => false,
                    }
            })
    }

    pub(super) fn visible(
        links: &[Self],
        entities: &[impl std::ops::Deref<Target = Actor>],
        driven: impl Fn(u64) -> bool,
    ) -> Vec<Self> {
        let mut shown = Vec::new();
        for group in links.chunk_by(|a, b| a.mount == b.mount) {
            if driven(group[0].mount) {
                if group[0].behind_driver(entities) {
                    shown.push(group[0]);
                }
            } else if group[0].linked(entities) {
                shown.push(group[0]);
                // Only the contiguous prefix is visible. A cropped middle
                // passenger must never leave a rider suspended in midair.
                for (i, link) in group.iter().enumerate().skip(1) {
                    if !link.linked_at(entities, i) {
                        break;
                    }
                    shown.push(*link);
                }
            }
        }
        shown
    }
}

impl Life {
    // Tamed horses allow a lead with a mob passenger. Occupied shells never do.
    pub(in crate::life) fn leashable_seat(&self, mount: &Actor) -> bool {
        matches!(mount.body, Body::Creature(ZombieHorse))
            && self
                .horses
                .get(&mount.id)
                .is_some_and(|h| h.tamer.is_some())
    }

    // Reserve only the handles that this encounter created. A name tag
    // can clear the despawn clock while both seats remain occupied.
    pub(super) fn reserve_jockey_births(&self, ids: &mut BTreeSet<u64>) {
        if self.jockeys.is_empty() {
            return;
        }
        let bodies: BTreeMap<_, _> = self.entities.iter().map(|e| (e.id, e.body)).collect();
        for &Jockey { mount, rider } in &self.jockeys {
            match bodies.get(&mount) {
                // Trial spiders can hatch with an extra rider. A wild
                // baby can also choose a chicken already in the world.
                Some(Body::Creature(Spider | Chicken) | Body::Young(Chicken)) => {
                    ids.insert(rider);
                }
                // These formations are admitted together by the natural
                // spawn, raid and ruin writers.
                Some(Body::Creature(
                    Strider | ZombieHorse | ZombieNautilus | CamelHusk | Ravager,
                )) => ids.extend([mount, rider]),
                // A nursery forms after birth between existing residents.
                _ => {}
            }
        }
    }

    pub(super) fn valid_jockeys(&self, taken: &mut BTreeSet<u64>) -> bool {
        Jockey::valid(&self.jockeys, &self.entities, taken, |id| {
            self.horses.get(&id).is_some_and(|h| h.rider().is_some())
        }) && self.jockeys.iter().all(|j| {
            (self.jockey_chicken(j.mount)
                || unique(&self.entities, j.mount).is_some_and(|m| {
                    matches!(
                        m.body,
                        Body::Creature(
                            ZombieHorse | ZombieNautilus | CamelHusk | Ravager | Strider | Spider
                        ) | Body::Young(Hoglin | Zoglin | Piglin | Pigman)
                    ) && m.valid_form()
                        && (self.leashable_seat(m)
                            || !self.leads.iter().any(|link| link.holds(j.mount)))
                }))
                && self.horses.get(&j.mount).is_none_or(|h| {
                    h.rider().is_none()
                        || h.riders()[1].is_none()
                            && unique(&self.entities, j.rider).is_some_and(|e| {
                                let m = unique(&self.entities, j.mount).unwrap();
                                e.at == h.camel_rear(m.at, e.collision_body().unwrap())
                            })
                })
                && self.horses.get(&j.rider).is_none_or(|h| {
                    h.rider().is_none()
                        || unique(&self.entities, j.rider)
                            .is_some_and(|e| matches!(e.body, Body::Creature(Strider)))
                })
                && (!j.requires_saddle(&self.entities)
                    || self.horse_tack(j.mount).is_some_and(|t| t.saddle.is_some()))
                && self
                    .entities
                    .iter()
                    .find(|e| e.id == j.rider)
                    .is_some_and(|e| match e.body {
                        Body::Creature(k @ (Zombie | Drowned | Husk | Parched | Pigman))
                        | Body::Young(k @ (Zombie | Husk | Pigman)) => {
                            e.health <= self.horde.cap(e, k.max_hp())
                        }
                        _ => e.villager().is_none() || self.recovery.cured(e.id),
                    })
                && [j.mount, j.rider].into_iter().all(|id| {
                    id <= self.next_id
                        && !self.vehicle_passenger(id)
                        && !self.pigman_riders.contains_key(&id)
                })
        }) && self
            .recovery
            .jockey_chickens
            .iter()
            .all(|&id| id <= self.next_id && unique(&self.entities, id).is_some_and(|e| chicken(e)))
    }

    pub(in crate::life) fn jockey_chicken(&self, id: u64) -> bool {
        self.recovery.jockey_chickens.contains(&id)
    }

    // Only these three illagers can occupy a Ravager. Test eye immersion
    // at the synchronized seat before choosing either actor's next move.
    pub(super) fn ravager_riders(
        &mut self,
        w: &mut World,
        seats: &mut BTreeMap<u64, u64>,
        players: &[Observer],
    ) -> BTreeMap<u64, Mob> {
        let mut riders = BTreeMap::new();
        if seats.is_empty() || self.jockeys.is_empty() {
            return riders;
        }
        for e in &mut self.entities {
            if !matches!(e.body, Body::Creature(Pillager | Evoker | Vindicator)) {
                continue;
            }
            let Some(&mount) = seats.get(&e.id) else {
                continue;
            };
            let Some(mut rider) = e.collision_body() else {
                continue;
            };
            // Use the same activation paths as prepare_mobs. Saved water
            // edits are readable even when the seat's column isn't loaded.
            rider.raid = self.raids.duty(w, e);
            let [x, _, z] = cell(e.at);
            if rider.in_simulation_range(w, players)
                && w.loaded(rustcraft_voxel::ChunkPos::at(x, z)).is_some()
                && rider.eyes_underwater(w)
            {
                seats.remove(&e.id);
                self.jockeys.retain(|j| j.rider != e.id);
                // A dismounted illager surfaces over the beast's back. A
                // low ceiling must not teleport it through a solid block.
                let height = Ravager.species().dimensions(false)[1];
                let mut top = above(e.at, height - RAVAGER_SEAT_HEIGHT);
                top[2] += RAVAGER_SEAT_BACK;
                if terrain::fits_read(w, rider, top, terrain::TerrainRead::Loaded) {
                    e.at = top;
                }
            } else {
                riders.insert(mount, rider);
            }
        }
        riders
    }

    /// Keep this query available after removing a victim and until its
    /// rewards are resolved, even if the mount fell in the same step.
    pub(in crate::life) fn jockey_vehicle(&self, rider: &Actor) -> Option<Creature> {
        if let Some(j) = self.jockeys.iter().find(|j| j.rider == rider.id) {
            return Some(if self.jockey_chicken(j.mount) {
                Chicken
            } else if matches!(rider.body, Body::Young(Piglin | Pigman))
                && let Some(Body::Young(kind @ (Hoglin | Zoglin | Piglin | Pigman))) =
                    unique(&self.entities, j.mount).map(|e| &e.body)
            {
                *kind
            } else if matches!(rider.body, Body::Young(Piglin)) {
                Hoglin
            } else if matches!(rider.body, Body::Creature(Pillager | Evoker | Vindicator)) {
                Ravager
            } else if matches!(rider.body, Body::Creature(Skeleton | Stray)) {
                Spider
            } else if matches!(rider.body, Body::Creature(Zombie) | Body::Young(Zombie)) {
                ZombieHorse
            } else if matches!(
                rider.body,
                Body::Creature(Husk | Parched) | Body::Young(Husk)
            ) {
                CamelHusk
            } else if matches!(
                rider.body,
                Body::Creature(Pigman | Strider) | Body::Young(Pigman | Strider)
            ) {
                Strider
            } else {
                ZombieNautilus
            });
        }
        self.horses
            .values()
            .any(|h| h.jockey == Some(rider.id))
            .then_some(SkeletonHorse)
    }

    /// Ordered animal seats, also available in the remote horse view.
    pub fn jockeys(&self) -> &[Jockey] {
        &self.jockeys
    }

    /// Creature occupying this mount's seat, if any.
    pub fn jockey_on(&self, mount: u64) -> Option<u64> {
        self.jockeys
            .iter()
            .find(|j| j.mount == mount)
            .map(|j| j.rider)
    }

    pub(in crate::life) fn in_jockey_pair(&self, id: u64) -> bool {
        self.jockeys.iter().any(|j| j.contains(id))
    }

    // Promote the archer immediately, even if a checkpoint or frame is
    // taken before the next wildlife tick. Simultaneous victims still need
    // their other links for loot, so leave unrelated pairs alone.
    pub(in crate::life) fn release_passenger_mob(&mut self, id: u64) {
        if !self.in_jockey_pair(id) {
            return;
        }
        if !self.entities.iter().any(|e| e.id == id) {
            self.split_nurseries();
        }
        if self.leave_hoglin(id, None) {
            return;
        }
        let promotion = self
            .jockeys
            .windows(2)
            .find(|p| p[0].rider == id && p[0].mount == p[1].mount)
            .map(|p| p[1]);
        self.jockeys.retain(|link| !link.contains(id));
        if let Some(j) = promotion
            && let Some(mount) = unique(&self.entities, j.mount).and_then(|e| vehicle(e))
            && let Some(e) = self.entities.iter_mut().find(|e| e.id == j.rider)
            && let Some(rider) = e.collision_body()
        {
            e.at = seat_at(mount, rider, false);
        }
    }

    pub(super) fn sync_passenger_mobs(&mut self, seats: &mut BTreeMap<u64, u64>) {
        self.split_nurseries();
        self.recovery.jockey_chickens.retain(|id| {
            self.entities.iter().any(|e| {
                e.id == *id && matches!(e.body, Body::Young(Chicken) | Body::Creature(Chicken))
            })
        });
        let mut occupied = None;
        let mut level = 0;
        self.jockeys.retain(|j| {
            let Some(mount) = self.entities.iter().find(|e| e.id == j.mount) else {
                return false;
            };
            let dead = mount.health == 0;
            let body = vehicle(mount);
            let Some(rider) = self.entities.iter_mut().find(|e| e.id == j.rider) else {
                return false;
            };
            // Damage may be resolved before this tick's casualty sweep.
            // Keep the link through loot, but never give a dead actor a turn.
            if dead || rider.health == 0 {
                if body.is_some_and(nursery) {
                    // Surviving seats above this one keep their height
                    // until the casualty sweep can separate the group.
                    level = if occupied.replace(j.mount) == Some(j.mount) {
                        level + 1
                    } else {
                        0
                    };
                }
                return true;
            }
            let Some(body) = body.filter(|m| passenger(*m, rider)) else {
                return false;
            };
            let rear = occupied.replace(j.mount) == Some(j.mount);
            level = if rear { level + 1 } else { 0 };
            if nursery(body) {
                let Some(at) = piglets::position(body.kind, body.at, level) else {
                    return false;
                };
                rider.at = at;
                seats.insert(j.rider, j.mount);
                return true;
            }
            let r = rider.collision_body().unwrap();
            rider.at = if body.kind == CamelHusk
                && let Some(h) = self.horses.get(&j.mount).filter(|h| h.rider().is_some())
            {
                h.camel_rear(body.at, r)
            } else {
                seat_at(body, r, rear)
            };
            seats.insert(j.rider, j.mount);
            true
        });
    }
}

impl Life {
    fn seat_clear(
        &self,
        w: &mut World,
        mount: Mob,
        rider: Mob,
        prior: Option<u64>,
        id: Option<u64>,
    ) -> bool {
        [mount, rider].into_iter().all(|m| {
            m.loaded_footprint(w, m.at)
                && terrain::fits(w, m, m.at)
                && self.clear_of_travelers(w, m, &self.growth_players)
                && !self.entities.iter().any(|other| {
                    other.health > 0
                        && Some(other.id) != id
                        && Some(other.id) != prior
                        && other.collision_body().is_some_and(|body| m.overlaps(body))
                })
        })
    }

    // Only a newly admitted adult can draw a passenger. A rejected Pigman
    // never leaves a spare saddle, and a calf never rerolls its own rider.
    pub(super) fn try_strider_jockey(&mut self, w: &mut World, draw: u64) {
        let Some(e) = self.entities.last() else {
            return;
        };
        let Some(mount) = vehicle(e).filter(|m| m.kind == Strider) else {
            return;
        };
        let id = e.id;
        let seed = mix(draw ^ 0xbaf1_2b3d);
        let mut rider = if mix(draw ^ 0xf09c_47ac).is_multiple_of(30) && self.may_spawn(Pigman) {
            Mob::unowned(Pigman, mount.at, loadout::young_undead(seed))
        } else if mix(draw ^ 0x504d_c815).is_multiple_of(10) && self.may_spawn(Strider) {
            Mob::unowned(Strider, mount.at, true)
        } else {
            return;
        };
        rider.at = seat(mount, rider);
        if !self.seat_clear(w, mount, rider, Some(id), None) {
            return;
        }
        if rider.kind == Pigman {
            let mut gear = horses::Horse::stock(Strider, id);
            if !gear.equip(Stack::one(329), false) {
                return;
            }
            self.horses.insert(id, gear);
            self.admit_natural(w, rider.at, Pigman, seed);
            let e = self.entities.last_mut().unwrap();
            self.recovery.replace_spawn_hand(e, Weapon::FungusRod);
        } else {
            self.entity(rider.at, Body::Young(Strider), Strider.max_hp());
        }
        self.jockeys.push(Jockey {
            mount: id,
            rider: self.next_id,
        });
    }

    /// Preflight both occupants before using either ID. Natural horsemen
    /// always arrive as a pair, even when the rider is a juvenile.
    pub(super) fn admit_horseman(&mut self, w: &mut World, pos: Point, draw: u64) -> bool {
        if self.rules.difficulty == Difficulty::Peaceful
            && self.rules.spawn_monsters
            && self.entities.len() < 256
        {
            self.admit_natural(w, pos, ZombieHorse, draw);
            return true;
        }
        if self.entities.len() > 254 || !self.may_spawn(ZombieHorse) {
            return false;
        }
        let mount = Mob::unowned(ZombieHorse, pos, false);
        let seed = mix(draw ^ 0x5add_1e04);
        let mut rider = Mob::unowned(Zombie, pos, loadout::young_undead(seed));
        rider.at = seat(mount, rider);
        if !self.seat_clear(w, mount, rider, None, None) {
            return false;
        }
        self.admit_natural(w, pos, ZombieHorse, draw);
        let mount = self.next_id;
        self.admit_natural(w, rider.at, Zombie, seed);
        let e = self.entities.last_mut().unwrap();
        self.recovery.replace_spawn_hand(e, Weapon::IronSpear);
        self.jockeys.push(Jockey { mount, rider: e.id });
        true
    }

    pub(super) fn nautilus_site(w: &World, pos: Point, draw: u64) -> bool {
        use rustcraft_voxel::climate::Habitat;
        let [x, y, z] = cell(pos);
        mix(draw ^ 0xc0a1_5ea7).is_multiple_of(2)
            && !matches!(w.habitat(x, y, z), Habitat::River | Habitat::FrozenRiver)
    }

    pub(super) fn add_nautilus(&mut self, w: &World, pos: Point, draw: u64, rider: Option<u64>) {
        self.admit_natural(w, pos, ZombieNautilus, mix(draw ^ 0x5ea0_c0a1));
        if let Some(rider) = rider {
            self.jockeys.push(Jockey {
                mount: self.next_id,
                rider,
            });
        }
    }

    // Called only for accepted natural Drowned. Reinforcements, conversions,
    // eggs and spawners can roll a trident without claiming a mount.
    pub(super) fn try_nautilus_jockey(&mut self, w: &mut World, draw: u64) {
        let Some(e) = self.entities.last() else {
            return;
        };
        let mount = Mob::unowned(ZombieNautilus, e.at, false);
        if !passenger(mount, e)
            || !Self::nautilus_site(w, e.at, draw)
            || self.in_jockey_pair(e.id)
            || self.vehicle_passenger(e.id)
            || !self.may_spawn(ZombieNautilus)
        {
            return;
        }
        let rider = e.id;
        let mut body = e.collision_body().unwrap();
        body.at = seat(mount, body);
        if !self.seat_clear(w, mount, body, None, Some(rider)) {
            return;
        }
        self.entities.last_mut().unwrap().at = body.at;
        self.add_nautilus(w, mount.at, draw, Some(rider));
    }

    // Each natural Husk rolls once. Preflight the entire group first so a
    // failed admission leaves the original pedestrian and equipment intact.
    pub(super) fn try_camel_jockey(&mut self, w: &mut World, draw: u64) {
        if mix(draw ^ 0x562) % 10_000 >= 1000
            || self.entities.len() > 254
            || !self.may_spawn(CamelHusk)
            || !self.may_spawn(Parched)
        {
            return;
        }
        let Some(e) = self
            .entities
            .last()
            .filter(|e| matches!(e.body, Body::Creature(Husk) | Body::Young(Husk)))
        else {
            return;
        };
        let rider = e.id;
        let camel = Mob::unowned(CamelHusk, e.at, false);
        let mut front = e.collision_body().unwrap();
        let mut rear = Mob::unowned(Parched, e.at, false);
        front.at = seat_at(camel, front, false);
        rear.at = seat_at(camel, rear, true);
        if [camel, front, rear].into_iter().any(|m| {
            !m.loaded_footprint(w, m.at)
                || !terrain::fits_read(w, m, m.at, terrain::TerrainRead::Loaded)
                || !self.clear_of_travelers(w, m, &self.growth_players)
                || self.entities.iter().any(|other| {
                    other.id != rider
                        && other.health > 0
                        && other.collision_body().is_some_and(|b| m.overlaps(b))
                })
        }) {
            return;
        }
        let front_rider = self.entities.last_mut().unwrap();
        self.recovery
            .replace_spawn_hand(front_rider, Weapon::IronSpear);
        front_rider.at = front.at;
        self.admit_natural(w, camel.at, CamelHusk, mix(draw ^ 0xca4e_1001));
        let mount = self.next_id;
        self.admit_natural(w, rear.at, Parched, mix(draw ^ 0xca4e_1002));
        self.jockeys.extend([
            Jockey { mount, rider },
            Jockey {
                mount,
                rider: self.next_id,
            },
        ]);
    }

    pub(super) fn try_chicken_jockey(&mut self, w: &mut World, draw: u64) {
        let Some(e) = self.entities.last().filter(|e| chicken_rider(e)) else {
            return;
        };
        let rider = e.id;
        if e.villager().is_some() || self.vehicle_passenger(rider) || self.in_jockey_pair(rider) {
            return;
        }
        let mut passenger = e.collision_body().unwrap();
        // Try a nearby mount 5% of the time. Only the other 95% get the
        // independent 5% chance of a new mount, even on a failed search.
        let (prior, mount) = match mix(draw ^ 0x5ea7) % 400 {
            0..20 => {
                let Some(found) = self.entities.iter().find(|hen| {
                    if !chicken(hen)
                        || self.vehicle_passenger(hen.id)
                        || self.in_jockey_pair(hen.id)
                    {
                        return false;
                    }
                    let other = hen.collision_body().unwrap();
                    let range = 5. + passenger.radius() + other.radius();
                    (0..=2)
                        .step_by(2)
                        .all(|i| (other.at[i] - passenger.at[i]).abs() < range)
                        && other.at[1] + other.height() > passenger.at[1] - 3.
                        && other.at[1] < passenger.at[1] + passenger.height() + 3.
                }) else {
                    return;
                };
                (Some(found.id), found.collision_body().unwrap())
            }
            20..39 if self.may_spawn(Chicken) => (None, Mob::unowned(Chicken, e.at, false)),
            _ => return,
        };
        passenger.at = seat(mount, passenger);
        if !self.seat_clear(w, mount, passenger, prior, Some(rider)) {
            return;
        }
        self.entities.last_mut().unwrap().at = passenger.at;
        let mount = prior.unwrap_or_else(|| {
            self.admit_natural(w, mount.at, Chicken, mix(draw ^ 0x0e66));
            self.next_id
        });
        self.jockeys.push(Jockey { mount, rider });
        self.recovery.jockey_chickens.insert(mount);
        if !self.names.contains_key(&mount) {
            self.wild_since.insert(mount, self.time);
        }
    }
}

/// A low passenger can reach the rim of a clutch just before the narrower
/// chick does. Step up together without extending the horizontal stride.
pub(super) fn chick_step(w: &mut World, chick: Mob, rider: Mob, mut next: Point) -> Point {
    use terrain::TerrainRead::Loaded;
    let top = chick.at[1].floor() + 7. / 16.;
    if chick.at[1] > top
        || next[1] > top
        || !terrain::surface_contact_read(w, next, rider.radius(), top, top, Loaded)
            .is_some_and(|(_, b)| b.turtle_eggs().is_some())
    {
        return next;
    }
    let mut raised = chick;
    raised.at[1] = top;
    next[1] = top;
    let seated = Mob {
        at: seat(raised, rider),
        ..rider
    };
    let end = seat(Mob { at: next, ..chick }, rider);
    if raised.slide_with(w, next, true, Loaded) && seated.slide_with(w, end, true, Loaded) {
        next
    } else {
        chick.at
    }
}

pub(super) fn room_for_rider(w: &mut World, mount: Mob, rider: Mob, rear: bool) -> bool {
    let at = seat_at(mount, rider, rear);
    if mount.kind == Ravager {
        return terrain::fits_read(w, rider, at, terrain::TerrainRead::Loaded);
    }
    // The spider fits under a low roof even when the rider does not.
    rider.loaded_footprint(w, at) && (mount.kind == Spider || terrain::fits(w, rider, at))
}

impl Mob {
    pub(super) fn mounted_reach(self, feet: Point, height: f32, radius: f32) -> bool {
        // The rider must overlap its target vertically. Horizontally the
        // Ravager covers the entire seat, so measure from the beast's edges.
        const STRIKE_GAP: f32 = 0.828_285_7;
        let reach = Ravager.species().dimensions(false)[0] * 0.5 + radius + STRIKE_GAP;
        let [x, y, z] = self.at;
        y < feet[1] + height
            && feet[1] < y + self.height()
            && (x - feet[0])
                .abs()
                .max((z + RAVAGER_SEAT_BACK - feet[2]).abs())
                < reach
    }
}

impl Brain {
    pub(in crate::life) fn mounted_contact(&self, e: &Entity, feet: Point, now: u64) -> bool {
        self.pursuit
            .as_ref()
            .is_some_and(|h| h.permits_contact(now))
            && e.collision_body()
                .is_some_and(|rider| rider.mounted_reach(feet, 1.8, 0.3))
    }

    pub(super) fn follow_rider(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        plan: Plan,
        speed: f32,
        searches: &mut u8,
    ) {
        if self.plan.goal != plan.goal || dist(self.plan.destination, plan.destination) > 9. {
            self.navigation.clear_route();
        }
        self.plan = plan;
        self.navigation.advance(w, e, s, plan, speed, searches);
    }
}

#[cfg(test)]
mod tests;
