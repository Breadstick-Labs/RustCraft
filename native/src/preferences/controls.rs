//! Action names are part of both preferences.json and browser storage.
//! The array positions below are internal. Only legacy profiles use indices.
use super::{Key, Preferences, egui};
use egui::{Event, PointerButton};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Key(Key),
    Mouse(PointerButton),
    Shift,
    Ctrl,
    Alt,
    WheelUp,
    WheelDown,
}
use Button::{Alt, Ctrl, Mouse, Shift, WheelDown, WheelUp};
use PointerButton::{Extra1, Extra2, Middle, Primary, Secondary};

macro_rules! actions {
    ($($group:literal { $($action:ident, $id:literal, $label:literal, $button:expr;)+ })+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Binding { $($($action,)+)+ }
        impl Binding {
            pub const ALL: &'static [Self] = &[$($(Self::$action,)+)+];
            fn group(self) -> &'static str { match self { $($(Self::$action => $group,)+)+ } }
            fn label(self) -> &'static str { match self { $($(Self::$action => $label,)+)+ } }
            fn id(self) -> &'static str { match self { $($(Self::$action => $id,)+)+ } }
            pub fn default_button(self) -> Option<Button> { match self { $($(Self::$action => $button,)+)+ } }
        }
    }
}

fn key(k: Key) -> Option<Button> {
    Some(Button::Key(k))
}
fn platform(desktop: Button, browser: Key) -> Option<Button> {
    Some(if cfg!(target_arch = "wasm32") {
        Button::Key(browser)
    } else {
        desktop
    })
}
actions! {
    "Movement" {
        Forward, "forward", "Forward (double-tap to sprint)", key(Key::W);
        Back, "back", "Back", key(Key::S);
        Left, "left", "Strafe left", key(Key::A);
        Right, "right", "Strafe right", key(Key::D);
        Jump, "jump", "Jump / swim / fly up (double-tap to fly)", key(Key::Space);
        Sneak, "sneak", "Sneak / descend / dismount", Some(Shift);
        Sprint, "sprint", "Sprint", platform(Ctrl, Key::R);
    }
    "Interaction" {
        Attack, "attack", "Attack / mine", Some(Mouse(Primary));
        Use, "use", "Use / place / ride", Some(Mouse(Secondary));
        Pick, "pick", "Pick block", Some(Mouse(Middle));
        Eat, "eat", "Eat / drink directly", key(Key::F);
        Drop, "drop", "Drop item", key(Key::Q);
        Inventory, "inventory", "Open / close inventory", key(Key::E);
    }
    "View" {
        Perspective, "perspective", "Cycle perspective (first / third person)", platform(Button::Key(Key::F5), Key::V);
        Debug, "debug", "Debug overlay", platform(Button::Key(Key::F3), Key::G);
        Hud, "hud", "Show / hide HUD", platform(Button::Key(Key::F1), Key::H);
        Screenshot, "screenshot", "Screenshot", platform(Button::Key(Key::F2), Key::P);
        Fullscreen, "fullscreen", "Fullscreen", platform(Button::Key(Key::F11), Key::M);
        LookUp, "look_up", "Look up", key(Key::ArrowUp);
        LookDown, "look_down", "Look down", key(Key::ArrowDown);
        LookLeft, "look_left", "Look left", key(Key::ArrowLeft);
        LookRight, "look_right", "Look right", key(Key::ArrowRight);
    }
    "Hotbar" {
        Previous, "previous_slot", "Previous slot", Some(WheelUp);
        Next, "next_slot", "Next slot", Some(WheelDown);
        Slot1, "slot_1", "Slot 1", key(Key::Num1);
        Slot2, "slot_2", "Slot 2", key(Key::Num2);
        Slot3, "slot_3", "Slot 3", key(Key::Num3);
        Slot4, "slot_4", "Slot 4", key(Key::Num4);
        Slot5, "slot_5", "Slot 5", key(Key::Num5);
        Slot6, "slot_6", "Slot 6", key(Key::Num6);
        Slot7, "slot_7", "Slot 7", key(Key::Num7);
        Slot8, "slot_8", "Slot 8", key(Key::Num8);
        Slot9, "slot_9", "Slot 9", key(Key::Num9);
    }
    "Chat and menus" {
        QuickMove, "quick_move", "Quick move (hold and click in inventory)", Some(Shift);
        Chat, "chat", "Open chat", key(Key::T);
        Command, "command", "Open command", key(Key::Slash);
        Pause, "pause", "Pause (Esc always works)", None;
        BookBack, "book_back", "Previous book page", key(Key::PageUp);
        BookNext, "book_next", "Next book page", key(Key::PageDown);
    }
}
impl Binding {
    pub(super) const LEGACY: [Self; 6] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Inventory,
    ];
    pub const SLOTS: [Self; 9] = [
        Self::Slot1,
        Self::Slot2,
        Self::Slot3,
        Self::Slot4,
        Self::Slot5,
        Self::Slot6,
        Self::Slot7,
        Self::Slot8,
        Self::Slot9,
    ];
}

