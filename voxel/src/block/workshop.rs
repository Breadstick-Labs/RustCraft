use super::Block;

impl Block {
    pub const fn is_anvil(self) -> bool {
        matches!(self.launch_id(), 4296..=4298)
    }

    const fn workshop_forms(self) -> Option<(Self, Self)> {
        Some(match self.launch_id() {
            4296 => (Self::Anvil, Self::AnvilEast),
            4297 => (Self::ChippedAnvil, Self::ChippedAnvilEast),
            4298 => (Self::DamagedAnvil, Self::DamagedAnvilEast),
            4299 => (Self::Grindstone, Self::GrindstoneEast),
            _ => return None,
        })
    }

    /// Floor (0), wall (1), ceiling (2) and clockwise turns from north.
    /// The smithing table is fixed and has no orientation.
    pub fn workshop_pose(self) -> Option<(u8, u8)> {
        let (_, second) = self.workshop_forms()?;
        let pose = self.pose(second);
        Some((pose / 4, pose % 4))
    }

    pub fn with_workshop_pose(self, mount: u8, turn: u8) -> Self {
        let Some((base, second)) = self.workshop_forms() else {
            return self;
        };
        let mount = if base == Self::Grindstone {
            mount.min(2)
        } else {
            0
        };
        base.at_pose(second, mount * 4 + turn % 4)
    }

    pub fn worn_anvil(self) -> Self {
        let base = match self.launch_id() {
            4296 => Self::ChippedAnvil,
            4297 => Self::DamagedAnvil,
            4298 => Self::Air,
            _ => return self,
        };
        base.with_workshop_pose(0, self.workshop_pose().unwrap().1)
    }
}
