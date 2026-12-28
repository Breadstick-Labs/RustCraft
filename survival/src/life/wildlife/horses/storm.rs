//! Natural storm encounters. Each horse and each archer has its own normal
//! entity ID. The horse is the sole authority for the passenger relationship.
use super::Horse;
use crate::Difficulty;
use crate::environment::{Lightning, Precipitation, Weather, mix};
use crate::life::{
    Actor, ArmorMaterial, Body, Cell,
    Creature::{Skeleton, SkeletonHorse},
    Life, Point, cell, combat, dist,
    wildlife::{ACTIVE_RADIUS, Mob, Observer, above, terrain},
};
use rustcraft_voxel::World;
use std::collections::{BTreeMap, BTreeSet};

/// Skeleton feet are below the player's riding position.
pub const JOCKEY_SEAT: f32 = 0.61875;
#[cfg(test)]
mod tests;
pub(super) const EXPIRES: u16 = 18_000;

pub(super) fn linked(
    horse: &Actor,
    id: u64,
    entities: &[impl std::ops::Deref<Target = Actor>],
) -> bool {
    if horse.id == 0
        || horse.id == id
        || id == 0
        || horse.health == 0
        || !matches!(horse.body, Body::Creature(SkeletonHorse))
    {
        return false;
    }
    let mut mount = false;
    let mut found = false;
    for e in entities {
        // Vehicles have a separate ID space.
        if matches!(e.body, Body::Vehicle(..)) {
            continue;
        }
        if e.id == horse.id {
            if mount {
                return false;
            }
            mount = true;
        }
        if e.id != id {
            continue;
        }
        if found
            || !(1..=Skeleton.max_hp()).contains(&e.health)
            || !matches!(e.body, Body::Creature(Skeleton))
            || e.weapon() != crate::life::Weapon::Bow
            || e.at != above(horse.at, JOCKEY_SEAT)
        {
            return false;
        }
        found = true;
    }
    mount && found
}

fn loaded(w: &World, at: Point) -> bool {
    [-0.7, 0.7].into_iter().all(|dx| {
        [-0.7, 0.7].into_iter().all(|dz| {
            w.loaded_block(cell([at[0] + dx, at[1], at[2] + dz]))
                .is_some()
        })
    })
}

fn clear(w: &mut World, at: Point) -> bool {
    let rider = above(at, JOCKEY_SEAT);
    loaded(w, at)
        && terrain::fits(w, Mob::unowned(SkeletonHorse, at, false), at)
        && terrain::fits(w, Mob::unowned(Skeleton, rider, false), rider)
}

pub(in crate::life) fn trap_site(
    w: &mut World,
    [x, y, z]: Cell,
    difficulty: f32,
    tick: u64,
) -> Option<Point> {
    // Keep this roll independent of the storm's occurrence and column draw.
    let roll = mix(w.seed().rotate_left(17) ^ tick ^ 0xe60d_7d57);
    let at = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    if (roll % 1_000_000) as f32 >= difficulty * 10_000.
        || Weather::Thunder.precipitation(w, at) != Some(Precipitation::Rain)
        || !clear(w, at)
    {
        return None;
    }
    Some(at)
}

impl Life {
    // The trap marks the first horse. Once sprung, each new horse
    // and archer are born together. Ordinary passengers never set jockey.
    pub(in crate::life::wildlife) fn storm_residents(&self) -> impl Iterator<Item = u64> {
        self.horses.iter().flat_map(|(&id, horse)| {
            let storm = horse.trap_age.is_some() || horse.jockey.is_some();
            storm.then_some(id).into_iter().chain(horse.jockey)
        })
    }

    pub(in crate::life) fn storm_arrival(&mut self, at: Point) {
        self.families.flash = Some(self.time);
        self.entity(at, Body::Creature(SkeletonHorse), SkeletonHorse.max_hp());
        let mut horse = Horse::stock(SkeletonHorse, self.next_id);
        horse.trap_age = Some(0);
        self.horses.insert(self.next_id, horse);
    }

    // Use the normal hit timer so melee and swept projectile contacts share
    // one countdown, including across a save. No temporary armor is equipped.
    fn protect_arrival(&mut self, id: u64) {
        self.creature_recovery.insert(
            id,
            (self.time.saturating_add(60 - combat::HURT_TICKS), u8::MAX),
        );
    }

    fn spawn_jockey(&mut self, id: u64, at: Point, world_seed: u64) {
        self.entity(
            above(at, JOCKEY_SEAT),
            Body::Creature(Skeleton),
            Skeleton.max_hp(),
        );
        // Roll ordinary skeleton armor and pickup permission first. Only an
        // empty helmet slot receives iron, then both required items get magic.
        let seed = mix(world_seed ^ self.time.rotate_left(17) ^ self.next_id.rotate_left(31));
        self.equip_raider(seed, Skeleton);
        let rider = self.entities.last_mut().unwrap();
        if rider.kit.armor(0) == ArmorMaterial::None {
            rider.kit = rider.kit.with_armor(0, ArmorMaterial::Iron);
        }
        self.recovery
            .enchant_horseman(rider, seed, self.rules.difficulty, self.time);
        self.protect_arrival(self.next_id);
        let horse = self.horses.get_mut(&id).unwrap();
        horse.trap_age = None;
        horse.tamer = Some(0); // tame without granting a player any seat
        horse.jockey = Some(self.next_id);
        self.brains.remove(&id);
    }

