//! A wall stack carries only its masonry. Water is a separate bank of saved
//! states. Connections, post and height follow actual neighbors at query time.
use super::Block;
use Block::*;

impl Block {
    pub const fn is_wall(self) -> bool {
        self.launch_id() == 150
    }

    pub fn wall_source(self) -> Option<Self> {
        const SOURCES: [Block; 9] = [
            Bricks,
            Cobblestone,
            EndStoneBricks,
            MossyCobblestone,
            MossyStoneBricks,
            NetherBricks,
            RedNetherBricks,
            Sandstone,
            StoneBricks,
        ];
        self.is_wall().then(|| SOURCES[usize::from(self.variant())])
    }

    pub(super) fn with_wall_water(self, wet: bool) -> Self {
        let start = if wet { WetBrickWall } else { BrickWall };
        Self::ALL[start as usize + usize::from(self.variant())]
    }

    /// These blocks can reach into the cell above their own. Movement,
    /// camera and vehicle sweeps must check the row below as well.
    pub const fn tall_barrier(self) -> bool {
        matches!(self.launch_id(), 85 | 107 | 113 | 150)
    }
}
