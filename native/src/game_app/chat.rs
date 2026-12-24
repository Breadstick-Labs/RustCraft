use super::{Desktop, gamepad, input};
use crate::preferences::Binding;
use eframe::egui::{self, Color32, Key};
use std::collections::VecDeque;
use web_time::Instant;

#[derive(Default)]
pub(super) struct Chat {
    lines: VecDeque<(Instant, String)>,
    draft: String,
    pub(super) open: bool,
    queue_full: bool,
}
impl Chat {
    fn field_id() -> egui::Id {
        egui::Id::new("network_chat_message")
    }
    fn field(&mut self, ui: &mut egui::Ui, was_open: bool) {
        // Keep the keyboard on the text field from the very first
        // frame, including a touch-opened chat on mobile Safari.
        let field = Self::field_id();
        if !was_open {
            ui.memory_mut(|memory| memory.request_focus(field));
        }
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.draft)
                .id(field)
                .desired_width(ui.available_width())
                .hint_text("Message or /help"),
        );
        if response.changed() {
            self.queue_full = false;
        }
        let bytes = self.draft.len();
        let limit = rustcraft_net::MAX_CHAT_BYTES;
        if !rustcraft_net::valid_chat_line(&self.draft) {
            ui.colored_label(
                Color32::LIGHT_RED,
                format!("{bytes}/{limit} bytes · Use one line within the limit"),
            );
        } else if self.queue_full {
            ui.colored_label(
                Color32::LIGHT_RED,
                "Message queue full. Press Enter to retry.",
            );
        } else {
            ui.label(format!("{bytes}/{limit} bytes"));
        }
    }

    fn finish(&mut self, cancel: bool, send: impl FnOnce(String) -> bool) {
        if !cancel && !self.draft.trim().is_empty() {
            if !rustcraft_net::valid_chat_line(&self.draft) {
                return;
            }
            if !send(self.draft.clone()) {
                self.queue_full = true;
                return;
            }
        }
        if !cancel {
            self.draft.clear();
        }
        self.queue_full = false;
        self.open = false;
    }

    pub fn receive(&mut self, messages: &[String]) {
        for message in messages {
            if self.lines.len() >= 64 {
                self.lines.pop_front();
            }
            self.lines.push_back((Instant::now(), message.clone()));
        }
    }
}
impl Desktop {
    pub(super) fn private_commands(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing() {
            return false;
        }
        !self.online.playing && self.explorer.mode == rustcraft_survival::progress::Mode::Creative
    }

    pub(super) fn chat_controls(&mut self, ctx: &egui::Context, actions: &input::Actions) -> bool {
        let was_open = self.chat.open;
        if !was_open
            && !input::locked(&self.explorer)
            && (actions.pressed(Binding::Chat)
                || actions.pressed(Binding::Command)
                || self.input.pad.hit(gamepad::RIGHT))
        {
            // Chat stops sampling key and pointer releases. Cancel on the host
            // even if the reply acknowledging a meal hasn't arrived yet.
            self.input.cancel_use();
            self.chat.open = true;
            if self.chat.draft.is_empty() && actions.pressed(Binding::Command) {
                self.chat.draft.push('/');
            }
            ctx.input_mut(|i| {
                i.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                    )
                });
            });
            self.capture(ctx, false);
        }
        let visible = self
            .chat
            .lines
            .iter()
            .any(|(at, _)| at.elapsed().as_secs() < 8);
        if !self.chat.open && !visible {
            return false;
        }

        let mut submit = false;
        let mut close = false;
        egui::Area::new("network_chat".into())
            .anchor(egui::Align2::LEFT_BOTTOM, [12., -104.])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(175))
                    .inner_margin(6)
                    .show(ui, |ui| {
                        ui.set_max_width((ctx.screen_rect().width() - 28.).clamp(120., 520.));
                        let count = if self.chat.open { 12 } else { 4 };
                        for (_, text) in self
                            .chat
                            .lines
                            .iter()
                            .filter(|(at, _)| self.chat.open || at.elapsed().as_secs() < 8)
                            .rev()
                            .take(count)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                        {
                            ui.label(text);
                        }
                        if self.chat.open {
                            self.chat.field(ui, was_open);
                            submit = was_open && ctx.input(|i| i.key_pressed(Key::Enter));
                            close = was_open && ctx.input(|i| i.key_pressed(Key::Escape));
                        }
                    });
            });
        if submit || close {
            let private = self.private_commands();
            let mut reply = None;
            self.chat.finish(close, |text| {
                if private {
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
                        .private_command(self.embedded.as_ref().expect("private owner"), &text);
                    self.saves.dirty |= result.is_ok();
                    reply = Some(result.unwrap_or_else(String::from));
                    return true;
                }
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(driver) = &mut self.embedded {
                    return driver.chat(&text);
                }
                self.online.chat(text)
            });
            if let Some(message) = reply {
                self.chat.receive(&[message]);
            }
            if self.chat.open {
                ctx.memory_mut(|m| m.request_focus(Chat::field_id()));
            } else {
                self.capture(ctx, !input::locked(&self.explorer));
            }
        }
        was_open || self.chat.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_preserves_overflow_cancel_and_a_full_queue_until_retry() {
        let ctx = egui::Context::default();
        let mut chat = Chat {
            open: true,
            ..Default::default()
        };
        let text = "水".repeat(86);
        for (i, events) in [vec![], vec![egui::Event::Paste(text.clone())]]
            .into_iter()
            .enumerate()
        {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| chat.field(ui, i != 0));
                },
            );
        }
        assert_eq!(chat.draft, text);
        chat.finish(false, |_| panic!("Invalid draft must stay local"));
        assert!(chat.open);
        assert_eq!(chat.draft, text);
        chat.finish(true, |_| unreachable!());
        assert!(!chat.open);
        assert_eq!(chat.draft, text);
        chat.open = true;
        chat.draft.pop();
        chat.draft.push('!');
        let expected = chat.draft.clone();
        assert_eq!(expected.len(), 256);
        chat.finish(false, |_| false);
        assert!(chat.open && chat.queue_full);
        assert_eq!(chat.draft, expected);
        chat.finish(false, |line| {
            assert_eq!(line, expected);
            true
        });
        assert!(!chat.open && !chat.queue_full && chat.draft.is_empty());
    }
}
