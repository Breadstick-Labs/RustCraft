//! Resolve the physical controls once per frame. A held action must have
//! started in play. Menus retain their own unmodified pointer and text events.
use super::{Binding, PlayInput, Preferences, egui, lost_focus};
use crate::preferences::Button;

#[derive(Default)]
pub(in crate::game_app) struct Actions {
    pub(super) edges: Vec<(Binding, bool)>,
    // Touch actions follow keyboard and mouse edges in their original order.
    pub(super) touch_start: usize,
    // Index the Use presses made while Sneak was down. A later edge in
    // the same draw may already have changed the live movement keys.
    sneaking_uses: Vec<usize>,
    step: Option<usize>,
    jump: Option<usize>,
    held: u64,
    wheel_remainder: f32,
}

impl Actions {
    pub fn pressed(&self, a: Binding) -> bool {
        self.edges.contains(&(a, true))
    }
    pub(super) fn clicks(
        &self,
        range: std::ops::Range<usize>,
    ) -> impl Iterator<Item = (usize, super::EditIntent)> + '_ {
        use super::EditIntent;
        let (mut attack, mut usage) = (false, false);
        // Delay Use until release (or the slot boundary). An overlapping
        // Attack owns the gesture from its start, including both buttons.
        let mut pending = None;
        (range.start..=range.end).filter_map(move |i| {
            if i == range.end {
                return pending.take().map(|start| (start, EditIntent::Use));
            }
            match self.edges[i] {
                (Binding::Attack, down) => {
                    let press = down && !attack;
                    attack = down;
                    press.then(|| (pending.take().unwrap_or(i), EditIntent::Mine))
                }
                (Binding::Use, down) => {
                    if down && !usage && !attack {
                        pending = Some(i);
                    }
                    usage = down;
                    if down {
                        None
                    } else {
                        pending.take().map(|start| (start, EditIntent::Use))
                    }
                }
                _ => None,
            }
        })
    }
    pub(super) fn more_clicks(&self, intent: super::EditIntent, from: usize) -> usize {
        self.clicks(from..self.edges.len())
            .filter(|&(_, click)| click == intent)
            .take(super::GESTURES)
            .count()
            .saturating_sub(1)
    }

    // Share a sample only when the button and its meaning agree. Sneaking
    // can change a ride into an inventory request on the very same ray.
    pub(super) fn last_click_run(&self, from: usize) -> usize {
        let mut start = from;
        let mut previous = None;
        for (i, intent) in self.clicks(from..self.edges.len()) {
            let sneak = intent == super::EditIntent::Use && self.use_sneak(i);
            let click = (intent, sneak);
            if previous.is_some_and(|before| before != click) {
                start = i;
            }
            previous = Some(click);
        }
        start
    }

    pub fn held(&self, a: Binding) -> bool {
        self.held & (1 << a as usize) != 0
    }
    pub(super) fn use_sneak(&self, index: usize) -> bool {
        // Touch can deliver both Use and Sneak before the same paint.
        // The live stance belongs to movement, even if the press came first.
        self.sneaking_uses.binary_search(&index).is_ok()
    }

    // A jump can start in between two stationary clicks. Keep the step
    // behind both presses and the jump with the second.
    pub(super) fn order(
        &self,
        clicks: impl Iterator<Item = usize>,
        pad: &super::gamepad::Frame,
    ) -> (usize, usize) {
        let Some(start) = self.step.or(self.jump) else {
            return (0, 0);
        };
        if start == 0 || pad.walk != glam::Vec2::ZERO {
            return (0, 0);
        }
        let jump = if pad.held(super::gamepad::A) || pad.hit(super::gamepad::A) {
            0
        } else {
            self.jump.unwrap_or(0)
        };
        clicks
            .take_while(|&edge| edge < start)
            .fold((0, 0), |(count, prior), edge| {
                (count + 1, prior + usize::from(edge < jump))
            })
    }

    fn edge(&mut self, a: Binding, pressed: bool, modifier: Option<bool>) {
        use Binding::{Back, Forward, Left, Right};
        const WALK: [Binding; 4] = [Forward, Back, Left, Right];
        if pressed {
            if WALK.contains(&a) {
                self.step.get_or_insert(self.edges.len());
            } else if a == Binding::Jump {
                self.jump.get_or_insert(self.edges.len());
            } else if matches!(a, Binding::Attack | Binding::Use)
                && WALK.iter().any(|key| self.held(*key))
            {
                // Already moving when this draw began.
                self.step.get_or_insert(0);
            }
        }
        if pressed && a == Binding::Use && modifier.unwrap_or_else(|| self.held(Binding::Sneak)) {
            self.sneaking_uses.push(self.edges.len());
        }
        // Clear only the partial motion that preceded a numbered selection.
        if pressed && Binding::SLOTS.contains(&a) {
            self.wheel_remainder = 0.;
        }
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
            wheel_remainder: self.wheel_remainder,
            ..Default::default()
        };
        // Modifier keys arrive as snapshots on each event. Ignore a key
        // held across a menu until its next press, just as movement does.
        let sneak = Button::MODIFIERS
            .into_iter()
            .zip(self.modifiers)
            .find_map(|(button, down)| {
                (prefs.button(Binding::Sneak) == Some(button)
                    && (!down || frame.held(Binding::Sneak)))
                .then_some(button)
            });
        let modifier = |m: egui::Modifiers| match sneak {
            Some(Button::Shift) => Some(m.shift),
            Some(Button::Ctrl) => Some(m.ctrl),
            Some(Button::Alt) => Some(m.alt),
            _ => None,
        };
        for event in &input.events {
            if let Some((button, pressed)) = Button::edge(event)
                && let Some(a) = prefs.action(button)
            {
                let state = match event {
                    egui::Event::Key { modifiers, .. }
                    | egui::Event::PointerButton { modifiers, .. } => modifier(*modifiers),
                    _ => None,
                };
                frame.edge(a, pressed, state);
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
                    if motion.signum() != frame.wheel_remainder.signum() || motion.abs() >= 1. {
                        frame.wheel_remainder = 0.;
                    }
                    frame.wheel_remainder += motion.clamp(-1., 1.);
                    let step = frame.wheel_remainder.trunc();
                    frame.wheel_remainder -= step;
                    if step != 0.
                        && let Some(a) = prefs.action(Button::wheel(step))
                    {
                        frame.edge(a, true, modifier(*modifiers));
                        frame.edge(a, false, None);
                    }
                }
            }
        }
        for (m, last) in Button::MODIFIERS.into_iter().zip(&mut self.modifiers) {
            let pressed = m.down(input);
            if std::mem::replace(last, pressed) != pressed
                && let Some(a) = prefs.action(m)
            {
                frame.edge(a, pressed, None);
            }
        }
        frame.touch_start = frame.edges.len();
        #[cfg(any(target_arch = "wasm32", test))]
        for (action, pressed) in self.touch.drain(..) {
            frame.edge(action, pressed, None);
        }
        self.held = frame.held;
        self.wheel_remainder = frame.wheel_remainder;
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
        #[cfg(any(target_arch = "wasm32", test))]
        self.touch.clear();
    }
}
