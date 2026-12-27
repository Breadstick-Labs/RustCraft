//! Resolve each active Ravager's contact after all movement decisions.
use super::*;
use crate::mining;

impl Life {
    pub(in crate::life::wildlife) fn ravage(
        &mut self,
        w: &mut World,
        at: Point,
        collision: bool,
        mob_griefing: bool,
    ) {
        if !mob_griefing || self.rules.difficulty == Difficulty::Peaceful {
            return;
        }
        let [width, height, _] = Ravager.species().dimensions(false);
        let r = width * 0.5;
        let [x, y, z] = at;
        let low = [x - r, y, z - r];
        let high = [x + r, y + height, z + r];
        // Crops break on contact. Leaves need a physical obstruction and
        // use a slightly wider box, including above and below the body.
        let margin = if collision { 0.2 } else { 0. };
        let [x0, y0, z0] = cell(low.map(|v| v - margin));
        let [x1, y1, z1] = cell(high.map(|v| (v + margin).next_down()));
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in y0..=y1 {
                    let p = [x, y, z];
                    let Some(block) = w.loaded_block(p) else {
                        continue;
                    };
                    let crop = block.crop_age().is_some()
                        && (0..3).all(|i| low[i] < p[i] as f32 + 1. && high[i] > p[i] as f32);
                    if crop || collision && block.is_leaves() {
                        self.ravage_plant(w, p, block);
                    }
                }
            }
        }
    }

    fn ravage_plant(&mut self, w: &mut World, p: Cell, block: Block) {
        let age = self.environment.crop_age(p, block);
        // Environment edits publish both halves of tall crops. Re-reading
        // each cell avoids duplicate harvests from overlapping bodies.
        if !self.environment.trample_plant(w, self.time, p, block) {
            return;
        }
        if block.is_leaves() {
            for stack in crate::environment::leaf_drops(w.seed(), self.time, p, block) {
                self.drop_stack(center(p), stack);
            }
            return;
        }
        let roll = mining::HarvestRoll::new(w.seed(), self.time, p);
        if let Some(stack) = mining::extra_drop(block, age, roll) {
            self.drop_stack(center(p), stack);
        }
        let base = mining::harvest_state(block, 0, false, true).and_then(|h| h.drop);
        if let Some(stack) = roll.product(block, age, Default::default(), base) {
            self.drop_stack(center(p), stack);
        }
    }
}
