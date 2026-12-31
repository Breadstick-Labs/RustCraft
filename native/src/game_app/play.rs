//! Sample each frame once and submit it to the active session.
#[cfg(test)]
mod effort_tests;
use super::{
    Desktop, Menu,
    input::{self, FrameInput},
};
use crate::preferences::Binding;
use eframe::egui::{self, Key};
use glam::Vec2;
use rustcraft_survival::{
    encounter::Ending,
    life::{Command, Station},
};

pub(super) use rustcraft_survival::life::PHYSICS_HZ;
pub(super) const PHYSICS_STEP: f32 = 1. / PHYSICS_HZ;
// Survival and world simulation run at 20 Hz.
pub(super) const STEPS_PER_TICK: u32 = 3;

impl Desktop {
    pub(super) fn capture(&mut self, ctx: &egui::Context, on: bool) {
        if self.chat.open && (self.menu != Menu::Play || input::locked(&self.explorer)) {
            self.chat.cancel(ctx);
        }
        self.player.sneaking = false;
        ctx.input(|i| self.input.suspend(i));
        let on = on && self.menu == Menu::Play && !self.chat.open && self.book.is_none();
        if self.smoke.is_some() || self.peer_probe.is_some() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            use crate::preferences::Button;
            use egui::PointerButton::*;
            let look = [
                Binding::LookUp,
                Binding::LookLeft,
                Binding::LookDown,
                Binding::LookRight,
            ];
            let label = if look
                .iter()
                .all(|a| self.prefs.button(*a) == a.default_button())
            {
                "arrow keys".to_owned()
            } else {
                look.map(|a| self.prefs.hint(a)).join(" / ")
            };
            let button = match self.prefs.button(Binding::Use) {
                Some(Button::Mouse(b)) => match b {
                    Primary => 0,
                    Middle => 1,
                    Secondary => 2,
                    Extra1 => 3,
                    Extra2 => 4,
                },
                _ => -1,
            };
            crate::web::control_hints(&label, button);
            crate::web::capture(on);
        }
        #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
        if std::env::var_os("RUSTCRAFT_INTERACTION_TRACE").is_some() {
            return;
        }
        let grab = if !on {
            egui::CursorGrab::None
        } else if cfg!(target_os = "macos") {
            // AppKit supports relative mouse lock, but not confinement to a window.
            egui::CursorGrab::Locked
        } else {
            egui::CursorGrab::Confined
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(grab));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
    }

    fn private_window(&self) -> Option<Station> {
        self.embedded.as_ref()?;
        self.remote.pack.projected_station(&self.explorer)
    }

    fn window_open(&self) -> bool {
        !matches!(
            self.private_window()
                .as_ref()
                .unwrap_or(&self.explorer.station),
            Station::Closed
        )
    }

    pub(super) fn controls_locked(&self) -> bool {
        self.private_window().map_or_else(
            || input::locked(&self.explorer),
            |station| station != Station::Closed,
        )
    }

    // Project a pending local window only in the two synchronous UI calls.
    // The slot, simulation and save worker see the committed station.
    pub(super) fn with_private_window<T>(&mut self, draw: impl FnOnce(&mut Self) -> T) -> T {
        let Some(shown) = self.private_window() else {
            return draw(self);
        };
        let actual = std::mem::replace(&mut self.explorer.station, shown);
        let result = draw(self);
        self.explorer.station = actual;
        result
    }

    pub(super) fn play(&mut self, ctx: &egui::Context, dt: f32) {
        if let Some(smoke) = &self.smoke {
            if smoke.demo {
                self.demo_frame(ctx);
                return;
            }
            if smoke.hold_scene(self.tick) {
                return;
            }
        }
        let actions = ctx.input(|i| self.input.actions(i, &self.prefs));
        let ui_action = |a| {
            actions.pressed(a)
                && !self
                    .prefs
                    .button(a)
                    .is_some_and(|button| button.ui_pointer())
        };
        let slot = Binding::SLOTS
            .into_iter()
            .position(ui_action)
            .map(|i| i as u8);
        let open = self.window_open();
        let inventory = if open {
            ui_action(Binding::Inventory)
        } else {
            actions.pressed(Binding::Inventory)
        };
        // The inspector is available both in play and over inventory cells.
        // Keep clicks and scrolling with the inventory, and text with its editor.
        let advanced = if open {
            ui_action(Binding::Advanced)
        } else {
            !self.controls_locked() && actions.pressed(Binding::Advanced)
        };
        if self.book.is_some() {
            self.book_frame(ctx, dt, Some(&actions));
            return;
        }
        if !open && self.chat_controls(ctx, &actions) {
            // Typing is a modal input owner, never a pause. Keep the normal
            // clock, collision, mounts, sleep and damage in every world.
            let neutral = FrameInput::default();
            if self.online.playing {
                self.send_network_input(ctx, neutral);
            } else {
                self.advance_private(ctx, dt, neutral);
            }
            return;
        }
        let pause = self.pause_requested(ctx)
            || (actions.pressed(Binding::Pause) && !self.controls_locked());
        let journal = !pause
            && actions.pressed(Binding::Achievements)
            && !self.controls_locked()
            && !self.input.opening_inventory()
            && !self.explorer.interaction.resting();
        if pause || journal {
            self.pause(ctx);
            if journal {
                self.journal.open_from_play();
            }
            if self.online.playing {
                self.send_network_input(ctx, FrameInput::default());
            }
            self.save();
            return;
        }

        if advanced
            && !self.settings_open
            && !self.palette.typing
            && !ctx.wants_keyboard_input()
            && !matches!(self.explorer.station, Station::Sign(_))
        {
            self.toggle_advanced_tooltips();
        }
        if open {
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("inventory_slot"), slot);
                d.insert_temp(
                    egui::Id::new("quick_move"),
                    self.prefs.button(Binding::QuickMove),
                );
            });
        }
        self.inventory_key(ctx, inventory);
        if !self.controls_locked()
            && !self.explorer.interaction.resting()
            && !self.input.opening_inventory()
        {
            self.play_shortcuts(ctx, &actions);
        }
        let mut frame = self.with_private_window(|app| {
            ctx.input(|input| {
                app.input
                    .sample_actions(input, &actions, &mut app.explorer, app.player.slot)
            })
        });
        self.player.sneaking =
            self.input.descend && !self.explorer.flying && self.explorer.mount.is_none();
        if self.smoke.as_ref().is_some_and(|smoke| smoke.mining) {
            self.input.mine_held = true;
            frame.edit = Some(input::EditIntent::Mine);
        }
        self.fov.sprinting =
            self.explorer
                .sprinting(self.input.sprint, frame.walk.y, self.input.descend);
        if self.input.pad.look != Vec2::ZERO
            && !self.controls_locked()
            && !self.explorer.interaction.resting()
            && !self.input.opening_inventory()
        {
            let pad = &self.prefs.controller;
            let v = self.input.pad.look * (dt.min(0.1) * 3.6 * pad.sensitivity);
            frame.look = egui::vec2(v.x, v.y * if pad.invert_y { -1. } else { 1. });
            self.turn(frame.look);
        } else {
            #[cfg(feature = "interaction-trace")]
            crate::interaction::look(frame.look.x);
            self.look_around(frame.look);
        }
        if let Some(slot) = frame.slot {
            self.player.slot = slot;
        }
        if self.open_book(ctx, frame.use_press) {
            self.book_frame(ctx, dt, None);
            return;
        }
        if self.online.playing {
            self.send_network_input(ctx, frame);
        } else {
            self.advance_private(ctx, dt, frame);
        }
    }

    fn inventory_key(&mut self, ctx: &egui::Context, inventory: bool) {
        let open = self.window_open();
        if !open {
            self.palette.typing = false;
            if self.controls_locked() {
                return;
            }
        }
        // The sign panel owns Escape so it can keep unsaved lines.
        if matches!(self.explorer.station, Station::Sign(_)) {
            return;
        }
        let escape = open && ctx.input(|i| input::just_pressed(i, Key::Escape));
        if escape && self.palette.back(ctx) {
            return;
        }
        if (inventory && !self.palette.typing && (!open || !ctx.wants_keyboard_input())) || escape {
            self.input.inventory_action(if open {
                Command::Close
            } else {
                Command::Inventory
            });
        }
    }

    fn pause_requested(&self, ctx: &egui::Context) -> bool {
        let interactive = self.smoke.is_none();
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        let interactive = interactive || self.walkthrough.is_some();
        self.explorer.journey.ending != Ending::Reading
            && interactive
            && self.peer_probe.is_none()
            && ctx.input(|i| {
                // Switching from touch to a mouse may blur and refocus the
                // canvas in one pass. Discard stale gestures, but keep playing.
                !i.focused
                    || lost_pointer()
                    || (input::just_pressed(i, Key::Escape) && !self.window_open())
            })
    }

    pub(super) fn pause(&mut self, ctx: &egui::Context) {
        self.life.control_horse(&self.explorer, &self.player, None);
        if let Some(driver) = &mut self.embedded {
            driver.suspend();
            self.remote.cancel_local(&mut self.world);
        }
        self.menu = Menu::Paused;
        self.previous_feet = None;
        self.preview_player = None;
        self.palette.cancel_drag();
        self.palette.crafting_requested = false;
        self.input.cancel_use();
        self.capture(ctx, false);
    }

    pub(super) fn resume(&mut self, ctx: &egui::Context) {
        self.menu = Menu::Play;
        self.last = web_time::Instant::now();
        self.capture(ctx, !input::locked(&self.explorer));
    }

    fn look_around(&mut self, look: egui::Vec2) {
        let v = look * (0.0021 * self.prefs.sensitivity);
        self.turn(egui::vec2(
            v.x,
            v.y * if self.prefs.invert_y { -1. } else { 1. },
        ));
    }

    fn turn(&mut self, radians: egui::Vec2) {
        let radians = if self.scoping() {
            radians * 0.1
        } else {
            radians
        };
        self.player.yaw = self.boat_look.turn(self.player.yaw, radians.x);
        self.player.pitch = (self.player.pitch - radians.y).clamp(-1.54, 1.54);
    }
}

fn lost_pointer() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::escaped()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}
