//! Persistent ages and faces. Branch geometry is derived from the neighboring
//! cells instead of storing six potentially stale links.
use super::Block;

impl Block {
    /// Vine, resin and mushroom masks run west, east, down, up,
    /// north, south. Each offset points from this block to that face.
    pub const FACE_OFFSETS: [[i32; 3]; 6] = [
        [-1, 0, 0],
        [1, 0, 0],
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
    ];

    /// A vine cannot anchor to its floor. Omit the unused bit on disk.
    pub const fn vine(mask: u8) -> Option<Self> {
        if mask == 0 || mask >= 64 || mask & 4 != 0 {
            return None;
        }
        let pose = (mask & 3) | ((mask & 56) >> 1);
        Some(Self::Vines.at_pose(Self::Vines1, pose))
    }

    /// Zero on the original free-hanging vines and on other materials.
    pub const fn vine_faces(self) -> u8 {
        if self.launch_id() != 106 {
            return 0;
        }
        let pose = self.pose(Self::Vines1);
        (pose & 3) | ((pose & 28) << 1)
    }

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

    // The original cap state (pose zero) has gills underneath. Its
    // down-only mask is 4, so use pose 4 for an intact, freshly placed cap.
    // This exchange works in both directions and leaves old worlds intact.
    const fn cap_pose(mask: u8) -> u8 {
        match mask {
            0 => 4,
            4 => 0,
            other => other,
        }
    }

    pub const fn mushroom_pores(self) -> Option<u8> {
        match self.launch_id() {
            99 => Some(Self::cap_pose(self.pose(Self::BrownMushroomBlock1))),
            100 => Some(Self::cap_pose(self.pose(Self::RedMushroomBlock1))),
            _ => self.stem_pores(),
        }
    }

    pub const fn with_mushroom_pores(self, pores: u8) -> Self {
        assert!(pores < 64);
        match self.launch_id() {
            99 => {
                Self::BrownMushroomBlock.at_pose(Self::BrownMushroomBlock1, Self::cap_pose(pores))
            }
            100 => Self::RedMushroomBlock.at_pose(Self::RedMushroomBlock1, Self::cap_pose(pores)),
            4303 => Self::mushroom_stem(pores),
            _ => self,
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
