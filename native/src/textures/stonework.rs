//! Opaque 16px faces for Classic. Each group below is a row of stonework.png.
//! These indices are local to the source painting. GPU slots and external
//! pack indices are assigned by the material that owns each cut.
use std::sync::OnceLock;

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
    CutSandstone,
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
    CutRedSandstone,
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
        static PAINT: OnceLock<image::RgbImage> = OnceLock::new();
        let image = PAINT.get_or_init(|| {
            let art = image::load_from_memory(include_bytes!("../../assets/classic/stonework.png"))
                .expect("built-in stonework")
                .into_rgb8();
            assert_eq!(art.dimensions(), (256, 64));
            art
        });
        let i = self as u32;
        image[(i % 16 * 16 + x, i / 16 * 16 + y)].0
    }
}
