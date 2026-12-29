//! Local clock and presentation. Gameplay decisions live in rustcraft-net.
use super::{Desktop, Menu, input};
use eframe::egui;
use rustcraft_voxel::Block;

pub(super) use rustcraft_net::frame_ticks as ticks;

impl Desktop {
    pub(super) fn advance_private(
        &mut self,
        ctx: &egui::Context,
        dt: f32,
        frame: input::FrameInput,
    ) {
        self.saves.dirty |= frame.look != egui::Vec2::ZERO || frame.slot.is_some();
        // Build the edit hint against the frame the player clicked. A
        // tick boundary wraps elapsed before the mesh advances.
        let mut elapsed = self.elapsed;
        let steps = ticks(&mut elapsed, dt);
        let (controls, resume) = self.authoritative_input(&frame, steps == 0);
        self.elapsed = elapsed;
        let samples = frame
            .tap(controls)
            .into_iter()
            .chain(self.ordered_clicks(&frame, controls))
            .chain(resume);
        for sample in samples {
            let sequence = match self.embedded.as_mut().unwrap().submit(sample) {
                Ok(sequence) => sequence,
                Err(error) => {
                    self.error = error.to_string();
                    self.pause(ctx);
                    return;
                }
            };
            if let Some(open) = self
                .remote
                .pack
                .intent(&self.explorer, sample.command, sequence)
            {
                self.capture(ctx, !open);
            }
            self.predict_placement(sample, sequence);
            // Between ticks, show the first eligible crack and swing. The
            // next committed step is the source of all later progress.
            if steps == 0
                && matches!(
                    sample.command,
                    Some(rustcraft_survival::life::Command::Attack)
                )
            {
                self.predict_mining(sample, sequence);
            }
        }
        for step in 0..steps {
            if step > 0 && self.input.brushing {
                let repeat = rustcraft_net::Input {
                    command: Some(rustcraft_survival::life::Command::RepeatUse),
                    ..controls
                };
                if let Err(error) = self.embedded.as_mut().unwrap().submit(repeat) {
                    self.error = error.to_string();
                    self.pause(ctx);
                    return;
                }
            }
            self.embedded_tick(ctx);
            if self.menu != Menu::Play {
                break;
            }
        }
        self.preview_feet = if self.menu == Menu::Play {
            self.embedded.as_mut().and_then(|driver| {
                driver.frame_feet(&mut self.world, self.player, &self.explorer, self.elapsed)
            })
        } else {
            None
        };
        if self.saves.due() {
            self.save();
        }
    }

