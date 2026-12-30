//! A single chest above a jukebox feeds its tray in slot order. Use the
//! ordinary station inventory so viewers, hoppers and golems all see one swap.
use super::*;
use crate::furnishings::Record;

pub(super) fn jukebox_below(w: &World, [x, y, z]: Cell) -> Option<Cell> {
    let p = [x, y.checked_sub(1)?, z];
    (w.loaded_block(p).or_else(|| w.edited_block(p)) == Some(Block::Jukebox)).then_some(p)
}

impl Life {
    fn playlist_chest(&self, w: &World, [x, y, z]: Cell) -> Option<Cell> {
        let q = [x, y.checked_add(1)?, z];
        let b = w.loaded_block(q)?;
        // Old, unposed chests can form pairs through adjacency. Explicit
        // halves stay ineligible even while the other column is unloaded.
        if !matches!(b.launch_id(), 54 | 239 | 241)
            || b.chest_side() != 0
            || self.loaded_chest_halves(w, q, b)?[1].is_some()
        {
            return None;
        }
        Some(q)
    }

    fn advance_playlist(&mut self, w: &mut World, p: Cell, chest: Cell) {
        if !self.environment.chests.contains_key(&chest) {
            self.prepare_storage(w, chest);
        }
        let Some(slots) = self.environment.chests.get_mut(&chest) else {
            return;
        };
        let cursor = self.playlists.entry(p).or_default();
        let start = cursor.map_or(0, |slot| {
            (usize::from(slot).min(slots.len()) + 1) % slots.len()
        });
        let next = (start..slots.len()).chain(0..start).find_map(|i| {
            let s = slots[i]?;
            (Record::DISCS.contains(&s.id) && s == Stack::one(s.id)).then_some((i, s.id))
        });
        if let Some((slot, disc)) = next {
            let previous = self.furnishings.records.insert(
                p,
                Record {
                    disc,
                    started: self.time,
                },
            );
            slots[slot] = previous.map(|r| Stack::one(r.disc));
            *cursor = Some(slot as u8);
            if previous.is_none() {
                self.machines.jukebox_record_changed(w, p, self.time, true);
            }
        } else {
            // Only the disc in the tray remains. With a playlist chest it
            // loops, otherwise the ordinary hopper release time applies.
            *cursor = None;
            if let Some(current) = self.furnishings.records.get_mut(&p) {
                current.started = self.time;
            }
        }
    }

    pub(in crate::life) fn eject_record(&mut self, w: &mut World, p: Cell) {
        let Some(record) = self.furnishings.records.remove(&p) else {
            return;
        };
        self.machines.jukebox_record_changed(w, p, self.time, false);
        let chest = self.playlist_chest(w, p);
        let mut drop = center(p);
        drop[1] = p[1] as f32 + if chest.is_some() { 2.2 } else { 1.01 };
        self.drop_stack(drop, Stack::one(record.disc));
        if let Some(q) = chest {
            self.advance_playlist(w, p, q);
        }
    }

    /// Run once per world tick before hopper extraction, even without a
    /// listener. A pending swap never loads terrain on behalf of a jukebox.
    pub(in crate::life) fn tick_playlists(&mut self, w: &mut World) {
        if !self.checked_storage {
            // Old saves predate playlist cursors. Also recheck saved loads
            // if a record expired on the very first tick after a reload.
            for &p in self.furnishings.records.keys() {
                self.playlists.entry(p).or_default();
                self.machines.neighbor_change(p);
            }
        }
        let mut ready = Vec::new();
        for &p in self.playlists.keys() {
            let playing = self
                .furnishings
                .records
                .get(&p)
                .is_some_and(|r| r.playing(self.time));
            if !playing
                && w.loaded_block(p) == Some(Block::Jukebox)
                && let Some(q) = self.playlist_chest(w, p)
            {
                ready.push((p, q));
            } else {
                self.machines.jukebox_playback(w, p, playing);
            }
        }
        for (p, q) in ready {
            self.advance_playlist(w, p, q);
            self.machines.jukebox_playback(
                w,
                p,
                self.furnishings
                    .records
                    .get(&p)
                    .is_some_and(|r| r.playing(self.time)),
            );
        }
    }
}