impl Button {
    pub fn name(self) -> &'static str {
        match self {
            Self::Key(k) => k.name(),
            Mouse(Primary) => "Left-click",
            Mouse(Secondary) => "Right-click",
            Mouse(Middle) => "Middle-click",
            Mouse(Extra1) => "Mouse 4",
            Mouse(Extra2) => "Mouse 5",
            Shift => "Left Shift",
            Ctrl => "Ctrl",
            Alt => "Alt",
            WheelUp => "Wheel up",
            WheelDown => "Wheel down",
        }
    }
    fn parse(name: &str) -> Option<Self> {
        [
            Mouse(Primary),
            Mouse(Secondary),
            Mouse(Middle),
            Mouse(Extra1),
            Mouse(Extra2),
            Shift,
            Ctrl,
            Alt,
            WheelUp,
            WheelDown,
        ]
        .into_iter()
        .find(|b| b.name() == name)
        .or_else(|| {
            Key::from_name(name)
                .filter(|k| *k != Key::Escape)
                .map(Self::Key)
        })
    }
    pub fn down(self, i: &egui::InputState) -> bool {
        match self {
            Self::Key(k) => i.key_down(k),
            Mouse(b) => i.pointer.button_down(b),
            Shift => i.modifiers.shift,
            Ctrl => i.modifiers.ctrl,
            Alt => i.modifiers.alt,
            WheelUp | WheelDown => false,
        }
    }
    pub fn wheel(y: f32) -> Self {
        if y > 0. { WheelUp } else { WheelDown }
    }
    pub fn edge(e: &Event) -> Option<(Self, bool)> {
        match *e {
            Event::Key {
                key,
                pressed,
                repeat: false,
                modifiers,
                ..
            } if !pressed
                || (!modifiers.mac_cmd
                    && !(cfg!(target_arch = "wasm32")
                        && (modifiers.ctrl || modifiers.alt || modifiers.command))) =>
            {
                Some((Self::Key(key), pressed))
            }
            Event::PointerButton {
                button, pressed, ..
            } => Some((Mouse(button), pressed)),
            _ => None,
        }
    }
    pub const MODIFIERS: [Self; 3] = [Shift, Ctrl, Alt];
    pub fn ui_pointer(self) -> bool {
        matches!(
            self,
            Mouse(Primary | Secondary | Middle) | WheelUp | WheelDown
        )
    }
}

