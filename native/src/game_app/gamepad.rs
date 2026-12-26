//! Poll once per eframe input pass. Keep button ownership here so a held
//! trigger cannot become a click when a screen opens or closes.
mod device;
mod navigation;
mod settings;
#[cfg(test)]
mod tests;

pub(crate) use settings::Settings;

use super::{Desktop, Menu, input};
use eframe::egui::{self, Event, Key};
use glam::Vec2;
use rustcraft_survival::life::Station;

pub const A: u16 = 1;
pub const B: u16 = 1 << 1;
pub const X: u16 = 1 << 2;
pub const Y: u16 = 1 << 3;
const LB: u16 = 1 << 4;
const RB: u16 = 1 << 5;
pub const LT: u16 = 1 << 6;
pub const RT: u16 = 1 << 7;
const VIEW: u16 = 1 << 8;
const MENU: u16 = 1 << 9;
const LS: u16 = 1 << 10;
const RS: u16 = 1 << 11;
pub const UP: u16 = 1 << 12;
const DOWN: u16 = 1 << 13;
pub const LEFT: u16 = 1 << 14;
pub const RIGHT: u16 = 1 << 15;

#[derive(Default, Copy, Clone)]
struct Sample {
    id: usize,
    down: u16,
    // Native rising edges, including taps that ended between renders.
    taps: u16,
    walk: Vec2,
    look: Vec2,
}

#[cfg(not(target_arch = "wasm32"))]
impl Sample {
    fn button(&mut self, bit: u16, pressed: bool) {
        if pressed {
            self.taps |= bit & !self.down;
            self.down |= bit;
        } else {
            self.down &= !bit;
        }
    }
}

fn radial(v: Vec2, deadzone: f32) -> Vec2 {
    let length = v.length();
    if !length.is_finite() || length <= deadzone {
        return Vec2::ZERO;
    }
    v / length * ((length.min(1.) - deadzone) / (1. - deadzone))
}

#[derive(Default, Copy, Clone)]
pub(super) struct Frame {
    pub pressed: u16,
    pub down: u16,
    pub released: u16,
    pub walk: Vec2,
    pub look: Vec2,
    pub sprint: bool,
    pub sneak: bool,
    pub dismount: bool,
}

impl Frame {
    pub fn hit(self, mask: u16) -> bool {
        self.pressed & mask != 0
    }
    pub fn held(self, mask: u16) -> bool {
        self.down & mask != 0
    }
    pub fn slot_delta(self) -> i8 {
        i8::from(self.hit(RB)) - i8::from(self.hit(LB))
    }
}

#[derive(Default)]
struct State {
    active: bool,
    previous: Option<Sample>,
    reconnect: bool,
    blocked: u16,
    block_walk: bool,
    block_look: bool,
    sprint: bool,
    sneak: bool,
}

impl State {
    fn interrupt(&mut self) {
        if let Some(last) = self.previous {
            self.blocked = last.down;
            self.block_walk = last.walk != Vec2::ZERO;
            self.block_look = last.look != Vec2::ZERO;
        }
        self.sprint = false;
        self.sneak = false;
    }

    fn sample(
        &mut self,
        sample: Option<Sample>,
        settings: &Settings,
        manual: bool,
        focused: bool,
    ) -> Frame {
        let Some(mut pad) = sample else {
            let reconnect = self.reconnect || self.previous.is_some();
            *self = Self {
                reconnect,
                ..Default::default()
            };
            return Frame::default();
        };
        pad.walk = radial(pad.walk, settings.move_deadzone);
        pad.look = radial(pad.look, settings.look_deadzone);
        // A replacement device (or a reconnected pad) may arrive with
        // triggers already down. Require release before accepting them.
        let replaced = self.previous.is_some_and(|last| last.id != pad.id);
        let last = self.previous.replace(pad).unwrap_or_default();
        if std::mem::take(&mut self.reconnect) || replaced || manual || !focused {
            self.active = false;
            self.interrupt();
            return Frame::default();
        }
        self.block_walk &= pad.walk != Vec2::ZERO;
        self.block_look &= pad.look != Vec2::ZERO;
        let mut frame = Frame {
            pressed: (pad.down & !last.down | pad.taps) & !self.blocked,
            down: pad.down & !self.blocked,
            released: (last.down | pad.taps) & !pad.down & !self.blocked,
            walk: if self.block_walk {
                Vec2::ZERO
            } else {
                pad.walk
            },
            look: if self.block_look {
                Vec2::ZERO
            } else {
                pad.look
            },
            ..Default::default()
        };
        self.blocked &= pad.down;
        // Crossing the inner deadzone alone isn't enough to steal input.
        if frame.pressed != 0 || frame.walk.length() > 0.2 || frame.look.length() > 0.2 {
            self.active = true;
        }
        if !self.active {
            frame = Frame::default();
        }
        frame
    }

    fn play(&mut self, mut frame: Frame, settings: &Settings) -> Frame {
        frame.pressed = settings.map(frame.pressed);
        frame.down = settings.map(frame.down);
        frame.released = settings.map(frame.released);
        self.sprint = if settings.toggle_sprint {
            self.sprint ^ frame.hit(LS)
        } else {
            frame.held(LS)
        };
        self.sneak = if settings.toggle_sneak {
            self.sneak ^ frame.hit(RS)
        } else {
            frame.held(RS)
        };
        frame.sprint = self.sprint;
        frame.sneak = self.sneak;
        // A brief stick click can end between samples. Keep this edge
        // separate from hold-to-sneak and the toggle's off transition.
        frame.dismount = frame.hit(RS) && (!settings.toggle_sneak || self.sneak);
        frame
    }
}

