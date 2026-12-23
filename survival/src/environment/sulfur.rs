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
}

#[cfg(test)]
mod tests;
