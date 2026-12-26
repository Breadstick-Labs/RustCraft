//! Count living, loaded populations separately from pickups, projectiles,
//! vehicles and structure residents. Check the quota before starting a pack.
use super::*;
use std::collections::BTreeMap;

// A lead or seat suspends distance retirement only for the duration of
// the attachment. Keep the original wild status for the first free tick.
fn attached(
    e: &Entity,
    seats: &BTreeMap<u64, u64>,
    horses: &BTreeMap<u64, crate::life::horses::Horse>,
    leads: &[crate::life::leads::Link],
    jockeys: &[Jockey],
) -> bool {
    e.enderman_block().is_some()
        || seats.contains_key(&e.id)
        || jockeys.iter().any(|j| j.rider == e.id)
        || leads.iter().any(|l| l.holds(e.id))
        || (matches!(e.body, Body::Creature(Creature::Skeleton))
            && horses.values().any(|h| h.jockey == Some(e.id)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::life::wildlife) enum Category {
    Monster,
    Animal,
    Squid,
    Fish,
    Underground,
    Ambient,
    Axolotl,
}

impl Category {
    pub(super) fn of(kind: Creature) -> Option<Self> {
        use crate::life::species::Population;
        // Structure residents and their duplicates have permanent residence.
        if matches!(kind, Creature::Shulker | Creature::Allay) {
            return None;
        }
        match kind.species().population {
            Population::Animal => Some(Self::Animal),
            Population::Monster => Some(Self::Monster),
            Population::Water => Some(Self::Squid),
            Population::CaveWater => Some(Self::Underground),
            Population::Fish => Some(Self::Fish),
            Population::Axolotl => Some(Self::Axolotl),
            Population::Ambient => Some(Self::Ambient),
            Population::Other => None,
        }
    }

    pub(super) fn can_despawn(self) -> bool {
        matches!(
            self,
            Self::Monster | Self::Ambient | Self::Squid | Self::Axolotl
        )
    }

    pub(super) fn cap(self) -> usize {
        match self {
            Self::Monster => 70,
            Self::Animal => 10,
            Self::Squid | Self::Underground | Self::Axolotl => 5,
            Self::Ambient => 15,
            Self::Fish => 20,
        }
    }
}

fn chunk(p: Point) -> ChunkPos {
    let [x, _, z] = cell(p);
    ChunkPos::at(x, z)
}

const DESPAWN_RADIUS: f32 = 128.;

fn nearby(q: ChunkPos, p: Point) -> bool {
    let x = q.x as f32 * 16. + 8. - p[0];
    let z = q.z as f32 * 16. + 8. - p[2];
    x * x + z * z < DESPAWN_RADIUS * DESPAWN_RADIUS
}

// Sample the same chunks that count toward this player's monster cap.
// Fixed row order keeps the draw independent of streaming order. Restrict
// the pool to ready terrain so a short view doesn't waste its attempts.
pub(super) fn monster_chunks(w: &World, player: Point) -> Vec<ChunkPos> {
    let origin = chunk(player);
    let mut chunks = Vec::new();
    for z in origin.z - 8..=origin.z + 8 {
        for x in origin.x - 8..=origin.x + 8 {
            let q = ChunkPos { x, z };
            if nearby(q, player) && ready(w, x * 16, z * 16) {
                chunks.push(q);
            }
        }
    }
    chunks
}

pub(in crate::life::wildlife) struct Area<'a> {
    pub(super) players: &'a [Point],
    home: Option<Point>,
    chunks: usize,
}

impl<'a> Area<'a> {
    pub(in crate::life::wildlife) fn new(w: &World, players: &'a [Point]) -> Self {
        let home = w
            .generator()
            .is_overworld()
            .then(|| w.generator().spawn(w.seed()).map(|v| v as f32 + 0.5));
        let chunks = if players.len() <= 1 {
            players.len() * 289
        } else {
            // The union of 17×17 squares, coalescing runs along each row
            // so even a widely dispersed party needs only 17 spans per player.
            let mut runs = Vec::with_capacity(players.len() * 17);
            for &p in players {
                let q = chunk(p);
                runs.extend((q.z - 8..=q.z + 8).map(|z| (z, q.x - 8)));
            }
            runs.sort_unstable();
            let mut last: Option<(i32, i32)> = None;
            let mut count = 0;
            for (z, x) in runs {
                let width = match last {
                    Some((row, start)) if row == z => (x - start).min(17),
                    _ => 17,
                };
                count += width as usize;
                last = Some((z, x));
            }
            count
        };
        Self {
            players,
            home,
            chunks,
        }
    }

    pub(super) fn allows(&self, pos: Point, category: Category) -> bool {
        // The world exclusion is measured from the block center. Player
        // distances are from the actual feet, including vertical separation.
        if self.home.is_some_and(|p| dist(pos, p) < 24. * 24.) {
            return false;
        }
        let nearest = self
            .players
            .iter()
            .map(|&p| dist(pos, p))
            .fold(f32::INFINITY, f32::min);
        if nearest <= 24. * 24. {
            return false;
        }
        if category != Category::Monster {
            return nearest <= ACTIVE_RADIUS * ACTIVE_RADIUS;
        }
        // A pack can walk across a chunk edge. Keep every member inside
        // both the despawn sphere and a chunk covered by a player cap.
        let q = chunk(pos);
        nearest <= DESPAWN_RADIUS * DESPAWN_RADIUS && self.players.iter().any(|&p| nearby(q, p))
    }

    pub(super) fn allows_site(&self, site: Cell, category: Category) -> bool {
        let mut pos = center(site);
        if category == Category::Monster {
            // The center helper is above the feet, which would reject a
            // level site exactly on the 128-block boundary.
            pos[1] = site[1] as f32;
        }
        self.allows(pos, category)
    }

    pub(in crate::life::wildlife) fn limit(&self, category: Category) -> usize {
        category.cap() * self.chunks / 289
    }

    pub(in crate::life::wildlife) fn room(
        &self,
        life: &Life,
        w: &World,
        site: Cell,
        category: Category,
    ) -> bool {
        let cap = category.cap();
        let limit = self.limit(category);
        if life.entities.len() < cap && limit >= cap {
            return true;
        }
        let mut total = 0;
        let mut local = vec![0; self.players.len()];
        for e in &life.entities {
            let kind = match e.body {
                Body::Creature(k) | Body::Young(k) => k,
                Body::ChargedCreeper => Creature::Creeper,
                _ => continue,
            };
            if e.health == 0
                || life.names.contains_key(&e.id)
                || life.recovery.has_acquired(e.id)
                || Category::of(kind) != Some(category)
                || life.sentries.residents.contains(&e.id)
                || life.environment.owner.contains_key(&e.id)
                || matches!(
                    kind,
                    Creature::Cat | Creature::ZombieNautilus | Creature::ZombieHorse
                ) && !life.wild_since.contains_key(&e.id)
                || kind == Creature::Ocelot && life.families.trust.contains_key(&e.id)
                || life.flowers.locked(e.id)
                || attached(
                    e,
                    &life.passengers,
                    &life.horses,
                    &life.leads,
                    &life.jockeys,
                )
                || category == Category::Underground
                    && !life.glow_squids.get(&e.id).is_some_and(|s| s.wild)
                || category == Category::Fish && !life.swimmers.get(&e.id).is_some_and(|f| f.wild())
            {
                continue;
            }
            let q = chunk(e.at);
            // A monster can be within despawn range even when its chunk
            // center is outside every player's local cap. It still occupies
            // a global slot while loaded.
            if w.loaded(q).is_none()
                || category != Category::Monster && !self.players.iter().any(|&p| nearby(q, p))
            {
                continue;
            }
            total += 1;
            if total >= limit {
                return false;
            }
            for (count, &p) in local.iter_mut().zip(self.players) {
                if nearby(q, p) {
                    *count += 1;
                }
            }
        }
        let q = ChunkPos::at(site[0], site[2]);
        self.players
            .iter()
            .zip(local)
            .any(|(&p, n)| n < cap && nearby(q, p))
    }
}

// Lighting, body clearance and support can all read across chunk edges.
// Never pull another column into the simulation for a natural attempt.
pub(in crate::life::wildlife) fn ready(w: &World, x: i32, z: i32) -> bool {
    let q = ChunkPos::at(x, z);
    w.loaded(q).is_some()
        && (-1..=1).all(|dx| {
            (-1..=1).all(|dz| {
                w.loaded(ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                })
                .is_some()
            })
        })
}

