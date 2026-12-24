//! Translate finger presses before egui samples held keys and button edges.
//! The desktop controls then handle repeats, flight, and local/remote play.
use crate::preferences::Binding;
use eframe::egui::{self, Event, Key};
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
    pub fn touch_sneak() -> bool;
    pub fn touch_sprint() -> bool;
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
    input: &mut egui::RawInput,
    actions: &mut Vec<(Binding, bool)>,
    mut meal: impl FnMut(bool),
) {
    while let Some(event) = touch_event() {
        let Some((edge, action)) = event.split_at_checked(1) else {
            continue;
        };
        let pressed = edge == "+";
        let binding = match action {
            "consume" => {
                meal(pressed);
                continue;
            }
            "pause" => {
                input.events.push(Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: input.modifiers,
                });
                continue;
            }
            "mine" => Binding::Attack,
            "use" => Binding::Use,
            "pick" => Binding::Pick,
            "forward" => Binding::Forward,
            "back" => Binding::Back,
            "left" => Binding::Left,
            "right" => Binding::Right,
            "jump" => Binding::Jump,
            "sneak" => Binding::Sneak,
            "pack" => Binding::Inventory,
            "chat" => Binding::Chat,
            "drop" => Binding::Drop,
            slot => match slot.parse::<usize>() {
                Ok(n @ 1..=9) => Binding::SLOTS[n - 1],
                _ => continue,
            },
        };
        actions.push((binding, pressed));
    }
}