#[derive(Default)]
pub(super) struct Controller {
    device: device::Device,
    state: State,
    nav: navigation::Focus,
    screen: Option<egui::Id>,
}

fn tap(raw: &mut egui::RawInput, key: Key, shift: bool) {
    for pressed in [true, false] {
        raw.events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers {
                shift,
                ..Default::default()
            },
        });
    }
}

impl Desktop {
    fn pad_screen(&self) -> egui::Id {
        egui::Id::new((
            self.menu,
            self.settings_open,
            self.wardrobe.open,
            self.journal.open,
            (self.chat.open, self.book.is_some()),
            self.rename.is_some(),
            self.confirm_delete,
            std::mem::discriminant(&self.explorer.station),
            self.palette.guide_depth(),
            self.explorer.vitals.health == 0,
            self.explorer.journey.ending == rustcraft_survival::encounter::Ending::Reading,
            #[cfg(not(target_arch = "wasm32"))]
            (self.invite.is_some(), self.save_as.is_some()),
        ))
    }

    pub(super) fn controller_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        #[cfg(target_arch = "wasm32")]
        if crate::web::take_chat_dismissal() && self.chat.open {
            tap(raw, Key::Escape, false);
        }
        let screen = self.pad_screen();
        let playing = self.menu == Menu::Play
            && !input::locked(&self.explorer)
            && !self.chat.open
            && self.book.is_none();
        let sample = self.controller.device.poll();
        let settings = &mut self.prefs.controller;
        let controller = &mut self.controller;
        let was_active = controller.state.active;
        let changed = controller.screen.replace(screen) != Some(screen);
        if changed {
            controller.state.interrupt();
        }
        let manual = raw.events.iter().any(|event| {
            matches!(
                event,
                Event::Key {
                    pressed: true,
                    repeat: false,
                    ..
                } | Event::PointerButton { pressed: true, .. }
                    | Event::MouseWheel { .. }
                    | Event::Text(_)
                    | Event::Touch {
                        phase: egui::TouchPhase::Start,
                        ..
                    }
            ) || matches!(event, Event::MouseMoved(delta) if delta.length_sq() > 4.)
        });
        #[cfg(target_arch = "wasm32")]
        let manual = crate::web::manual_input() || manual;
        let focused = raw.focused && !raw.events.contains(&Event::WindowFocused(false));
        let frame = controller.state.sample(sample, settings, manual, focused);
        let active = controller.state.active;
        #[cfg(target_arch = "wasm32")]
        crate::web::gamepad_mode(active, sample.is_some(), settings.overlay as u8);
        if active != was_active {
            self.palette.cancel_drag();
            egui::DragAndDrop::clear_payload(ctx);
            if playing {
                ctx.input(|i| self.input.handoff(i));
            }
        }
        self.input.pad = Frame::default();
        controller
            .nav
            .begin(ctx, active, changed && !self.chat.open, screen);
        if !active {
            return;
        }
        if self.settings_open && settings.capture(frame.pressed) {
            return;
        }
        if playing {
            let pad = controller.state.play(frame, settings);
            if pad.hit(MENU) {
                tap(raw, Key::Escape, false);
            } else if !self.input.opening_inventory() {
                // Chat takes precedence over simultaneous inventory buttons
                // and works even when its keyboard binding is unbound.
                if pad.hit(X | Y) && !pad.hit(RIGHT) {
                    self.input
                        .inventory_action(rustcraft_survival::life::Command::Inventory);
                    self.palette.crafting_requested = pad.hit(X);
                } else {
                    self.input.pad = pad;
                }
            }
        } else if self.menu != Menu::Loading {
            controller.nav.route(
                ctx,
                raw,
                frame,
                self.chat.open,
                self.settings_open,
                (self.book.is_some() || !matches!(self.explorer.station, Station::Closed))
                    && self.menu == Menu::Play,
            );
        }
    }

    pub(super) fn controller_hud(&self, ctx: &egui::Context) {
        if !self.controller.state.active {
            return;
        }
        if self.menu == Menu::Play
            && !input::locked(&self.explorer)
            && !self.chat.open
            && self.book.is_none()
        {
            if self.input.pad.held(VIEW) {
                egui::Area::new("pad-roster".into())
                    .anchor(egui::Align2::CENTER_TOP, [0., 14.])
                    .show(ctx, |ui| {
                        super::theme::panel().show(ui, |ui| {
                            ui.strong("Players");
                            ui.label("You");
                            for name in &self.remote.names {
                                ui.label(name);
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Some(server) = self.embedded.as_ref().and_then(|d| d.sharing()) {
                                for (_, name) in server.guests() {
                                    ui.label(name);
                                }
                            }
                        });
                    });
            }
            return;
        }
        if self.menu == Menu::Loading {
            return;
        }
        let prompt = if self.menu == Menu::Play && self.book.is_some() {
            "LT / RT  Pages    A  Select    B  Back"
        } else if self.chat.open {
            "A  Send    B  Cancel    X  Complete    D-pad  Browse"
        } else if self.palette.guide_depth().is_some() {
            "A  Select    LT / RT  Browse    B  Back"
        } else if self.menu == Menu::Play
            && self.explorer.mode == rustcraft_survival::progress::Mode::Creative
            && matches!(self.explorer.station, Station::Pack)
        {
            // The catalog displays its own prompt above the hotbar.
            ""
        } else if self.menu == Menu::Play
            && !matches!(self.explorer.station, Station::Closed | Station::Sign(_))
        {
            "A  Move    X  Split    Y  Quick move    B  Back"
        } else if self.settings_open {
            "A  Select    LB / RB  Tabs    B  Done"
        } else {
            "A  Select    B  Back"
        };
        navigation::paint(ctx, prompt);
    }
}