// An animal that returns to a nearby player gets the whole grace period
// again. Keep this distinct from its biological age and bucket origin.
pub(in crate::life::wildlife) fn distant(
    e: &Entity,
    players: &[Observer],
    tick: u64,
    since: &mut u64,
    limit: f32,
) -> bool {
    let d = players
        .iter()
        .filter(|p| p.active)
        .map(|p| dist(e.at, p.feet))
        .fold(f32::INFINITY, f32::min);
    if !d.is_finite() {
        return false;
    }
    if d < 32. * 32. {
        *since = tick;
    }
    d > limit * limit
        || (d > 32. * 32.
            && tick.saturating_sub(*since) > 600
            && mix(e.id ^ tick.rotate_left(23)).is_multiple_of(800))
}

impl Life {
    pub(in crate::life::wildlife) fn retire_wildlife(&mut self, w: &World, players: &[Observer]) {
        if (self.wild_since.is_empty() && self.swimmers.is_empty())
            || !players.iter().any(|p| p.active)
        {
            return;
        }
        let mut retired = Vec::new();
        self.entities.retain(|e| {
            if e.glow_squid() || e.health == 0 || self.names.contains_key(&e.id) {
                return true;
            }
            let fish = self.swimmers.get(&e.id).is_some_and(|fish| fish.wild());
            if !fish && !self.wild_since.contains_key(&e.id) {
                return true;
            }
            let feline = matches!(
                e.body,
                Body::Creature(Creature::Cat | Creature::Ocelot)
                    | Body::Young(Creature::Cat | Creature::Ocelot)
            );
            let eligible = match e.body {
                Body::Creature(k) | Body::Young(k) => {
                    fish || feline
                        || self.recovery.jockey_chickens.contains(&e.id)
                        || Category::of(k).is_some_and(Category::can_despawn)
                }
                Body::ChargedCreeper => true,
                _ => false,
            };
            if !eligible
                || feline && self.families.trust.contains_key(&e.id)
                || self.flowers.locked(e.id)
                || self.environment.owner.contains_key(&e.id)
                || e.zombie_villager().is_some()
                || self.recovery.has_acquired(e.id)
            {
                self.wild_since.remove(&e.id);
                return true;
            }
            if self.raids.contains(e.id)
                || attached(
                    e,
                    &self.passengers,
                    &self.horses,
                    &self.leads,
                    &self.jockeys,
                )
            {
                self.wild_since.insert(e.id, self.time);
                return true;
            }
            if w.loaded(chunk(e.at)).is_none() {
                return true;
            }
            let since = self.wild_since.entry(e.id).or_insert(self.time);
            // A travelling patrol is exempt from the random distance roll,
            // but still leaves immediately beyond the hard radius.
            if matches!(e.body, Body::Creature(Creature::Pillager))
                && self.brains.get(&e.id).is_some_and(|b| b.patrol.is_some())
            {
                *since = self.time;
            }
            let range = if fish { 64. } else { DESPAWN_RADIUS };
            if feline && e.age <= 2400 || !distant(e, players, self.time, since, range) {
                return true;
            }
            self.wild_since.remove(&e.id);
            retired.push(e.id);
            self.brains.remove(&e.id);
            false
        });
        self.discard_mob_cargo(retired);
    }
}
