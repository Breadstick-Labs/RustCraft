//! Crop ages are world states. Cocoa points toward its supporting trunk.
use super::Block;

impl Block {
    pub const fn sweet_berry_bush(age: u8) -> Self {
        assert!(age <= 3);
        Self::SweetBerryBush.at_pose(Self::SweetBerryBush1, age)
    }

    pub const fn sweet_berry_age(self) -> Option<u8> {
        if self.launch_id() == 4253 {
            Some(self.pose(Self::SweetBerryBush1))
        } else {
            None
        }
    }

    pub const fn cocoa(turn: u8, age: u8) -> Self {
        assert!(age <= 2);
        Self::Cocoa.at_pose(Self::CocoaEast, 4 * age + turn % 4)
    }

    pub const fn cocoa_age(self) -> Option<u8> {
        if self.launch_id() == 4254 {
            Some(self.pose(Self::CocoaEast) / 4)
        } else {
            None
        }
    }

    pub const fn beetroots(age: u8) -> Self {
        assert!(age <= 3);
        Self::Beetroots.at_pose(Self::Beetroots1, age)
    }

    pub const fn beetroot_age(self) -> Option<u8> {
        if self.launch_id() == 4367 {
            Some(self.pose(Self::Beetroots1))
        } else {
            None
        }
    }

    /// Only ages three and four have an upper half. A harvested pitcher
    /// plant is a separate, non-growing block.
    pub const fn pitcher_age(self) -> Option<u8> {
        match self {
            Self::PitcherCrop => Some(0),
            Self::PitcherCrop1 => Some(1),
            Self::PitcherCrop2 => Some(2),
            Self::PitcherCrop3 | Self::PitcherCrop3Upper => Some(3),
            Self::PitcherCrop4 | Self::PitcherCrop4Upper => Some(4),
            _ => None,
        }
    }

    pub const fn torchflower_age(self) -> Option<u8> {
        match self {
            Self::TorchflowerCrop => Some(0),
            Self::TorchflowerCrop1 => Some(1),
            _ => None,
        }
    }

    pub const fn potatoes(age: u8) -> Self {
        assert!(age <= 7);
        Self::Potatoes.at_pose(Self::Potatoes1, age)
    }

    pub const fn potato_age(self) -> Option<u8> {
        if self.launch_id() == 4255 {
            Some(self.pose(Self::Potatoes1))
        } else {
            None
        }
    }
}
