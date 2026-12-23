use super::Block;

impl Block {
    /// Clockwise turns from north. Books run left to right when looking
    /// at the front, with the upper row in bits 0 through 2.
    pub const fn chiseled_bookshelf(turn: u8, mask: u8) -> Self {
        assert!(turn < 4 && mask < 64);
        Self::ALL[Self::ChiseledBookshelf as usize + mask as usize * 4 + turn as usize]
    }

    pub const fn shelf_mask(self) -> Option<u8> {
        if self.launch_id() == 4327 {
            Some(((self.state_id() - Self::ChiseledBookshelf.state_id()) >> 2) as u8)
        } else {
            None
        }
    }

    pub const fn decorated_pot(turn: u8, wet: bool, cracked: bool) -> Self {
        assert!(turn < 4);
        Self::ALL
            [Self::DecoratedPot as usize + turn as usize + wet as usize * 4 + cracked as usize * 8]
    }

    pub const fn storage_turn(self) -> u8 {
        let base = match self.launch_id() {
            4327 => Self::ChiseledBookshelf,
            4328 => Self::DecoratedPot,
            4354..=4366 => Self::OakShelf,
            _ => panic!("expected shelf or decorated pot"),
        };
        ((self.state_id() - base.state_id()) & 3) as u8
    }

    pub const fn wet_pot(self) -> bool {
        self.launch_id() == 4328 && (self.state_id() - Self::DecoratedPot.state_id()) & 4 != 0
    }

    pub const fn pot_cracked(self) -> bool {
        self.launch_id() == 4328 && (self.state_id() - Self::DecoratedPot.state_id()) & 8 != 0
    }

    /// Power poses are off, single, leftmost, middle and rightmost.
    pub const fn wood_shelf(wood: u8, turn: u8, power: u8, wet: bool) -> Self {
        assert!(wood < 13 && turn < 4 && power < 5);
        let pose = turn as usize + 4 * power as usize + 20 * wet as usize;
        Self::ALL[Self::OakShelf as usize + 40 * wood as usize + pose]
    }

    pub const fn is_wood_shelf(self) -> bool {
        matches!(self.launch_id(), 4354..=4366)
    }

    pub const fn shelf_power(self) -> u8 {
        assert!(self.is_wood_shelf());
        ((self.state_id() - Self::OakShelf.state_id()) / 4 % 5) as u8
    }

    pub(crate) const fn wet_wood_shelf(self) -> bool {
        self.is_wood_shelf() && (self.state_id() - Self::OakShelf.state_id()) % 40 >= 20
    }

    /// Clockwise turns from north. Looking at the front, right is west
    /// for a north-facing shelf and north for an east-facing one.
    pub const fn shelf_right(self) -> [i32; 3] {
        [[-1, 0, 0], [0, 0, -1], [1, 0, 0], [0, 0, 1]][self.storage_turn() as usize]
    }
}

#[test]
fn earthen_poses_keep_item_ids_and_water_separate() {
    for turn in 0..4 {
        for mask in 0..64 {
            let b = Block::chiseled_bookshelf(turn, mask);
            assert_eq!(b.shelf_mask(), Some(mask));
            assert_eq!(b.storage_turn(), turn);
            assert_eq!(b.variant(), 0);
            assert!(!b.can_waterlog());
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        }
        for cracked in [false, true] {
            let b = Block::decorated_pot(turn, false, cracked);
            let wet = b.with_waterlogged(true);
            assert_eq!(wet.storage_turn(), turn);
            assert_eq!(wet.pot_cracked(), cracked);
            assert!(wet.is_waterlogged());
            assert_eq!(wet.with_waterlogged(false), b);
            assert_eq!(wet.variant(), 0);
            assert_eq!(Block::from_state_id(wet.state_id()), Some(wet));
            assert!(!crate::shape::at(wet, [Block::Air; 4], true).full());
        }
    }
}

#[test]
fn generated_shelf_poses_follow_existing_storage_states() {
    // Older state IDs are offsets into the saved palette. Adding wood forms
    // to the generator for pots must never move the content after the pots.
    assert_eq!(Block::CalibratedSculkSensor.state_id(), 10526);
    assert_eq!(Block::DesertWellSand3West.state_id(), 10715);
    assert_eq!(Block::ShulkerBox.state_id(), 10716);
    assert_eq!(Block::OakShelf.state_id(), 10818);
    assert_eq!(Block::Beetroots.state_id(), 11338);
}
