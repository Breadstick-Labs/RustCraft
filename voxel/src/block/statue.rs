//! The four dry, north-facing poses are also the portable item variants.
//! Turning or flooding a statue must never change the pose it drops.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopperStatue {
    /// Fresh through oxidized, followed by the four waxed finishes.
    pub finish: u8,
    /// Standing, sitting, running, star.
    pub pose: u8,
    /// Quarter turns clockwise from north.
    pub turn: u8,
    pub wet: bool,
}

impl CopperStatue {
    pub const fn block(self) -> Option<Block> {
        if self.finish >= 8 || self.pose >= 4 || self.turn >= 4 {
            return None;
        }
        let offset = self.finish as usize * 32
            + self.wet as usize * 16
            + self.turn as usize * 4
            + self.pose as usize;
        Some(Block::ALL[Block::CopperGolemStatue as usize + offset])
    }

    pub const fn comparator_output(self) -> u8 {
        self.pose + 1
    }

    pub const fn next_pose(self) -> Self {
        Self {
            pose: (self.pose + 1) % 4,
            ..self
        }
    }

    /// An axe can restore a living golem only after removing wax and patina.
    /// The caller must be able to create the entity before consuming the block.
    pub const fn can_reanimate(self) -> bool {
        self.finish == 0
    }
}

impl Block {
    pub const fn copper_statue(self) -> Option<CopperStatue> {
        if !matches!(self.launch_id(), 4309..=4316) {
            return None;
        }
        let offset = self.state_id() - Self::CopperGolemStatue.state_id();
        Some(CopperStatue {
            finish: (offset / 32) as u8,
            pose: (offset & 3) as u8,
            turn: ((offset / 4) & 3) as u8,
            wet: offset & 16 != 0,
        })
    }
}

const _: () = assert!(
    Block::WetStarWaxedOxidizedCopperGolemStatueWest.state_id()
        == Block::CopperGolemStatue.state_id() + 255
);
