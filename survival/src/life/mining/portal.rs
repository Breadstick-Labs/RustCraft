//! An opening breaks its contents without a player or a tool. Read each
//! cell in turn because removing a support can already have cleared a later
//! cell, such as the other half of a bed.
use super::*;
use rustcraft_voxel::portals;

impl Life {
    pub(crate) fn open_end_portal(&mut self, w: &mut World, origin: Cell) {
        let mut drops = Vec::new();
        for cell in portals::end_interior(origin) {
            let face = at(w, cell);
            if !matches!(face, Block::Air | Block::EndPortal)
                && !face.is_fluid()
                && let Some((p, block)) = self.removal_target(w, cell, face)
            {
                // Capture the original shell and harvest before change retires
                // storage, packs filled boxes and clears growth records.
                let pot = self.pot_at(w, p, block);
                let packed = block.is_shulker_box() && self.shulker_filled(p);
                drops.clear();
                if pot.is_none() && !packed {
                    self.collect_block_drops(w.seed(), p, block, |stack| {
                        drops.push(self.furnishings.mounted(w, p, stack));
                    });
                }
                if self.change(w, p, Block::Air) {
                    self.finish_removal(w, p, block, None);
                    if block.infested_host().is_some() {
                        self.release_silverfish(p);
                    }
                    if let Some(pot) = pot {
                        self.drop_pot(p, pot, block.pot_cracked());
                    }
                    for &stack in &drops {
                        self.drop_stack(center(p), stack);
                    }
                }
            }
            self.change(w, cell, Block::EndPortal);
        }
    }
}
