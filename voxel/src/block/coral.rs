//! Reef states are thirteen groups in the same ten-stack order. Wet and
//! wall-mounted fans share their inventory identity with the floor mount.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoralForm {
    Plant,
    Cube,
    Fan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coral(u8);

const GROUP: u8 = 10;
const PLANT: u8 = 0;
const CUBE: u8 = 1;
const FLOOR: u8 = 2;
const WET_PLANT: u8 = 3;
const WET_FLOOR: u8 = 4;
const WALL: u8 = 5;
const WET_WALL: u8 = WALL + 4;

// Ordered by the outward normal, starting at north.
const ANCHORS: [[i32; 3]; 4] = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];

impl Block {
    pub const fn coral(self) -> Option<Coral> {
        let index = self.state_id().wrapping_sub(Self::TubeCoral.state_id());
        if index < ((WET_WALL + 4) * GROUP) as u16 {
            Some(Coral(index as u8))
        } else {
            None
        }
    }

    pub(crate) const fn wet_coral(self) -> bool {
        matches!(self.coral(), Some(coral) if coral.wet())
    }
}

impl Coral {
    const fn group(self) -> u8 {
        self.0 / GROUP
    }

    pub const fn form(self) -> CoralForm {
        match self.group() {
            PLANT | WET_PLANT => CoralForm::Plant,
            CUBE => CoralForm::Cube,
            _ => CoralForm::Fan,
        }
    }

    pub const fn variant(self) -> u8 {
        self.0 % GROUP
    }

    pub const fn alive(self) -> bool {
        self.variant() < 5
    }

    pub const fn wet(self) -> bool {
        matches!(self.group(), WET_PLANT | WET_FLOOR | WET_WALL..)
    }

    /// Offset from this cell to its support. A cube is free-standing.
    pub const fn support(self) -> Option<[i32; 3]> {
        match self.group() {
            CUBE => None,
            side @ WALL.. => Some(ANCHORS[((side - WALL) % 4) as usize]),
            _ => Some([0, -1, 0]),
        }
    }

    pub fn block(self) -> Block {
        Block::ALL[Block::TubeCoral as usize + self.0 as usize]
    }

    fn regroup(self, group: u8) -> Self {
        Self(group * GROUP + self.variant())
    }

    pub fn watered(self, wet: bool) -> Block {
        let group = match self.group() {
            PLANT | WET_PLANT if wet => WET_PLANT,
            PLANT | WET_PLANT => PLANT,
            CUBE => CUBE,
            FLOOR | WET_FLOOR if wet => WET_FLOOR,
            FLOOR | WET_FLOOR => FLOOR,
            side => (if wet { WET_WALL } else { WALL }) + (side - WALL) % 4,
        };
        self.regroup(group).block()
    }

    pub fn dead(self) -> Block {
        Self(if self.alive() { self.0 + 5 } else { self.0 }).block()
    }

    pub(super) fn attached(self, offset: [i32; 3]) -> Option<Block> {
        if self.form() != CoralForm::Fan {
            return Some(self.block());
        }
        let group = if offset == [0, -1, 0] {
            FLOOR
        } else {
            WALL + ANCHORS.iter().position(|&anchor| anchor == offset)? as u8
        };
        Some(self.regroup(group).watered(self.wet()))
    }
}
