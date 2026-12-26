use super::Block;

impl Block {
    /// One shoot becomes a pair of stalks. Each stalk retains its width,
    /// leaf stage (bare, small or large) and permanent growth stop.
    pub const fn bamboo(thick: bool, leaves: u8, stopped: bool) -> Self {
        assert!(leaves <= 2);
        let index = thick as usize * 6 + stopped as usize * 3 + leaves as usize;
        if index == 0 {
            Self::Bamboo
        } else {
            Self::ALL[Self::BambooSmall as usize + index - 1]
        }
    }

    pub const fn stalk(self) -> Option<(bool, u8, bool)> {
        if self.launch_id() != 203 || self as u16 == Self::BambooShoot as u16 {
            return None;
        }
        let index = if self as u16 == Self::Bamboo as u16 {
            0
        } else {
            self as u16 - Self::BambooSmall as u16 + 1
        };
        Some((index >= 6, (index % 3) as u8, index % 6 >= 3))
    }

    pub const fn bamboo_soil(self) -> bool {
        self.brush_host().is_some()
            || matches!(
                self,
                Self::Dirt
                    | Self::Grass
                    | Self::Podzol
                    | Self::CoarseDirt
                    | Self::RootedDirt
                    | Self::MossBlock
                    | Self::PaleMossBlock
                    | Self::Gravel
                    | Self::Sand
                    | Self::RedSand
                    | Self::Mycelium
                    | Self::Mud
                    | Self::MuddyMangroveRoots
                    | Self::MuddyMangroveRootsX
                    | Self::MuddyMangroveRootsZ
            )
    }
}
