//! Cracks and orientations live in world states only.
use super::{Block, rod::FACING};

impl Block {
    pub const fn brittle_age(self) -> Option<u8> {
        if self.launch_id() == 4385 {
            Some((self.state_id() - Self::BrittleIce.state_id()) as u8)
        } else {
            None
        }
    }

    pub const fn frosted_age(self) -> Option<u8> {
        if self.launch_id() == 4386 {
            Some((self.state_id() - Self::FrostedIce.state_id()) as u8)
        } else {
            None
        }
    }

    /// Outward normal, from the attachment toward the tip.
    pub const fn ice_crystal_facing(self) -> Option<[i32; 3]> {
        if self.launch_id() == 4387 {
            Some(FACING[(self as usize - Self::IceCrystal as usize) % 6])
        } else {
            None
        }
    }

    pub(super) fn ice_crystal_attached(offset: [i32; 3], wet: bool) -> Option<Self> {
        let face = FACING.iter().position(|&d| d == offset.map(|v| -v))?;
        Some(Self::ALL[Self::IceCrystal as usize + face + 6 * usize::from(wet)])
    }

    /// Same profile numbering as pointed dripstone.
    pub const fn icicle(self) -> Option<(bool, u8)> {
        if self.launch_id() != 4388 {
            return None;
        }
        let i = (self.state_id() - Self::Icicle.state_id()) % 10;
        Some((i >= 5, (i % 5) as u8))
    }

    pub const fn icicle_pose(hanging: bool, thickness: u8, wet: bool) -> Self {
        assert!(thickness < 5);
        Self::ALL
            [Self::Icicle as usize + thickness as usize + 5 * hanging as usize + 10 * wet as usize]
    }
}
