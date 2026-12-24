//! Standing and wall mounts share one portable item per wool color.
use super::{Block, signs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banner {
    /// Wool order, white through black.
    pub color: u8,
    pub wall: bool,
    /// Sixteenths from south through west. Wall mounts face outwards.
    pub rotation: u8,
}

const POSES: u16 = 20;
const FIRST: u16 = Block::WhiteBanner.state_id();

impl Banner {
    pub fn normal(self) -> [f32; 3] {
        signs::normal(self.rotation)
    }

    pub fn block(self) -> Option<Block> {
        if self.color >= 16 || self.rotation >= 16 || self.wall && !self.rotation.is_multiple_of(4)
        {
            return None;
        }
        let pose = if self.wall {
            // Wall slots follow north, east, south, west.
            16 + ((self.rotation + 8) % 16) / 4
        } else {
            self.rotation
        };
        Block::from_state_id(FIRST + u16::from(self.color) * POSES + u16::from(pose))
    }
}

impl Block {
    pub const fn is_banner(self) -> bool {
        self.state_id() >= FIRST && self.state_id() <= Self::BlackWallBannerW.state_id()
    }

    pub const fn banner(self) -> Option<Banner> {
        if !self.is_banner() {
            return None;
        }
        let index = self.state_id() - FIRST;
        let pose = (index % POSES) as u8;
        let wall = pose >= 16;
        Some(Banner {
            color: (index / POSES) as u8,
            wall,
            rotation: if wall { (pose * 4 + 8) % 16 } else { pose },
        })
    }
}
