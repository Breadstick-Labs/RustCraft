//! Opaque 16px faces for Classic. Each group below is a row of stonework.png.
//! These indices are local to the source painting. GPU slots and external
//! pack indices are assigned by the material that owns each cut.

#[derive(Clone, Copy)]
pub(super) enum Cut {
    // Row 1
    Clay,
    Nether,
    Stone,
    Mossy,
    Cracked,
    Slab,
    SandstoneCap,
    ChiseledStone,
    SmoothStone,
    DressedSandstone,
    SmoothSandstone,
    ChiseledSandstone,
    EndBricks,
    RedNether,
    CrackedNether,
    ChiseledNether,

    // Row 2
    Granite,
    Diorite,
    Andesite,
    PolishedGranite,
    PolishedDiorite,
    PolishedAndesite,
    QuartzBlock,
    SmoothQuartz,
    QuartzPillar,
    QuartzEnd,
    ChiseledQuartzBlock,
    QuartzKey,
    QuartzBricks,
    RedSand,
    RedCap,
    RedSandstone,

    // Row 3
    ChiseledRedSandstone,
    DressedRedSandstone,
    SmoothRedSandstone,
    CobbledDeepslate,
    PolishedDeepslate,
    DeepslateBricks,
    DeepslateTiles,
    CrackedDeepslateBricks,
    CrackedDeepslateTiles,
    ChiseledDeepslate,
    Tuff,
    PolishedTuff,
    TuffBricks,
    ChiseledTuff,
    TuffEnd,
    ChiseledTuffBricks,

    // Row 4
    TuffBrickEnd,
    Calcite,
    CalcitePillar,
    CalciteEnd,
    PolishedCalcite,
    PolishedCalciteBricks,
    Basalt,
    BasaltEnd,
    PolishedBasalt,
    PolishedBasaltEnd,
    SmoothBasalt,
    Blackstone,
    PolishedBlackstone,
    PolishedBlackstoneBricks,
    CrackedPolishedBlackstoneBricks,
    ChiseledPolishedBlackstone,
}

impl Cut {
    pub(super) fn pixel(self, x: u32, y: u32) -> [u8; 3] {
        static ART: super::Sheet =
            super::Sheet::new(include_bytes!("../../assets/classic/stonework.png"), 16, 4);
        ART.opaque(self as u32, x, y)
    }
}
