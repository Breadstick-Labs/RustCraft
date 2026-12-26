use super::Sample;
use glam::Vec2;

#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Device(Option<gilrs::Gilrs>);

#[cfg(not(target_arch = "wasm32"))]
impl Default for Device {
    fn default() -> Self {
        // A missing platform driver must not prevent launch.
        Self(gilrs::Gilrs::new().ok())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Device {
    pub fn poll(&mut self) -> Option<Sample> {
        use gilrs::{Axis, Button::*, EventType};
        const ORDER: [gilrs::Button; 16] = [
            South,
            East,
            West,
            North,
            LeftTrigger,
            RightTrigger,
            LeftTrigger2,
            RightTrigger2,
            Select,
            Start,
            LeftThumb,
            RightThumb,
            DPadUp,
            DPadDown,
            DPadLeft,
            DPadRight,
        ];
        let buttons = |pad: gilrs::Gamepad<'_>| {
            let mut down = 0;
            for (i, button) in ORDER.iter().enumerate() {
                if pad.is_pressed(*button) {
                    down |= 1 << i;
                }
            }
            down
        };
        let gilrs = self.0.as_mut()?;
        // Seed the edge detector before next_event updates the cached buttons.
        let mut edges = Sample::default();
        let first = gilrs.gamepads().next().map(|(id, pad)| {
            edges.down = buttons(pad);
            id
        });
        while let Some(event) = gilrs.next_event() {
            if Some(event.id) != first {
                continue;
            }
            let (button, pressed) = match event.event {
                EventType::ButtonPressed(button, _) => (button, true),
                EventType::ButtonReleased(button, _) => (button, false),
                _ => continue,
            };
            if let Some(i) = ORDER.iter().position(|b| *b == button) {
                edges.button(1 << i, pressed);
            }
        }
        let (id, pad) = gilrs.gamepads().next()?;
        Some(Sample {
            id: id.into(),
            down: buttons(pad),
            taps: if Some(id) == first { edges.taps } else { 0 },
            walk: Vec2::new(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY)),
            look: Vec2::new(pad.value(Axis::RightStickX), -pad.value(Axis::RightStickY)),
        })
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub(super) struct Device;

#[cfg(target_arch = "wasm32")]
impl Device {
    pub fn poll(&mut self) -> Option<Sample> {
        let [id, buttons, x, y, rx, ry]: [f32; 6] =
            crate::web::gamepad_sample().as_slice().try_into().ok()?;
        Some(Sample {
            id: id as usize,
            down: buttons as u16,
            taps: 0,
            walk: Vec2::new(x, -y),
            look: Vec2::new(rx, ry),
        })
    }
}