    pub(super) fn embedded_tick(&mut self, ctx: &egui::Context) {
        let start = self.player.feet;
        let mount = self.explorer.mount;
        if self.gameplay_audio() && self.audio.needs_wildlife_origin() {
            // Sample the saved state before advancing it. A resident that
            // ignites this tick must be distinguishable from a loaded fuse.
            let residents = self.life.visible(start);
            self.wildlife_sounds(&residents);
        }
        let dim = self.explorer.journey.dimension;
        let before = self.controls_locked();
        let alive = self.explorer.vitals.health > 0;
        let order = crate::audio::stonecutter::Order::active(&self.explorer);
        if self
            .benchmark
            .as_ref()
            .is_some_and(|b| b.route == crate::benchmark::Route::Crowd)
        {
            crate::benchmark::move_crowd(
                &mut self.life,
                start,
                self.player.yaw,
                self.tick.wrapping_add(super::play::STEPS_PER_TICK),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        let step_started = self.trace.as_ref().map(|_| std::time::Instant::now());
        let tick = self
            .slot
            .as_mut()
            .expect("embedded slot")
            .state(
                &mut self.world,
                &mut self.life,
                &mut self.player,
                &mut self.explorer,
            )
            .advance(self.embedded.as_mut().unwrap());
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(trace), Some(start)) = (&mut self.trace, step_started) {
            trace.simulation(start, tick.changes.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing() {
            self.chat
                .receive(&self.embedded.as_mut().unwrap().messages());
        }
        self.tick = self.tick.wrapping_add(super::play::STEPS_PER_TICK);
        self.saves.dirty |= self.player.feet != start;
        self.previous_feet = Some(start);
        if dim != self.explorer.journey.dimension {
            self.previous_feet = None;
            self.input.reset_commands();
            self.reset_scene();
        } else {
            self.scene.invalidate_tick(&tick, dim);
            if self.gameplay_audio() && self.prefs.sound > 0. {
                if let Some(bounce) = tick.effects.shelf_bounce {
                    self.audio.shelf_landing(bounce, self.prefs.sound);
                }
                let manual = tick
                    .actions
                    .iter()
                    .find(|a| rustcraft_net::Embedded::owner(a.id))
                    .and_then(|a| a.changed);
                self.audio.chorus_changes(
                    &self.world,
                    self.player.feet,
                    &tick.effects.changed_cells,
                    manual,
                    self.prefs.sound,
                );
            }
            for result in tick.actions {
                if !rustcraft_net::Embedded::owner(result.id) {
                    continue;
                }
                if result.teleport.is_some()
                    && !super::living::craft_step(
                        mount,
                        self.explorer.mount,
                        start,
                        self.player.feet,
                    )
                {
                    self.previous_feet = None;
                }
                if let Some(action) = result.field_action {
                    self.field_feedback(action);
                } else if let Some(cell) = result.changed {
                    let after = self.world.get(cell[0], cell[1], cell[2]);
                    let old = tick
                        .effects
                        .owner_hit
                        .filter(|(p, _)| *p == cell)
                        .map_or(Block::Air, |(_, b)| b);
                    if old == Block::Tnt
                        && after == Block::Air
                        && matches!(result.command, Some(rustcraft_survival::life::Command::Use))
                    {
                        self.audio.ignite(self.prefs.sound);
                    } else if (old.campfire_lit() && after.is_waterlogged())
                        || !self.explorer.interaction.sounded_use(self.life.time)
                    {
                        self.edit_feedback(cell, old, after);
                    }
                }
            }
            if self.previous_feet.is_some() {
                self.footsteps(u64::from(super::play::STEPS_PER_TICK));
                self.stride.advance(
                    start,
                    self.player.feet,
                    self.player.grounded()
                        && !self.explorer.flying
                        && self.explorer.mount.is_none(),
                );
            }
            if let Some(order) = order
                && self.gameplay_audio()
            {
                self.audio
                    .cutter_result(order, &self.explorer, self.prefs.sound);
            }
            if !self.life.blasts().is_empty() {
                self.blast_feedback(
                    self.life.time.saturating_sub(1),
                    &self.life.blast_effects(self.player.feet),
                );
            }
        }
        let reset = self.remote.owner_reset(tick.effects.owner_resolution.epoch);
        if reset
            || self
                .remote
                .pack
                .retire(&self.explorer, tick.effects.owner_resolution.through)
        {
            self.input.discard_gestures(
                !reset && self.explorer.station == rustcraft_survival::life::Station::Pack,
            );
            self.palette.cancel_drag();
        }
        self.present_survival(ctx, before, alive, self.player.feet);
        #[cfg(feature = "interaction-trace")]
        self.remote.placements.trace_outcome(
            tick.effects.owner_resolution.through,
            tick.effects.owner_placement,
        );
        self.remote.owner_step(
            tick.effects.owner_resolution,
            &mut self.world,
            &self.explorer,
        );
    }
}

#[test]
fn one_second_of_draws_and_a_stall_use_the_same_capped_clock() {
    for fps in [30, 60, 120, 144] {
        let mut time = 0.;
        let count: u32 = (0..fps).map(|_| ticks(&mut time, 1. / fps as f32)).sum();
        assert_eq!(count, 20, "{fps}");
        assert_eq!(ticks(&mut time, 4.), 2);
        assert_eq!(ticks(&mut time, 0.), 0);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn offline_owner_reopens_on_the_same_slot_and_clock() -> anyhow::Result<()> {
    use crate::slots::Slot;
    use rustcraft_net::Input;
    use rustcraft_survival::{Stack, life::Command};
    let root = tempfile::tempdir()?;
    let (mut slot, mut world) = Slot::create(root.path(), "Old solo".into(), 73)?;
    let path = crate::slots::list(root.path())?[0].0.clone();
    slot.info.explorer.owner = 971;
    slot.info.explorer.pack.items.belt[4] = Some(Stack::one(264));
    world.set(1, 111, 2, Block::Stone);
    slot.save(&world)?;
    drop(slot);
    let (mut slot, mut world) = Slot::open(path.clone())?;
    assert!(Slot::open(path.clone()).is_err());
    let mut life = slot.info.life.clone();
    let mut actor = slot.info.explorer.clone();
    let mut player = slot.info.player;
    // Restore live slot data newer than the last checkpoint.
    life.time += 137;
    actor.pack.items.belt[5] = Some(Stack::one(12));
    player.slot = 5;
    world.set(-17, 89, 3, Block::Stone);
    let before = life.time;
    let feet = player.feet;
    let mut driver = slot.attach(&mut world, &mut life, &mut player, &mut actor)?;
    assert_eq!(player.feet, feet);
    assert_eq!(player.slot, 5);
    assert_eq!(actor.owner, 971);
    let mut state = slot.state(&mut world, &mut life, &mut player, &mut actor);
    driver.submit(Input {
        command: Some(Command::Inventory),
        jump: true,
        ..Default::default()
    })?;
    driver.suspend();
    assert_eq!(state.life.time, before);
    state.advance(&mut driver);
    assert!(matches!(
        state.explorer.station,
        rustcraft_survival::life::Station::Closed
    ));
    slot.info.life = life;
    slot.info.player = player;
    slot.info.explorer = actor;
    slot.save(&world)?;
    drop(slot);
    let (slot, mut world) = Slot::open(path)?;
    assert_eq!(slot.info.life.time, before + 1);
    assert_eq!(slot.info.explorer.owner, 971);
    assert_eq!(slot.info.explorer.pack.items.belt[4], Some(Stack::one(264)));
    assert_eq!(world.get(1, 111, 2), Block::Stone);
    assert_eq!(world.get(-17, 89, 3), Block::Stone);
    assert_eq!(slot.info.explorer.pack.items.belt[5], Some(Stack::one(12)));
    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
#[ignore = "Local timing probe. Run with --ignored --nocapture on an idle machine"]
fn compare_local_ticks() -> anyhow::Result<()> {
    use crate::slots::Slot;
    use std::time::Instant;
    for fps in [30, 60, 120, 144] {
        let root = tempfile::tempdir()?;
        let (mut slot, mut world) = Slot::create(root.path(), "Timing".into(), 77)?;
        let mut actor = slot.info.explorer.clone();
        let mut player = slot.info.player;
        let mut life = slot.info.life.clone();
        let mut elapsed = 0.;
        let mut driver = slot.attach(&mut world, &mut life, &mut player, &mut actor)?;
        let start = Instant::now();
        let mut longest = std::time::Duration::ZERO;
        for _ in 0..5 * fps {
            let draw = Instant::now();
            driver.submit(rustcraft_net::Input {
                yaw: player.yaw,
                pitch: player.pitch,
                ..Default::default()
            })?;
            for _ in 0..ticks(&mut elapsed, 1. / fps as f32) {
                slot.state(&mut world, &mut life, &mut player, &mut actor)
                    .advance(&mut driver);
            }
            if elapsed > 1e-7 {
                std::hint::black_box(driver.frame_feet(&mut world, player, &actor, elapsed));
            }
            longest = longest.max(draw.elapsed());
        }
        let cpu = start.elapsed();
        let rss = memory_stats::memory_stats().map(|m| m.physical_mem);
        assert_eq!(life.time, 100);
        slot.info.life = life;
        slot.info.player = player;
        slot.info.explorer = actor;
        let start = Instant::now();
        slot.save(&world)?;
        eprintln!(
            "fps={fps} 100ticks={cpu:?} longest_update={longest:?} rss={rss:?} save={:?}",
            start.elapsed()
        );
    }
    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
#[ignore = "Emit a native portal checkpoint for the opt-in browser test"]
fn browser_portal_fixture() -> anyhow::Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let root = tempfile::tempdir()?;
    let (mut slot, mut world) = crate::slots::Slot::create(root.path(), "Portal".into(), 79)?;
    slot.info.player.relocate([0.5, 119., 0.5]);
    slot.info.explorer.owner = 827;
    slot.info.explorer.pack.items.belt[5] = Some(rustcraft_survival::Stack::one(264));
    world.set(0, 118, 0, Block::Stone);
    world.set(0, 119, 0, Block::EndPortal);
    let mut terrain = Vec::new();
    world.snapshot().write_to(&mut terrain)?;
    let record =
        serde_json::json!({"info":slot.info, "terrain":STANDARD.encode(terrain), "others":{}});
    std::fs::write(
        std::env::var("RUSTCRAFT_TEST_PORTAL")?,
        serde_json::to_vec(&record)?,
    )?;
    Ok(())
}
