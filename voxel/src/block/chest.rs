use super::Block;

impl Block {
    pub const fn is_chest(self) -> bool {
        matches!(self.launch_id(), 54 | 239..=241)
    }

    // Original Chest stays unposed for generated loot and pre-pairing saves.
    // Explicit poses have four turns per side, with finish in the low bits.
    const fn chest_bank(self) -> Self {
        match self.launch_id() {
            54 => Self::ChestPose0,
            239 => Self::TrappedChestPose0,
            240 => Self::EnderChestPose0,
            241 => Self::CopperChestPose0,
            _ => panic!("not a chest"),
        }
    }
    pub(super) const fn chest_finish(self) -> u8 {
        if self.launch_id() != 241 {
            return 0;
        }
        let start = if self.state_id() < Self::CopperChestPose0.state_id() {
            Self::CopperChest
        } else {
            Self::CopperChestPose0
        };
        ((self.state_id() - start.state_id()) % 8) as u8
    }
    const fn pose_index(self) -> u8 {
        let n = self.state_id().saturating_sub(self.chest_bank().state_id());
        (if self.launch_id() == 241 { n / 8 } else { n }) as u8
    }
    pub const fn chest_turn(self) -> u8 {
        if self.state_id() < self.chest_bank().state_id() {
            2
        } else {
            self.pose_index() % 4
        }
    }
    pub const fn chest_side(self) -> u8 {
        self.pose_index() / 4
    }
    pub fn chest_pose(self, turn: u8, side: u8) -> Self {
        assert!(turn < 4 && side < 3 && (side == 0 || self.launch_id() != 240));
        let stride = if self.launch_id() == 241 { 8 } else { 1 };
        Self::ALL[self.chest_bank() as usize
            + ((side * 4 + turn) * stride + self.chest_finish()) as usize]
    }
    pub fn chest_front(self) -> [i32; 3] {
        [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][self.chest_turn() as usize]
    }
    pub fn chest_partner(self, mut p: [i32; 3]) -> Option<([i32; 3], Self)> {
        if !self.is_chest() || self.chest_side() == 0 {
            return None;
        }
        let [x, _, z] = self.chest_front();
        let sign = if self.chest_side() == 1 { 1 } else { -1 };
        p[0] = p[0].checked_add(z * sign)?;
        p[2] = p[2].checked_sub(x * sign)?;
        Some((p, self.chest_pose(self.chest_turn(), 3 - self.chest_side())))
    }
}

impl Block {
    pub const fn is_barrel(self) -> bool {
        self.launch_id() == 4250
    }

    /// Clockwise from north, followed by up and down. A viewer changes
    /// only the end texture, never the portable item or the storage cell.
    pub fn barrel_pose(self, turn: u8, open: bool) -> Self {
        assert!(self.is_barrel() && turn < 6);
        Self::ALL[Self::Barrel as usize + usize::from(turn) + 6 * usize::from(open)]
    }

    pub const fn barrel_turn(self) -> u8 {
        assert!(self.is_barrel());
        ((self.state_id() - Self::Barrel.state_id()) % 6) as u8
    }

    pub const fn barrel_front(self) -> [i32; 3] {
        [
            [0, 0, -1],
            [1, 0, 0],
            [0, 0, 1],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
        ][self.barrel_turn() as usize]
    }

    pub const fn barrel_open(self) -> bool {
        self.is_barrel() && self.state_id() >= Self::OpenBarrel.state_id()
    }
}
