//! Short-lived, server-confirmed sounds. The device owns the transition,
//! so a blocked stroke, a failed click or a steady input stays silent.
use super::{Cell, Machines};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceSound {
    Lever(bool),
    Button(bool),
    WoodPlate(bool),
    StonePlate(bool),
    WoodDoor(bool),
    IronDoor(bool),
    Hatch(bool),
    Gate(bool),
    Piston(bool),
    Dispense,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEvent {
    pub tick: u64,
    pub at: Cell,
    pub sound: DeviceSound,
}

impl DeviceSound {
    /// Relative source level, before distance attenuation and the sound slider.
    pub fn volume(self) -> f32 {
        use DeviceSound::*;
        match self {
            Lever(_) | Button(_) | WoodPlate(_) | StonePlate(_) => 0.3,
            WoodDoor(_) | IronDoor(_) | Hatch(_) | Gate(_) => 0.9,
            Piston(_) => 0.5,
            Dispense | Empty => 1.,
        }
    }
}

impl DeviceEvent {
    const HISTORY: usize = 512;
    pub const WINDOW: u64 = crate::SOUND_WINDOW;
    pub const PER_LISTENER: usize = 32;

    pub fn radius(self) -> f32 {
        if matches!(self.sound, DeviceSound::Piston(_)) {
            8.
        } else {
            16.
        }
    }

    pub fn gain(self, feet: [f32; 3]) -> Option<f32> {
        let distance_sq: f32 = self
            .at
            .into_iter()
            .zip(feet)
            .map(|(cell, point)| (cell as f32 + 0.5 - point).powi(2))
            .sum();
        let radius = self.radius();
        (distance_sq < radius * radius).then(|| 1. - distance_sq.sqrt() / radius)
    }
}

impl Machines {
    pub(super) fn emit(&mut self, tick: u64, at: Cell, sound: DeviceSound) {
        if self.sounds.len() >= DeviceEvent::HISTORY {
            self.sounds.pop_front();
        }
        self.sounds.push_back(DeviceEvent { tick, at, sound });
    }

    /// Newest first. Distant activity does not consume the listener's allowance.
    pub fn audible_devices(
        &self,
        now: u64,
        feet: [f32; 3],
    ) -> impl Iterator<Item = DeviceEvent> + '_ {
        self.sounds
            .iter()
            .rev()
            .copied()
            .take_while(move |s| now.wrapping_sub(s.tick) < DeviceEvent::WINDOW)
            .filter(move |s| s.gain(feet).is_some())
            .take(DeviceEvent::PER_LISTENER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_one_history_for_multiple_visitors_with_independent_budgets() {
        let mut m = Machines::default();
        let a = [0.5; 3];
        let b = [80.5, 0.5, 0.5];
        for n in 0..600 {
            m.emit(12, [0; 3], DeviceSound::Lever(n % 2 == 0));
        }
        m.emit(13, [80, 0, 0], DeviceSound::Empty);
        assert_eq!(m.sounds.len(), DeviceEvent::HISTORY);
        assert_eq!(m.audible_devices(13, b).count(), 1);
        assert_eq!(m.audible_devices(13, a).count(), DeviceEvent::PER_LISTENER);
        assert_eq!(
            m.audible_devices(19, a).next().unwrap().sound,
            DeviceSound::Lever(false)
        );
        assert_eq!(m.audible_devices(20, a).count(), 0);
        assert_eq!(m.audible_devices(21, b).count(), 0);
    }
}
