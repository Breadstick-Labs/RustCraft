use eframe::egui;
use serde::{Deserialize, Serialize};

// Physical indices follow the Web standard layout on both platforms.
// Gameplay bindings are a permutation. Menu controls stay fixed so a
// remap can never lock a player out of Settings.
pub(super) const BUTTONS: [&str; 16] = [
    "A",
    "B",
    "X",
    "Y",
    "LB",
    "RB",
    "LT",
    "RT",
    "View",
    "Menu",
    "LS",
    "RS",
    "D-pad up",
    "D-pad down",
    "D-pad left",
    "D-pad right",
];
const ACTIONS: [&str; 16] = [
    "Jump / swim",
    "Drop one",
    "Crafting",
    "Inventory",
    "Previous slot",
    "Next slot",
    "Use / place",
    "Mine / attack",
    "Player list",
    "Pause",
    "Sprint",
    "Sneak / descend",
    "Camera",
    "Unassigned",
    "Pick block",
    "Chat",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Overlay {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub(super) move_deadzone: f32,
    pub(super) look_deadzone: f32,
    pub sensitivity: f32,
    pub invert_y: bool,
    pub(super) toggle_sprint: bool,
    pub(super) toggle_sneak: bool,
    pub(super) overlay: Overlay,
    bindings: [u8; 16],
    #[serde(skip)]
    waiting: Option<usize>,
}

const DEFAULT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

impl Default for Settings {
    fn default() -> Self {
        Self {
            move_deadzone: 0.18,
            look_deadzone: 0.14,
            sensitivity: 1.,
            invert_y: false,
            toggle_sprint: true,
            toggle_sneak: false,
            overlay: Overlay::Auto,
            bindings: DEFAULT,
            waiting: None,
        }
    }
}

impl Settings {
    pub fn validate(&mut self) {
        self.move_deadzone = self.move_deadzone.clamp(0.05, 0.5);
        self.look_deadzone = self.look_deadzone.clamp(0.05, 0.5);
        self.sensitivity = self.sensitivity.clamp(0.15, 3.);
        let mut sorted = self.bindings;
        sorted.sort_unstable();
        if sorted != DEFAULT || self.bindings[9] != 9 {
            self.bindings = DEFAULT;
        }
    }

    pub(crate) fn use_button(&self) -> &'static str {
        BUTTONS[usize::from(self.bindings[super::LT.trailing_zeros() as usize])]
    }

    pub(crate) fn sneak_button(&self) -> &'static str {
        BUTTONS[usize::from(self.bindings[super::RS.trailing_zeros() as usize])]
    }

    pub(super) fn map(&self, physical: u16) -> u16 {
        self.bindings
            .iter()
            .enumerate()
            .fold(0, |bits, (i, b)| bits | (((physical >> b) & 1) << i))
    }

    pub(super) fn capture(&mut self, pressed: u16) -> bool {
        let Some(index) = self.waiting else {
            return false;
        };
        if pressed != 0 {
            let button = pressed.trailing_zeros() as u8;
            if button != 9
                && let Some(other) = self.bindings.iter().position(|&b| b == button)
            {
                self.bindings.swap(index, other);
            }
            self.waiting = None;
        }
        true
    }

    pub fn cancel(&mut self) -> bool {
        self.waiting.take().is_some()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.label("Left stick moves • Right stick looks");
        ui.add(egui::Slider::new(&mut self.sensitivity, 0.15..=3.).text("Look speed"));
        ui.add(egui::Slider::new(&mut self.move_deadzone, 0.05..=0.5).text("Move deadzone"));
        ui.add(egui::Slider::new(&mut self.look_deadzone, 0.05..=0.5).text("Look deadzone"));
        ui.checkbox(&mut self.invert_y, "Invert look Y");
        ui.checkbox(&mut self.toggle_sprint, "Toggle sprint");
        ui.checkbox(&mut self.toggle_sneak, "Toggle sneak");
        #[cfg(target_arch = "wasm32")]
        ui.horizontal_wrapped(|ui| {
            ui.label("Touch");
            ui.selectable_value(&mut self.overlay, Overlay::Auto, "Auto");
            ui.selectable_value(&mut self.overlay, Overlay::Always, "Always");
            ui.selectable_value(&mut self.overlay, Overlay::Never, "Never");
        });
        if ui.button("Reset controller").clicked() {
            *self = Self::default();
        }
        ui.separator();
        ui.add_space(7.);
        ui.label("Choose an action and press a button to swap. Menu cancels.");
        for (i, label) in ACTIONS.iter().enumerate() {
            if i == 9 {
                continue;
            }
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [110., 26.],
                        egui::Button::new(if self.waiting == Some(i) {
                            "Press button"
                        } else {
                            BUTTONS[self.bindings[i] as usize]
                        }),
                    )
                    .clicked()
                {
                    self.waiting = (self.waiting != Some(i)).then_some(i);
                }
                ui.label(*label);
            });
        }
    }
}

#[test]
fn old_preferences_defaults_swaps_and_corrupt_bindings_are_safe() {
    let mut settings: Settings = serde_json::from_str("{}").unwrap();
    settings.waiting = Some(0);
    assert!(settings.capture(super::Y));
    let mut restored: Settings =
        serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    restored.validate();
    assert_eq!(restored.map(super::Y), super::A);
    assert_eq!(restored.map(super::A), super::Y);
    assert_eq!(restored.use_button(), "LT");
    restored.waiting = Some(super::LT.trailing_zeros() as usize);
    assert!(restored.capture(super::RT));
    assert_eq!(restored.use_button(), "RT");
    restored.waiting = Some(0);
    assert!(restored.capture(super::MENU));
    assert_eq!(restored.map(super::MENU), super::MENU);
    restored.bindings[1] = 255;
    restored.validate();
    assert_eq!(restored.bindings, DEFAULT);
}
