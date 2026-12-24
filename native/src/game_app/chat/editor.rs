use super::*;
use egui::{
    Event, ImeEvent,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};

/// Remove the opening keystroke and at most its own text. Another T or slash
/// typed before this draw is input, as are paste and IME events.
pub(super) fn opening(
    i: &mut egui::InputState,
    prefs: &Preferences,
    actions: &input::Actions,
    pad: bool,
) -> Option<bool> {
    if !i.focused {
        return None;
    }
    // A touch tap focuses the browser text input synchronously, then
    // delivers the binding after a canvas blur and refocus in one frame.
    // Only accept openers that arrived after the last loss of focus.
    let begin = i
        .events
        .iter()
        .rposition(|e| matches!(e, Event::WindowFocused(false)))
        .map_or(0, |n| n + 1);
    let chat = prefs.button(Binding::Chat);
    let command = prefs.button(Binding::Command);
    let opener = i
        .events
        .iter()
        .enumerate()
        .skip(begin)
        .find_map(|(n, event)| {
            let button = match event {
                // A logical slash can arrive as Shift+7 with no Slash key event.
                Event::Text(s) if s == "/" => {
                    // A held key can keep producing text after dismissal.
                    // Check both orders used by native and browser input.
                    let repeat = |e: &Event| {
                        matches!(
                            e,
                            Event::Key {
                                repeat: true,
                                pressed: true,
                                ..
                            }
                        )
                    };
                    if i.events[..n].last().is_some_and(repeat)
                        || i.events.get(n + 1).is_some_and(repeat)
                    {
                        return None;
                    }
                    Button::Key(Key::Slash)
                }
                Event::MouseWheel {
                    delta, modifiers, ..
                } if Button::allows_input(*modifiers) && delta.y != 0. => {
                    // Fractional trackpad events don't always make a whole step.
                    let wheel = Button::wheel(delta.y);
                    if !prefs.action(wheel).is_some_and(|a| actions.pressed(a)) {
                        return None;
                    }
                    wheel
                }
                _ => match Button::edge(event) {
                    Some((button, true)) => button,
                    _ => return None,
                },
            };
            (Some(button) == chat || Some(button) == command)
                .then_some((n, Some(button) == command))
        });
    let Some((start, is_command)) = opener else {
        // Modifiers, touch and gamepad have no corresponding text event.
        let command = actions.pressed(Binding::Command);
        if command || actions.pressed(Binding::Chat) || pad {
            i.events.drain(..begin);
            return Some(command);
        }
        return None;
    };
    // Discard gameplay text already queued before opening. On web, eframe
    // sends Text *before* the corresponding Key while the canvas has focus.
    let event = i.events.remove(start);
    let Event::Key { key, .. } = event else {
        if matches!(event, Event::Text(_))
            && matches!(
                i.events.get(start),
                Some(Event::Key {
                    key: Key::Slash,
                    pressed: true,
                    ..
                })
            )
        {
            i.events.remove(start);
        }
        i.events.drain(..start);
        return Some(is_command);
    };
    let matches_key = |s: &str| {
        Key::from_name(s) == Some(key)
            || s.eq_ignore_ascii_case(key.name())
            || key == Key::Space && s == " "
    };
    let text_first = matches!(i.events[..start].last(), Some(Event::Text(s)) if matches_key(s));
    i.events.drain(..start);
    if text_first {
        return Some(is_command);
    }
    for (n, event) in i.events.iter().enumerate() {
        match event {
            Event::Key { pressed: true, .. } | Event::Paste(_) | Event::Ime(_) => break,
            Event::Text(s) => {
                if matches_key(s) {
                    i.events.remove(n);
                }
                break;
            }
            _ => {}
        }
    }
    Some(is_command)
}

#[derive(Default)]
struct Controls {
    send: bool,
    cancel: bool,
    complete: bool,
    direction: i32,
}

impl Chat {
    pub(super) fn field_id() -> egui::Id {
        egui::Id::new("network_chat_message")
    }

