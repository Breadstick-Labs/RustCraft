//! Route one frame of play to the server or the fixed-step local simulation.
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
    progress::Mode,
};
use std::time::Duration;

pub(super) const PHYSICS_STEP: f32 = 1. / 60.;
// Survival and world simulation run at 20 Hz.
pub(super) const STEPS_PER_TICK: u32 = 3;

impl Desktop {
    pub(super) fn capture(&mut self, ctx: &egui::Context, on: bool) {
        self.input.reset_pointer();
        if self.smoke.is_some() || self.peer_probe.is_some() {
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

    pub(super) fn play(&mut self, ctx: &egui::Context, dt: f32) {
        self.input.descend = ctx.input(|i| i.modifiers.shift);
        if self.online.playing && self.chat_controls(ctx) {
            self.send_network_input(Vec2::ZERO, false, None);
            return;
        }
        ctx.input(|i| {
            self.input
                .update_sprint(i, self.prefs.key(Binding::Forward))
        });
        self.player.sneaking = self.input.descend && !self.explorer.flying;
        self.inventory_key(ctx);
        if self.pause_requested(ctx) {
            self.pause(ctx);
            if self.online.playing {
                self.send_network_input(Vec2::ZERO, false, None);
            }
            self.save();
            return;
        }

        let frame = ctx.input(|input| {
            self.input.sample(
                input,
                &self.prefs,
                &mut self.explorer,
                self.player.slot,
                self.online.playing,
            )
        });
        self.look_around(frame.look);
        if let Some(slot) = frame.slot {
            self.player.slot = slot;
        }
        if self.online.playing {
            self.send_network_input(frame.walk, frame.jump, frame.edit);
        } else {
            self.advance_local(ctx, dt, frame);
        }
    }

    fn inventory_key(&mut self, ctx: &egui::Context) {
        let open = !matches!(self.explorer.station, Station::Closed);
        if !open {
            self.palette.typing = false;
        }
        if ctx.input(|i| {
            (i.key_pressed(self.prefs.key(Binding::Inventory))
                && !self.palette.typing
                && !matches!(self.explorer.station, Station::Sign(_)))
                || (open && i.key_pressed(Key::Escape))
        }) {
            self.input.command = Some(if open {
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
                !i.focused
                    || (i.key_pressed(Key::Escape)
                        && matches!(self.explorer.station, Station::Closed))
            })
    }

    pub(super) fn pause(&mut self, ctx: &egui::Context) {
        self.menu = Menu::Paused;
        self.input.cancel_weapon();
        self.capture(ctx, false);
    }

    fn look_around(&mut self, look: egui::Vec2) {
        self.player.yaw = (self.player.yaw + look.x * 0.0021 * self.prefs.sensitivity)
            .rem_euclid(std::f32::consts::TAU);
        self.player.pitch = (self.player.pitch
            - look.y
                * 0.0021
                * self.prefs.sensitivity
                * if self.prefs.invert_y { -1. } else { 1. })
        .clamp(-1.54, 1.54);
    }

    fn advance_local(&mut self, ctx: &egui::Context, dt: f32, frame: FrameInput) {
        let (walk, jump) = (frame.walk, frame.jump);
        let input_locked = input::locked(&self.explorer);
        let previous = self.player.feet;
        self.elapsed += dt.min(0.1);
        while self.elapsed >= PHYSICS_STEP {
            self.previous_flight_feet = self.explorer.flying.then_some(self.player.feet);
            if self.explorer.flying && self.explorer.mode == Mode::Creative {
                self.player.fly(
                    &mut self.world,
                    walk,
                    f32::from(jump) - f32::from(self.input.descend && !input_locked),
                    PHYSICS_STEP,
                );
            } else if self.explorer.mount.is_none() {
                let sprint = self
                    .explorer
                    .running(self.input.sprint, walk.y, self.input.descend);
                if sprint && self.tick.is_multiple_of(STEPS_PER_TICK) {
                    self.explorer.vitals.exhaust(0.01);
                }
                self.player.step_with_speed(
                    &mut self.world,
                    walk,
                    jump,
                    PHYSICS_STEP,
                    self.explorer.movement_speed(sprint),
                );
            }
            self.elapsed -= PHYSICS_STEP;
            self.tick = self.tick.wrapping_add(1);
            if self.tick.is_multiple_of(STEPS_PER_TICK) {
                self.advance_survival(ctx, walk != Vec2::ZERO);
            }
        }
        self.dirty |=
            previous != self.player.feet || frame.look != egui::Vec2::ZERO || frame.slot.is_some();
        if self.dirty && self.saved.elapsed() > Duration::from_secs(5) {
            self.save();
        }
    }
}
