//! Advance a local survival tick and forward world changes to the UI.
use super::{Desktop, Menu, input};
use crate::{controller::Player, renderer::TerrainGpu};
use eframe::egui;
use rustcraft_survival::life::{Aim, Collection, Command, FieldAction, Ride};
use rustcraft_voxel::Block;

// Fleet corrections share the relocation channel with respawns and
// dismounts. Keep history only within a single continuous ticket.
pub(super) fn craft_step(from: Option<Ride>, to: Option<Ride>, a: [f32; 3], b: [f32; 3]) -> bool {
    // Blue ice reaches 40/11 blocks per tick, plus the seat turn.
    let delta = glam::Vec3::from(a) - glam::Vec3::from(b);
    matches!((from, to), (Some(Ride::Craft(x)), Some(Ride::Craft(y))) if x == y)
        && delta.x.hypot(delta.z) <= 4.5
        && delta.y.abs() <= 1.
}

// For edit feedback a water source left in a broken scaffold's cell
// means the cane was removed. The water itself was already there.
pub(super) fn mined(before: Block, after: Block) -> bool {
    before != after
        && (after == Block::Air
            || after == Block::Water && matches!(before.scaffolding(), Some((_, _, true))))
}

#[test]
fn scaffold_mining_keeps_the_break_cue_when_the_water_remains() {
    let wet = Block::scaffold(2, true, true);
    assert!(mined(wet, Block::Water));
    assert!(mined(Block::Scaffolding, Block::Air));
    assert!(!mined(Block::Scaffolding, Block::Water));
    assert!(!mined(Block::Water, wet));
    assert!(!mined(wet, Block::scaffold(3, true, true)));
}

impl Desktop {
    pub(super) fn collections(&mut self, previous: u64, events: &[Collection]) {
        if events.is_empty() {
            return;
        }
        let now = self.life.time;
        let feet = self.player.feet;
        if self.gameplay_audio() {
            self.audio
                .collections(events, previous, now, feet, self.prefs.sound);
        }
        let mut renderer = self.renderer.renderer.write();
        let terrain = renderer
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized");
        for event in events.iter().take(Collection::LIMIT) {
            if event.confirmed(previous, now, feet) {
                terrain.collect(now, *event);
            }
        }
    }

    pub(super) fn action_sounds(
        &mut self,
        previous: u64,
        peers: &[rustcraft_net::Peer],
        newest: bool,
    ) {
        let playing =
            matches!(self.menu, Menu::Play) && self.benchmark.is_none() && self.smoke.is_none();
        let now = self.life.time;
        let gain = self.prefs.sound;
        let feet = self.player.feet;
        // Overlapping replies in one poll carry the same note history.
        // Schedule it once, keeping the spacing between missed ticks.
        if newest {
            self.chime.update(
                &mut self.audio,
                &self.life.notes,
                now,
                feet,
                if playing { gain } else { 0. },
                &self.world,
            );
        }
        if !playing {
            return;
        }
        self.audio.campfires(&self.world, feet, previous, now, gain);
        self.audio.canopy(&self.world, feet, previous, now, gain);
        self.audio.fireflies(
            &self.world,
            feet,
            previous,
            now,
            self.life.world_time(),
            gain,
        );
        let local = (self.explorer.interaction.gesture(now), 0.);
        // Only a confirmed stroke lifts grains. The shared swish is also
        // used for dyes, so check both tool and target before adding grit.
        if matches!(
            local.0.audible(previous, now, 0.),
            Some((rustcraft_survival::life::ActionSound::Brush, _))
        ) && self.explorer.pack.items.belt[self.player.slot].is_some_and(|s| s.id == 679)
            && let Some(target) = self.aimed_block()
            && let Some(block) = self.world.loaded_block(target.hit.0)
            && (block.dusted().is_some() || matches!(block, Block::Sand | Block::Gravel))
        {
            if block.dusted().is_some() {
                self.audio.mine(block, gain * 0.56);
            } else {
                self.audio.edit(false, block, gain * 0.65);
            }
            let (cell, adjacent) = target.hit;
            let point = std::array::from_fn(|i| {
                cell[i] as f32 + 0.5 + (adjacent[i] - cell[i]) as f32 * 0.56
            });
            self.chips(cell, block, point);
        }
        let nearby = peers.iter().map(|peer| {
            let distance = glam::Vec3::from(feet).distance(peer.feet.into());
            (peer.gesture, distance)
        });
        self.audio
            .gestures(std::iter::once(local).chain(nearby), previous, now, gain);
    }

