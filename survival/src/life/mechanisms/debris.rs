//! Loot from the blocks broken by one explosion. Existing loose items take
//! damage first. A subsequent explosion can still destroy the new piles.
use super::*;
use crate::environment::mix;
use rustcraft_voxel::machines::Blast;

pub(super) struct Debris {
    piles: Vec<(Cell, Stack)>,
    seed: u64,
    decay: u8,
}

impl Debris {
    pub(super) fn new(seed: u64, time: u64, blast: &Blast, source: &BlastSource) -> Self {
        // Block and mob explosions use drop decay by default. This depends
        // on the source, not the radius. A TNT chain starts a new event.
        let decay = if matches!(source, BlastSource::Tnt) {
            1
        } else {
            blast.power.max(1.) as u8
        };
        let [x, y, z] = blast.at;
        let column = (u64::from(x as u32) << 32) | u64::from(z as u32);
        Self {
            piles: Vec::new(),
            seed: mix(seed ^ mix(time) ^ mix(column) ^ (y as u64).rotate_left(37)),
            decay,
        }
    }

    pub(super) fn collect(&mut self, life: &Life, seed: u64, p: Cell, b: Block) {
        if b.is_tnt()
            || b.is_piston_head()
            || b.is_upper_door()
            || b.meadow_half() == Some(true)
            || (b.bed_partner(p).is_some() && !b.is_bed_head())
        {
            return;
        }
        life.collect_block_drops(seed, p, b, |stack| self.push(p, stack));
    }

    fn push(&mut self, p: Cell, mut stack: Stack) {
        if self.decay > 1 {
            let [x, y, z] = p;
            let column = (u64::from(x as u32) << 32) | u64::from(z as u32);
            let mut roll =
                mix(self.seed ^ mix(column) ^ (y as u64).rotate_left(21) ^ u64::from(stack.id));
            stack.count = (0..stack.count)
                .filter(|_| {
                    roll = mix(roll);
                    roll.is_multiple_of(u64::from(self.decay))
                })
                .count() as u8;
            if stack.count == 0 {
                return;
            }
        }
        // Collect directly into small piles before allocating entity IDs.
        // Keep unlike variants distinct and never exceed an item's own limit.
        let limit = crate::item(stack.id).map_or(1, |def| def.limit.min(16));
        if let Some((_, old)) = self
            .piles
            .iter_mut()
            .rev()
            .find(|(_, s)| s.matches(stack) && s.count < limit)
        {
            let moved = stack.count.min(limit - old.count);
            old.count += moved;
            stack.count -= moved;
        }
        if stack.count > 0 {
            self.piles.push((p, stack));
        }
    }

    pub(super) fn spill(self, life: &mut Life) {
        for (p, s) in self.piles {
            life.drop_stack(center(p), s);
        }
    }
}
