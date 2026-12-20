//! Logs and bark blocks follow the clicked face. Picking, breaking or
//! putting a log on the bench ignores the axis but keeps the species.
use super::Block;
use Block::*;

macro_rules! pillars {
    ($($vertical:ident => [$x:ident, $z:ident]),+ $(,)?) => {
        impl Block {
            /// Order the three forms by world X, Y, Z, independent of state IDs.
            fn pillar(self) -> Option<[Self; 3]> {
                match self {
                    $($vertical | $x | $z => Some([$x, $vertical, $z]),)+
                    _ => None,
                }
            }

            pub fn timber_axis(self) -> Option<usize> {
                self.pillar()?.iter().position(|&b| b == self)
            }
        }
    }
}

pillars! {
    Log => [LogX, LogZ],
    SpruceLog => [SpruceLogX, SpruceLogZ],
    BirchLog => [BirchLogX, BirchLogZ],
    JungleLog => [JungleLogX, JungleLogZ],
    AcaciaLog => [AcaciaLogX, AcaciaLogZ],
    DarkOakLog => [DarkOakLogX, DarkOakLogZ],
    MangroveLog => [MangroveLogX, MangroveLogZ],
    CherryLog => [CherryLogX, CherryLogZ],
    PaleOakLog => [PaleOakLogX, PaleOakLogZ],
    PoplarLog => [PoplarLogX, PoplarLogZ],
    CrimsonStem => [CrimsonStemX, CrimsonStemZ],
    WarpedStem => [WarpedStemX, WarpedStemZ],
    BambooBlock => [BambooBlockX, BambooBlockZ],
    StrippedBambooBlock => [StrippedBambooBlockX, StrippedBambooBlockZ],
    StrippedOakLog => [StrippedOakLogX, StrippedOakLogZ],
    StrippedSpruceLog => [StrippedSpruceLogX, StrippedSpruceLogZ],
    StrippedBirchLog => [StrippedBirchLogX, StrippedBirchLogZ],
    StrippedJungleLog => [StrippedJungleLogX, StrippedJungleLogZ],
    StrippedAcaciaLog => [StrippedAcaciaLogX, StrippedAcaciaLogZ],
    StrippedDarkOakLog => [StrippedDarkOakLogX, StrippedDarkOakLogZ],
    StrippedMangroveLog => [StrippedMangroveLogX, StrippedMangroveLogZ],
    StrippedCherryLog => [StrippedCherryLogX, StrippedCherryLogZ],
    StrippedPaleOakLog => [StrippedPaleOakLogX, StrippedPaleOakLogZ],
    StrippedPoplarLog => [StrippedPoplarLogX, StrippedPoplarLogZ],
    StrippedCrimsonStem => [StrippedCrimsonStemX, StrippedCrimsonStemZ],
    StrippedWarpedStem => [StrippedWarpedStemX, StrippedWarpedStemZ],
    OakWood => [OakWoodX, OakWoodZ],
    SpruceWood => [SpruceWoodX, SpruceWoodZ],
    BirchWood => [BirchWoodX, BirchWoodZ],
    JungleWood => [JungleWoodX, JungleWoodZ],
    AcaciaWood => [AcaciaWoodX, AcaciaWoodZ],
    DarkOakWood => [DarkOakWoodX, DarkOakWoodZ],
    MangroveWood => [MangroveWoodX, MangroveWoodZ],
    CherryWood => [CherryWoodX, CherryWoodZ],
    PaleOakWood => [PaleOakWoodX, PaleOakWoodZ],
    PoplarWood => [PoplarWoodX, PoplarWoodZ],
    CrimsonHyphae => [CrimsonHyphaeX, CrimsonHyphaeZ],
    WarpedHyphae => [WarpedHyphaeX, WarpedHyphaeZ],
    StrippedOakWood => [StrippedOakWoodX, StrippedOakWoodZ],
    StrippedSpruceWood => [StrippedSpruceWoodX, StrippedSpruceWoodZ],
    StrippedBirchWood => [StrippedBirchWoodX, StrippedBirchWoodZ],
    StrippedJungleWood => [StrippedJungleWoodX, StrippedJungleWoodZ],
    StrippedAcaciaWood => [StrippedAcaciaWoodX, StrippedAcaciaWoodZ],
    StrippedDarkOakWood => [StrippedDarkOakWoodX, StrippedDarkOakWoodZ],
    StrippedMangroveWood => [StrippedMangroveWoodX, StrippedMangroveWoodZ],
    StrippedCherryWood => [StrippedCherryWoodX, StrippedCherryWoodZ],
    StrippedPaleOakWood => [StrippedPaleOakWoodX, StrippedPaleOakWoodZ],
    StrippedPoplarWood => [StrippedPoplarWoodX, StrippedPoplarWoodZ],
    StrippedCrimsonHyphae => [StrippedCrimsonHyphaeX, StrippedCrimsonHyphaeZ],
    StrippedWarpedHyphae => [StrippedWarpedHyphaeX, StrippedWarpedHyphaeZ],
}

impl Block {
    pub(super) fn along(self, axis: usize) -> Option<Self> {
        Some(self.pillar()?[axis])
    }

    /// Strip once. A second use must leave the axe and world alone.
    pub fn stripped(self) -> Option<Self> {
        let id = match self.launch_id() {
            17 => 151,
            152 => 153,
            204 if self.variant() == 0 => return StrippedBambooBlock.along(self.timber_axis()?),
            _ => return None,
        };
        Self::from_item(id, u64::from(self.variant()))?.along(self.timber_axis()?)
    }

    pub fn nether_wood(self) -> bool {
        self.wood_kind().is_some_and(|wood| !wood.burns())
    }
}
