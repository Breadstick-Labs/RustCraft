use super::Block;
use Block::*;

impl Block {
    /// Mounted lanterns share a stack between floor, ceiling and water poses.
    pub const fn lantern_hanging(self) -> Option<bool> {
        match self {
            Lantern | WetLantern | SoulLantern | WetSoulLantern => Some(false),
            HangingLantern | WetHangingLantern | HangingSoulLantern | WetHangingSoulLantern => {
                Some(true)
            }
            _ if self.is_copper_lantern() => {
                Some((self.state_id() - CopperLantern.state_id()) & 1 != 0)
            }
            _ => None,
        }
    }

    pub(super) const fn is_copper_lantern(self) -> bool {
        matches!(self.launch_id(), 4179..=4186)
    }

    pub(crate) const fn wet_lantern(self) -> bool {
        matches!(
            self,
            WetLantern | WetHangingLantern | WetSoulLantern | WetHangingSoulLantern
        ) || self.is_copper_lantern() && (self.state_id() - CopperLantern.state_id()) & 2 != 0
    }

    // Within each finish the two low offset bits encode water and mounting.
    pub(super) const fn copper_lantern_pose(finish: u8, hanging: bool, wet: bool) -> Self {
        let offset = finish as usize * 4 + wet as usize * 2 + hanging as usize;
        Self::ALL[CopperLantern as usize + offset]
    }

    pub(super) fn lantern_pose(self, hanging: bool, wet: bool) -> Self {
        let poses = match self.launch_id() {
            4174 => [Lantern, HangingLantern, WetLantern, WetHangingLantern],
            4175 => [
                SoulLantern,
                HangingSoulLantern,
                WetSoulLantern,
                WetHangingSoulLantern,
            ],
            id @ 4179..=4186 => return Self::copper_lantern_pose((id - 4179) as u8, hanging, wet),
            _ => return self,
        };
        poses[usize::from(hanging) + 2 * usize::from(wet)]
    }
}
