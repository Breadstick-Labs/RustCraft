//! Resolve the physical controls once per frame. A held action must have
//! started in play. Menus retain their own unmodified pointer and text events.
use super::{Binding, PlayInput, Preferences, egui, lost_focus};
use crate::preferences::Button;

#[derive(Default)]
pub(in crate::game_app) struct Actions {
    pub(super) edges: Vec<(Binding, bool)>,
    held: u64,
}

impl Actions {
    pub fn pressed(&self, a: Binding) -> bool {
        self.edges.contains(&(a, true))
    }
    pub fn held(&self, a: Binding) -> bool {
        self.held & (1 << a as usize) != 0
    }
    pub fn slot(&self) -> Option<usize> {
        self.edges.iter().rev().find_map(|&(action, pressed)| {
            Binding::SLOTS
                .iter()
                .position(|&slot| pressed && action == slot)
        })
    }
    fn edge(&mut self, a: Binding, pressed: bool) {
        let bit = 1 << a as usize;
        if pressed {
            self.held |= bit;
        } else {
            self.held &= !bit;
        }
        self.edges.push((a, pressed));
    }
}

impl PlayInput {
    // winit can report a different symbol on repeat or release after Shift
    // changes. Pin the first logical key before egui computes repeat flags.
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::game_app) fn play_keys(&mut self, events: &mut [egui::Event]) {
        for event in events {
            match event {
                egui::Event::WindowFocused(false) => self.physical_keys.clear(),
                egui::Event::Key {
                    key,
                    physical_key: Some(code),
                    pressed,
                    ..
                } => {
                    if let Some(i) = self.physical_keys.iter().position(|(k, _)| k == code) {
                        *key = self.physical_keys[i].1;
                        if !*pressed {
                            self.physical_keys.swap_remove(i);
                        }
                    } else if *pressed {
                        self.physical_keys.push((*code, *key));
                    }
                }
                _ => {}
            }
        }
    }

    pub(in crate::game_app) fn actions(
        &mut self,
        input: &egui::InputState,
        prefs: &Preferences,
    ) -> Actions {
        if lost_focus(input) {
            // The touch Chat button focuses the text field during the tap
            // for mobile keyboards. Keep just that explicit activation when
            // the canvas loses focus. Window blur cancels taps in touch.js.
            #[cfg(target_arch = "wasm32")]
            let open_chat = self.touch.contains(&(Binding::Chat, true));
            self.suspend_actions(input);
            #[cfg(target_arch = "wasm32")]
            if open_chat {
                return Actions {
                    edges: vec![(Binding::Chat, true), (Binding::Chat, false)],
                    ..Default::default()
                };
            }
            return Actions::default();
        }
        let mut frame = Actions {
            held: self.held,
            ..Default::default()
        };
        for event in &input.events {
            if let Some((button, pressed)) = Button::edge(event)
                && let Some(a) = prefs.action(button)
            {
                frame.edge(a, pressed);
            } else if let egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
            } = event
                && Button::allows_input(*modifiers)
            {
                let motion = match unit {
                    egui::MouseWheelUnit::Point => delta.y / 40.,
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                };
                // Accumulate trackpad motion and cap a single notch at one step.
                if motion.is_finite() && motion != 0. {
                    if motion.signum() != self.wheel_remainder.signum() || motion.abs() >= 1. {
                        self.wheel_remainder = 0.;
                    }
                    self.wheel_remainder += motion.clamp(-1., 1.);
                    let step = self.wheel_remainder.trunc();
                    self.wheel_remainder -= step;
                    if step != 0.
                        && let Some(a) = prefs.action(Button::wheel(step))
                    {
                        frame.edge(a, true);
                        frame.edge(a, false);
                    }
                }
            }
        }
        for (m, last) in Button::MODIFIERS.into_iter().zip(&mut self.modifiers) {
            let pressed = m.down(input);
            if std::mem::replace(last, pressed) != pressed
                && let Some(a) = prefs.action(m)
            {
                frame.edge(a, pressed);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            for (action, pressed) in self.touch.drain(..) {
                frame.edge(action, pressed);
            }
        }
        self.held = frame.held;
        #[cfg(target_arch = "wasm32")]
        for (action, pressed) in [
            (Binding::Sneak, crate::web::touch_sneak()),
            (Binding::Sprint, crate::web::touch_sprint()),
        ] {
            if pressed {
                frame.held |= 1 << action as usize;
            }
        }
        frame
    }

    pub(super) fn suspend_actions(&mut self, input: &egui::InputState) {
        self.held = 0;
        #[cfg(not(target_arch = "wasm32"))]
        self.physical_keys.clear();
        self.modifiers = Button::MODIFIERS.map(|b| b.down(input));
        #[cfg(target_arch = "wasm32")]
        self.touch.clear();
    }
}
