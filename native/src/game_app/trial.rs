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
                if self.world.loaded_block([8, 120, 4]) != Some(Block::Stone)
                    || self.player.feet[0] != 8.5
                    || self.player.feet[2] != 8.5
                    || self.scene.spawn_progress() < 1.
                {
                    return;
                }
                self.trial.ready_at = Some(now());
                let _ = js_sys::Reflect::set(&js_sys::global(), &"trialReady".into(), &true.into());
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
                let age = js_sys::Reflect::get(&js_sys::global(), &"inputAge".into())
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.);
                mark("age", (age * 1000.) as u64, 0);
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
            return false;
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
