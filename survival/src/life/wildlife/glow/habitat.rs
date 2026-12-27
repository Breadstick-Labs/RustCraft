//! Independent underground-water quota. Only probe on a population turn,
//! and never generate neighboring chunks to answer a lighting question.
use super::*;
use rustcraft_voxel::ChunkPos;
use spawn::{Area, Category};

#[cfg(test)]
mod tests;

const RADIUS: f32 = 128.;

fn in_radius(at: Point, p: Point, radius: f32) -> bool {
    dist(at, p) <= radius * radius
}

fn habitat(w: &mut World, p: Cell) -> bool {
    spawn::underground_count(w, p, 0).is_some() && dark_water(w, p)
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

impl Life {
    pub(in crate::life::wildlife) fn retire_glow_squids(&mut self, players: &[Observer]) {
        self.entities.retain(|e| {
            if !e.glow_squid() {
                return true;
            }
            if self.names.contains_key(&e.id)
                || self.flowers.locked(e.id)
                || !self.glow_squids.get(&e.id).is_some_and(|v| v.wild)
            {
                self.wild_since.remove(&e.id);
                return true;
            }
            let since = self.wild_since.entry(e.id).or_insert(self.time);
            if self.passengers.contains_key(&e.id) || self.leads.iter().any(|l| l.holds(e.id)) {
                *since = self.time;
                return true;
            }
            if !spawn::distant(e, players, self.time, since, RADIUS) {
                return true;
            }
            self.wild_since.remove(&e.id);
            self.glow_squids.remove(&e.id);
            self.brains.remove(&e.id);
            false
        });
    }

    fn gather_school(
        &mut self,
        w: &mut World,
        players: &[Point],
        site: Cell,
        mut draw: u64,
    ) -> bool {
        let [_, y, _] = site;
        if !habitat(w, site) || !Area::new(w, players).room(self, w, site, Category::Underground) {
            return false;
        }
        let home = w.generator().spawn(w.seed()).map(|v| v as f32 + 0.5);
        let Some(size) = spawn::underground_count(w, site, mix(draw ^ 0x554e_4445_5257_4154))
        else {
            return false;
        };
        let mut made = 0;
        let mut q = site;
        // Each individual has the normal collision checks. A failed
        // position does not permit a member to spawn in a solid wall.
        for n in 0..size {
            if !self.rules.spawn_animals {
                break;
            }
            draw = mix(draw.wrapping_add(1));
            if n != 0 {
                let shift = |i: u32| ((draw >> i) % 6) as i32 - ((draw >> (i + 8)) % 6) as i32;
                q[0] += shift(0);
                q[2] += shift(16);
            }
            let at = [q[0] as f32 + 0.5, y as f32, q[2] as f32 + 0.5];
            if dist(at, home) < 24. * 24.
                || players.iter().any(|&p| in_radius(at, p, 24.))
                || !players.iter().any(|&p| in_radius(at, p, ACTIVE_RADIUS))
                || n != 0 && !habitat(w, q)
            {
                continue;
            }
            if self.spawn_room(w, Mob::unowned(GlowSquid, at, false)) {
                let young = made != 0 && mix(draw ^ 0xa9ed_6a11).is_multiple_of(20);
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
        if !self.rules.spawn_animals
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
