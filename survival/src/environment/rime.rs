//! Ice created by world updates and entity effects. Cracks live in the
//! block states. Only the timing of the next change needs extra save data.
use super::*;
use crate::life::{Body, Creature, Life};
use Block::*;
use rustcraft_voxel::lighting::receives_block_light;

impl Life {
    /// Apply the water-freezing component of Frost Walker, centered on the
    /// supporting cell. The caller checks gear, grounded movement and mounts.
    /// The player list includes all active bodies that could obstruct freezing.
    pub fn freeze_water(
        &mut self,
        w: &mut World,
        ground: Cell,
        level: u8,
        players: &[Point],
    ) -> usize {
        if level == 0 {
            return 0;
        }
        let radius = (i32::from(level) + 2).min(16);
        self.freeze_disk(w, ground, radius * radius, players)
    }

    pub(crate) fn freeze_disk(
        &mut self,
        w: &mut World,
        ground: Cell,
        radius_sq: i32,
        players: &[Point],
    ) -> usize {
        let radius = radius_sq.isqrt();
        let occupants = FarmOccupants {
            players,
            entities: &self.entities,
            user: None,
        };
        let mut frozen = 0;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx * dx + dz * dz > radius_sq {
                    continue;
                }
                let p = add(ground, [dx, 0, dz]);
                if w.loaded_block(p) == Some(Water)
                    && w.loaded_block(add(p, [0, 1, 0])) == Some(Air)
                    && !occupants.blocks(p, FrostedIce)
                    && self.environment.set(w, self.time, p, FrostedIce)
                {
                    self.machines.vibrate(w, p, self.time, 13, false);
                    frozen += 1;
                }
            }
        }
        frozen
    }
}

fn brittle_under(w: &World, [x, y, z]: Point) -> Option<Cell> {
    let feet = [
        x.floor() as i32,
        (y + 0.001).floor() as i32,
        z.floor() as i32,
    ];
    let gap = y - feet[1] as f32;
    if gap > 0.251 {
        return None;
    }
    let p = add(feet, [0, -1, 0]);
    w.loaded_block(p)?.brittle_age()?;
    if gap > 0.001 {
        let shape = rustcraft_voxel::shape::at(w.loaded_block(feet)?, [Air; 4], true);
        if (f32::from(shape.bounds()?.max[1]) / 16. - gap).abs() > 0.001 {
            return None;
        }
    }
    Some(p)
}

fn known(w: &World, p: Cell) -> Block {
    w.loaded_block(p)
        .or_else(|| w.edited_block(p))
        .unwrap_or(Air)
}

fn frosted_neighbors(w: &World, p: Cell) -> usize {
    ADJ.iter()
        .filter(|&&d| known(w, add(p, d)).frosted_age().is_some())
        .count()
}

fn bright_enough(w: &mut World, p: Cell, sky: u8, threshold: u8) -> bool {
    if sky < threshold {
        return receives_block_light(w, p, threshold);
    }
    // A clear path above age-bearing ice costs one skylight level. Avoid
    // solving nine columns for every newly melted cell on an open pond.
    if sky > threshold && upper_blocks(w, add(p, [0, 1, 0])).all(|(_, b)| b == Air) {
        return true;
    }
    w.light_at(p, sky) >= threshold
}

fn melts_icicle(w: &mut World, p: Cell) -> bool {
    w.generator().is_nether()
        || (1..=2).any(|n| get(w, add(p, [0, -n, 0])) == MagmaBlock)
        || receives_block_light(w, p, 5)
}

impl Environment {
    pub(super) fn tick_icicle(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let (down, _) = b.icicle().unwrap();
        let support = get(w, add(p, b.support().unwrap()));
        if support.icicle().is_some_and(|s| s.0 == down) && melts_icicle(w, p) {
            self.release_spikes(w, t, p, b, down);
            return;
        }
        // Only a dry, free hanging tip can grow. Count the existing
        // segments back to the anchor so hand-placed tall runs stay put.
        if b != HangingIcicle || plants::roll(w.seed(), t, p) % 5625 >= 64 {
            return;
        }
        for n in 1..=4 {
            let above = get(w, add(p, [0, n, 0]));
            if above == PackedIce {
                let q = add(p, [0, -1, 0]);
                if get(w, q) == Air && !melts_icicle(w, q) && self.set(w, t, q, b) {
                    self.join_spikes(w, t, q, b);
                }
                return;
            }
            if above.icicle().is_none_or(|s| !s.0) {
                return;
            }
        }
    }

    pub(super) fn schedule_thaw(&mut self, w: &World, t: u64, p: Cell) {
        self.thaw
            .schedule(t + 20 + plants::roll(w.seed(), t, p) % 21, p);
    }

    pub(super) fn thaw_neighbors(&mut self, w: &mut World, t: u64, p: Cell, melting: bool) {
        // Only affect the six direct neighbors, even if one also melts.
        for d in ADJ {
            let q = add(p, d);
            let b = known(w, q);
            if let Some(age) = b.frosted_age() {
                if frosted_neighbors(w, q) < 2 {
                    self.replace(w, t, q, b, Water);
                } else if melting {
                    self.age_frost(w, t, q, b, age);
                }
            }
        }
    }

    fn age_frost(&mut self, w: &mut World, t: u64, p: Cell, b: Block, age: u8) {
        let next = [FrostedIce1, FrostedIce2, FrostedIce3, Water][age as usize];
        self.replace(w, t, p, b, next);
    }

    pub(super) fn tick_rime(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        players: &[Point],
        occupants: FarmOccupants<'_>,
    ) {
        let mobs = occupants.entities.iter().filter_map(|e| match e.body {
            Body::Young(k) | Body::Creature(k) if e.health > 0 && k != Creature::Stray => {
                Some(e.at)
            }
            _ => None,
        });
        let standing: BTreeSet<_> = occupants
            .players
            .iter()
            .copied()
            .chain(mobs)
            .filter_map(|feet| brittle_under(w, feet))
            .collect();
        self.brittle_pressure.retain(|p, _| standing.contains(p));
        // Coalesce feet sharing a cell, but count each shattering neighbor.
        let mut cracks = Vec::new();
        for p in standing {
            let due = self.brittle_pressure.entry(p).or_default();
            if *due <= t {
                *due = t + 24;
                cracks.push(p);
            }
        }
        while let Some(p) = cracks.pop() {
            let Some(age) = known(w, p).brittle_age() else {
                continue;
            };
            let next = [BrittleIce1, BrittleIce2, BrittleIce3, Air][age as usize];
            if self.set(w, t, p, next) && next == Air {
                cracks.extend(ADJ.map(|d| add(p, d)));
            }
        }

        if self.thaw.is_empty() {
            return;
        }
        let sky = if crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld {
            (self.weather.daylight(hour) * 15.).round() as u8
        } else {
            0
        };
        for _ in 0..96 {
            let Some(p) = self.thaw.pop(t) else { break };
            if !motion::nearby(players, p) {
                self.thaw.schedule(t + 100, p);
                continue;
            }
            let b = get(w, p);
            let Some(age) = b.frosted_age() else { continue };
            let threshold = 12 - age;
            if (frosted_neighbors(w, p) < 4 || plants::roll(w.seed(), t, p).is_multiple_of(3))
                && bright_enough(w, p, sky, threshold)
            {
                self.age_frost(w, t, p, b, age);
                if age == 3 {
                    self.thaw_neighbors(w, t, p, true);
                }
            } else {
                self.schedule_thaw(w, t, p);
            }
        }
    }
}

#[cfg(test)]
mod tests;
