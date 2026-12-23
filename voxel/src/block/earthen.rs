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
            _ => panic!("expected chiseled bookshelf or decorated pot"),
        };
        ((self.state_id() - base.state_id()) & 3) as u8
    }

    pub const fn wet_pot(self) -> bool {
        self.launch_id() == 4328 && (self.state_id() - Self::DecoratedPot.state_id()) & 4 != 0
    }

    pub const fn pot_cracked(self) -> bool {
        self.launch_id() == 4328 && (self.state_id() - Self::DecoratedPot.state_id()) & 8 != 0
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