    fn trigger_storm(&mut self, w: &mut World, id: u64, at: Point) {
        // A second flash never replaces a real bolt aimed at a different site.
        if self
            .environment
            .lightning
            .is_none_or(|s| s.tick != self.time)
        {
            self.environment.lightning = Some(Lightning {
                at: cell(at),
                tick: self.time,
            });
            self.families.flash = Some(self.time);
        }
        let world_seed = w.seed();
        self.spawn_jockey(id, at, world_seed);
        // Prefer distinct, supported sites. In tight terrain the riders
        // start together rather than materialising behind a wall.
        const RING: [[f32; 2]; 8] = [
            [2., 0.],
            [2., 2.],
            [0., 2.],
            [-2., 2.],
            [-2., 0.],
            [-2., -2.],
            [0., -2.],
            [2., -2.],
        ];
        let first = mix(id ^ self.time) as usize;
        let mut sites = (0..8).filter_map(|i| {
            let [dx, dz] = RING[first.wrapping_add(i * 3) % 8];
            let p = [at[0] + dx, at[1], at[2] + dz];
            if !loaded(w, p) || !terrain::clear_line(w, above(at, 1.), above(p, 1.)) {
                return None;
            }
            let p = terrain::landing(w, Mob::unowned(SkeletonHorse, p, false), p, 1., 1.)?;
            clear(w, p).then_some(p)
        });
        for _ in 0..3 {
            let point = sites.next().unwrap_or(at);
            self.entity(point, Body::Creature(SkeletonHorse), SkeletonHorse.max_hp());
            let horse = self.next_id;
            self.horses
                .insert(horse, Horse::stock(SkeletonHorse, horse));
            self.protect_arrival(horse);
            self.spawn_jockey(horse, point, world_seed);
        }
    }

    pub(in crate::life::wildlife) fn storm_traps(&mut self, w: &mut World, players: &[Observer]) {
        if !self.horses.values().any(|h| h.trap_age.is_some()) {
            return;
        }
        let mut triggered = Vec::new();
        let mut expired = BTreeSet::new();
        for e in &self.entities {
            if e.health == 0 || !matches!(e.body, Body::Creature(SkeletonHorse)) {
                continue;
            }
            let Some(age) = self.horses.get_mut(&e.id).and_then(|h| h.trap_age.as_mut()) else {
                continue;
            };
            if !players
                .iter()
                .any(|p| p.active && dist(e.at, p.feet) <= ACTIVE_RADIUS * ACTIVE_RADIUS)
                || !loaded(w, e.at)
            {
                continue;
            }
            if self.rules.difficulty != Difficulty::Peaceful
                && players
                    .iter()
                    .any(|p| p.active && dist(p.feet, e.at) < 100.)
                && clear(w, e.at)
            {
                triggered.push((e.id, e.at));
            } else if *age == EXPIRES {
                expired.insert(e.id);
            } else {
                *age += 1;
            }
        }
        if !expired.is_empty() {
            self.entities.retain(|e| !expired.contains(&e.id));
            for id in expired {
                self.horses.remove(&id);
                self.brains.remove(&id);
                self.burning.remove(&id);
                self.creature_recovery.remove(&id);
            }
        }
        for (id, at) in triggered {
            self.trigger_storm(w, id, at);
        }
    }

    pub(in crate::life) fn release_jockey(&mut self, dead: u64) {
        for (&mount, horse) in &mut self.horses {
            let Some(rider) = horse.jockey else {
                continue;
            };
            if dead != mount && dead != rider {
                continue;
            }
            horse.jockey = None;
            let survivor = if dead == mount { rider } else { mount };
            // Reconsider movement on foot. Storm protection belongs to each
            // entity and keeps its original deadline when the pair separates.
            self.brains.remove(&survivor);
            break;
        }
    }

    /// Also handles administrative removal and the switch to Peaceful.
    /// Pair only the original IDs, never a replacement at the same location.
    pub(in crate::life) fn sync_jockeys(&mut self) -> BTreeMap<u64, u64> {
        let mut seats = BTreeMap::new();
        let mut detached = Vec::new();
        for (&mount, h) in &self.horses {
            let Some(rider) = h.jockey else {
                continue;
            };
            let Some(at) = self
                .entities
                .iter()
                .find(|e| {
                    e.id == mount && e.health > 0 && matches!(e.body, Body::Creature(SkeletonHorse))
                })
                .map(|e| e.at)
            else {
                detached.push(mount);
                continue;
            };
            let Some(passenger) = self.entities.iter_mut().find(|e| {
                e.id == rider && e.health > 0 && matches!(e.body, Body::Creature(Skeleton))
            }) else {
                detached.push(rider);
                continue;
            };
            passenger.at = above(at, JOCKEY_SEAT);
            seats.insert(rider, mount);
        }
        for dead in detached {
            self.release_jockey(dead);
            if !self.entities.iter().any(|e| e.id == dead) {
                self.horses.remove(&dead);
                self.brains.remove(&dead);
                self.creature_recovery.remove(&dead);
            }
        }
        self.sync_passenger_mobs(&mut seats);
        seats
    }
}
