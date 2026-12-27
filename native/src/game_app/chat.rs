//! A session-local editor and log. Only the authority echoes accepted speech.
mod editor;

use super::{
    Desktop, gamepad, input,
    theme::{GOLD, HINT},
};
use crate::preferences::{Binding, Button, Preferences};
use eframe::egui::{self, Color32, Key};
use rustcraft_net::commands::{self, Role};
use rustcraft_survival::progress::Mode;
use std::collections::VecDeque;
use web_time::Instant;

const HISTORY: usize = 100;

struct Line {
    at: Instant,
    color: Color32,
    text: String,
}

#[derive(Default)]
pub(super) struct Chat {
    lines: VecDeque<Line>,
    draft: String,
    unsent: Option<String>,
    sent: VecDeque<String>,
    recall: Option<(usize, String)>,
    selected: usize,
    composing: bool,
    operator: bool,
    limited: bool,
    pub(super) open: bool,
    queue_full: bool,
    invalid: bool,
}

impl Chat {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    pub(super) fn received_once(&self, text: &str) -> bool {
        self.lines.iter().filter(|line| line.text == text).count() == 1
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
        #[cfg(target_arch = "wasm32")]
        crate::web::touch::clear_chat();
    }

    pub(super) fn receive(&mut self, messages: &[String]) {
        for message in messages {
            match message.as_str() {
                commands::GRANTED | commands::LIMITED => {
                    self.operator = true;
                    self.limited = message == commands::LIMITED;
                }
                commands::REVOKED => self.operator = false,
                _ => {}
            }
            let (color, text) = if message.starts_with("Error · ") {
                (Color32::LIGHT_RED, message.clone())
            } else if message.starts_with("To ") || message.starts_with("From ") {
                (
                    Color32::from_rgb(222, 184, 255),
                    format!("Whisper · {message}"),
                )
            } else if message.starts_with('<') || message.starts_with("* ") {
                (Color32::WHITE, format!("Player · {message}"))
            } else {
                (GOLD, format!("System · {message}"))
            };
            if self.lines.len() >= HISTORY {
                self.lines.pop_front();
            }
            #[cfg(target_arch = "wasm32")]
            crate::web::touch::chat_line(&text);
            self.lines.push_back(Line {
                at: Instant::now(),
                color,
                text,
            });
        }
    }

    fn log(&self, ui: &mut egui::Ui, height: f32) {
        if self.lines.is_empty() || height < 20. {
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("chat_history", self.open))
            .stick_to_bottom(true)
            .enable_scrolling(self.open)
            .max_height(height)
            .min_scrolled_height(0.)
            .show(ui, |ui| {
                for line in self.lines.iter().skip(if self.open {
                    0
                } else {
                    self.lines.len().saturating_sub(4)
                }) {
                    let alpha = if self.open {
                        1.
                    } else {
                        (8. - line.at.elapsed().as_secs_f32()).clamp(0., 1.)
                    };
                    if alpha > 0. {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&line.text)
                                    .color(line.color.gamma_multiply(alpha)),
                            )
                            .wrap(),
                        );
                    }
                }
            });
    }

    fn overlay(&mut self, ctx: &egui::Context, role: Role, names: &[String]) -> Option<bool> {
        if !self.open
            && self
                .lines
                .back()
                .is_none_or(|l| l.at.elapsed().as_secs() >= 8)
        {
            return None;
        }
        let screen = ctx.screen_rect();
        #[cfg(not(target_arch = "wasm32"))]
        let keyboard = 0_f32;
        #[cfg(target_arch = "wasm32")]
        let keyboard = crate::web::touch::keyboard_inset() / ctx.zoom_factor();
        let bottom = (keyboard + 8.)
            .max(112.)
            .min((screen.height() - 100.).max(8.));
        let space = (screen.height() - bottom - 24.).max(0.);
        let mut action = None;
        // A fresh Area disables its children for a sizing pass. Give that
        // pass an estimate so TextEdit receives input on the opening frame.
        let id = egui::Id::new("network_chat");
        if egui::AreaState::load(ctx, id).is_none() {
            egui::Area::new(id)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.set_min_size(egui::vec2(screen.width().min(556.), 76.));
                });
        }
        egui::Area::new(id)
            .anchor(egui::Align2::LEFT_BOTTOM, [8., -bottom])
            .order(egui::Order::Foreground)
            .interactable(self.open)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(super::theme::NIGHT.gamma_multiply(0.95))
                    .stroke((1., super::theme::LINE))
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width((screen.width() - 32.).clamp(100., 540.));
                        // A bottom-anchored Area starts with the previous frame's
                        // height. Let both scroll regions grow as hints and lines arrive.
                        ui.set_max_height(space);
                        if self.open {
                            self.log(ui, (space - 140.).clamp(0., 300.));
                            action = self.field(ui, role, names, space.min(140.));
                        } else {
                            self.log(ui, space.min(110.));
                        }
                    });
            });
        action
    }
}

