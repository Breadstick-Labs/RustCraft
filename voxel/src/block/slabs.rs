//! One portable stack per material. Its launch ID and metadata do not
//! depend on orientation, the water in the other half, or merging.
use super::Block;

#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub source: Block,
    pub meta: u8,
    pub lower: Block,
    pub upper: Block,
    pub double: Block,
    wet_lower: Block,
    wet_upper: Block,
}

macro_rules! profiles {
    ($($source:ident : $meta:literal => [$lower:ident, $upper:ident, $double:ident, $wet:ident, $top:ident]),+ $(,)?) => {
        impl Block {
            pub const fn slab(self) -> Option<Slab> {
                match self {
                    $(Self::$lower | Self::$upper | Self::$double | Self::$wet | Self::$top => Some(Slab {
                        source: Self::$source, meta: $meta, lower: Self::$lower,
                        upper: Self::$upper, double: Self::$double,
                        wet_lower: Self::$wet, wet_upper: Self::$top,
                    }),)+
                    _ => None,
                }
            }

            pub const fn is_upper_slab(self) -> bool {
                matches!(self, $(Self::$upper | Self::$top)|+)
            }

            pub const fn is_lower_slab(self) -> bool {
                matches!(self, $(Self::$lower | Self::$wet)|+)
            }

            pub const fn is_double_slab(self) -> bool {
                matches!(self, $(Self::$double)|+)
            }

            pub(crate) const fn wet_slab(self) -> bool {
                matches!(self, $(Self::$wet | Self::$top)|+)
            }
        }
    }
}

profiles! {
    Stone: 0 => [Slab, UpperSlab, DoubleSlab, WetSlab, WetUpperSlab],
    Sandstone: 1 => [SandstoneSlab, UpperSandstoneSlab, DoubleSandstoneSlab, WetSandstoneSlab, WetUpperSandstoneSlab],
    Planks: 2 => [WoodenSlab, UpperWoodenSlab, DoubleWoodenSlab, WetWoodenSlab, WetUpperWoodenSlab],
    Cobblestone: 3 => [CobblestoneSlab, UpperCobblestoneSlab, DoubleCobblestoneSlab, WetCobblestoneSlab, WetUpperCobblestoneSlab],
    Bricks: 4 => [BrickSlab, UpperBrickSlab, DoubleBrickSlab, WetBrickSlab, WetUpperBrickSlab],
    StoneBricks: 5 => [StoneBrickSlab, UpperStoneBrickSlab, DoubleStoneBrickSlab, WetStoneBrickSlab, WetUpperStoneBrickSlab],
    MossyCobblestone: 0 => [MossyCobblestoneSlab, UpperMossyCobblestoneSlab, DoubleMossyCobblestoneSlab, WetMossyCobblestoneSlab, WetUpperMossyCobblestoneSlab],
    MossyStoneBricks: 1 => [MossyStoneBrickSlab, UpperMossyStoneBrickSlab, DoubleMossyStoneBrickSlab, WetMossyStoneBrickSlab, WetUpperMossyStoneBrickSlab],
    SmoothSandstone: 2 => [SmoothSandstoneSlab, UpperSmoothSandstoneSlab, DoubleSmoothSandstoneSlab, WetSmoothSandstoneSlab, WetUpperSmoothSandstoneSlab],
    EndStoneBricks: 3 => [EndStoneBrickSlab, UpperEndStoneBrickSlab, DoubleEndStoneBrickSlab, WetEndStoneBrickSlab, WetUpperEndStoneBrickSlab],
    NetherBricks: 4 => [NetherBrickSlab, UpperNetherBrickSlab, DoubleNetherBrickSlab, WetNetherBrickSlab, WetUpperNetherBrickSlab],
    RedNetherBricks: 5 => [RedNetherBrickSlab, UpperRedNetherBrickSlab, DoubleRedNetherBrickSlab, WetRedNetherBrickSlab, WetUpperRedNetherBrickSlab],
    SmoothStone: 6 => [SmoothStoneSlab, UpperSmoothStoneSlab, DoubleSmoothStoneSlab, WetSmoothStoneSlab, WetUpperSmoothStoneSlab],
    CutSandstone: 7 => [CutSandstoneSlab, UpperCutSandstoneSlab, DoubleCutSandstoneSlab, WetCutSandstoneSlab, WetUpperCutSandstoneSlab],
    Planks: 0 => [OakSlab, UpperOakSlab, DoubleOakSlab, WetOakSlab, WetUpperOakSlab],
    SprucePlanks: 1 => [SpruceSlab, UpperSpruceSlab, DoubleSpruceSlab, WetSpruceSlab, WetUpperSpruceSlab],
    BirchPlanks: 2 => [BirchSlab, UpperBirchSlab, DoubleBirchSlab, WetBirchSlab, WetUpperBirchSlab],
}

impl Block {
    pub const fn can_waterlog(self) -> bool {
        self.launch_id() == 160
            || self.is_lower_slab()
            || self.is_upper_slab()
            || self.stair().is_some()
    }

    pub fn with_waterlogged(self, wet: bool) -> Self {
        if let Some(s) = self.stair() {
            return s.block(s.facing, s.upper, wet);
        }
        if let Some(slab) = self.slab() {
            match (self.is_upper_slab(), self.is_lower_slab(), wet) {
                (true, _, true) => slab.wet_upper,
                (true, _, false) => slab.upper,
                (_, true, true) => slab.wet_lower,
                (_, true, false) => slab.lower,
                _ => self,
            }
        } else {
            self.with_pane_water(wet)
        }
    }
}
