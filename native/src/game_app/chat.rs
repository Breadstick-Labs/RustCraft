use super::Desktop;
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::life::Station;
use std::collections::VecDeque;
use web_time::Instant;

#[derive(Default)]
pub(super) struct Chat {
    lines: VecDeque<(Instant, String)>,
    draft: String,
    open: bool,
}
impl Chat {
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
    pub(super) fn chat_controls(&mut self, ctx: &egui::Context) -> bool {
        let was_open = self.chat.open;
        if !was_open
            && matches!(self.explorer.station, Station::Closed)
            && ctx.input(|i| i.key_pressed(Key::T) || i.key_pressed(Key::Slash))
        {
            // Chat stops sampling key and pointer releases. Cancel on the host
            // even if the reply acknowledging a meal hasn't arrived yet.
            self.input.cancel_use();
            self.chat.open = true;
            self.chat.draft = if ctx.input(|i| i.key_pressed(Key::Slash)) {
                "/".into()
            } else {
                String::new()
            };
            ctx.input_mut(|i| {
                i.events.retain(|event| {
                    !matches!(event, egui::Event::Text(s) if s.eq_ignore_ascii_case("t") || s == "/")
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
                            // Keep the keyboard on the text field from the very first
                            // frame, including a touch-opened chat on mobile Safari.
                            let field = ui.id().with("message");
                            if !was_open {
                                ui.memory_mut(|memory| memory.request_focus(field));
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.chat.draft)
                                    .id(field)
                                    .desired_width(ui.available_width())
                                    .hint_text("Message or /help")
                                    .char_limit(256),
                            );
                            submit = was_open && ctx.input(|i| i.key_pressed(Key::Enter));
                            close = was_open && ctx.input(|i| i.key_pressed(Key::Escape));
                        }
                    });
            });
        if submit || close {
            if submit
                && !self.chat.draft.trim().is_empty()
                && !self.online.chat(std::mem::take(&mut self.chat.draft))
            {
                self.chat.receive(&["Message queue is full".into()]);
            }
            self.chat.open = false;
            self.chat.draft.clear();
            self.capture(ctx, true);
        }
        was_open || self.chat.open
    }
}
