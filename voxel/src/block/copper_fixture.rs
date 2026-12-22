//! Material states remain unique even where a power flag does not move a panel.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopperFixture {
    pub hatch: bool,
    pub finish: u8,
    pub turn: u8,
    pub upper: bool,
    pub open: bool,
    pub right: bool,
    pub powered: bool,
    pub wet: bool,
}

impl CopperFixture {
    /// A door needs its hinge and both halves. Only a hatch can contain water.
    pub fn block(self) -> Option<Block> {
        if self.finish >= 8
            || self.turn >= 4
            || (self.hatch && self.right)
            || (!self.hatch && self.wet)
        {
            return None;
        }
        let (first, side, source) = if self.hatch {
            (Block::CopperTrapdoor, self.powered, self.wet)
        } else {
            (Block::CopperDoor, self.right, self.powered)
        };
        Some(
            Block::ALL[first as usize
                + usize::from(self.finish)
                + 8 * usize::from(self.open)
                + 16 * usize::from(self.upper)
                + 32 * usize::from(self.turn)
                + 128 * usize::from(side)
                + 256 * usize::from(source)],
        )
    }
}

impl Block {
    pub const fn copper_fixture(self) -> Option<CopperFixture> {
        let id = self.state_id();
        if id < Self::CopperDoor.state_id() || id >= Self::CopperDoor.state_id() + 1024 {
            return None;
        }
        let bits = id - Self::CopperDoor.state_id();
        let hatch = bits & 512 != 0;
        Some(CopperFixture {
            hatch,
            finish: (bits & 7) as u8,
            turn: ((bits >> 5) & 3) as u8,
            upper: bits & 16 != 0,
            open: bits & 8 != 0,
            right: !hatch && bits & 128 != 0,
            powered: bits & (if hatch { 128 } else { 256 }) != 0,
            wet: hatch && bits & 256 != 0,
        })
    }

    /// Preserve collision, mounting face and source on a read-only older client.
    pub fn copper_as_oak(self) -> Option<Self> {
        let p = self.copper_fixture()?;
        Some(if p.hatch {
            Self::hatch(0, usize::from(p.turn), p.upper, p.open, p.wet)
        } else {
            Self::wood_door(0, usize::from(p.turn), !p.right, p.upper, p.open)
        })
    }
}

const _: () = {
    assert!(Block::CopperTrapdoor.state_id() == Block::CopperDoor.state_id() + 512);
    assert!(
        Block::WetPoweredUpperOpenWaxedOxidizedCopperTrapdoorWest.state_id()
            == Block::CopperDoor.state_id() + 1023
    );
};
