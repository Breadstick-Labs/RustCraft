//! Persistent ages and faces. Branch geometry is derived from the neighboring
//! cells instead of storing six potentially stale links.
use super::Block;

impl Block {
    pub const fn chorus_flower(age: u8) -> Self {
        assert!(age <= 5);
        Self::ChorusFlower.at_pose(Self::ChorusFlower1, age)
    }

    pub const fn chorus_age(self) -> Option<u8> {
        if self.launch_id() == 4301 {
            Some(self.pose(Self::ChorusFlower1))
        } else {
            None
        }
    }

    /// Pores stay exposed after separation. Bits run from west, east,
    /// down, up, north, south. The portable item has fresh skin on every face.
    pub const fn mushroom_stem(pores: u8) -> Self {
        assert!(pores < 64);
        Self::MushroomStem.at_pose(Self::MushroomStem1, pores)
    }

    pub const fn stem_pores(self) -> Option<u8> {
        if self.launch_id() == 4303 {
            Some(self.pose(Self::MushroomStem1))
        } else {
            None
        }
    }

    /// Outward face clockwise from north. Only bone meal grows a large shelf.
    pub const fn shelf_mushroom(turn: u8, large: bool) -> Self {
        Self::ShelfMushroom.at_pose(Self::ShelfMushroomEast, turn % 4 + 4 * large as u8)
    }

    pub const fn shelf(self) -> Option<(u8, bool)> {
        if self.launch_id() == 4304 {
            let pose = self.pose(Self::ShelfMushroomEast);
            Some((pose % 4, pose >= 4))
        } else {
            None
        }
    }

    pub const fn springy_landing(self) -> bool {
        matches!(self.launch_id(), 26 | 4304)
    }
}
