//! Geyser phases belong to the world clock. A saved countdown advances
//! only while this spring's column is inside the simulation radius.
use super::*;
use Block::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Cycle {
    depth: i32,
    remaining: u16,
}

fn duration(p: Cell, depth: i32, hot: bool) -> u16 {
    let bits = plants::roll(0, 0, p);
    let extra = (depth - 1) as u16;
    20 * if hot {
        extra + 1 + ((bits >> 4) & 1) as u16
    } else {
        10 * extra + 15 + (bits & 15) as u16
    }
}

impl Environment {
    pub(super) fn tick_spring(&mut self, w: &mut World, t: u64, p: Cell) {
        let block = get(w, p);
        let depth = w.sulfur_spring(p).map(|(y, _)| y - p[1]);
        let heat = get(w, add(p, [0, -1, 0]));
        let next = if let Some(depth) = depth
            && heat == MagmaBlock
        {
            self.periodic_spring(p, depth, block)
        } else {
            self.springs.remove(&p);
            if depth.is_some() && heat == Lava {
                ContinuousPotentSulfur
            } else if get(w, add(p, [0, 1, 0])).water_material().is_water() {
                WetPotentSulfur
            } else {
                PotentSulfur
            }
        };
        if block != next {
            self.set(w, t, p, next);
        }
    }

    fn periodic_spring(&mut self, p: Cell, depth: i32, block: Block) -> Block {
        let mut hot = block == EruptingPotentSulfur;
        let cycle = self.springs.entry(p).or_insert(Cycle {
            depth,
            remaining: duration(p, depth, hot),
        });
        if cycle.depth != depth || !matches!(block, EruptingPotentSulfur | DormantPotentSulfur) {
            hot = false;
            *cycle = Cycle {
                depth,
                remaining: duration(p, depth, hot),
            };
        }
        if cycle.remaining == 0 {
            hot = !hot;
            cycle.remaining = duration(p, depth, hot);
        }
        cycle.remaining -= 1;
        if hot {
            EruptingPotentSulfur
        } else {
            DormantPotentSulfur
        }
    }

    /// Join only on a new, non-sneaking placement or growth. Two free
    /// tips intentionally left apart must survive later neighbor updates.
    pub(crate) fn join_spikes(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let Some((down, 0)) = b.sulfur_spike() else {
            return;
        };
        let q = add(p, [0, if down { -1 } else { 1 }, 0]);
        let other = get(w, q);
        if other.sulfur_spike() == Some((!down, 0)) {
            self.set(w, t, p, Block::spike(down, 1, b.is_waterlogged()));
            self.set(w, t, q, Block::spike(!down, 1, other.is_waterlogged()));
        }
    }

    pub(super) fn update_spike(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
        down: bool,
        profile: u8,
    ) {
        let anchor = b.support().unwrap();
        let back = add(p, anchor);
        let step = [0, -anchor[1], 0];
        if !crate::placement::supports(w, back, b, anchor) {
            // Release the entire unsupported run together. The opposite
            // side of a joined column is independently supported.
            let mut q = p;
            loop {
                let segment = get(w, q);
                if segment.sulfur_spike().is_none_or(|s| s.0 != down)
                    || !self.set(w, t, q, if segment.is_waterlogged() { Water } else { Air })
                {
                    break;
                }
                if down {
                    self.falling_spike(q);
                } else {
                    self.detached.push((q, Stack::one(4249)));
                }
                q = add(q, step);
            }
            return;
        }
        let ahead = add(p, step);
        let next = match get(w, ahead).sulfur_spike() {
            Some((direction, thickness)) if direction == down => {
                if thickness < 2 {
                    2
                } else if get(w, back).sulfur_spike().is_some() {
                    3
                } else {
                    4
                }
            }
            Some((_, 1)) if profile == 1 => 1,
            _ => 0,
        };
        let current = Block::spike(down, next, b.is_waterlogged());
        if b != current {
            self.set(w, t, p, current);
        }
        self.schedule_fluid(w, t, p, current);
    }

    pub(super) fn grow_spike(&mut self, w: &mut World, t: u64, p: Cell, upward: bool) {
        if get(w, p) != HangingSulfurSpike {
            return;
        }
        let one = get(w, add(p, [0, 1, 0]));
        if one != Sulfur
            && !(one.sulfur_spike().is_some_and(|s| s.0) && get(w, add(p, [0, 2, 0])) == Sulfur)
        {
            return;
        }
        let mut target = add(p, [0, -1, 0]);
        if upward {
            // A failed upward choice never retries the downward branch.
            let Some(q) = (1..=10)
                .map(|d| add(p, [0, -d, 0]))
                .find(|&q| get(w, q) != Air)
            else {
                return;
            };
            let base = get(w, q);
            if base != SulfurSpike
                && !(base.is_solid() && rustcraft_voxel::shape::full_face(base, [0, -1, 0]))
            {
                return;
            }
            target = add(q, [0, 1, 0]);
        }
        let old = get(w, target);
        let opposing_tip = Block::spike(upward, 0, false);
        if old == opposing_tip {
            self.join_spikes(w, t, p, HangingSulfurSpike);
        } else if old == Air {
            let tip = Block::spike(!upward, 0, false);
            if self.set(w, t, target, tip)
                && get(w, add(target, [0, if upward { 1 } else { -1 }, 0])) == opposing_tip
            {
                self.join_spikes(w, t, target, tip);
            }
        }
    }

    pub(crate) fn spike_damage(&self, feet: Point, radius: f32, height: f32) -> Option<u8> {
        self.spike_impacts
            .iter()
            .filter_map(|&([x, y, z], damage)| {
                ((feet[0] - x as f32 - 0.5).abs() < radius + 0.49
                    && (feet[2] - z as f32 - 0.5).abs() < radius + 0.49
                    && feet[1] < y as f32 + 0.98
                    && feet[1] + height > y as f32)
                    .then_some(damage)
            })
            .max()
    }
}

#[cfg(test)]
mod tests;
