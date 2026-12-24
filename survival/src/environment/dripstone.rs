//! Drips are sampled at the root. Growth is sampled at the free tip.
use super::*;
use Block::*;

impl Environment {
    pub(super) fn tick_dripstone(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let random = plants::roll(w.seed(), t, p);
        let anchor = add(p, [0, 1, 0]);
        let ceiling = get(w, anchor);
        if !hanging(ceiling)
            && (random as u8) < 45
            && crate::placement::supports(w, anchor, b, [0, 1, 0])
            && let Some(tip) = free_tip(w, p)
        {
            let source = add(anchor, [0, 1, 0]);
            let feed = get(w, source).water_material();
            if feed == Mud && !w.generator().is_nether() {
                self.set(w, t, source, Clay);
            } else if (feed == Water || (feed == Lava && (random as u8) < 15))
                && let Some((basin, vessel)) = obstruction(w, tip, -1)
                && accepts(vessel, feed)
            {
                // Track which liquid left the tip and recheck it on arrival.
                let due = t + 50 + (tip[1] - basin[1]) as u64;
                self.drip_queue(feed).schedule(due, basin);
            }
        }
        if b == HangingPointedDripstone && (random >> 8) % 5625 < 64 {
            self.grow_dripstone(w, t, p, random >> 63 == 1);
        }
    }

    fn drip_queue(&mut self, liquid: Block) -> &mut Updates {
        if liquid == Lava {
            &mut self.lava_drips
        } else {
            &mut self.water_drips
        }
    }

    pub(super) fn tick_drips(&mut self, w: &mut World, t: u64, players: &[Point]) {
        for feed in [Water, Lava] {
            for _ in 0..96 {
                let Some(p) = self.drip_queue(feed).pop(t) else {
                    break;
                };
                if !motion::nearby(players, p) {
                    self.drip_queue(feed).schedule(t + 100, p);
                    continue;
                }
                let vessel = get(w, p);
                if accepts(vessel, feed)
                    && let Some((tip, HangingPointedDripstone)) = obstruction(w, p, 1)
                    && let Some((anchor, _)) = root(w, tip)
                    && get(w, add(anchor, [0, 1, 0])).water_material() == feed
                {
                    let next = if feed == Lava {
                        LavaCauldron
                    } else {
                        Block::cauldron(vessel.cauldron_level().unwrap() + 1)
                    };
                    self.set(w, t, p, next);
                }
            }
        }
    }

    fn grow_dripstone(&mut self, w: &mut World, t: u64, p: Cell, upward: bool) {
        let Some((anchor, 1..=7)) = root(w, p) else {
            return;
        };
        if get(w, anchor) != DripstoneBlock
            || get(w, add(anchor, [0, 1, 0])).water_material() != Water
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
            if base != PointedDripstone
                && !(base.is_solid() && rustcraft_voxel::shape::full_face(base, [0, -1, 0]))
            {
                return;
            }
            target = add(q, [0, 1, 0]);
        }
        let old = get(w, target);
        let opposing_tip = Block::dripstone(upward, 0, false);
        if old == opposing_tip {
            self.join_spikes(w, t, p, HangingPointedDripstone);
        } else if old == Air {
            let tip = Block::dripstone(!upward, 0, false);
            if self.set(w, t, target, tip)
                && get(w, add(target, [0, if upward { 1 } else { -1 }, 0])) == opposing_tip
            {
                self.join_spikes(w, t, target, tip);
            }
        }
    }
}

fn accepts(vessel: Block, feed: Block) -> bool {
    vessel == Cauldron || (feed == Water && matches!(vessel.cauldron_level(), Some(1 | 2)))
}

fn hanging(b: Block) -> bool {
    b.pointed_dripstone().is_some_and(|s| s.0)
}

/// A dry end on a hanging run no longer than ten cells.
fn free_tip(w: &mut World, top: Cell) -> Option<Cell> {
    for i in 0..10 {
        let q = add(top, [0, -i, 0]);
        let b = get(w, q);
        if !hanging(b) {
            return None;
        }
        if !hanging(get(w, add(q, [0, -1, 0]))) {
            return (b == HangingPointedDripstone).then_some(q);
        }
    }
    None
}

fn root(w: &mut World, tip: Cell) -> Option<(Cell, i32)> {
    if get(w, tip) != HangingPointedDripstone || hanging(get(w, add(tip, [0, -1, 0]))) {
        return None;
    }
    for i in 1..=10 {
        let q = add(tip, [0, i, 0]);
        if !hanging(get(w, q)) {
            return crate::placement::supports(w, q, HangingPointedDripstone, [0, 1, 0])
                .then_some((q, i));
        }
    }
    None
}

fn obstruction(w: &mut World, p: Cell, direction: i32) -> Option<(Cell, Block)> {
    for i in 1..=10 {
        let q = add(p, [0, direction * i, 0]);
        let b = get(w, q);
        if b.water_material().is_fluid()
            || (!b.is_open_trapdoor()
                && !rustcraft_voxel::shape::at(b, [Air; 4], true)
                    .parts()
                    .is_empty())
        {
            return Some((q, b));
        }
    }
    None
}

#[cfg(test)]
mod tests;