#[derive(Clone, Debug)]
pub(super) struct Bindings([Option<Button>; Binding::ALL.len()]);
impl Default for Bindings {
    fn default() -> Self {
        Self(std::array::from_fn(|i| Binding::ALL[i].default_button()))
    }
}
impl Bindings {
    // Inventory clicks are handled by the UI. Their modifier can deliberately
    // reuse a gameplay key, but it mustn't close the bag or swap a belt slot.
    fn gameplay(&self, button: Button) -> Option<Binding> {
        Binding::ALL
            .iter()
            .copied()
            .find(|&a| a != Binding::QuickMove && self.0[a as usize] == Some(button))
    }
    fn valid_quick_move(&self) -> bool {
        self.0[Binding::QuickMove as usize].is_none_or(|button| {
            !button.ui_pointer()
                && !self
                    .gameplay(button)
                    .is_some_and(|a| a == Binding::Inventory || Binding::SLOTS.contains(&a))
        })
    }
}
impl Serialize for Bindings {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Binding::ALL
            .iter()
            .map(|a| (a.id(), self.0[*a as usize].map(Button::name)))
            .collect::<BTreeMap<_, _>>()
            .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Bindings {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let values = serde_json::Value::deserialize(d)?;
        let mut result = Self([None; Binding::ALL.len()]);
        let mut missing = [true; Binding::ALL.len()];
        // Reserve every explicit assignment (including null = Unbound) before
        // filling absent defaults. An old Forward on F must still win over Eat.
        for &a in Binding::ALL {
            let value = if values.is_array() {
                Binding::LEGACY
                    .iter()
                    .position(|&k| k == a)
                    .and_then(|n| values.get(n))
            } else {
                values.get(a.id())
            };
            if let Some(b) = value.and_then(|v| v.as_str()).and_then(Button::parse)
                && (a == Binding::QuickMove || result.gameplay(b).is_none())
            {
                result.0[a as usize] = Some(b);
                missing[a as usize] = false;
            } else if !values.is_array() && value.is_some_and(serde_json::Value::is_null) {
                missing[a as usize] = false;
            }
        }
        for &a in Binding::ALL {
            if missing[a as usize]
                && (a == Binding::QuickMove
                    || a.default_button()
                        .and_then(|b| result.gameplay(b))
                        .is_none())
            {
                result.0[a as usize] = a.default_button();
            }
        }
        if !result.valid_quick_move() {
            result.0[Binding::QuickMove as usize] = None;
        }
        Ok(result)
    }
}

