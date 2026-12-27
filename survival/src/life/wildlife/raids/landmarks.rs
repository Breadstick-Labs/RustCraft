use super::*;

// The census chooses at most one home and one bell per resident. Worksites
// already have persistent career records, and player edits live in the world.
const LIMIT: usize = 2 * 256;

pub(super) fn meeting_place(block: Block) -> bool {
    block == Block::Bed
        || (block.is_bed_head() && !block.is_straw_bed())
        || block.bell_state().is_some()
}

fn local(center: Cell, site: Cell) -> bool {
    valid_center(site)
        && saved_cell(site[1])
        && section(center)
            .into_iter()
            .zip(section(site))
            .all(|(a, b)| a.abs_diff(b) <= 1)
}

impl Raid {
    pub(super) fn valid_landmarks(&self) -> bool {
        self.landmarks.len() <= LIMIT
            && self.landmarks.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && self.landmarks.iter().all(|&(p, id)| {
                local(self.center, p) && Block::from_state_id(id).is_some_and(meeting_place)
            })
    }

    // Keep still-unloaded evidence through partial surveys. It can only
    // defer a loss while a living resident independently claims this site.
    pub(super) fn remember(&mut self, village: &Village) {
        self.landmarks.extend_from_slice(&village.landmarks);
        self.landmarks.retain(|&(p, _)| local(self.center, p));
        self.landmarks.sort_unstable();
        self.landmarks.dedup();
        self.landmarks.truncate(LIMIT);
    }
}
