//! Look for an approach from farther out first. A selected location is
//! tentative until the entire group can stand on the edited terrain.
use super::*;
use rustcraft_voxel::ChunkPos;

fn loaded(w: &World, [x, _, z]: Cell) -> bool {
    let low = ChunkPos::at(x.saturating_sub(10), z.saturating_sub(10));
    let high = ChunkPos::at(x.saturating_add(10), z.saturating_add(10));
    (low.x..=high.x).all(|x| (low.z..=high.z).all(|z| w.loaded(ChunkPos { x, z }).is_some()))
}

fn surface(w: &World, x: i32, z: i32) -> Option<Cell> {
    let c = w.loaded(ChunkPos::at(x, z))?;
    let top = c.min_y() + c.occupied_height() as i32;
    let floor = (c.min_y()..top).rev().find(|&y| {
        c.get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
            .effective()
            != Block::Air
    })?;
    let base = w.loaded_block([x, floor, z])?;
    (floor + 2 < w.max_y() && (base == Block::SnowLayer || terrain::spawn_floor(base))).then_some([
        x,
        floor + 1,
        z,
    ])
}

fn standing(w: &mut World, [x, y, z]: Cell, kind: Creature) -> Option<Mob> {
    // A snow layer is the top non-air surface, but its support is one below.
    let foot = y - i32::from(w.loaded_block([x, y - 1, z])? == Block::SnowLayer);
    let at = terrain::spawn_point(w, [x, foot, z], kind)?;
    Some(Mob::unowned(kind, at, false))
}

impl Raid {
    pub(super) fn valid_site(&self, [x, y, z]: Cell) -> bool {
        saved_cell(y)
            && x.abs_diff(self.center[0]) <= 104
            && z.abs_diff(self.center[2]) <= 104
            && y.abs_diff(self.center[1]) <= 96
    }

    fn sample(&self, w: &mut World, village: &Village, seed: u64, attempts: u32) -> Option<Cell> {
        let seconds = self.cooldown / 20;
        let scale = 0.22 * f32::from(seconds) - 0.24;
        let start = (mix(seed) >> 40) as f32 * (std::f32::consts::TAU / 16777216.);
        (0..attempts).find_map(|i| {
            let angle = start + i as f32 * std::f32::consts::FRAC_PI_8;
            let random = mix(seed.wrapping_add(u64::from(i) + 1));
            let shift = |factor: f32, roll: u64| {
                (factor * 32. * scale).floor() as i32 + (roll % 3) as i32 * scale.floor() as i32
            };
            let x = self.center[0].checked_add(shift(angle.cos(), random))?;
            let z = self.center[2].checked_add(shift(angle.sin(), random >> 32))?;
            let p = surface(w, x, z)?;
            if !self.valid_site(p) || seconds > 7 && village.contains(p) || !loaded(w, p) {
                return None;
            }
            standing(w, p, Creature::Ravager).map(|_| p)
        })
    }

    pub(super) fn scout(&mut self, w: &mut World, village: &Village, seed: u64) {
        let unloaded = self.site.is_some_and(|p| !loaded(w, p));
        if unloaded || self.site.is_none() && self.cooldown.is_multiple_of(5) {
            self.site = self.sample(w, village, seed, 8);
        }
    }

    pub(super) fn landing(&mut self, w: &mut World, village: &Village, seed: u64) -> Option<Cell> {
        if let Some(p @ [x, _, z]) = self.site.take()
            && loaded(w, p)
            && surface(w, x, z) == Some(p)
            && standing(w, p, Creature::Ravager).is_some()
        {
            return Some(p);
        }
        (0..6).find_map(|i| self.sample(w, village, mix(seed ^ i), 20))
    }
}

// Process larger bodies first to avoid leaving a ravager in a one-cell gap.
// The four-block radius, neighbors and connected collision shapes all fit
// within the loaded ten-block margin of the anchor.
pub(super) fn formation(
    life: &Life,
    w: &mut World,
    [x, y, z]: Cell,
    observers: &[Observer],
    roster: &[(Creature, Option<Creature>)],
) -> Option<Vec<(Mob, Option<Mob>)>> {
    let mut group: Vec<(Mob, Option<Mob>)> = Vec::with_capacity(roster.len());
    let players: Vec<_> = observers
        .iter()
        .filter(|o| o.active)
        .map(|o| o.feet)
        .collect();
    for &(kind, rider) in roster {
        let position = (0_i32..=4).find_map(|radius| {
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    if dx.abs().max(dz.abs()) != radius {
                        continue;
                    }
                    let Some(p) = surface(w, x.checked_add(dx)?, z.checked_add(dz)?) else {
                        continue;
                    };
                    if y.abs_diff(p[1]) > 2 {
                        continue;
                    }
                    let Some(mob) = standing(w, p, kind) else {
                        continue;
                    };
                    let room = |w: &World, body: Mob| {
                        !group.iter().any(|&(other, seat)| {
                            body.overlaps(other) || seat.is_some_and(|r| body.overlaps(r))
                        }) && life.room_for(body)
                            && life.clear_of_travelers(w, body, &players)
                    };
                    if !room(w, mob) {
                        continue;
                    }
                    let passenger = if let Some(kind) = rider {
                        let mut body = Mob::unowned(kind, mob.at, false);
                        body.at = jockeys::seat(mob, body);
                        if !jockeys::room_for_rider(w, mob, body, false) || !room(w, body) {
                            continue;
                        }
                        Some(body)
                    } else {
                        None
                    };
                    return Some((mob, passenger));
                }
            }
            None
        })?;
        group.push(position);
    }
    Some(group)
}
