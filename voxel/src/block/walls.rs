//! A wall stack carries only its masonry. Water is a separate bank of saved
//! states. Connections, post and height follow actual neighbors at query time.
use super::Block;
use Block::*;

impl Block {
    // Both banks use the same metadata order. Earlier palettes may
    // separate the two runs with unrelated stair or slab states.
    const fn wall_bank(self) -> Option<(Block, Block, &'static [Block])> {
        Some(match self.launch_id() {
            150 => (
                BrickWall,
                WetBrickWall,
                &[
                    Bricks,
                    Cobblestone,
                    EndStoneBricks,
                    MossyCobblestone,
                    MossyStoneBricks,
                    NetherBricks,
                    RedNetherBricks,
                    Sandstone,
                    StoneBricks,
                ],
            ),
            166 => (
                AndesiteWall,
                WetAndesiteWall,
                &[Andesite, Diorite, Granite, RedSandstone],
            ),
            173 => (
                CobbledDeepslateWall,
                WetCobbledDeepslateWall,
                &[
                    CobbledDeepslate,
                    DeepslateBricks,
                    DeepslateTiles,
                    PolishedDeepslate,
                    PolishedTuff,
                    TuffBricks,
                    Tuff,
                    Calcite,
                    PolishedCalciteBricks,
                    PolishedCalcite,
                ],
            ),
            177 => (
                BlackstoneWall,
                WetBlackstoneWall,
                &[Blackstone, PolishedBlackstoneBricks, PolishedBlackstone],
            ),
            246 => (MudBrickWall, WetMudBrickWall, &[MudBricks]),
            4121 => (PrismarineWall, WetPrismarineWall, &[Prismarine]),
            4132 => (CinnabarWall, WetCinnabarWall, &[Cinnabar]),
            4133 => (
                PolishedCinnabarWall,
                WetPolishedCinnabarWall,
                &[PolishedCinnabar],
            ),
            4134 => (CinnabarBrickWall, WetCinnabarBrickWall, &[CinnabarBricks]),
            4145 => (SulfurWall, WetSulfurWall, &[Sulfur]),
            4146 => (PolishedSulfurWall, WetPolishedSulfurWall, &[PolishedSulfur]),
            4147 => (SulfurBrickWall, WetSulfurBrickWall, &[SulfurBricks]),
            4158 => (
                PackedIceBrickWall,
                WetPackedIceBrickWall,
                &[PackedIceBricks],
            ),
            4162 => (SnowBrickWall, WetSnowBrickWall, &[SnowBricks]),
            4221 => (ResinBrickWall, WetResinBrickWall, &[ResinBricks]),
            _ => return None,
        })
    }

    pub const fn is_wall(self) -> bool {
        self.wall_bank().is_some()
    }

    pub(crate) const fn wet_wall(self) -> bool {
        match self.wall_bank() {
            Some((_, wet, _)) => self.state_id() >= wet.state_id(),
            None => false,
        }
    }

    pub(super) fn wall_variant(self) -> u8 {
        let (dry, wet, _) = self.wall_bank().unwrap();
        let first = if self.wet_wall() { wet } else { dry };
        (self.state_id() - first.state_id()) as u8
    }

    pub fn wall_source(self) -> Option<Self> {
        let (_, _, materials) = self.wall_bank()?;
        Some(materials[usize::from(self.wall_variant())])
    }

    pub(super) fn with_wall_water(self, wet: bool) -> Self {
        let (dry, filled, _) = self.wall_bank().unwrap();
        let bank = if wet { filled } else { dry } as usize;
        Self::ALL[bank + usize::from(self.wall_variant())]
    }

    /// These blocks can reach into the cell above their own. Movement,
    /// camera and vehicle sweeps must check the row below as well.
    pub const fn tall_barrier(self) -> bool {
        matches!(self.launch_id(), 85 | 107 | 113) || self.is_wall()
    }
}
