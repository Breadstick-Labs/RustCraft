//! Loot from the blocks broken by one explosion. Existing loose items take
//! damage first. A subsequent explosion can still destroy the new piles.
use super::*;
use crate::environment::mix;
use crate::mining::{HarvestRoll, blast_drop, extra_drop};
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
        if b == Block::Tnt
            || b.is_piston_head()
            || b.is_upper_door()
            || b.meadow_half() == Some(true)
            || (b.bed_partner(p).is_some() && !b.is_bed_head())
        {
            return;
        }
        let mut add = |stack| self.push(p, stack);
        if b.is_leaves() {
            for s in crate::environment::leaf_drops(seed, life.time, p, b) {
                add(s);
            }
            return;
        }
        let age = life.environment.crop_age(p, b);
        let roll = HarvestRoll::new(seed, life.time, p);
        if let Some(stack) = extra_drop(b, age, roll) {
            add(stack);
        }
        if let Some(stack) = roll.product(b, age, Default::default(), blast_drop(b)) {
            add(stack);
        }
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
