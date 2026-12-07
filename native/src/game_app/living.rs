use super::*;

impl Desktop {
    pub(super) fn advance_survival(&mut self, ctx: &egui::Context, moving: bool) {
        let p = self.player.feet;
        let locked = |a: &Explorer| {
            a.journey.ending == rustcraft_survival::encounter::Ending::Reading
                || a.vitals.health == 0
                || !matches!(a.station, Station::Closed)
        };
        let before = locked(&self.explorer);
        let was_alive = self.explorer.vitals.health > 0;
        self.life.tick(&mut self.world, &[p]);
        self.life
            .tick_actor(&mut self.world, &mut self.explorer, p, moving);
        let hit = self.player.target_with_bucket(
            &mut self.world,
            self.explorer.pack.items.belt[self.player.slot]
                .is_some_and(|s| matches!(s.id, 325 | 374)),
        );
        let aim = Aim {
            feet: p,
            direction: self.player.forward().to_array(),
            slot: self.player.slot,
            can_place: hit
                .as_ref()
                .is_some_and(|h| !self.player.overlaps(h.previous)),
            hit: hit.map(|h| (h.cell.to_array(), h.previous.to_array())),
        };
        let cmd = self
            .command
            .take()
            .or_else(|| self.weapon_edges.pop_front())
            .or_else(|| std::mem::take(&mut self.use_pressed).then_some(Command::Use));
        let result = self.life.act(
            &mut self.world,
            &mut self.explorer,
            aim,
            self.mine_held,
            cmd,
        );
        for [x, _, z] in self.life.take_changes() {
            self.scene.invalidate(x, z);
        }
        if let Some(q) = result.changed {
            self.audio.edit(
                self.world.get(q[0], q[1], q[2]) != rustcraft_voxel::Block::Air,
                self.prefs.sound,
            );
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
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .unwrap()
            .update_peers(
                &self.renderer.device,
                &self.renderer.queue,
                &self.self_avatar().into_iter().collect::<Vec<_>>(),
                &self.life.visible(p),
                (&self.encounter, &self.furnishings, self.life.time),
                self.world.seed(),
            );
        self.dirty = true;
    }
}