    pub(super) fn blast_feedback(&mut self, previous: u64, effects: &[(u64, [i32; 3])]) {
        let mut volume = 0_f32;
        // Network snapshots overlap. Present each event only on the first
        // frame past its tick, with one sound for simultaneous events.
        for &(tick, cell) in effects.iter().take(32) {
            if tick <= previous || tick > self.life.time || self.life.time - tick >= 10 {
                continue;
            }
            let at = glam::Vec3::from(cell.map(|n| n as f32 + 0.5));
            let distance = at.distance(self.player.feet.into());
            if distance >= 48. {
                continue;
            }
            volume = volume.max(1. - distance / 48.);
            self.renderer
                .renderer
                .write()
                .callback_resources
                .get_mut::<TerrainGpu>()
                .expect("GPU initialized")
                .blast_effect(cell, self.life.time);
        }
        if volume > 0. {
            self.audio.blast(self.prefs.sound * volume);
        }
    }

    pub(super) fn field_feedback(&mut self, action: FieldAction) {
        self.audio.field(action, self.prefs.sound);
        if let FieldAction::BreakIce(cell) = action {
            self.break_effect(cell, Block::Ice);
        }
    }

    pub(super) fn edit_feedback(&mut self, cell: [i32; 3], before: Block, after: Block) {
        if before == after || self.audio.statue_pose(before, after, self.prefs.sound) {
            return;
        }
        if mined(before, after) {
            self.audio.edit(false, before, self.prefs.sound);
            self.break_effect(cell, before);
            return;
        }
        if before.is_campfire() && after.is_campfire() {
            self.audio.campfire_change(before, after, self.prefs.sound);
            return;
        }
        self.audio.block_change(before, after, self.prefs.sound);
    }

    pub(super) fn break_effect(&mut self, cell: [i32; 3], before: Block) {
        if !before.is_fluid() {
            self.renderer
                .renderer
                .write()
                .callback_resources
                .get_mut::<TerrainGpu>()
                .expect("GPU initialized")
                .block_effect(cell, before, self.life.time, None, &self.world);
        }
    }

    /// Trigger small chips and a quieter material tap only for a confirmed
    /// mining target. Use simulation ticks so frame rate cannot change cadence.
    pub(super) fn mining_feedback(&mut self, target: Option<[i32; 3]>) {
        let Some(cell) = target.filter(|_| self.input.mine_held && self.explorer.progress > 0.)
        else {
            self.input.last_dig = None;
            return;
        };
        let tick = self.life.time;
        if self
            .input
            .last_dig
            .is_some_and(|(last, time)| last == cell && tick.saturating_sub(time) < 4)
        {
            return;
        }
        let eye = self.explorer.aiming_player(&self.player).eye();
        let dir = self.player.forward();
        let Some(d) = rustcraft_voxel::player::surface_distance(
            &mut self.world,
            cell,
            eye.to_array(),
            dir.to_array(),
        ) else {
            return;
        };
        let [x, y, z] = cell;
        let block = self.world.get(x, y, z);
        self.input.last_dig = Some((cell, tick));
        self.audio.mine(block, self.prefs.sound);
        let point = (eye + dir * (d - 0.075)).to_array();
        self.chips(cell, block, point);
    }

    fn chips(&mut self, cell: [i32; 3], block: Block, point: [f32; 3]) {
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized")
            .block_effect(cell, block, self.life.time, Some(point), &self.world);
    }

