//! Independent underground-water quota. Only probe on a population turn,
//! and never generate neighboring chunks to answer a lighting question.
use super::*;
use rustcraft_voxel::ChunkPos;

#[cfg(test)]
mod tests;

const RADIUS: f32 = 128.;
const CAP: usize = 5;

fn in_radius(at: Point, p: Point, radius: f32) -> bool {
    dist(at, p) <= radius * radius
}

fn nearby(pos: ChunkPos, feet: Point) -> bool {
    let dx = pos.x as f32 * 16. + 8. - feet[0];
    let dz = pos.z as f32 * 16. + 8. - feet[2];
    dx * dx + dz * dz <= RADIUS * RADIUS
}

fn habitat(w: &mut World, p: Cell) -> bool {
    w.generator().is_overworld() && dark_water(w, p)
}

/// The local water, depth and light checks also apply inside an active
/// cage. Biome, player exclusion and population checks are natural only.
pub(in crate::life::wildlife) fn dark_water(w: &mut World, p: Cell) -> bool {
    let [x, y, z] = p;
    if !(w.min_y()..=30).contains(&y)
        || !w
            .loaded_block(p)
            .is_some_and(|b| matches!(b.launch_id(), 8 | 9))
    {
        return false;
    }
    // Check every column in the lighting solver footprint before calling it.
    let pos = ChunkPos::at(x, z);
    (-1..=1).all(|dx| {
        (-1..=1).all(|dz| {
            w.loaded(ChunkPos {
                x: pos.x + dx,
                z: pos.z + dz,
            })
            .is_some()
        })
    }) && w.light_at(p, 15) == 0
}

fn cap(players: &[Point]) -> usize {
    if players.len() <= 1 {
        return players.len() * CAP;
    }
    let mut area = BTreeSet::new();
    for &p in players {
        let [x, _, z] = cell(p);
        let q = ChunkPos::at(x, z);
        for dx in -8..=8 {
            for dz in -8..=8 {
                area.insert((q.x + dx, q.z + dz));
            }
        }
    }
    CAP * area.len() / 289
}

impl Life {
    pub(in crate::life::wildlife) fn retire_glow_squids(&mut self, players: &[Observer]) {
        // One check per wild individual per second, sharing the existing
        // simulation clocks. No world reads and no loot on distance removal.
        self.entities.retain(|e| {
            if !e.glow_squid()
                || self.passengers.contains_key(&e.id)
                || self.flowers.locked(e.id)
                || !self.glow_squids.get(&e.id).is_some_and(|v| v.wild)
            {
                return true;
            }
            let near = |distance| players.iter().any(|p| in_radius(e.at, p.feet, distance));
            if near(RADIUS)
                && (e.age <= 600
                    || near(32.)
                    || !mix(e.id ^ self.time.rotate_left(31)).is_multiple_of(40))
            {
                return true;
            }
            self.glow_squids.remove(&e.id);
            self.brains.remove(&e.id);
            false
        });
    }

    fn can_start(&self, w: &World, players: &[Point], pos: ChunkPos) -> bool {
        if self.glow_squids.len() < CAP {
            return true;
        }
        let wild = self
            .entities
            .iter()
            .filter_map(|e| {
                if !e.glow_squid() || e.health == 0 || !self.glow_squids.get(&e.id)?.wild {
                    return None;
                }
                let [x, _, z] = cell(e.at);
                let chunk = ChunkPos::at(x, z);
                w.loaded(chunk).map(|_| chunk)
            })
            .collect::<Vec<_>>();
        wild.len() < CAP
            || (wild.len() < cap(players)
                && players.iter().any(|&p| {
                    nearby(pos, p) && wild.iter().filter(|&&q| nearby(q, p)).take(CAP).count() < CAP
                }))
    }

    fn gather_school(
        &mut self,
        w: &mut World,
        players: &[Point],
        site: Cell,
        mut draw: u64,
    ) -> bool {
        let [x, y, z] = site;
        if !self.can_start(w, players, ChunkPos::at(x, z)) || !habitat(w, site) {
            return false;
        }
        let size = 4 + mix(draw ^ 0x554e_4445_5257_4154) % 3;
        let mut made = 0;
        let mut q = site;
        // Each individual has the normal collision checks. A failed
        // position does not permit a member to spawn in a solid wall.
        for n in 0..size {
            if !self.may_spawn(GlowSquid) {
                break;
            }
            draw = mix(draw.wrapping_add(1));
            if n != 0 {
                let shift = |i: u32| ((draw >> i) % 6) as i32 - ((draw >> (i + 8)) % 6) as i32;
                q[0] += shift(0);
                q[2] += shift(16);
            }
            let at = [q[0] as f32 + 0.5, y as f32, q[2] as f32 + 0.5];
            if players.iter().any(|&p| in_radius(at, p, 24.))
                || !players.iter().any(|&p| in_radius(at, p, ACTIVE_RADIUS))
                || n != 0 && !habitat(w, q)
            {
                continue;
            }
            let young = mix(draw ^ 0xa9ed_6a11).is_multiple_of(20);
            if self.spawn_room(w, Mob::unowned(GlowSquid, at, young)) {
                let body = if young {
                    Body::Young(GlowSquid)
                } else {
                    Body::Creature(GlowSquid)
                };
                self.glow_arrival(at, body, 10, true);
                made += 1;
            }
        }
        made > 0
    }

    pub(in crate::life::wildlife) fn underground_school(
        &mut self,
        w: &mut World,
        players: &[Point],
        feet: Point,
        roll: u64,
    ) {
        if !self.may_spawn(GlowSquid)
            || !w.generator().is_overworld()
            || feet[1] > 30. + ACTIVE_RADIUS
            || players.is_empty()
        {
            return;
        }
        // Keep the ordinary fish and hostile streams unchanged. A loaded
        // column needs at most 31 cell reads and no surface generation.
        let [x, y, z] = cell(feet);
        // Move the same 31-cell window with underground observers. Worlds
        // starting at zero always sample the original 0..=30 interval.
        let bottom = y.saturating_sub(15).clamp(w.min_y(), 0);
        let mut draw = mix(roll ^ 0x676c_6f77_7365_6101);
        for _ in 0..4 {
            let dx = ((draw >> 16) % 73) as i32 - 36;
            let dz = ((draw >> 24) % 73) as i32 - 36;
            let first = (draw % 31) as i32;
            draw = mix(draw.wrapping_add(1));
            let Some(col) = w.loaded(ChunkPos::at(x + dx, z + dz)) else {
                continue;
            };
            let at = |i: i32| bottom + (first + i) % 31;
            let Some(y) = (0..31).map(at).find(|&y| {
                let b = col.get_signed(
                    (x + dx).rem_euclid(16) as usize,
                    y,
                    (z + dz).rem_euclid(16) as usize,
                );
                matches!(b.launch_id(), 8 | 9)
            }) else {
                continue;
            };
            if self.gather_school(w, players, [x + dx, y, z + dz], draw) {
                break;
            }
        }
    }
}