impl Desktop {
    fn role(&self) -> Role {
        if self.online.playing {
            return if self.chat.operator && self.chat.limited {
                Role::AdminOnly
            } else if self.chat.operator {
                Role::Operator
            } else {
                Role::Guest
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing() {
            return Role::SharedOwner;
        }
        if !self
            .slot
            .as_ref()
            .is_some_and(|slot| slot.info.allow_cheats())
        {
            Role::Solo
        } else if self.explorer.mode == Mode::Creative {
            Role::CreativeOwner
        } else {
            Role::SoloCheats
        }
    }

    pub(super) fn chat_controls(&mut self, ctx: &egui::Context, actions: &input::Actions) -> bool {
        if input::locked(&self.explorer) || self.input.opening_inventory() {
            return false;
        }
        if !self.chat.open
            && let Some(command) = ctx.input_mut(|i| {
                editor::opening(i, &self.prefs, actions, self.input.pad.hit(gamepad::RIGHT))
            })
        {
            self.input.begin_chat(&self.explorer);
            if let Some(driver) = &mut self.embedded {
                driver.suspend();
                self.remote.cancel_local(&mut self.world);
            }
            self.chat.open = true;
            if command && self.chat.draft.is_empty() {
                self.chat.draft.push('/');
            }
            self.chat.focus(ctx);
            self.capture(ctx, false);
        }

        if self.chat.open && !ctx.input(|i| i.focused) {
            self.chat.cancel(ctx);
            return false; // pause_requested handles a real blur
        }

        let role = self.role();
        let names = if self.online.playing {
            self.remote.names.as_slice()
        } else {
            &[]
        };
        #[cfg(not(target_arch = "wasm32"))]
        let guests: Vec<String>;
        #[cfg(not(target_arch = "wasm32"))]
        let names = if self.chat.open
            && let Some(server) = self.embedded.as_ref().and_then(|d| d.sharing())
        {
            guests = server.guests().map(|(_, name)| name.to_string()).collect();
            guests.as_slice()
        } else {
            names
        };

        if let Some(cancel) = self.chat.overlay(ctx, role, names) {
            let mut reply = None;
            self.chat.finish(cancel, |text| {
                if self.online.playing {
                    return self.online.chat(text);
                }
                #[cfg(not(target_arch = "wasm32"))]
                if role == Role::SharedOwner {
                    return self.embedded.as_mut().is_some_and(|d| d.chat(&text));
                }
                reply = Some(
                    commands::solo(&text, role, |command| {
                        let result = self
                            .slot
                            .as_mut()
                            .expect("private slot")
                            .state(
                                &mut self.world,
                                &mut self.life,
                                &mut self.player,
                                &mut self.explorer,
                            )
                            .private_command(
                                self.embedded.as_ref().expect("private owner"),
                                command,
                            );
                        self.saves.dirty |= result.is_ok();
                        result.map_err(anyhow::Error::msg)
                    })
                    .unwrap_or_else(|error| format!("Error · {error}")),
                );
                true
            });
            if let Some(message) = reply {
                self.chat.receive(&[message]);
            }
            if self.chat.open {
                ctx.memory_mut(|m| m.request_focus(Chat::field_id()));
            } else {
                self.chat.blur(ctx);
                self.capture(ctx, !input::locked(&self.explorer));
            }
            return true;
        }
        self.chat.open
    }
}
