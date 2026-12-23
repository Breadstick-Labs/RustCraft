//! Local clock and presentation. Gameplay decisions live in rustcraft-net.
use super::{Desktop, Menu, input};
use eframe::egui;
use rustcraft_voxel::Block;

pub(super) fn enabled(_prefs: &crate::preferences::Preferences) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var_os("RUSTCRAFT_INTEGRATED_SERVER")
            .map_or(_prefs.integrated_server, |s| s == "1")
    }
    #[cfg(target_arch = "wasm32")]
    {
        option_env!("RUSTCRAFT_INTEGRATED_SERVER") == Some("1")
    }
}

pub(super) fn ticks(elapsed: &mut f32, dt: f32) -> u32 {
    let step = rustcraft_net::TICK_DURATION.as_secs_f32();
    *elapsed += dt.clamp(0., 0.1);
    let count = ((*elapsed + 1e-7) / step).floor() as u32;
    *elapsed = (*elapsed - count as f32 * step).max(0.);
    count
}

impl Desktop {
    pub(super) fn advance_embedded(
        &mut self,
        ctx: &egui::Context,
        dt: f32,
        mut frame: input::FrameInput,
    ) {
        self.saves.dirty |= frame.look != egui::Vec2::ZERO || frame.slot.is_some();
        (frame.walk, frame.jump) = self.input.physics_input(frame.walk, frame.jump);
        let steps = ticks(&mut self.elapsed, dt);
        let (controls, _) = self.authoritative_input(frame, steps == 0);
        if let Err(error) = self.embedded.as_mut().unwrap().submit(controls) {
            self.error = error.to_string();
            self.pause(ctx);
            return;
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
        self.preview_feet = if self.menu == Menu::Play && self.elapsed > 1e-7 {
            self.embedded.as_ref().and_then(|driver| {
                driver.preview_feet(&mut self.world, self.player, &self.explorer)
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
        let dim = self.explorer.journey.dimension;
        let before = input::locked(&self.explorer);
        let alive = self.explorer.vitals.health > 0;
        let order = crate::audio::stonecutter::Order::active(&self.explorer);
        let hit = self
            .aimed_block()
            .map(|h| h.hit.0)
            .map(|[x, y, z]| ([x, y, z], self.world.get(x, y, z)));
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
        if self.sharing() {
            self.chat
                .receive(&self.embedded.as_mut().unwrap().messages());
        }
        self.tick = self.tick.wrapping_add(super::play::STEPS_PER_TICK);
        self.previous_feet = Some(start);
        if dim != self.explorer.journey.dimension {
            self.previous_feet = None;
            self.input.reset_commands();
            self.reset_scene();
        } else {
            for change in tick.changes {
                if change.dimension == dim {
                    self.scene.invalidate_column(change.chunk);
                }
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
                    let old = hit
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
        self.present_survival(ctx, before, alive, self.player.feet);
    }
}

#[test]
fn one_second_of_draws_and_a_stall_use_the_same_capped_clock() {
    for fps in [30, 60, 144] {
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
    // Simulate pressing Invite after play, with a stale checkpoint.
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
    use rustcraft_survival::life::Aim;
    use std::time::Instant;
    for fps in [30, 60, 144] {
        for embedded in [false, true] {
            let root = tempfile::tempdir()?;
            let (mut slot, mut world) = Slot::create(root.path(), "Timing".into(), 77)?;
            let mut actor = slot.info.explorer.clone();
            let mut player = slot.info.player;
            let mut life = slot.info.life.clone();
            let mut elapsed = 0.;
            let mut steps = 0;
            let mut driver = if embedded {
                Some(
                    slot.state(&mut world, &mut life, &mut player, &mut actor)
                        .open()?,
                )
            } else {
                None
            };
            let start = Instant::now();
            let mut longest = std::time::Duration::ZERO;
            for _ in 0..5 * fps {
                let draw = Instant::now();
                if let Some(driver) = &mut driver {
                    driver.submit(rustcraft_net::Input {
                        yaw: player.yaw,
                        pitch: player.pitch,
                        ..Default::default()
                    })?;
                    for _ in 0..ticks(&mut elapsed, 1. / fps as f32) {
                        slot.state(&mut world, &mut life, &mut player, &mut actor)
                            .advance(driver);
                    }
                    if elapsed > 1e-7 {
                        std::hint::black_box(driver.preview_feet(&mut world, player, &actor));
                    }
                } else {
                    elapsed += 1. / fps as f32;
                    while elapsed >= super::play::PHYSICS_STEP - 1e-7 {
                        elapsed = (elapsed - super::play::PHYSICS_STEP).max(0.);
                        actor
                            .move_player(&mut world, &mut player, [0., 0.], false, false, false)
                            .apply(&mut actor);
                        steps += 1;
                        if steps % 3 == 0 {
                            life.tick_players(&mut world, [(&actor, &player)]);
                            player.apply_push(&world);
                            life.tick_avatar(&mut world, &mut actor, &mut player, false);
                            let target = rustcraft_survival::placement::target(
                                &mut world,
                                &player,
                                actor.pack.items.belt[player.slot],
                            );
                            let aim = Aim {
                                feet: player.feet,
                                direction: player.forward().to_array(),
                                slot: player.slot,
                                hit: target.map(|h| h.hit),
                                can_place: target.is_some_and(|h| h.clear_of(&player)),
                            };
                            life.act_from(&mut world, &mut actor, aim, false, None, Some(&player));
                        }
                    }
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
                "fps={fps} embedded={embedded} 100ticks={cpu:?} longest_update={longest:?} rss={rss:?} save={:?}",
                start.elapsed()
            );
        }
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
