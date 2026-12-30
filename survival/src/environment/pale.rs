//! The simulation clock schedules work. The local daylight clock decides
//! the pose, including after sleep or a time command.
use super::*;
use Block::*;

fn night(hour: u64) -> bool {
    (12600..=23400).contains(&(hour % crate::life::DAY))
}

impl Environment {
    pub(crate) fn remove_pale_state(&mut self, p: Cell, b: Block) {
        if b.heart().is_some() {
            self.resin_until.remove(&p);
            self.heart_due.remove(&p);
            self.heart_links.remove(&p);
        } else if b.is_eyeblossom() {
            self.blossoms.cancel(p);
        }
    }

    pub(super) fn tick_blossom(&mut self, w: &mut World, t: u64, hour: u64, p: Cell, b: Block) {
        if !w.generator().is_overworld() {
            return;
        }
        let next = match (b.is_flower_pot(), night(hour)) {
            (true, true) => PottedOpenEyeblossom,
            (true, false) => PottedClosedEyeblossom,
            (false, true) => OpenEyeblossom,
            (false, false) => ClosedEyeblossom,
        };
        if b == next || !self.set(w, t, p, next) || b.is_flower_pot() {
            return;
        }
        // Only unpotted flowers propagate. Stagger the wave by distance,
        // then check daylight again when each scheduled visit runs.
        for x in -3..=3 {
            for z in -3..=3 {
                for y in -2..=2 {
                    let q = add(p, [x, y, z]);
                    if w.loaded_block(q) == Some(b) {
                        let distance =
                            u64::from(x.unsigned_abs() + y.unsigned_abs() + z.unsigned_abs());
                        self.blossoms
                            .schedule(t + distance + plants::roll(w.seed(), t, q) % 4, q);
                    }
                }
            }
        }
    }

    pub(super) fn tick_blossoms(&mut self, w: &mut World, t: u64, hour: u64, players: &[Point]) {
        for _ in 0..96 {
            let Some(p) = self.blossoms.pop(t) else {
                break;
            };
            if !motion::nearby(players, p) {
                self.blossoms.schedule(t + 100, p);
            } else if let b @ (ClosedEyeblossom | OpenEyeblossom) = get(w, p) {
                self.tick_blossom(w, t, hour, p, b);
            }
        }
    }

    // Unstreamed supports are unknown, not broken. Placement and the
    // scheduled phase change must agree even before the next block tick.
    pub(crate) fn heart_supports(w: &World, p: Cell, axis: usize) -> Option<bool> {
        let mut aligned = true;
        for sign in [-1, 1] {
            let mut q = p;
            q[axis] += sign;
            let timber = w.loaded_block(q)?;
            aligned &= timber.is_pale_timber() && timber.timber_axis() == Some(axis);
        }
        Some(aligned)
    }

    pub(super) fn tick_heart(&mut self, w: &mut World, t: u64, hour: u64, p: Cell) {
        let Some((axis, phase, natural)) = w.loaded_block(p).and_then(Block::heart) else {
            return;
        };
        let linked = self.heart_links.contains(&p);
        let aligned = if linked {
            true
        } else if let Some(aligned) = Self::heart_supports(w, p, axis) {
            aligned
        } else {
            return;
        };
        let next = if !aligned {
            0
        } else if w.generator().is_overworld() && night(hour) {
            2
        } else {
            1
        };
        if phase != next {
            self.replace_with_wakes(
                w,
                t,
                p,
                Block::creaking_heart(axis, phase, natural),
                Block::creaking_heart(axis, next, natural),
                true,
            );
        }
        if next == 2 && !linked {
            // A second aligned check is required before a resident appears.
            let due = self.heart_due.entry(p).or_insert(t + 23);
            if t >= *due {
                self.heart_calls.push(p);
                *due = t + 2;
            }
        } else {
            self.heart_due.remove(&p);
        }
    }

    /// The host's creature simulation must establish a qualifying hit and
    /// supply that creature's linked heart. Breaking a log or striking the
    /// heart itself never produces an extra crop.
    pub fn linked_creaking_hit(&mut self, w: &mut World, t: u64, hour: u64, p: Cell) -> u8 {
        if !w.generator().is_overworld()
            || !night(hour)
            || !matches!(w.loaded_block(p).and_then(Block::heart), Some((_, 2, _)))
            || self.resin_until.get(&p).is_some_and(|&until| until > t)
        {
            return 0;
        }
        self.resin_until.insert(p, t + 100);
        let mut random = plants::roll(w.seed(), t, p);
        let wanted = 2 + (random & 1) as u8;
        let mut made = 0;
        let mut timber = vec![p];
        // Breadth first, two steps through connected pale timber at most.
        for _ in 0..2 {
            let mut next = Vec::new();
            for log in timber {
                let start = (random % 6) as usize;
                random = mix(random);
                for i in 0..6 {
                    let q = add(log, ADJ[(i + start) % 6]);
                    if !w.loaded_block(q).is_some_and(Block::is_pale_timber) || next.contains(&q) {
                        continue;
                    }
                    next.push(q);
                    let first = (random % 6) as usize;
                    random = mix(random);
                    for j in 0..6 {
                        let face = (first + j) % 6;
                        let at = add(q, Block::RESIN_SUPPORTS[face].map(|d| -d));
                        let Some(old) = w.loaded_block(at) else {
                            continue;
                        };
                        if !matches!(old, Air | Water) && old.resin_faces() == 0 {
                            continue;
                        }
                        let mask = old.resin_faces() | 1 << face;
                        let b = Block::resin_clump(mask, old.water_material() == Water);
                        if old != b && self.replace_with_wakes(w, t, at, old, b, true) {
                            made += 1;
                            if made == wanted {
                                return made;
                            }
                        }
                    }
                }
            }
            timber = next;
        }
        made
    }

    pub(super) fn detach_resin(&mut self, w: &mut World, t: u64, p: Cell, b: Block) -> bool {
        let mut mask = b.resin_faces();
        for (i, d) in Block::RESIN_SUPPORTS.into_iter().enumerate() {
            if mask & (1 << i) != 0 && !crate::placement::supports(w, add(p, d), b, d) {
                mask &= !(1 << i);
            }
        }
        if mask == b.resin_faces() {
            return false;
        }
        let next = if mask != 0 {
            Block::resin_clump(mask, b.is_waterlogged())
        } else if b.is_waterlogged() {
            Water
        } else {
            Air
        };
        if self.set(w, t, p, next) {
            self.detached.push((
                p,
                Stack {
                    count: (mask ^ b.resin_faces()).count_ones() as u8,
                    ..Stack::one(653)
                },
            ));
        }
        true
    }
}

#[cfg(test)]
mod tests;
