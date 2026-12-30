use super::*;

pub(in crate::life) fn has_station_data(b: Block) -> bool {
    b.is_furnace()
        || b.is_shulker_box()
        || matches!(
            b.launch_id(),
            23 | 25 | 54 | 239..=241 | 58 | 63 | 68 | 84 | 116 | 117 | 149 | 210 | 212 | 213 | 4250 | 4290 | 4257..=4272 | 4291 | 4293 | 4296..=4300 | 4327 | 4328 | 4354..=4366 | 4377 | 4378 | 4380
        )
}

impl Life {
    pub(in crate::life) fn drop_machine_contents(&mut self) {
        // Shifting a row of benches can leave an identical block under an
        // open window. Return the private input at the next validation.
        for p in self.machines.lost_supports() {
            self.windows.ids.remove(&p);
        }
        for (p, id, meta, count) in self.machines.take_spills() {
            self.drop_stack(center(p), Stack { id, meta, count });
        }
    }

    /// Reconcile a direct terrain write, e.g. when a dragon clears a cell.
    /// Calling twice must never create a second drop or roll new loot.
    pub fn reconcile_cell(&mut self, w: &mut World, p: Cell) {
        self.reconcile_station(p, at(w, p));
    }

    pub(in crate::life) fn release_shelf(&mut self, p: Cell, block: Block) {
        if self
            .furnishings
            .shelves
            .get(&p)
            .is_some_and(|s| s.id != block.launch_id())
            && let Some(shelf) = self.furnishings.shelves.remove(&p)
        {
            for stack in shelf.slots.into_iter().flatten() {
                self.drop_stack(center(p), stack);
            }
        }
    }

    pub(in crate::life) fn reconcile_station(&mut self, p: Cell, block: Block) {
        self.release_book(p, block);
        if self.automation.get(&p).is_some_and(|d| !d.matches(block))
            && let Some(device) = self.automation.remove(&p)
        {
            self.windows.ids.remove(&p);
            for stack in device.slots.into_iter().flatten() {
                self.drop_stack(center(p), stack);
            }
        }
        self.retire_earthen(p, block);
        self.release_shelf(p, block);
        self.machines.reconcile_storage(p, block);
        self.drop_machine_contents();
        // Windows without shared storage also expire on replacement.
        if block == Block::Air {
            self.windows.ids.remove(&p);
        }
        if !block.is_chest()
            && !block.is_barrel()
            && let Some(pair) = self.windows.pairs.remove(&p)
        {
            for cell in pair.into_iter().flatten() {
                self.windows.pairs.remove(&cell);
            }
        }
        if self.shulkers.contains(p) && !block.is_shulker_box() {
            self.windows.ids.remove(&p);
        }
        self.detach_shulker(p, block, p);
        if !block.is_chest()
            && !block.is_barrel()
            && !block.is_shulker_box()
            && let Some(store) = self.environment.chests.remove(&p)
        {
            self.windows.ids.remove(&p);
            for stack in store.into_iter().flatten() {
                self.drop_stack(center(p), stack);
            }
        }
        if !block.is_furnace()
            && let Some(i) = self.furnaces.iter().position(|v| v.0 == p)
        {
            self.windows.ids.remove(&p);
            let f = self.furnaces.swap_remove(i).1;
            self.release_furnace_xp(p);
            for stack in [f.input, f.fuel, f.output].into_iter().flatten() {
                self.drop_stack(center(p), stack);
            }
        }
        if block.launch_id() != 117
            && let Some(i) = self.brewing.iter().position(|v| v.0 == p)
        {
            self.windows.ids.remove(&p);
            let stand = self.brewing.swap_remove(i).1;
            for stack in stand.contents() {
                self.drop_stack(center(p), stack);
            }
        }
        if block.launch_id() != 210
            && let Some(store) = self.hoppers.retire(p)
        {
            self.windows.ids.remove(&p);
            for stack in store.into_iter().flatten() {
                self.drop_stack(center(p), stack);
            }
        }
        if self
            .furnishings
            .banners
            .get(&p)
            .is_some_and(|s| s.id != block.launch_id())
        {
            self.furnishings.banners.remove(&p);
        }
        if !block.is_sign() {
            self.furnishings.signs.remove(&p);
            self.furnishings.attachments.remove(&p);
        }
        if block != Block::Jukebox {
            self.playlists.remove(&p);
            if let Some(record) = self.furnishings.records.remove(&p) {
                self.drop_stack(center(p), Stack::one(record.disc));
            }
        }
    }

    // Existing saves may already have stale entries. Check the sparse terrain
    // overrides once on load, and before every step for active processors.
    // Do not load columns across the world just to check distant inventories.
    pub(in crate::life) fn check_storage(&mut self, w: &World) {
        let mut stale = Vec::new();
        if !self.checked_storage {
            self.checked_storage = true;
            self.earthen.check(w, &mut stale);
            for (&p, device) in &self.automation {
                let b = w.edited_block(p).unwrap_or(Block::Air);
                if !device.matches(b) {
                    stale.push((p, b));
                }
            }
            self.machines.check_storage(w);
            for p in self.library.positions() {
                let b = w.edited_block(p).unwrap_or(Block::Air);
                if !matches!(b.lectern_state(), Some((_, true, _))) {
                    stale.push((p, b));
                }
            }
            self.drop_machine_contents();
            for &p in self.environment.chests.keys() {
                // Viewers don't survive a reload. A previously active
                // trapped chest can leave a saved line powered below it.
                if w.loaded_block(p)
                    .or_else(|| w.edited_block(p))
                    .is_some_and(|b| b.launch_id() == 239)
                {
                    self.machines.trapped_chest_changed(p);
                }
                // Recover a silent jukebox under an existing chest in
                // worlds from before playlist positions were saved.
                if let Some(q) = playlists::jukebox_below(w, p) {
                    self.playlists.entry(q).or_default();
                }
                // An unedited structure chest is still a valid inventory.
                if let Some(b) = w.edited_block(p)
                    && !b.is_chest()
                    && !b.is_barrel()
                    && !b.is_shulker_box()
                {
                    stale.push((p, b));
                }
            }
            for (&p, shelf) in &self.furnishings.shelves {
                let b = w.edited_block(p).unwrap_or(Block::Air);
                if b.launch_id() != shelf.id {
                    stale.push((p, b));
                }
            }
            for (&p, s) in &self.furnishings.banners {
                let b = w.edited_block(p).unwrap_or(Block::Air);
                if b.launch_id() != s.id {
                    stale.push((p, b));
                }
            }
            for &p in self.furnishings.records.keys() {
                self.playlists.entry(p).or_default();
                if let Some(b) = w.edited_block(p)
                    && b != Block::Jukebox
                {
                    stale.push((p, b));
                }
            }
            for &p in self
                .furnishings
                .signs
                .keys()
                .chain(self.furnishings.attachments.keys())
            {
                if let Some(b) = w.edited_block(p)
                    && !b.is_sign()
                {
                    stale.push((p, b));
                }
            }
        }
        // Opening or automating a generated furnace also records its terrain override.
        for (p, _) in &self.furnaces {
            let b = w.edited_block(*p).unwrap_or(Block::Air);
            if !b.is_furnace() {
                stale.push((*p, b));
            }
        }
        for (p, _) in &self.brewing {
            let b = w.edited_block(*p).unwrap_or(Block::Air);
            if b.launch_id() != 117 {
                stale.push((*p, b));
            }
        }
        for (p, b) in stale {
            self.reconcile_station(p, b);
        }
    }
}