impl Preferences {
    pub fn button(&self, a: Binding) -> Option<Button> {
        self.bindings.0[a as usize]
    }
    pub fn action(&self, button: Button) -> Option<Binding> {
        self.bindings.gameplay(button)
    }
    pub fn hint(&self, a: Binding) -> &'static str {
        self.button(a).map_or("Unbound", Button::name)
    }
    pub fn use_hint(&self, touch: bool) -> &'static str {
        if touch {
            "Tap Use"
        } else if self.button(Binding::Use).is_none() {
            "Bind Use"
        } else {
            self.hint(Binding::Use)
        }
    }
    fn assign(&mut self, a: Binding, button: Option<Button>) {
        self.notice.clear();
        let before = self.bindings.clone();
        if a != Binding::QuickMove
            && let Some(other) = button.and_then(|b| self.action(b))
            && a != other
        {
            self.bindings.0.swap(a as usize, other as usize);
            self.notice = format!(
                "{} now uses {}. {} → {}",
                a.label(),
                self.hint(a),
                other.label(),
                self.hint(other)
            );
        } else {
            self.bindings.0[a as usize] = button;
        }
        if !self.bindings.valid_quick_move() {
            self.bindings = before;
            self.notice =
                "Quick move needs a hold key separate from Inventory and slot keys.".into();
        } else if a == Binding::QuickMove && button.is_some() {
            self.notice = "Quick move works in inventory. Its key can also be used in play.".into();
        }
    }
    pub(super) fn capture_binding(&mut self, ctx: &egui::Context) -> bool {
        let Some(a) = self.waiting else { return false };
        if crate::game_app::pad_ui::navigation(ctx).active
            || ctx.input(|i| !i.focused || i.events.contains(&Event::WindowFocused(false)))
        {
            self.waiting = None;
            return true;
        }
        let button = ctx.input_mut(|i| {
            let b =
                i.events
                    .iter()
                    .find_map(|event| match event {
                        Event::MouseWheel {
                            delta, modifiers, ..
                        } if !modifiers.command && !modifiers.ctrl && delta.y.abs() > 0. => {
                            Some(Button::wheel(delta.y))
                        }
                        _ => Button::edge(event)
                            .and_then(|(button, pressed)| pressed.then_some(button)),
                    })
                    .or_else(|| Button::MODIFIERS.into_iter().find(|b| b.down(i)));
            if b.is_some() {
                i.events.clear();
                i.smooth_scroll_delta = egui::Vec2::ZERO;
            }
            b
        });
        if let Some(button) = button {
            self.waiting = None;
            if button != Button::Key(Key::Escape) {
                self.assign(a, Some(button));
            }
        }
        true
    }

    pub(super) fn controls(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().button_padding = egui::vec2(4., 2.);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Search controls")
                    .desired_width((ui.available_width() - 125.).max(78.)),
            );
            if ui.button("Reset all keys").clicked() {
                self.bindings = Bindings::default();
                self.notice.clear();
            }
        });
        if self.waiting.is_some() {
            ui.colored_label(
                crate::game_app::HINT,
                "Press a key, mouse button or wheel. Esc cancels.",
            );
        } else if self.notice.is_empty() {
            ui.label("Choosing an assigned key swaps the two controls.");
        } else {
            ui.colored_label(crate::game_app::HINT, &self.notice);
        }
        let query = self.filter.trim().to_lowercase();
        if query.is_empty() || "mouse sensitivity invert mouse y".contains(&query) {
            ui.add(egui::Slider::new(&mut self.sensitivity, 0.15..=3.0).text("Mouse sensitivity"));
            ui.checkbox(&mut self.invert_y, "Invert mouse Y");
        }
        let mut group = "";
        let width = ui.available_width();
        for &a in Binding::ALL {
            let key = self.hint(a);
            if ![a.group(), a.label(), key]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
            {
                continue;
            }
            if a.group() != group {
                group = a.group();
                ui.separator();
                ui.strong(group);
            }
            let waiting = self.waiting == Some(a);
            let narrow = width < 430.;
            if narrow {
                ui.label(a.label());
            }
            ui.horizontal(|ui| {
                if !narrow {
                    ui.add_sized([width - 254., 26.], egui::Label::new(a.label()).wrap());
                }
                let title = if waiting { "Press input…" } else { key };
                let r = ui
                    .add_sized(
                        [94., 26.],
                        egui::Button::new(title).truncate().selected(waiting),
                    )
                    .on_hover_text(title);
                if r.clicked() {
                    self.waiting = Some(a);
                    self.notice.clear();
                    r.surrender_focus();
                }
                if ui.button("Unbind").clicked() {
                    self.assign(a, None);
                }
                if ui.button("Reset").clicked() {
                    self.assign(a, a.default_button());
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Binding::*;

    #[test]
    fn stable_ids_round_trip_legacy_priority_and_unbound_actions() {
        let prefs: Preferences =
            serde_json::from_str(r#"{"bindings":["F","F5","Left","Right","T","Q"],"music":0.22}"#)
                .unwrap();
        assert_eq!(prefs.button(Forward), key(Key::F));
        assert_eq!(prefs.button(Back), key(Key::F5));
        assert_eq!(prefs.button(Left), key(Key::ArrowLeft));
        assert_eq!(prefs.button(Inventory), key(Key::Q));
        for lost in [Eat, Perspective, LookLeft, LookRight, Chat, Drop] {
            assert_eq!(prefs.button(lost), None, "{lost:?}");
        }
        let encoded = serde_json::to_value(&prefs).unwrap();
        assert_eq!(encoded["bindings"]["inventory"], "Q");
        assert_eq!(encoded["bindings"]["use"], "Right-click");
        assert!(encoded["bindings"]["perspective"].is_null());
        assert_eq!(
            encoded["bindings"].as_object().unwrap().len(),
            Binding::ALL.len()
        );
        let after: Preferences = serde_json::from_value(encoded).unwrap();
        assert_eq!(prefs.bindings.0, after.bindings.0);
        assert_eq!(after.music, 0.22);
    }

    #[test]
    fn desktop_profile_keeps_every_assignment_across_restarts() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("preferences.json");
        std::fs::write(
            &path,
            r#"{"bindings":["G","X","A","D","Space","T"],"music":0.21}"#,
        )?;
        let mut prefs = Preferences::load(root.path());
        assert_eq!(prefs.button(Forward), key(Key::G));
        assert_eq!(prefs.button(Chat), None);
        assert_eq!(prefs.button(Inventory), key(Key::T));
        prefs.assign(Use, Some(Mouse(Extra1)));
        prefs.assign(Sneak, key(Key::Z));
        prefs.assign(Debug, None);
        prefs.assign(Perspective, Some(WheelUp));
        prefs.save(root.path())?;
        let restored = Preferences::load(root.path());
        assert_eq!(restored.bindings.0, prefs.bindings.0);
        assert_eq!(restored.button(Debug), None);
        assert_eq!(restored.button(Previous), key(Key::F5));
        assert_eq!(restored.music, 0.21);
        Ok(())
    }

    #[test]
    fn inventory_modifier_reuses_a_gameplay_key_but_never_a_slot_or_close_key() {
        let mut prefs = Preferences::default();
        prefs.assign(QuickMove, key(Key::W));
        prefs.assign(Sneak, key(Key::X));
        let saved = serde_json::to_value(&prefs).unwrap();
        let mut restored: Preferences = serde_json::from_value(saved).unwrap();
        assert_eq!(restored.button(QuickMove), key(Key::W));
        assert_eq!(restored.action(Button::Key(Key::W)), Some(Forward));
        assert_eq!(restored.button(Sneak), key(Key::X));
        for bad in [
            Button::Key(Key::E),
            Button::Key(Key::Num1),
            Mouse(Secondary),
            WheelDown,
        ] {
            restored.assign(QuickMove, Some(bad));
            assert_eq!(restored.button(QuickMove), key(Key::W));
            assert!(!restored.notice.is_empty());
        }
        restored.assign(Inventory, key(Key::W));
        assert_eq!(restored.button(Inventory), key(Key::E));
        restored.assign(QuickMove, None);
        restored.assign(Inventory, key(Key::W));
        assert_eq!(restored.button(Inventory), key(Key::W));
    }

    #[test]
    fn malformed_or_missing_controls_keep_other_preferences() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"music":0.2,"bindings":{"look_up":false,"forward":"Escape","inventory":"W","back":null,"use":"bad","attack":"Mouse 4"}}"#
        ).unwrap();
        assert_eq!(prefs.music, 0.2);
        assert_eq!(prefs.button(Forward), None);
        assert_eq!(prefs.button(Back), None);
        assert_eq!(prefs.button(LookUp), key(Key::ArrowUp));
        assert_eq!(prefs.button(Use), Some(Mouse(Secondary)));
        assert_eq!(prefs.button(Attack), Some(Mouse(Extra1)));
    }

    #[test]
    fn capture_swaps_mouse_modifier_and_wheel_then_unbinds_and_resets() {
        let mut prefs = Preferences::default();
        let ctx = egui::Context::default();
        for (event, modifiers, expected) in [
            (
                Event::PointerButton {
                    pos: egui::Pos2::ZERO,
                    button: Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Modifiers::NONE,
                Mouse(Secondary),
            ),
            (Event::PointerGone, egui::Modifiers::SHIFT, Shift),
            (
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., -1.),
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Modifiers::NONE,
                WheelDown,
            ),
        ] {
            ctx.begin_pass(egui::RawInput {
                events: vec![event],
                modifiers,
                ..Default::default()
            });
            prefs.waiting = Some(Perspective);
            assert!(prefs.capture_binding(&ctx));
            assert_eq!(prefs.action(expected), Some(Perspective));
            assert!(!prefs.notice.is_empty());
            assert!(ctx.input(|i| i.events.is_empty()));
            let _ = ctx.end_pass();
        }
        prefs.assign(Perspective, None);
        assert_eq!(prefs.hint(Perspective), "Unbound");
        prefs.assign(Perspective, Perspective.default_button());
        assert_eq!(prefs.hint(Perspective), "F5");
        assert_eq!(prefs.button(Use), None);
    }
}
