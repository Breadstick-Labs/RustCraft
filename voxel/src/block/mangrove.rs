use super::Block::{self, *};

const SPROUTS: [[Block; 5]; 2] = [
    [
        HangingPropagule0,
        HangingPropagule1,
        HangingPropagule2,
        HangingPropagule3,
        HangingPropagule4,
    ],
    [
        WetHangingPropagule0,
        WetHangingPropagule1,
        WetHangingPropagule2,
        WetHangingPropagule3,
        WetHangingPropagule4,
    ],
];

impl Block {
    pub const fn hanging_propagule(self) -> Option<u8> {
        let id = self.state_id();
        if id >= HangingPropagule0.state_id() && id <= WetHangingPropagule4.state_id() {
            Some(((id - HangingPropagule0.state_id()) % 5) as u8)
        } else {
            None
        }
    }

    pub const fn propagule(self) -> bool {
        matches!(self, MangrovePropagule | WetMangrovePropagule)
            || self.hanging_propagule().is_some()
    }

    pub fn sprout(age: u8, wet: bool) -> Self {
        SPROUTS[usize::from(wet)][usize::from(age.min(4))]
    }

    pub const fn wet_root(self) -> bool {
        matches!(self, WetMangrovePropagule | WetMangroveRoots)
            || (self.state_id() >= WetHangingPropagule0.state_id()
                && self.state_id() <= WetHangingPropagule4.state_id())
    }
    pub fn root_axis(self) -> Option<usize> {
        match self {
            MuddyMangroveRootsX => Some(0),
            MuddyMangroveRoots => Some(1),
            MuddyMangroveRootsZ => Some(2),
            _ => None,
        }
    }
}
