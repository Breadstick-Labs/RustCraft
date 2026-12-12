use super::*;

impl Desktop {
    pub(super) fn edit_feedback(&mut self, cell: [i32; 3], before: Block, after: Block) {
        if before == after {
            return;
        }
        let placed = after != Block::Air;
        self.audio.edit(
            placed,
            if placed { after } else { before },
            self.prefs.sound,
        );
        if !placed && !before.is_fluid() {
            self.renderer
                .renderer
                .write()
                .callback_resources
                .get_mut::<TerrainGpu>()
                .unwrap()
                .break_block(cell, before, self.life.time);
        }
    }
    pub(super) fn advance_survival(&mut self, ctx: &egui::Context, moving: bool) {
        let p = self.player.feet;
        let locked = |a: &Explorer| {
            a.journey.ending == rustcraft_survival::encounter::Ending::Reading
                || a.vitals.health == 0
                || !matches!(a.station, Station::Closed)
        };
        let before = locked(&self.explorer);
        let was_alive = self.explorer.vitals.health > 0;
        if self.benchmark.as_ref().is_some_and(|b| b.crowd) {
            crate::benchmark::move_crowd(&mut self.life, p, self.player.yaw, self.tick);
        }
        self.life
            .tick_players(&mut self.world, [(&self.explorer, &self.player)]);
        self.life
            .tick_actor(&mut self.world, &mut self.explorer, p, moving);
        let hit = rustcraft_survival::placement::target(
            &mut self.world,
            &self.player,
            self.explorer.pack.items.belt[self.player.slot],
        );
        let aim = Aim {
            feet: p,
            direction: self.player.forward().to_array(),
            slot: self.player.slot,
            can_place: hit.is_some_and(|h| h.clear_of(&self.player)),
            hit: hit.map(|h| h.hit),
        };
        let cmd = self
            .command
            .take()
            .or_else(|| self.weapon_edges.pop_front())
            .or_else(|| std::mem::take(&mut self.use_pressed).then_some(Command::Use));
        let before_hit = aim
            .hit
            .map(|([x, y, z], _)| self.world.get(x, y, z))
            .unwrap_or(Block::Air);
        let result = self.life.act(
            &mut self.world,
            &mut self.explorer,
            aim,
            self.mine_held || matches!(cmd, Some(Command::Attack)),
            cmd,
        );
        for [x, _, z] in self.life.take_changes() {
            self.scene.invalidate(x, z);
        }
        if let Some(q) = result.changed {
            let after = self.world.get(q[0], q[1], q[2]);
            let before = if aim.hit.is_some_and(|(hit, _)| hit == q) || after == Block::Air {
                before_hit
            } else {
                Block::Air
            };
            self.edit_feedback(q, before, after);
            self.scene.invalidate(q[0], q[2]);
        }
        if let Some(q) = result.teleport {
            if matches!(cmd, Some(Command::Respawn)) {
                self.player = Player::in_world(&self.world);
            }
            self.player.relocate(q);
        }
        if self.explorer.vitals.health > 0
            && let Some(travel) = result.travel.or_else(|| {
                self.explorer
                    .journey
                    .contact(&mut self.world, self.player.feet)
            })
            && let Some(slot) = &mut self.slot
        {
            self.life.depart(&mut self.explorer, self.player.feet);
            let feet = slot.travel(&mut self.world, &mut self.life, &mut self.explorer, travel);
            self.player = Player::in_world(&self.world);
            self.player.feet = feet;
            self.scene = Scene::default();
            self.renderer
                .renderer
                .write()
                .callback_resources
                .get_mut::<TerrainGpu>()
                .unwrap()
                .clear();
        }
        if self.explorer.mode == rustcraft_survival::progress::Mode::Hardcore
            && self.explorer.vitals.health == 0
            && was_alive
        {
            self.finish_save();
            if let Some(slot) = &self.slot
                && let Err(e) = slot.mark_fallen()
            {
                self.error = e.to_string();
            }
            self.dirty = true;
            self.save();
            self.finish_save();
            self.menu = Menu::Fallen;
            self.capture(ctx, false);
        }
        if before != locked(&self.explorer) {
            self.capture(ctx, !locked(&self.explorer));
        }
        self.encounter = self.life.encounter.view(self.player.feet);
        self.furnishings = self.life.furnishings.view(p);
        let avatar = self.self_avatar();
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .unwrap()
            .update_peers(
                &self.renderer.device,
                &self.renderer.queue,
                avatar.as_slice(),
                &self.life.visible(p),
                (&self.encounter, &self.furnishings, self.life.time),
                &self.world,
            );
        self.dirty = true;
    }
}
