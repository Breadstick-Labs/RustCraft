//! Portable switch identity stays independent of mount pose and sampled power.
use super::Block;
use Block::*;

impl Block {
    /// Share the existing drive phases and support rules without changing a
    /// stack ID. Wood timing and weighting still come from the placed block.
    pub const fn circuit_id(self) -> u16 {
        match self.launch_id() {
            178 | 206 => 77,
            179 => 70,
            207 | 208 => 72,
            223 | 4176 => 50,
            // Patina can change without a circuit edit.
            4163..=4170 => 4163,
            id => id,
        }
    }

    pub const fn is_switch_addition(self) -> bool {
        self.state_id() >= OakButton.state_id()
            && self.state_id() <= HeavyWeightedPressurePlate15.state_id()
    }

    pub(super) fn wood_button_kind(self) -> usize {
        (self as usize - OakButton as usize) / 24
    }

    pub(super) fn wood_button(kind: usize, pose: usize, on: bool) -> Self {
        Self::ALL[OakButton as usize + 24 * kind + 2 * pose + usize::from(on)]
    }

    // Legacy controls keep their anchor in the machine node. New controls
    // also store their face and horizontal turn on the visible block.
    pub(crate) const fn mounted_control(self) -> bool {
        matches!(self.launch_id(), 69 | 77) && self.state_id() >= LeverFloorNorth.state_id()
    }

    pub(crate) fn button_pose(self) -> usize {
        if self.mounted_control() {
            return (self as usize - LeverFloorNorth as usize) % 24 / 2;
        }
        if self.launch_id() == 206 {
            return (self as usize - OakButton as usize) % 24 / 2;
        }
        Self::BUTTONS
            .iter()
            .position(|pair| pair.contains(&self))
            .expect("blackstone button")
    }

    /// The throw of a lever or depression of a button, independent of mounting.
    pub fn control_powered(self) -> bool {
        if self.mounted_control() {
            return (self as usize - LeverFloorNorth as usize) % 2 == 1;
        }
        if self.launch_id() == 206 {
            return (self as usize - OakButton as usize) % 2 == 1;
        }
        matches!(self, OnLever | DownButton)
            || self.launch_id() == 178 && Self::BUTTONS[self.button_pose()][1] == self
    }

    pub(crate) fn button_power(self, on: bool) -> Self {
        match self {
            Lever | OnLever => [Lever, OnLever][usize::from(on)],
            StoneButton | DownButton => [StoneButton, DownButton][usize::from(on)],
            _ if self.mounted_control() || matches!(self.launch_id(), 178 | 206) => {
                self.button_at(self.button_pose(), on)
            }
            _ => self,
        }
    }

    pub(super) fn button_at(self, pose: usize, on: bool) -> Self {
        if matches!(self.launch_id(), 69 | 77) {
            let first = if self.launch_id() == 69 {
                LeverFloorNorth
            } else {
                StoneButtonFloorNorth
            };
            return Self::ALL[first as usize + 2 * pose + usize::from(on)];
        }
        if self.launch_id() == 206 {
            return Self::wood_button(self.wood_button_kind(), pose, on);
        }
        Self::BUTTONS[pose][usize::from(on)]
    }

    pub(super) fn wood_plate_kind(self) -> usize {
        match self {
            WoodPlate | DownWoodPlate => 0,
            _ => 1 + (self as usize - SprucePressurePlate as usize) / 2,
        }
    }

    pub(super) fn wood_plate(kind: usize, on: bool) -> Self {
        if kind == 0 {
            return if on { DownWoodPlate } else { WoodPlate };
        }
        Self::ALL[SprucePressurePlate as usize + 2 * (kind - 1) + usize::from(on)]
    }

    /// The ordinary plates have two states. Weighted plates retain levels
    /// one through fifteen even though the depressed model is the same.
    pub fn plate_signal(self) -> Option<u8> {
        Some(match self.launch_id() {
            70 => 15 * u8::from(self == DownStonePlate),
            72 => 15 * u8::from(self == Self::wood_plate(self.wood_plate_kind(), true)),
            179 => 15 * u8::from(self == DownPolishedBlackstonePressurePlate),
            207 => (self.state_id() - LightWeightedPressurePlate.state_id()) as u8,
            208 => (self.state_id() - HeavyWeightedPressurePlate.state_id()) as u8,
            _ => return None,
        })
    }

    pub(crate) fn plate_power(self, level: u8) -> Self {
        let base = match self.launch_id() {
            72 => return Self::wood_plate(self.wood_plate_kind(), level != 0),
            207 => LightWeightedPressurePlate,
            208 => HeavyWeightedPressurePlate,
            _ => return self,
        };
        Self::ALL[base as usize + usize::from(level.min(15))]
    }

    pub(crate) const fn button_ticks(self) -> u64 {
        if self.launch_id() == 206 { 30 } else { 20 }
    }
    pub(crate) fn weigh(self, count: u8) -> u8 {
        match self.launch_id() {
            207 => count.min(15),
            208 => count.div_ceil(10).min(15),
            _ => unreachable!("weighted pressure plate"),
        }
    }
}
