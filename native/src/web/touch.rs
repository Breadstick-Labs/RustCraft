//! Translate finger presses before egui samples held keys and button edges.
//! The desktop controls then handle repeats, flight, and local/remote play.
use crate::preferences::{Binding, Preferences};
use eframe::egui::{self, Event, Key, PointerButton};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/web/touch.js")]
extern "C" {
    pub fn touch_mode() -> bool;
    pub fn keyboard_inset() -> f32;
    pub fn chat_line(line: &str);
    pub fn clear_chat();
    pub fn touch_meal(label: &str);
    pub fn touch_belt(width: f32, height: f32, creative: bool);
    fn touch_event() -> Option<String>;
    fn touch_sneak() -> bool;
    fn touch_sprint() -> bool;
    pub fn touch_jump_pair() -> Option<bool>;
    pub fn touch_cancel_use() -> bool;
    fn toolbar_visible() -> bool;
}

/// The top row occupies up to 254 CSS pixels centered above the world.
/// Corner widgets can stay alongside it when there is enough space.
pub fn hud_top(ctx: &egui::Context, normal: f32, right_width: Option<f32>) -> f32 {
    let zoom = ctx.zoom_factor();
    let beside = (ctx.screen_rect().width() - 254. / zoom) / 2.;
    if toolbar_visible() && right_width.is_none_or(|width| width > beside) {
        62. / zoom
    } else {
        normal
    }
}

pub fn touch_input(
    ctx: &egui::Context,
    input: &mut egui::RawInput,
    prefs: &Preferences,
    mut meal: impl FnMut(bool),
) {
    input.modifiers.shift |= touch_sneak();
    input.modifiers.ctrl |= touch_sprint();
    // Drain releases even if we have just switched to a physical mouse.
    while let Some(event) = touch_event() {
        let Some((edge, action)) = event.split_at_checked(1) else {
            continue;
        };
        let pressed = edge == "+";
        if action == "consume" {
            meal(pressed);
            continue;
        }
        let modifiers = input.modifiers;
        let button = match action {
            "mine" => Some(PointerButton::Primary),
            "use" => Some(PointerButton::Secondary),
            "pick" => Some(PointerButton::Middle),
            _ => None,
        };
        if let Some(button) = button {
            input.events.push(Event::PointerButton {
                pos: ctx.screen_rect().center(),
                button,
                pressed,
                modifiers,
            });
            continue;
        }
        let key = match action {
            "forward" => prefs.key(Binding::Forward),
            "back" => prefs.key(Binding::Back),
            "left" => prefs.key(Binding::Left),
            "right" => prefs.key(Binding::Right),
            "jump" => prefs.key(Binding::Jump),
            "pack" => prefs.key(Binding::Inventory),
            "pause" => Key::Escape,
            "chat" => prefs.key(Binding::Chat),
            "drop" => Key::Q,
            slot => match Key::from_name(slot) {
                Some(key) => key,
                None => continue,
            },
        };
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
}
