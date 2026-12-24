use super::Block;

impl Block {
    /// Quarter turns clockwise from north, hydration stage, waterlogged.
    pub const fn dried_ghast_state(self) -> Option<(u8, u8, bool)> {
        if self.launch_id() != 4373 {
            return None;
        }
        let pose = self.pose(Self::DriedGhastEast);
        Some((pose % 4, pose / 4 % 4, pose >= 16))
    }

    pub const fn dried_ghast(facing: u8, stage: u8, wet: bool) -> Self {
        assert!(facing < 4 && stage < 4);
        Self::DriedGhast.at_pose(Self::DriedGhastEast, facing + stage * 4 + wet as u8 * 16)
    }

    pub const fn sniffer_hatch(self) -> Option<u8> {
        if self.launch_id() == 4375 {
            Some(self.pose(Self::SnifferEgg1))
        } else {
            None
        }
    }

    pub const fn sniffer_egg(stage: u8) -> Self {
        assert!(stage < 3);
        Self::SnifferEgg.at_pose(Self::SnifferEgg1, stage)
    }

    /// Number of eggs in the cluster and their shared cracking stage.
    pub const fn turtle_eggs(self) -> Option<(u8, u8)> {
        if self.launch_id() != 4376 {
            return None;
        }
        let pose = self.pose(Self::TurtleEggPair);
        Some((pose % 4 + 1, pose / 4))
    }

    pub const fn turtle_egg(count: u8, stage: u8) -> Self {
        assert!(count >= 1 && count <= 4 && stage < 3);
        Self::TurtleEgg.at_pose(Self::TurtleEggPair, count - 1 + stage * 4)
    }
}