    pub(super) fn advance_survival(&mut self, ctx: &egui::Context, moving: bool) {
        let p = self.player.feet;
        let before = input::locked(&self.explorer);
        let was_alive = self.explorer.vitals.health > 0;
        let mount = self.explorer.mount;
        if self
            .benchmark
            .as_ref()
            .is_some_and(|b| b.route == crate::benchmark::Route::Crowd)
        {
            crate::benchmark::move_crowd(&mut self.life, p, self.player.yaw, self.tick);
        }
        self.life
            .tick_players(&mut self.world, [(&self.explorer, &self.player)]);
        self.player.apply_push(&self.world);
        if self.player.feet != p {
            self.previous_feet = None;
        }
        let p = self.player.feet;
        self.life.tick_avatar(
            &mut self.world,
            &mut self.explorer,
            &mut self.player,
            moving,
        );
        let hit = rustcraft_survival::placement::target(
            &mut self.world,
            &self.explorer.aiming_player(&self.player),
            self.explorer.pack.items.belt[self.player.slot],
        );
        let aim = Aim {
            feet: p,
            direction: self.player.forward().to_array(),
            slot: self.player.slot,
            can_place: hit.is_some_and(|h| h.clear_of(&self.player)),
            hit: hit.map(|h| h.hit),
        };
        let cmd = if self.input.descend
            && self.explorer.station == rustcraft_survival::life::Station::Closed
            && matches!(self.explorer.mount, Some(Ride::Horse(_)))
        {
            self.input.cancel_use();
            Some(Command::Dismount)
        } else {
            self.input.next_command()
        };
        let before_hit = aim
            .hit
            .map(|([x, y, z], _)| self.world.get(x, y, z))
            .unwrap_or(Block::Air);
        let order = crate::audio::stonecutter::Order::active(&self.explorer);
        let result = self.life.operator_action(
            &mut self.world,
            &mut self.explorer,
            aim,
            self.input.mine_held || matches!(cmd, Some(Command::Attack)),
            cmd,
            &self.player,
        );
        if !self.life.blasts().is_empty() {
            self.blast_feedback(
                self.life.time.saturating_sub(1),
                &self.life.blast_effects(p),
            );
        }
        if let Some(order) = order
            && self.gameplay_audio()
        {
            self.audio
                .cutter_result(order, &self.explorer, self.prefs.sound);
        }
        let changes = self.life.take_changes();
        for &[x, _, z] in &changes {
            self.scene.invalidate(x, z);
        }
        if self.gameplay_audio() && self.prefs.sound > 0. {
            self.audio.chorus_changes(
                &self.world,
                self.player.feet,
                &changes,
                result.changed,
                self.prefs.sound,
            );
        }
        // A sign can change ink without changing the terrain mesh.
        if let Some(action) = result.field_action {
            self.field_feedback(action);
        } else if let Some(q) = result.changed {
            let after = self.world.get(q[0], q[1], q[2]);
            let before = if aim.hit.is_some_and(|(hit, _)| hit == q) || after == Block::Air {
                before_hit
            } else {
                Block::Air
            };
            if before == Block::Tnt && after == Block::Air && matches!(cmd, Some(Command::Use)) {
                self.audio.ignite(self.prefs.sound);
            } else if (before.campfire_lit() && after.is_waterlogged())
                || !self.explorer.interaction.sounded_use(self.life.time)
            {
                self.edit_feedback(q, before, after);
            }
        }
        if let Some(q) = result.changed {
            self.scene.invalidate(q[0], q[2]);
        }
        if let Some(q) = result.teleport {
            if !craft_step(mount, self.explorer.mount, p, q)
                || matches!(cmd, Some(Command::Respawn))
            {
                self.previous_feet = None;
            }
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
            self.life
                .depart_world(&mut self.world, &mut self.explorer, self.player.feet);
            let feet = slot.travel(&mut self.world, &mut self.life, &mut self.explorer, travel);
            if result.travel.is_some() && matches!(cmd, Some(Command::Respawn)) {
                self.player = Player::in_world(&self.world);
            }
            self.player.relocate(feet);
            self.player.sneaking = false;
            self.input.reset_commands();
            self.reset_scene();
        }
        self.present_survival(ctx, before, was_alive, p);
    }

    pub(super) fn present_survival(
        &mut self,
        ctx: &egui::Context,
        before: bool,
        was_alive: bool,
        p: [f32; 3],
    ) {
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
            self.saves.dirty = true;
            self.save();
            self.finish_save();
            self.menu = Menu::Fallen;
            self.capture(ctx, false);
        }
        if before != input::locked(&self.explorer) {
            self.capture(ctx, !input::locked(&self.explorer));
        }
        self.encounter = self.life.encounter.view(self.player.feet);
        self.furnishings = self.life.furnishing_view(&self.world, p, &self.explorer);
        let previous = self.life.time.saturating_sub(1);
        self.collections(
            previous,
            &self.life.collections(&self.explorer, self.player.feet),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let mut peers = self
            .embedded
            .as_mut()
            .map(|driver| driver.take_peers())
            .unwrap_or_default();
        #[cfg(target_arch = "wasm32")]
        let mut peers = Vec::new();
        self.action_sounds(previous, &peers, true);
        if self.gameplay_audio() {
            self.audio.brewing(
                &self.life.brewing_view(&self.explorer, self.player.feet),
                previous,
                self.life.time,
                self.player.feet,
                self.prefs.sound,
            );
            self.audio.devices(
                self.life
                    .machines
                    .audible_devices(self.life.time, self.player.feet),
                previous,
                self.life.time,
                self.player.feet,
                self.prefs.sound,
            );
        }
        self.mining_feedback(self.explorer.mining_cell());
        peers.extend(self.self_avatar());

        let entities = self.life.visible(p);
        self.wildlife_sounds(&entities);
        self.upload_actors(&peers, &entities);
        self.saves.dirty = true;
    }
}

#[test]
fn only_a_continuous_craft_correction_keeps_the_motion_history() {
    let ride = Some(Ride::Craft(8));
    let start = [1., 70., 2.];
    let stop = [1.4, 70.4, 2.];
    assert!(craft_step(ride, ride, start, stop));
    assert!(craft_step(ride, ride, start, [4.64, 70., 2.]));
    assert!(!craft_step(ride, ride, start, [1., 72., 2.]));
    assert!(!craft_step(ride, ride, start, [8., 70., 2.]));
    for other in [
        None,
        Some(Ride::Pig(8)),
        Some(Ride::Horse(8)),
        Some(Ride::Craft(9)),
    ] {
        assert!(!craft_step(ride, other, start, stop));
        assert!(!craft_step(other, ride, start, stop));
    }
}
