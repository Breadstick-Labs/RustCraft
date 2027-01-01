//! Completed items earn credit at their furnace. Fractional credit stays
//! there between collections, so splitting a stack cannot change its yield.
use super::*;

// All products have exact integer rates in twentieths of a point.
// At most one stack and a fractional point can be outstanding at a time.
const POINT: u16 = 20;

pub(super) fn value(product: Stack, count: u8) -> u16 {
    let rate = match (product.id, product.meta) {
        (1 | 20 | 263, 0) | (235, 0..=15) => 2, // stone, glass, coal, glazed terracotta
        (129 | 131 | 135 | 405, 0) | (98, 2) => 2, // masonry
        (198, 0) => 2,                          // leaf litter
        (560, 0) => 4,                          // nether quartz
        (162 | 163, 4) | (167, 0 | 5 | 6) | (174, 2 | 7) => 2,
        (371 | 452 | 606, 0) => 2, // nuggets reclaimed from metal equipment
        (263, 1) | (19, 0) => 3,   // charcoal, dry sponge
        (775, 0) | (351, 4) => 4,  // lapis, including finished pre-split output
        (336, 0) => 6,             // brick
        (
            172
            | 320
            | 350
            | 364
            | 366
            | 412
            | 424
            | crate::orchard::BAKED_POTATO
            | crate::fish::COOKED_SALMON,
            0,
        ) => 7, // terracotta, food
        (265 | 331 | 605, 0) => 14, // iron, redstone, copper
        (264 | 266 | 388, 0) | (351, 2) => POINT, // diamond, gold, emerald, green dye
        (651 | 654 | 656, 0) | (351, 10) => 2, // popped fruit, brick, dried kelp, lime dye
        (647, 0) => 2 * POINT,     // netherite scrap
        _ => 0,
    };
    u16::from(count) * rate
}

impl Life {
    // Both click buttons and quick move collect into the whole inventory.
    pub(super) fn collect_smelted(&mut self, actor: &mut Explorer, p: Cell) {
        let f = self.forge(p);
        let Some(product) = f.output else { return };
        if actor.pack.click(Slot::SmeltResult, false, false, Some(f)) {
            let left = f.output;
            self.claim_smelted(actor, p, product, left);
        }
    }

    /// A command can take only what fits. Re-read the result after moving
    /// items and keep enough credit for every remaining item. An old save
    /// can contain finished goods with no credit, consumed oldest first.
    pub(super) fn claim_smelted(
        &mut self,
        actor: &mut Explorer,
        p: Cell,
        product: Stack,
        remaining: Option<Stack>,
    ) {
        let left = remaining.map_or(0, |s| s.count);
        debug_assert!(left < product.count);
        // Cooked fish counts on withdrawal. Ingots and gems are checked
        // by the inventory transition, including when a cursor is stowed.
        if matches!(product.id, 350 | crate::fish::COOKED_SALMON) {
            actor.journal.smelted(product.id);
        }
        if let Some(credit) = self.furnace_xp.get_mut(&p) {
            let points = credit.saturating_sub(value(product, left)) / POINT;
            *credit -= points * POINT;
            if *credit == 0 {
                self.furnace_xp.remove(&p);
            }
            if points != 0 {
                actor.gear.gain(u32::from(points));
            }
        }
    }

    pub(super) fn release_furnace_xp(&mut self, p: Cell) {
        if let Some(credit) = self.furnace_xp.remove(&p) {
            self.encounter
                .drop_experience(u32::from(credit / POINT), center(p), self.time);
        }
    }
}

#[cfg(test)]
mod validation;
