//! Controlled raw input for a disposable diagnostic fixture.
use super::{Desktop, Menu};
use crate::interaction::{mark, now};
use eframe::egui::{Context, Event, Key, PointerButton, RawInput};
use rustcraft_voxel::Block;

#[derive(Default)]
pub(super) struct Trial {
    last_report: u64,
    ready_at: Option<u64>,
    pressed: u64,
    index: u64,
    released: bool,
    finished: bool,
    #[cfg(not(target_arch = "wasm32"))]
    walk: usize,
    #[cfg(target_arch = "wasm32")]
    bridge: bool,
    #[cfg(target_arch = "wasm32")]
    friend: i32,
    #[cfg(target_arch = "wasm32")]
    grounded: bool,
}
fn edge(action: u64, pressed: bool) -> Event {
    if action <= 2 {
        Event::PointerButton {
            pos: eframe::egui::pos2(320., 240.),
            button: if action == 1 {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            },
            pressed,
            modifiers: Default::default(),
        }
    } else {
        Event::Key {
            key: Key::E,
            physical_key: Some(Key::E),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        }
    }
}
impl Desktop {
    pub(super) fn trial_input(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.trial.finished {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("RUSTCRAFT_INTERACTION_TRACE").is_none() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if self.menu == Menu::Title
            && let Some(addr) = crate::web::get("trace-server")
        {
            self.menu = Menu::Multiplayer;
            self.online.show();
            self.online.trace_join(addr);
        }
        #[cfg(target_arch = "wasm32")]
        if crate::web::get("trace-server").is_none() {
            return;
        }
        // This isolated test feeds its own raw events and must never consume
        // the user's pointer or keyboard while another window has focus.
        #[cfg(target_arch = "wasm32")]
        if crate::web::get("trace-physical").is_some() {
            if !self.online.playing || self.menu != Menu::Play {
                return;
            }
            if self.trial.ready_at.is_none() {
                self.trial.bridge = crate::web::get("trace-bridge").is_some();
                let ready = if self.trial.bridge {
                    self.world.loaded_block([15, 119, -2]) == Some(Block::Stone)
                } else {
                    self.world.loaded_block([8, 120, 4]) == Some(Block::Stone)
                        && self.player.feet[0] == 8.5
                        && self.player.feet[2] == 8.5
                };
                if !ready || self.scene.spawn_progress() < 1. {
                    return;
                }
                self.trial.ready_at = Some(now());
                let _ = js_sys::Reflect::set(&js_sys::global(), &"trialReady".into(), &true.into());
            }
            if self.trial.bridge {
                self.trace_bridge();
            }
            for event in &input.events {
                let a = match event {
                    Event::PointerButton {
                        button: PointerButton::Primary,
                        pressed: true,
                        ..
                    } => 2,
                    Event::PointerButton {
                        button: PointerButton::Secondary,
                        pressed: true,
                        ..
                    } => 1,
                    Event::Key {
                        key: Key::E,
                        pressed: true,
                        repeat: false,
                        ..
                    } => {
                        if matches!(
                            self.explorer.station,
                            rustcraft_survival::life::Station::Closed
                        ) {
                            3
                        } else {
                            4
                        }
                    }
                    _ => continue,
                };
                mark("age", crate::interaction::input_age(), 0);
                mark("press", a, self.trial.index);
                self.trial.index += 1;
            }
            if js_sys::Reflect::get(&js_sys::global(), &"trialEnd".into())
                .is_ok_and(|v| v.is_truthy())
            {
                self.trial.finished = true;
                crate::interaction::finish();
            }
            return;
        }
        input.focused = true;
        input
            .events
            .retain(|e| matches!(e, Event::Screenshot { .. }));
        if now() > self.trial.last_report + 2_000_000 {
            self.trial.last_report = now();
            let status = format!(
                "online={} play={} focus={} fixture={} centered={} hand={} loaded={} trial={}",
                self.online.playing,
                self.menu == Menu::Play,
                input.focused,
                self.world.loaded_block([8, 120, 4]) == Some(Block::Stone),
                self.player.feet[0] == 8.5 && self.player.feet[2] == 8.5,
                self.explorer.pack.items.belt[0].is_some_and(|s| s.id == 3),
                self.scene.spawn_progress(),
                self.trial.index
            );
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(file) = std::env::var_os("RUSTCRAFT_INTERACTION_TRACE") {
                let _ = std::fs::write(
                    std::path::PathBuf::from(file).with_extension("status"),
                    status,
                );
            }
            #[cfg(target_arch = "wasm32")]
            let _ =
                js_sys::Reflect::set(&js_sys::global(), &"rustcraftStatus".into(), &status.into());
        }
        if self.online.playing && self.menu == Menu::Paused && input.focused {
            self.resume(ctx);
        }
        if self.menu != Menu::Play || !self.online.playing {
            return;
        }
        if self.trial.ready_at.is_none() {
            if self.world.loaded_block([8, 120, 4]) != Some(Block::Stone)
                || self.player.feet[0] != 8.5
                || self.player.feet[2] != 8.5
                || self.explorer.pack.items.belt[0].is_none_or(|s| s.id != 3 || s.count != 64)
                || self.scene.spawn_progress() < 1.
            {
                return;
            }
            self.trial.ready_at = Some(now() + 3_000_000);
            mark("ready", 0, 0);
        }
        let t = now();
        let action = self.trial.index % 4 + 1;
        if self.trial.pressed != 0 && !self.trial.released {
            let holding = action == 2 && self.world.loaded_block([8, 120, 5]) == Some(Block::Dirt);
            if holding && t - self.trial.pressed < 2_500_000 {
                return;
            }
            input.events.push(edge(action, false));
            mark("release", action, self.trial.index);
            self.trial.released = true;
            self.trial.ready_at = Some(t + 620_000 + (self.trial.index * 17131) % 90000);
            return;
        }
        if t < self.trial.ready_at.unwrap() {
            return;
        }
        if self.trial.released && self.trial.index < 48 {
            self.trial.index += 1;
        }
        if self.trial.index >= 48 {
            #[cfg(not(target_arch = "wasm32"))]
            if std::env::var_os("RUSTCRAFT_TRACE_WALK").is_some() && self.trial.walk(input, t) {
                return;
            }
            self.trial.finished = true;
            crate::interaction::finish();
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            return;
        }
        let action = self.trial.index % 4 + 1;
        self.trial.pressed = t;
        self.trial.released = false;
        mark("press", action, self.trial.index);
        input.events.push(edge(action, true));
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Trial {
    /// Match the browser route after completing the aimed edits.
    fn walk(&mut self, input: &mut RawInput, now: u64) -> bool {
        let key = |key, pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        let Some(&duration) = [205, 156, 34].get(self.walk / 3) else {
            let Some(&(button, down, delay)) = [
                (Key::Space, true, 54),
                (Key::Space, false, 610),
                (Key::ArrowRight, true, 88),
                (Key::ArrowRight, false, 130),
                (Key::ArrowLeft, true, 88),
                (Key::ArrowLeft, false, 540),
            ]
            .get(self.walk - 9) else {
                return false;
            };
            input.events.push(key(button, down));
            self.walk += 1;
            self.ready_at = Some(now + delay * 1_000);
            return true;
        };
        let delay = match self.walk % 3 {
            0 => {
                input.events.push(key(Key::W, true));
                duration
            }
            1 => {
                input.events.push(key(Key::W, false));
                input.events.push(key(Key::S, true));
                duration
            }
            _ => {
                input.events.push(key(Key::S, false));
                770
            }
        };
        self.walk += 1;
        self.ready_at = Some(now + delay * 1_000);
        true
    }
}

// Publish only quantities needed to distinguish a preview from a committed
// state. Never expose the player ID, raw packets or an inventory snapshot.
#[cfg(target_arch = "wasm32")]
impl Trial {
    pub(super) fn bridge_draw(
        &self,
        previews: &[([i32; 3], Block)],
        world: &rustcraft_voxel::World,
        scene: &crate::scene::Scene,
    ) {
        if self.bridge {
            let cell = [15, 119, -1];
            let cover = previews.contains(&(cell, Block::Dirt)) as u8;
            let confirmed = (world.loaded_cell(cell) == Some(Block::Dirt)) as u8;
            let current = scene.cell_current(cell) as u8;
            let state = cover | (confirmed << 1) | (current << 2);
            // Put the actual collision query and draw bits on the same
            // clock as the accepted reply, including unchanged Air.
            mark(
                "bridge",
                u64::from(state),
                u64::from(world.loaded_block(cell) == Some(Block::Dirt)),
            );
            let _ = js_sys::Reflect::set(&js_sys::global(), &"bridgeDraw".into(), &state.into());
        }
    }

    pub(super) fn observe_bridge(&mut self, frame: &rustcraft_net::Frame) {
        if self.bridge {
            self.grounded = frame.player.grounded();
            self.friend = frame.peers.first().map_or(-1, |p| dirt(p.held));
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn dirt(stack: Option<rustcraft_survival::Stack>) -> i32 {
    match stack {
        Some(item) if rustcraft_survival::placement::block(item) == Some(Block::Dirt) => {
            i32::from(item.count)
        }
        Some(_) => -2,
        None => 0,
    }
}

#[cfg(target_arch = "wasm32")]
impl Desktop {
    fn trace_bridge(&self) {
        let cell = [15, 119, -1];
        // The center can cross the edge while a heel still touches the
        // runway. Test the same footprint that placement checks.
        let over_gap = |feet| {
            rustcraft_voxel::player::occupied_cells(feet)
                .all(|[x, _, z]| x == cell[0] && z == cell[2])
        };
        // These observations intentionally come from different paths.
        // The picking pose is physical. Only the view gets easing.
        let local = self.aiming_view().feet;
        let camera = (glam::Vec3::from(self.player.feet) + self.remote.offset).to_array();
        let belt = &self.explorer.pack.items.belt;
        let shown = self.remote.placements.belt(belt);
        let status = js_sys::Array::new();
        for value in [
            self.player.feet[1],
            self.player.feet[2],
            self.trial.grounded as u8 as f32,
            dirt(belt[0]) as f32,
            dirt(shown.as_ref().unwrap_or(belt)[0]) as f32,
            (self.world.loaded_cell(cell) == Some(Block::Dirt)) as u8 as f32,
            (self.world.loaded_block(cell) == Some(Block::Dirt)) as u8 as f32,
            self.scene.cell_current(cell) as u8 as f32,
            self.trial.friend as f32,
            self.fov.sprinting as u8 as f32,
            over_gap(self.player.feet) as u8 as f32,
            local[1],
            local[2],
            over_gap(local) as u8 as f32,
            camera[1],
            camera[2],
            over_gap(camera) as u8 as f32,
        ] {
            status.push(&value.into());
        }
        let _ = js_sys::Reflect::set(&js_sys::global(), &"bridgeStatus".into(), &status);
    }
}