    pub(super) fn focus(&self, ctx: &egui::Context) {
        let mut state = TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(
                self.draft.chars().count(),
            ))));
        state.store(ctx, Self::field_id());
        ctx.memory_mut(|m| m.request_focus(Self::field_id()));
    }

    pub(super) fn blur(&mut self, ctx: &egui::Context) {
        ctx.memory_mut(|m| m.surrender_focus(Self::field_id()));
        // Selection and undo can contain private text even after Send.
        TextEditState::default().store(ctx, Self::field_id());
        self.composing = false;
        self.selected = 0;
    }

    pub(crate) fn cancel(&mut self, ctx: &egui::Context) {
        self.finish(true, |_| unreachable!());
        self.blur(ctx);
    }

    fn keys(&mut self, ui: &egui::Ui) -> Controls {
        let mut keys = Controls::default();
        ui.input_mut(|i| {
            let mut ime = self.composing;
            for event in &i.events {
                if let Event::Ime(event) = event {
                    match event {
                        ImeEvent::Enabled => (),
                        ImeEvent::Disabled => self.composing = false,
                        ImeEvent::Preedit(s) => {
                            self.composing = !s.is_empty();
                            ime = true;
                        }
                        ImeEvent::Commit(_) => {
                            self.composing = false;
                            ime = true;
                        }
                    }
                }
            }
            if ime {
                return;
            }
            i.events.retain(|event| {
                let Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                match key {
                    Key::Escape => keys.cancel |= !repeat,
                    Key::Enter => keys.send |= !repeat,
                    Key::Tab => keys.complete |= !repeat,
                    Key::ArrowUp if modifiers.is_none() => keys.direction -= 1,
                    Key::ArrowDown if modifiers.is_none() => keys.direction += 1,
                    _ => return true,
                }
                false
            });
        });
        keys
    }

    fn history(&mut self, delta: i32) {
        // Opening chat is always a fresh entry. A discarded draft can be
        // recovered explicitly without inserting it into sent history.
        if delta > 0
            && self.recall.is_none()
            && self.draft.is_empty()
            && let Some(draft) = self.unsent.take()
        {
            self.draft = draft;
            return;
        }
        let len = self.sent.len();
        let current = self.recall.as_ref().map_or(len, |(i, _)| *i);
        let next = current.saturating_add_signed(delta as isize).min(len);
        if next == current {
            return;
        }
        if next == len {
            self.draft = self.recall.take().unwrap().1;
        } else {
            self.recall
                .get_or_insert_with(|| (len, self.draft.clone()))
                .0 = next;
            self.draft.clone_from(&self.sent[next]);
        }
        self.queue_full = false;
        self.invalid = false;
    }

    /// Some(true) cancels, Some(false) submits, None continues editing.
    pub(super) fn field(
        &mut self,
        ui: &mut egui::Ui,
        role: Role,
        names: &[String],
        height: f32,
    ) -> Option<bool> {
        let mut keys = self.keys(ui);
        let id = Self::field_id();
        ui.memory_mut(|m| m.request_focus(id));
        let mut output = ui
            .horizontal(|ui| {
                let output = egui::TextEdit::singleline(&mut self.draft)
                    .id(id)
                    .lock_focus(true)
                    .return_key(None)
                    .desired_width((ui.available_width() - 88.).max(32.))
                    .hint_text("Message or /help")
                    .show(ui);
                keys.send |= ui
                    .add_sized([64., 28.], egui::Button::new("Send"))
                    .clicked();
                output
            })
            .inner;
        if output.response.changed() {
            self.queue_full = false;
            self.invalid = false;
            self.recall = None;
            self.selected = 0;
        }
        if keys.cancel {
            return Some(true);
        }
        let caret = output
            .cursor_range
            .map_or_else(|| self.draft.chars().count(), |c| c.primary.ccursor.index);
        let mut hints = commands::suggest(&self.draft, caret, role, names);
        if (self.invalid || keys.send && !keys.complete)
            && rustcraft_net::valid_chat_line(&self.draft)
        {
            hints.error = commands::correction(&self.draft, role);
            self.invalid = hints.error.is_some();
            keys.send &= !self.invalid;
        }
        let count = hints.choices.len();
        let browsing = count > 0 && (self.recall.is_none() || keys.complete);
        if self.composing {
            return None;
        }
        if browsing {
            self.selected =
                (self.selected as i32 + keys.direction).rem_euclid(count as i32) as usize;
        } else if keys.direction != 0 {
            self.history(keys.direction);
            self.focus(ui.ctx());
            return None;
        }
        let bytes = self.draft.len();
        let limit = rustcraft_net::MAX_CHAT_BYTES;
        egui::ScrollArea::vertical()
            .id_salt("chat_hints")
            .min_scrolled_height(0.)
            .max_height((height - 40.).max(18.))
            .show(ui, |ui| {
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
                } else if let Some(error) = hints.error {
                    ui.colored_label(Color32::LIGHT_RED, error);
                } else {
                    let hint = if self.draft.is_empty() && self.unsent.is_some() {
                        "Down to recover unsent draft".to_string()
                    } else if hints.usage.is_empty() {
                        format!("{bytes}/{limit} bytes")
                    } else {
                        hints.usage
                    };
                    ui.colored_label(HINT, hint);
                }
                if browsing {
                    ui.horizontal_wrapped(|ui| {
                        for (index, choice) in hints.choices.iter().enumerate() {
                            let selected = index == self.selected;
                            let text = egui::RichText::new(choice).color(if selected {
                                GOLD
                            } else {
                                Color32::WHITE
                            });
                            let button = ui.selectable_label(selected, text);
                            crate::game_app::theme::tab_edges(&button, ui, selected);
                            if selected && keys.direction != 0 {
                                button.scroll_to_me(None);
                            }
                            if button.clicked() {
                                self.selected = index;
                                keys.complete = true;
                            }
                        }
                    });
                }
            });
        if keys.complete {
            if browsing {
                let choice = &hints.choices[self.selected];
                let cursor =
                    self.draft[..hints.replace.start].chars().count() + choice.chars().count();
                self.draft.replace_range(hints.replace, choice);
                output
                    .state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
                output.state.store(ui.ctx(), id);
                self.recall = None;
                self.selected = 0;
                self.queue_full = false;
                self.invalid = false;
            }
            ui.memory_mut(|m| m.request_focus(id));
            return None;
        }
        keys.send.then_some(false)
    }

    pub(super) fn finish(&mut self, cancel: bool, send: impl FnOnce(String) -> bool) {
        if !cancel && !self.draft.trim().is_empty() {
            if !rustcraft_net::valid_chat_line(&self.draft) {
                return;
            }
            if !send(self.draft.clone()) {
                self.queue_full = true;
                return;
            }
            if self.sent.len() >= HISTORY {
                self.sent.pop_front();
            }
            self.sent.push_back(std::mem::take(&mut self.draft));
        }
        if cancel && !self.draft.trim().is_empty() && self.draft != "/" {
            self.unsent = Some(std::mem::take(&mut self.draft));
        }
        self.draft.clear();
        self.recall = None;
        self.queue_full = false;
        self.invalid = false;
        self.open = false;
    }
}

#[cfg(test)]
mod tests;
