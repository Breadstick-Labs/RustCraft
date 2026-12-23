//! Route one frame of play to the server or the fixed-step local simulation.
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

// Recover the final step when rounding frame deltas (e.g. 144 Hz)
// leaves less than a tenth of a microsecond to the 60 Hz boundary.
fn take_step(elapsed: &mut f32) -> bool {
    if *elapsed < PHYSICS_STEP - 1e-7 {
        return false;
    }
    *elapsed = (*elapsed - PHYSICS_STEP).max(0.);
    true
}

impl Desktop {
    pub(super) fn capture(&mut self, ctx: &egui::Context, on: bool) {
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

    pub(super) fn play(&mut self, ctx: &egui::Context, dt: f32) {
        if self.smoke.as_ref().is_some_and(|smoke| smoke.demo) {
            self.demo_frame(ctx);
            return;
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
        let open = !matches!(self.explorer.station, Station::Closed);
        let inventory = if open {
            ui_action(Binding::Inventory)
        } else {
            actions.pressed(Binding::Inventory)
        };
        if self.book.is_some() {
            ctx.data_mut(|d| {
                d.insert_temp(
                    egui::Id::new("book_turn"),
                    (ui_action(Binding::BookBack), ui_action(Binding::BookNext)),
                )
            });
            self.book_frame(ctx, dt);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing() && self.chat_controls(ctx, &actions) {
            self.embedded.as_mut().unwrap().suspend();
            self.neutral_ticks(ctx, dt);
            return;
        }
        if self.private_commands() && self.chat_controls(ctx, &actions) {
            // Private play pauses while the owner types. Shared worlds above
            // continue simulating with neutral input for the owner.
            return;
        }
        if self.online.playing && self.chat_controls(ctx, &actions) {
            self.send_network_input(FrameInput::default());
            return;
        }
        if self.pause_requested(ctx)
            || (actions.pressed(Binding::Pause) && !input::locked(&self.explorer))
        {
            self.pause(ctx);
            if self.online.playing {
                self.send_network_input(FrameInput::default());
            }
            self.save();
            return;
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
        if !input::locked(&self.explorer)
            && !self.explorer.interaction.resting()
            && !self.input.opening_inventory()
        {
            self.play_shortcuts(ctx, &actions);
        }
        let mut frame = ctx.input(|input| {
            self.input.sample_actions(
                input,
                &actions,
                &mut self.explorer,
                self.player.slot,
                self.online.playing,
            )
        });
        self.player.sneaking =
            self.input.descend && !self.explorer.flying && self.explorer.mount.is_none();
        if self.smoke.as_ref().is_some_and(|smoke| smoke.mining) {
            self.input.mine_held = true;
        }
        self.fov.sprinting =
            self.explorer
                .sprinting(self.input.sprint, frame.walk.y, self.input.descend);
        if self.input.pad.look != Vec2::ZERO
            && !input::locked(&self.explorer)
            && !self.explorer.interaction.resting()
            && !self.input.opening_inventory()
        {
            let pad = &self.prefs.controller;
            let v = self.input.pad.look * (dt.min(0.1) * 3.6 * pad.sensitivity);
            frame.look = egui::vec2(v.x, v.y * if pad.invert_y { -1. } else { 1. });
            self.turn(frame.look);
        } else {
            self.look_around(frame.look);
        }
        if let Some(slot) = frame.slot {
            self.player.slot = slot;
        }
        if self.open_book(ctx, actions.pressed(Binding::Use)) {
            self.book_frame(ctx, dt);
            return;
        }
        if self.online.playing {
            self.send_network_input(frame);
        } else {
            self.advance_private(ctx, dt, frame);
        }
    }

    pub(super) fn advance_private(&mut self, ctx: &egui::Context, dt: f32, frame: FrameInput) {
        if self.embedded.is_some() {
            self.advance_embedded(ctx, dt, frame);
        } else {
            self.advance_local(ctx, dt, frame);
        }
    }

    fn inventory_key(&mut self, ctx: &egui::Context, inventory: bool) {
        let open = !matches!(self.explorer.station, Station::Closed);
        if !open {
            self.palette.typing = false;
            if input::locked(&self.explorer) {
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
        self.explorer.journey.ending != Ending::Reading
            && self.smoke.is_none()
            && self.peer_probe.is_none()
            && ctx.input(|i| {
                // Switching from touch to a mouse may blur and refocus the
                // canvas in one pass. Discard stale gestures, but keep playing.
                !i.focused
                    || lost_pointer()
                    || (input::just_pressed(i, Key::Escape)
                        && matches!(self.explorer.station, Station::Closed))
            })
    }

    pub(super) fn pause(&mut self, ctx: &egui::Context) {
        self.life.control_horse(&self.explorer, &self.player, None);
        if let Some(driver) = &mut self.embedded {
            driver.suspend();
        }
        self.menu = Menu::Paused;
        self.previous_feet = None;
        self.preview_feet = None;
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
        self.player.yaw = (self.player.yaw + radians.x).rem_euclid(std::f32::consts::TAU);
        self.player.pitch = (self.player.pitch - radians.y).clamp(-1.54, 1.54);
    }

    pub(super) fn advance_local(&mut self, ctx: &egui::Context, dt: f32, frame: FrameInput) {
        let previous = self.player.feet;
        self.elapsed += dt.min(0.1);
        while take_step(&mut self.elapsed) {
            let start = self.player.feet;
            self.previous_feet = Some(start);
            let input_locked = input::locked(&self.explorer);
            let (walk, jump) = if input_locked {
                (Vec2::ZERO, false)
            } else {
                self.input.physics_input(frame.walk, frame.jump)
            };
            let grounded = self.player.grounded();
            let effort = self.explorer.move_player(
                &mut self.world,
                &mut self.player,
                walk.to_array(),
                jump,
                self.input.descend && !input_locked,
                self.input.sprint,
            );
            effort.apply(&mut self.explorer);
            // The landing substep retains the outgoing velocity, including
            // a suppressed bounce when sneaking.
            if !grounded
                && self.player.grounded()
                && self.gameplay_audio()
                && rustcraft_voxel::player::support(&mut self.world, self.player.feet)
                    .is_some_and(|b| b.shelf().is_some())
            {
                self.audio
                    .shelf_landing(self.player.throw_motion()[1] > 0., self.prefs.sound);
            }
            self.footsteps(1);
            self.stride.advance(
                start,
                self.player.feet,
                self.player.grounded() && !self.explorer.flying && self.explorer.mount.is_none(),
            );
            // Capture a tap in any physics substep. The fleet consumes
            // the request once, at the next world tick.
            self.life
                .control_carts(&self.explorer, &self.player, walk.to_array());
            let steering = !(input_locked || self.input.opening_inventory() || self.input.descend);
            self.life.control_horse(
                &self.explorer,
                &self.player,
                steering.then_some((walk.to_array(), jump)),
            );
            self.tick = self.tick.wrapping_add(1);
            if self.tick.is_multiple_of(STEPS_PER_TICK) {
                self.advance_survival(
                    ctx,
                    walk != Vec2::ZERO || jump && self.explorer.interaction.resting(),
                );
            }
        }
        self.saves.dirty |=
            previous != self.player.feet || frame.look != egui::Vec2::ZERO || frame.slot.is_some();
        if self.saves.due() {
            self.save();
        }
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
