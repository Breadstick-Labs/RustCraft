use super::*;

pub(super) fn igniter(id: u16) -> bool {
    matches!(id, 259 | 385)
}

impl Explorer {
    /// Settle a successful ignition once, after the target accepts the use.
    pub(super) fn finish_ignition(&mut self, slot: usize, time: u64) {
        let hand = &mut self.pack.items.belt[slot];
        let Some(item) = *hand else { return };
        let sound = match item.id {
            259 => ActionSound::FlintAndSteel,
            385 => ActionSound::FireCharge,
            _ => return,
        };
        if self.mode != crate::progress::Mode::Creative {
            if item.id == 259 {
                crate::use_tool(hand, time);
            } else {
                consume(hand);
            }
        }
        self.interaction.last_sound = Some((time, sound));
        self.journal.use_item(item.id);
    }
}

#[cfg(test)]
mod tests;
