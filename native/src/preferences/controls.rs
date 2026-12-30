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
        SwapHands, "swap_hands", "Swap hands", key(Key::X);
        Drop, "drop", "Drop item", key(Key::Q);
        Inventory, "inventory", "Open / close inventory", key(Key::E);
    }
    "View" {
        Perspective, "perspective", "Cycle perspective (first / third person)", platform(Button::Key(Key::F5), Key::V);
        Advanced, "advanced", "Advanced tooltips", key(Key::I);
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
        Achievements, "achievements", "Open / close achievements", key(Key::L);
    }
}
impl Binding {
    fn accepts(self, button: Button) -> bool {
        // Book dialogs need ordinary clicks and scrolling even on small screens.
        match self {
            Self::BookBack | Self::BookNext => !button.ui_pointer(),
            Self::Achievements => matches!(button, Button::Key(_) | Mouse(Extra1 | Extra2)),
            Self::Eat => !matches!(button, WheelUp | WheelDown),
            _ => true,
        }
    }

    fn active_in_inventory(self) -> bool {
        matches!(self, Self::Inventory | Self::Advanced) || Self::SLOTS.contains(&self)
    }

    // Original profiles end at Inventory. Chat profiles append three keys.
    pub(super) const LEGACY: [Self; 9] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Inventory,
        Self::Chat,
        Self::Command,
        Self::Advanced,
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
    pub fn allows_input(m: egui::Modifiers) -> bool {
        !m.mac_cmd && !(cfg!(target_arch = "wasm32") && (m.ctrl || m.alt || m.command))
    }
    pub fn edge(e: &Event) -> Option<(Self, bool)> {
        match *e {
            Event::Key {
                key,
                physical_key,
                pressed,
                repeat: false,
                modifiers,
                ..
            } if !pressed || Self::allows_input(modifiers) => {
                // The logical key can change mid-press when Sneak is held.
                // Keep letter layouts logical, but identify the hotbar row
                // and shifted command slash by their unshifted key.
                let key = match physical_key {
                    // Shift+7 on some keyboards is the command key.
                    _ if key == Key::Slash => key,
                    Some(k) if k.name().as_bytes().first().is_some_and(u8::is_ascii_digit) => k,
                    Some(Key::Slash) if key == Key::Questionmark => Key::Slash,
                    _ => key,
                };
                Some((Self::Key(key), pressed))
            }
            Event::PointerButton {
                button, pressed, ..
            } => Some((Mouse(button), pressed)),
            _ => None,
        }
    }
    pub const MODIFIERS: [Self; 3] = [Shift, Ctrl, Alt];
    fn browser_shortcut(self) -> bool {
        match self {
            Ctrl | Alt | Mouse(Extra1 | Extra2) => true,
            Self::Key(k) => k
                .name()
                .strip_prefix('F')
                .is_some_and(|n| n.parse::<u8>().is_ok()),
            _ => false,
        }
    }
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
    // reuse a gameplay key if that action is inactive inside the inventory.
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
                    .is_some_and(Binding::active_in_inventory)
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
                && a.accepts(b)
                && (a == Binding::QuickMove || result.gameplay(b).is_none())
            {
                result.0[a as usize] = Some(b);
                missing[a as usize] = false;
            } else if !values.is_array() && value.is_some_and(serde_json::Value::is_null) {
                missing[a as usize] = false;
            }
        }
        for &a in Binding::ALL {
            // An explicit Quick move on I predates the inspector shortcut.
            if missing[a as usize]
                && !(a.active_in_inventory()
                    && a.default_button() == result.0[Binding::QuickMove as usize])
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

#[derive(Clone, Copy, Debug)]
pub(super) struct Proposal {
    action: Binding,
    button: Button,
    other: Option<Binding>,
}

impl Proposal {
    fn apply(self, bindings: &Bindings, swap: bool) -> Option<Bindings> {
        let mut next = bindings.clone();
        if let Some(other) = self.other {
            next.0[other as usize] = if swap {
                let old = bindings.0[self.action as usize];
                if old.is_some_and(|button| !other.accepts(button)) {
                    return None;
                }
                old
            } else {
                None
            };
        }
        next.0[self.action as usize] = Some(self.button);
        next.valid_quick_move().then_some(next)
    }
}

impl Preferences {
    #[cfg(target_arch = "wasm32")]
    pub fn waiting_for_binding(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn button(&self, a: Binding) -> Option<Button> {
        self.bindings.0[a as usize]
    }
    pub fn action(&self, button: Button) -> Option<Binding> {
        self.bindings.gameplay(button)
    }
    pub fn hint(&self, a: Binding) -> &'static str {
        self.button(a).map_or("Unbound", Button::name)
    }
    pub fn held_use_hint(&self) -> Option<&'static str> {
        self.button(Binding::Use)
            .filter(|button| Binding::Eat.accepts(*button))
            .map(Button::name)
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
    fn assign(&mut self, action: Binding, button: Option<Button>) {
        self.notice.clear();
        let Some(button) = button else {
            self.bindings.0[action as usize] = None;
            return;
        };
        if !action.accepts(button) {
            self.notice = if action == Binding::Eat {
                "Eating requires a held input. Choose a key or mouse button.".into()
            } else if action == Binding::Achievements {
                "Choose a key or side mouse button to open and close the journal.".into()
            } else {
                "Books need clicks and scrolling. Choose a key or a side mouse button.".into()
            };
            return;
        }
        if self.button(action) == Some(button) {
            return;
        }
        let other = self.action(button).filter(|_| action != Binding::QuickMove);
        let proposal = Proposal {
            action,
            button,
            other,
        };
        if proposal.apply(&self.bindings, false).is_none() {
            self.notice = format!(
                "{} cannot be shared. Quick move needs a hold key separate from Inventory, Advanced tooltips and slot keys.",
                button.name()
            );
            return;
        }
        self.pending = Some(proposal);
        if other.is_none() && !(cfg!(target_arch = "wasm32") && button.browser_shortcut()) {
            self.accept_binding(false);
        }
    }

    pub(super) fn accept_binding(&mut self, swap: bool) {
        let Some(change) = self.pending.take() else {
            return;
        };
        if let Some(next) = change.apply(&self.bindings, swap) {
            self.bindings = next;
            if let Some(other) = change.other {
                self.notice = format!(
                    "{} → {}. {} → {}",
                    change.action.label(),
                    self.hint(change.action),
                    other.label(),
                    self.hint(other)
                );
            } else if change.action == Binding::QuickMove {
                self.notice =
                    "Quick move works in inventory. Its key can also be used in play.".into();
            }
        }
    }

    pub(super) fn confirm_binding(&mut self, ctx: &egui::Context) {
        let Some(change) = self.pending else { return };
        if ctx.input(|i| !i.focused || i.events.contains(&Event::WindowFocused(false)))
            || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.pending = None;
            return;
        }
        let key = change.button.name();
        let contents = |ui: &mut egui::Ui| {
            crate::game_app::theme::menu_visuals(ui);
            ui.set_width((ctx.screen_rect().width() - 64.).clamp(186., 375.));
            ui.heading(format!("Use {key} for {}?", change.action.label()));
            if cfg!(target_arch = "wasm32") && change.button.browser_shortcut() {
                let warning = if matches!(change.button, Ctrl | Alt) {
                    "While held, this modifier reserves shortcuts for the browser and prevents movement keys. Choose a letter to move and sprint together."
                } else {
                    "Your browser may use this shortcut first. Choose a letter for more reliable input."
                };
                ui.colored_label(crate::game_app::HINT, warning);
            }
            if let Some(other) = change.other {
                ui.label(format!("{key} is already assigned to {}.", other.label()));
                let can_swap = self.button(change.action).is_some()
                    && change.apply(&self.bindings, true).is_some();
                if can_swap {
                    ui.label(format!(
                        "Swap gives {} the {} control.",
                        other.label(),
                        self.hint(change.action)
                    ));
                }
                ui.label(format!("Replace leaves {} unbound.", other.label()));
                ui.horizontal_wrapped(|ui| {
                    if can_swap && ui.button("Swap").clicked() {
                        self.accept_binding(true);
                    }
                    if ui.button("Replace").clicked() {
                        self.accept_binding(false);
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending = None;
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Use anyway").clicked() {
                        self.accept_binding(false);
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending = None;
                    }
                });
            }
        };
        let modal = egui::Modal::new("binding-choice".into())
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                crate::game_app::menu_frame()
                    .inner_margin(12)
                    .show(ui, contents)
            });
        if modal.should_close() {
            self.pending = None;
        }
    }
    fn begin_capture(&mut self, action: Binding, input: &egui::InputState) {
        self.waiting = Some(action);
        self.held_modifiers = Button::MODIFIERS.map(|button| button.down(input));
        self.notice.clear();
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
                    .or_else(|| {
                        let down = Button::MODIFIERS.map(|button| button.down(i));
                        let previous = std::mem::replace(&mut self.held_modifiers, down);
                        (0..down.len())
                            .find(|&n| down[n] && !previous[n])
                            .map(|n| Button::MODIFIERS[n])
                    });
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
            ui.label("If a control is taken, choose Swap, Replace or Cancel.");
        } else {
            ui.colored_label(crate::game_app::HINT, &self.notice);
        }
        #[cfg(target_arch = "wasm32")]
        ui.small("Browsers may intercept function keys, Ctrl, Alt and mouse navigation buttons.");
        let query = self.filter.trim().to_lowercase();
        if query.is_empty() || "mouse sensitivity invert mouse y".contains(&query) {
            ui.add(egui::Slider::new(&mut self.sensitivity, 0.15..=3.0).text("Mouse sensitivity"));
            ui.checkbox(&mut self.invert_y, "Invert mouse Y");
        }
        if "show advanced item details".contains(&query) || "advanced tooltips".contains(&query) {
            ui.checkbox(&mut self.advanced_tooltips, "Show advanced item details");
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
                let title = if waiting { "Waiting…" } else { key };
                let r = ui
                    .add_sized(
                        [94., 26.],
                        egui::Button::new(title).truncate().selected(waiting),
                    )
                    .on_hover_text(title);
                if r.clicked() {
                    ui.input(|input| self.begin_capture(a, input));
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
    fn wheel_use_can_interact_but_cannot_replace_an_unbound_eat_key() {
        let mut prefs = Preferences::default();
        prefs.assign(Eat, None);
        assert_eq!(prefs.held_use_hint(), Some("Right-click"));
        for button in [Some(WheelUp), Some(WheelDown), None] {
            prefs.bindings.0[Use as usize] = button;
            assert_eq!(prefs.held_use_hint(), None);
            assert_eq!(
                prefs.use_hint(false),
                button.map_or("Bind Use", Button::name)
            );
        }
    }

    #[test]
    fn achievement_shortcut_respects_older_bindings_and_leaves_dialog_clicks_alone() {
        let mut prefs = Preferences::default();
        assert_eq!(prefs.button(Achievements), key(Key::L));
        for button in [Mouse(Primary), Mouse(Secondary), WheelUp, WheelDown, Shift] {
            prefs.assign(Achievements, Some(button));
            assert!(prefs.pending.is_none());
            assert_eq!(prefs.button(Achievements), key(Key::L));
        }
        prefs.assign(Achievements, key(Key::K));
        let loaded: Preferences =
            serde_json::from_value(serde_json::to_value(&prefs).unwrap()).unwrap();
        assert_eq!(loaded.button(Achievements), key(Key::K));
        let older: Preferences = serde_json::from_str(r#"{"bindings":{"inventory":"L"}}"#).unwrap();
        assert_eq!(older.button(Inventory), key(Key::L));
        assert_eq!(older.button(Achievements), None);
    }

    #[test]
    fn eating_requires_a_control_that_can_be_held() {
        let mut prefs = Preferences::default();
        for wheel in [WheelUp, WheelDown] {
            prefs.assign(Eat, Some(wheel));
            assert!(prefs.pending.is_none());
            assert_eq!(prefs.button(Eat), Eat.default_button());
            assert!(prefs.notice.contains("held"));
        }
        let loaded: Preferences =
            serde_json::from_str(r#"{"bindings":{"eat":"Wheel down"}}"#).unwrap();
        assert_eq!(loaded.button(Eat), Eat.default_button());
        assert_eq!(loaded.button(Next), Next.default_button());
    }

    #[test]
    fn hotbar_and_command_keys_survive_shifted_symbols() {
        for (key, physical) in [
            (Key::Exclamationmark, Key::Num1),
            (Key::Questionmark, Key::Slash),
        ] {
            for pressed in [true, false] {
                assert_eq!(
                    Button::edge(&Event::Key {
                        key,
                        physical_key: Some(physical),
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::SHIFT,
                    }),
                    Some((Button::Key(physical), pressed))
                );
            }
        }
    }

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
        assert_eq!(encoded["bindings"]["swap_hands"], "X");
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
        assert_eq!(prefs.button(Back), key(Key::X));
        assert_eq!(prefs.button(SwapHands), None);
        assert_eq!(prefs.button(Chat), None);
        assert_eq!(prefs.button(Inventory), key(Key::T));
        prefs.assign(Use, Some(Mouse(Extra1)));
        prefs.assign(Sneak, key(Key::Z));
        prefs.assign(Debug, None);
        prefs.assign(Perspective, Some(WheelUp));
        prefs.accept_binding(true);
        prefs.save(root.path())?;
        let restored = Preferences::load(root.path());
        assert_eq!(restored.bindings.0, prefs.bindings.0);
        assert_eq!(restored.button(Debug), None);
        assert_eq!(restored.button(Previous), key(Key::F5));
        assert_eq!(restored.music, 0.21);
        Ok(())
    }

    #[test]
    fn inventory_modifier_can_share_only_actions_inactive_in_inventory() {
        let mut prefs = Preferences::default();
        prefs.assign(QuickMove, key(Key::W));
        prefs.assign(Sneak, key(Key::X));
        assert_eq!(prefs.button(Sneak), Some(Shift));
        prefs.accept_binding(true);
        let saved = serde_json::to_value(&prefs).unwrap();
        let mut restored: Preferences = serde_json::from_value(saved).unwrap();
        assert_eq!(restored.button(QuickMove), key(Key::W));
        assert_eq!(restored.action(Button::Key(Key::W)), Some(Forward));
        assert_eq!(restored.button(Sneak), key(Key::X));
        assert_eq!(restored.button(SwapHands), Some(Shift));
        for bad in [
            Button::Key(Key::I),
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
        restored.accept_binding(true);
        assert_eq!(restored.button(Inventory), key(Key::W));
    }

    #[test]
    fn an_existing_quick_move_binding_precedes_the_new_inspector_shortcut() {
        let mut prefs: Preferences =
            serde_json::from_str(r#"{"bindings":{"quick_move":"I"}}"#).unwrap();
        assert_eq!(prefs.button(QuickMove), key(Key::I));
        assert_eq!(prefs.button(Advanced), None);
        prefs.assign(Advanced, key(Key::I));
        assert_eq!(prefs.button(Advanced), None);
        prefs.assign(Advanced, key(Key::K));
        let saved = serde_json::to_value(&prefs).unwrap();
        let restored: Preferences = serde_json::from_value(saved).unwrap();
        assert_eq!(restored.button(QuickMove), key(Key::I));
        assert_eq!(restored.button(Advanced), key(Key::K));
    }

    #[test]
    fn proposals_are_transient_and_replacing_clears_only_the_displaced_action() {
        let mut prefs = Preferences::default();
        prefs.assign(Use, key(Key::Q));
        assert_eq!(prefs.pending.unwrap().other, Some(Drop));
        assert_eq!(prefs.button(Use), Some(Mouse(Secondary)));
        let saved: Preferences =
            serde_json::from_value(serde_json::to_value(&prefs).unwrap()).unwrap();
        assert!(saved.pending.is_none());
        assert_eq!(saved.button(Drop), key(Key::Q));
        prefs.accept_binding(false);
        assert_eq!(prefs.button(Use), key(Key::Q));
        assert_eq!(prefs.button(Drop), None);
        assert_eq!(prefs.button(Attack), Some(Mouse(Primary)));
        prefs.assign(Drop, Drop.default_button());
        assert_eq!(prefs.pending.unwrap().other, Some(Use));
        prefs.accept_binding(false);
        assert_eq!(prefs.button(Use), None);
        assert_eq!(prefs.button(Drop), key(Key::Q));
        for shortcut in [
            Ctrl,
            Alt,
            Button::Key(Key::F5),
            Button::Key(Key::F11),
            Mouse(Extra1),
        ] {
            assert!(shortcut.browser_shortcut());
        }
        assert!(!Button::Key(Key::F).browser_shortcut());
        assert!(!Shift.browser_shortcut());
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
    fn book_bindings_preserve_dialog_clicks_and_scrolling_on_capture_swap_and_load() {
        let mut prefs = Preferences::default();
        for button in [
            Mouse(Primary),
            Mouse(Secondary),
            Mouse(Middle),
            WheelUp,
            WheelDown,
        ] {
            prefs.assign(BookNext, Some(button));
            assert!(prefs.pending.is_none());
            assert!(!prefs.notice.is_empty());
            assert_eq!(prefs.button(BookNext), BookNext.default_button());
        }
        prefs.assign(Attack, BookBack.default_button());
        let proposal = prefs.pending.unwrap();
        assert!(proposal.apply(&prefs.bindings, true).is_none());
        assert!(proposal.apply(&prefs.bindings, false).is_some());
        let loaded: Preferences = serde_json::from_str(
            r#"{"bindings":{"book_back":"Left-click","book_next":"Wheel down"}}"#,
        )
        .unwrap();
        for action in [BookBack, BookNext, Attack, Next] {
            assert_eq!(loaded.button(action), action.default_button());
        }
    }

    #[test]
    fn capture_ignores_modifiers_held_before_the_picker_opens_until_repressed() {
        for button in Button::MODIFIERS {
            let mut prefs = Preferences::default();
            let ctx = egui::Context::default();
            let held = egui::Modifiers::SHIFT | egui::Modifiers::ALT | egui::Modifiers::CTRL;
            let mut released = held;
            match button {
                Shift => released.shift = false,
                Ctrl => released.ctrl = false,
                Alt => released.alt = false,
                _ => unreachable!(),
            }
            let draw = |prefs: &mut Preferences, modifiers, begin| {
                ctx.begin_pass(egui::RawInput {
                    modifiers,
                    ..Default::default()
                });
                if begin {
                    ctx.input(|i| prefs.begin_capture(Perspective, i));
                }
                assert!(prefs.capture_binding(&ctx));
                let _ = ctx.end_pass();
            };
            draw(&mut prefs, held, true);
            draw(&mut prefs, held, false);
            draw(&mut prefs, released, false);
            assert_eq!(prefs.waiting, Some(Perspective));
            draw(&mut prefs, held, false);
            prefs.accept_binding(false);
            assert_eq!(prefs.button(Perspective), Some(button));
        }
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
            assert_ne!(prefs.action(expected), Some(Perspective));
            prefs.accept_binding(true);
            assert_eq!(prefs.action(expected), Some(Perspective));
            assert!(!prefs.notice.is_empty());
            assert!(ctx.input(|i| i.events.is_empty()));
            let _ = ctx.end_pass();
        }
        prefs.assign(Perspective, None);
        assert_eq!(prefs.hint(Perspective), "Unbound");
        prefs.assign(Perspective, Perspective.default_button());
        prefs.accept_binding(false);
        assert_eq!(prefs.hint(Perspective), "F5");
        assert_eq!(prefs.button(Use), None);
    }
}
