//! A portable head has a floor or wall pose and one redstone input.
//! Direction follows the same convention as sign text.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub base: Block,
    /// Sixteenths clockwise from south. A wall face takes only quarter turns.
    pub rotation: u8,
    pub wall: bool,
    pub powered: bool,
}

impl Block {
    pub const fn is_head(self) -> bool {
        matches!(self.launch_id(), 4320..=4326)
    }

    pub const fn head(self) -> Option<Head> {
        if !self.is_head() {
            return None;
        }
        let base = Self::from_launch_id(self.launch_id()).unwrap();
        let index = (self.state_id() - base.state_id()) as u8;
        let pose = index % 20;
        Some(Head {
            base,
            wall: pose >= 16,
            rotation: if pose < 16 { pose } else { (pose - 16) * 4 },
            powered: index >= 20,
        })
    }

    pub const fn head_pose(self, rotation: u8, wall: bool, powered: bool) -> Option<Self> {
        if !self.is_head() || rotation >= 16 || (wall && !rotation.is_multiple_of(4)) {
            return None;
        }
        let base = Self::from_launch_id(self.launch_id()).unwrap();
        let index = if wall { 16 + rotation / 4 } else { rotation };
        Some(Self::ALL[base as usize + index as usize + powered as usize * 20])
    }
}
