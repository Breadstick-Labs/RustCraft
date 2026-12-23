//! Stair items identify the material. The world also stores facing,
//! half and water. The corner depends only on neighboring stair states.
use super::Block;
use Block::*;

struct Material {
    source: Block,
    meta: u8,
    lower: Block,
    north: Block,
    upper: Block,
    wet: Block,
    wet_upper: Block,
}

macro_rules! materials {
    ($(($source:ident, $meta:literal, $lower:ident, $north:ident, $upper:ident, $wet:ident, $wet_upper:ident)),+ $(,)?) => {
        &[$(Material {
            source: $source, meta: $meta, lower: $lower, north: $north,
            upper: $upper, wet: $wet, wet_upper: $wet_upper,
        }),+]
    };
}

const MATERIALS: &[Material] = materials![
    (
        Planks,
        0,
        WoodStairs,
        WoodStairsNorth,
        UpperWoodStairs,
        WetWoodStairs,
        WetUpperWoodStairs
    ),
    (
        Cobblestone,
        0,
        CobbleStairs,
        CobbleStairsNorth,
        UpperCobbleStairs,
        WetCobbleStairs,
        WetUpperCobbleStairs
    ),
    (
        Bricks,
        0,
        BrickStairs,
        BrickStairsNorth,
        UpperBrickStairs,
        WetBrickStairs,
        WetUpperBrickStairs
    ),
    (
        StoneBricks,
        0,
        StoneBrickStairs,
        StoneBrickStairsNorth,
        UpperStoneBrickStairs,
        WetStoneBrickStairs,
        WetUpperStoneBrickStairs
    ),
    (
        NetherBricks,
        0,
        NetherStairs,
        NetherStairsNorth,
        UpperNetherStairs,
        WetNetherStairs,
        WetUpperNetherStairs
    ),
    (
        Stone,
        0,
        StoneStairs,
        StoneStairsNorth,
        UpperStoneStairs,
        WetStoneStairs,
        WetUpperStoneStairs
    ),
    (
        MossyCobblestone,
        1,
        MossyCobblestoneStairs,
        MossyCobblestoneStairsNorth,
        UpperMossyCobblestoneStairs,
        WetMossyCobblestoneStairs,
        WetUpperMossyCobblestoneStairs
    ),
    (
        MossyStoneBricks,
        2,
        MossyStoneBrickStairs,
        MossyStoneBrickStairsNorth,
        UpperMossyStoneBrickStairs,
        WetMossyStoneBrickStairs,
        WetUpperMossyStoneBrickStairs
    ),
    (
        Sandstone,
        3,
        SandstoneStairs,
        SandstoneStairsNorth,
        UpperSandstoneStairs,
        WetSandstoneStairs,
        WetUpperSandstoneStairs
    ),
    (
        SmoothSandstone,
        4,
        SmoothSandstoneStairs,
        SmoothSandstoneStairsNorth,
        UpperSmoothSandstoneStairs,
        WetSmoothSandstoneStairs,
        WetUpperSmoothSandstoneStairs
    ),
    (
        EndStoneBricks,
        5,
        EndStoneBrickStairs,
        EndStoneBrickStairsNorth,
        UpperEndStoneBrickStairs,
        WetEndStoneBrickStairs,
        WetUpperEndStoneBrickStairs
    ),
    (
        RedNetherBricks,
        6,
        RedNetherBrickStairs,
        RedNetherBrickStairsNorth,
        UpperRedNetherBrickStairs,
        WetRedNetherBrickStairs,
        WetUpperRedNetherBrickStairs
    ),
    (
        Planks,
        0,
        OakStairs,
        OakStairsNorth,
        UpperOakStairs,
        WetOakStairs,
        WetUpperOakStairs
    ),
    (
        SprucePlanks,
        1,
        SpruceStairs,
        SpruceStairsNorth,
        UpperSpruceStairs,
        WetSpruceStairs,
        WetUpperSpruceStairs
    ),
    (
        BirchPlanks,
        2,
        BirchStairs,
        BirchStairsNorth,
        UpperBirchStairs,
        WetBirchStairs,
        WetUpperBirchStairs
    ),
    (
        JunglePlanks,
        3,
        JungleStairs,
        JungleStairsNorth,
        UpperJungleStairs,
        WetJungleStairs,
        WetUpperJungleStairs
    ),
    (
        AcaciaPlanks,
        4,
        AcaciaStairs,
        AcaciaStairsNorth,
        UpperAcaciaStairs,
        WetAcaciaStairs,
        WetUpperAcaciaStairs
    ),
    (
        DarkOakPlanks,
        5,
        DarkOakStairs,
        DarkOakStairsNorth,
        UpperDarkOakStairs,
        WetDarkOakStairs,
        WetUpperDarkOakStairs
    ),
    (
        MangrovePlanks,
        6,
        MangroveStairs,
        MangroveStairsNorth,
        UpperMangroveStairs,
        WetMangroveStairs,
        WetUpperMangroveStairs
    ),
    (
        CherryPlanks,
        7,
        CherryStairs,
        CherryStairsNorth,
        UpperCherryStairs,
        WetCherryStairs,
        WetUpperCherryStairs
    ),
    (
        PaleOakPlanks,
        8,
        PaleOakStairs,
        PaleOakStairsNorth,
        UpperPaleOakStairs,
        WetPaleOakStairs,
        WetUpperPaleOakStairs
    ),
    (
        PoplarPlanks,
        9,
        PoplarStairs,
        PoplarStairsNorth,
        UpperPoplarStairs,
        WetPoplarStairs,
        WetUpperPoplarStairs
    ),
    (
        CrimsonPlanks,
        10,
        CrimsonStairs,
        CrimsonStairsNorth,
        UpperCrimsonStairs,
        WetCrimsonStairs,
        WetUpperCrimsonStairs
    ),
    (
        WarpedPlanks,
        11,
        WarpedStairs,
        WarpedStairsNorth,
        UpperWarpedStairs,
        WetWarpedStairs,
        WetUpperWarpedStairs
    ),
    (
        BambooPlanks,
        12,
        BambooStairs,
        BambooStairsNorth,
        UpperBambooStairs,
        WetBambooStairs,
        WetUpperBambooStairs
    ),
    (
        BambooMosaic,
        13,
        BambooMosaicStairs,
        BambooMosaicStairsNorth,
        UpperBambooMosaicStairs,
        WetBambooMosaicStairs,
        WetUpperBambooMosaicStairs
    ),
    (
        WhiteConcrete,
        0,
        WhiteConcreteStairs,
        WhiteConcreteStairsNorth,
        UpperWhiteConcreteStairs,
        WetWhiteConcreteStairs,
        WetUpperWhiteConcreteStairs
    ),
    (
        OrangeConcrete,
        1,
        OrangeConcreteStairs,
        OrangeConcreteStairsNorth,
        UpperOrangeConcreteStairs,
        WetOrangeConcreteStairs,
        WetUpperOrangeConcreteStairs
    ),
    (
        MagentaConcrete,
        2,
        MagentaConcreteStairs,
        MagentaConcreteStairsNorth,
        UpperMagentaConcreteStairs,
        WetMagentaConcreteStairs,
        WetUpperMagentaConcreteStairs
    ),
    (
        LightBlueConcrete,
        3,
        LightBlueConcreteStairs,
        LightBlueConcreteStairsNorth,
        UpperLightBlueConcreteStairs,
        WetLightBlueConcreteStairs,
        WetUpperLightBlueConcreteStairs
    ),
    (
        YellowConcrete,
        4,
        YellowConcreteStairs,
        YellowConcreteStairsNorth,
        UpperYellowConcreteStairs,
        WetYellowConcreteStairs,
        WetUpperYellowConcreteStairs
    ),
    (
        LimeConcrete,
        5,
        LimeConcreteStairs,
        LimeConcreteStairsNorth,
        UpperLimeConcreteStairs,
        WetLimeConcreteStairs,
        WetUpperLimeConcreteStairs
    ),
    (
        PinkConcrete,
        6,
        PinkConcreteStairs,
        PinkConcreteStairsNorth,
        UpperPinkConcreteStairs,
        WetPinkConcreteStairs,
        WetUpperPinkConcreteStairs
    ),
    (
        GrayConcrete,
        7,
        GrayConcreteStairs,
        GrayConcreteStairsNorth,
        UpperGrayConcreteStairs,
        WetGrayConcreteStairs,
        WetUpperGrayConcreteStairs
    ),
    (
        LightGrayConcrete,
        8,
        LightGrayConcreteStairs,
        LightGrayConcreteStairsNorth,
        UpperLightGrayConcreteStairs,
        WetLightGrayConcreteStairs,
        WetUpperLightGrayConcreteStairs
    ),
    (
        CyanConcrete,
        9,
        CyanConcreteStairs,
        CyanConcreteStairsNorth,
        UpperCyanConcreteStairs,
        WetCyanConcreteStairs,
        WetUpperCyanConcreteStairs
    ),
    (
        PurpleConcrete,
        10,
        PurpleConcreteStairs,
        PurpleConcreteStairsNorth,
        UpperPurpleConcreteStairs,
        WetPurpleConcreteStairs,
        WetUpperPurpleConcreteStairs
    ),
    (
        BlueConcrete,
        11,
        BlueConcreteStairs,
        BlueConcreteStairsNorth,
        UpperBlueConcreteStairs,
        WetBlueConcreteStairs,
        WetUpperBlueConcreteStairs
    ),
    (
        BrownConcrete,
        12,
        BrownConcreteStairs,
        BrownConcreteStairsNorth,
        UpperBrownConcreteStairs,
        WetBrownConcreteStairs,
        WetUpperBrownConcreteStairs
    ),
    (
        GreenConcrete,
        13,
        GreenConcreteStairs,
        GreenConcreteStairsNorth,
        UpperGreenConcreteStairs,
        WetGreenConcreteStairs,
        WetUpperGreenConcreteStairs
    ),
    (
        RedConcrete,
        14,
        RedConcreteStairs,
        RedConcreteStairsNorth,
        UpperRedConcreteStairs,
        WetRedConcreteStairs,
        WetUpperRedConcreteStairs
    ),
    (
        BlackConcrete,
        15,
        BlackConcreteStairs,
        BlackConcreteStairsNorth,
        UpperBlackConcreteStairs,
        WetBlackConcreteStairs,
        WetUpperBlackConcreteStairs
    ),
    (
        Wool,
        0,
        WhiteWoolStairs,
        WhiteWoolStairsNorth,
        UpperWhiteWoolStairs,
        WetWhiteWoolStairs,
        WetUpperWhiteWoolStairs
    ),
    (
        OrangeWool,
        1,
        OrangeWoolStairs,
        OrangeWoolStairsNorth,
        UpperOrangeWoolStairs,
        WetOrangeWoolStairs,
        WetUpperOrangeWoolStairs
    ),
    (
        MagentaWool,
        2,
        MagentaWoolStairs,
        MagentaWoolStairsNorth,
        UpperMagentaWoolStairs,
        WetMagentaWoolStairs,
        WetUpperMagentaWoolStairs
    ),
    (
        LightBlueWool,
        3,
        LightBlueWoolStairs,
        LightBlueWoolStairsNorth,
        UpperLightBlueWoolStairs,
        WetLightBlueWoolStairs,
        WetUpperLightBlueWoolStairs
    ),
    (
        YellowWool,
        4,
        YellowWoolStairs,
        YellowWoolStairsNorth,
        UpperYellowWoolStairs,
        WetYellowWoolStairs,
        WetUpperYellowWoolStairs
    ),
    (
        LimeWool,
        5,
        LimeWoolStairs,
        LimeWoolStairsNorth,
        UpperLimeWoolStairs,
        WetLimeWoolStairs,
        WetUpperLimeWoolStairs
    ),
    (
        PinkWool,
        6,
        PinkWoolStairs,
        PinkWoolStairsNorth,
        UpperPinkWoolStairs,
        WetPinkWoolStairs,
        WetUpperPinkWoolStairs
    ),
    (
        GrayWool,
        7,
        GrayWoolStairs,
        GrayWoolStairsNorth,
        UpperGrayWoolStairs,
        WetGrayWoolStairs,
        WetUpperGrayWoolStairs
    ),
    (
        LightGrayWool,
        8,
        LightGrayWoolStairs,
        LightGrayWoolStairsNorth,
        UpperLightGrayWoolStairs,
        WetLightGrayWoolStairs,
        WetUpperLightGrayWoolStairs
    ),
    (
        CyanWool,
        9,
        CyanWoolStairs,
        CyanWoolStairsNorth,
        UpperCyanWoolStairs,
        WetCyanWoolStairs,
        WetUpperCyanWoolStairs
    ),
    (
        PurpleWool,
        10,
        PurpleWoolStairs,
        PurpleWoolStairsNorth,
        UpperPurpleWoolStairs,
        WetPurpleWoolStairs,
        WetUpperPurpleWoolStairs
    ),
    (
        BlueWool,
        11,
        BlueWoolStairs,
        BlueWoolStairsNorth,
        UpperBlueWoolStairs,
        WetBlueWoolStairs,
        WetUpperBlueWoolStairs
    ),
    (
        BrownWool,
        12,
        BrownWoolStairs,
        BrownWoolStairsNorth,
        UpperBrownWoolStairs,
        WetBrownWoolStairs,
        WetUpperBrownWoolStairs
    ),
    (
        GreenWool,
        13,
        GreenWoolStairs,
        GreenWoolStairsNorth,
        UpperGreenWoolStairs,
        WetGreenWoolStairs,
        WetUpperGreenWoolStairs
    ),
    (
        RedWool,
        14,
        RedWoolStairs,
        RedWoolStairsNorth,
        UpperRedWoolStairs,
        WetRedWoolStairs,
        WetUpperRedWoolStairs
    ),
    (
        BlackWool,
        15,
        BlackWoolStairs,
        BlackWoolStairsNorth,
        UpperBlackWoolStairs,
        WetBlackWoolStairs,
        WetUpperBlackWoolStairs
    ),
    (
        Andesite,
        0,
        AndesiteStairs,
        AndesiteStairsNorth,
        UpperAndesiteStairs,
        WetAndesiteStairs,
        WetUpperAndesiteStairs
    ),
    (
        Diorite,
        1,
        DioriteStairs,
        DioriteStairsNorth,
        UpperDioriteStairs,
        WetDioriteStairs,
        WetUpperDioriteStairs
    ),
    (
        Granite,
        2,
        GraniteStairs,
        GraniteStairsNorth,
        UpperGraniteStairs,
        WetGraniteStairs,
        WetUpperGraniteStairs
    ),
    (
        PolishedAndesite,
        3,
        PolishedAndesiteStairs,
        PolishedAndesiteStairsNorth,
        UpperPolishedAndesiteStairs,
        WetPolishedAndesiteStairs,
        WetUpperPolishedAndesiteStairs
    ),
    (
        PolishedDiorite,
        4,
        PolishedDioriteStairs,
        PolishedDioriteStairsNorth,
        UpperPolishedDioriteStairs,
        WetPolishedDioriteStairs,
        WetUpperPolishedDioriteStairs
    ),
    (
        PolishedGranite,
        5,
        PolishedGraniteStairs,
        PolishedGraniteStairsNorth,
        UpperPolishedGraniteStairs,
        WetPolishedGraniteStairs,
        WetUpperPolishedGraniteStairs
    ),
    (
        QuartzBlock,
        6,
        QuartzStairs,
        QuartzStairsNorth,
        UpperQuartzStairs,
        WetQuartzStairs,
        WetUpperQuartzStairs
    ),
    (
        SmoothQuartz,
        7,
        SmoothQuartzStairs,
        SmoothQuartzStairsNorth,
        UpperSmoothQuartzStairs,
        WetSmoothQuartzStairs,
        WetUpperSmoothQuartzStairs
    ),
    (
        RedSandstone,
        8,
        RedSandstoneStairs,
        RedSandstoneStairsNorth,
        UpperRedSandstoneStairs,
        WetRedSandstoneStairs,
        WetUpperRedSandstoneStairs
    ),
    (
        SmoothRedSandstone,
        9,
        SmoothRedSandstoneStairs,
        SmoothRedSandstoneStairsNorth,
        UpperSmoothRedSandstoneStairs,
        WetSmoothRedSandstoneStairs,
        WetUpperSmoothRedSandstoneStairs
    ),
    (
        CobbledDeepslate,
        0,
        CobbledDeepslateStairs,
        CobbledDeepslateStairsNorth,
        UpperCobbledDeepslateStairs,
        WetCobbledDeepslateStairs,
        WetUpperCobbledDeepslateStairs
    ),
    (
        DeepslateBricks,
        1,
        DeepslateBrickStairs,
        DeepslateBrickStairsNorth,
        UpperDeepslateBrickStairs,
        WetDeepslateBrickStairs,
        WetUpperDeepslateBrickStairs
    ),
    (
        DeepslateTiles,
        2,
        DeepslateTileStairs,
        DeepslateTileStairsNorth,
        UpperDeepslateTileStairs,
        WetDeepslateTileStairs,
        WetUpperDeepslateTileStairs
    ),
    (
        PolishedDeepslate,
        3,
        PolishedDeepslateStairs,
        PolishedDeepslateStairsNorth,
        UpperPolishedDeepslateStairs,
        WetPolishedDeepslateStairs,
        WetUpperPolishedDeepslateStairs
    ),
    (
        PolishedTuff,
        4,
        PolishedTuffStairs,
        PolishedTuffStairsNorth,
        UpperPolishedTuffStairs,
        WetPolishedTuffStairs,
        WetUpperPolishedTuffStairs
    ),
    (
        TuffBricks,
        5,
        TuffBrickStairs,
        TuffBrickStairsNorth,
        UpperTuffBrickStairs,
        WetTuffBrickStairs,
        WetUpperTuffBrickStairs
    ),
    (
        Tuff,
        6,
        TuffStairs,
        TuffStairsNorth,
        UpperTuffStairs,
        WetTuffStairs,
        WetUpperTuffStairs
    ),
    (
        Calcite,
        7,
        CalciteStairs,
        CalciteStairsNorth,
        UpperCalciteStairs,
        WetCalciteStairs,
        WetUpperCalciteStairs
    ),
    (
        PolishedCalciteBricks,
        8,
        PolishedCalciteBrickStairs,
        PolishedCalciteBrickStairsNorth,
        UpperPolishedCalciteBrickStairs,
        WetPolishedCalciteBrickStairs,
        WetUpperPolishedCalciteBrickStairs
    ),
    (
        PolishedCalcite,
        9,
        PolishedCalciteStairs,
        PolishedCalciteStairsNorth,
        UpperPolishedCalciteStairs,
        WetPolishedCalciteStairs,
        WetUpperPolishedCalciteStairs
    ),
    (
        Blackstone,
        0,
        BlackstoneStairs,
        BlackstoneStairsNorth,
        UpperBlackstoneStairs,
        WetBlackstoneStairs,
        WetUpperBlackstoneStairs
    ),
    (
        PolishedBlackstoneBricks,
        1,
        PolishedBlackstoneBrickStairs,
        PolishedBlackstoneBrickStairsNorth,
        UpperPolishedBlackstoneBrickStairs,
        WetPolishedBlackstoneBrickStairs,
        WetUpperPolishedBlackstoneBrickStairs
    ),
    (
        PolishedBlackstone,
        2,
        PolishedBlackstoneStairs,
        PolishedBlackstoneStairsNorth,
        UpperPolishedBlackstoneStairs,
        WetPolishedBlackstoneStairs,
        WetUpperPolishedBlackstoneStairs
    ),
    (
        CutCopper,
        0,
        CutCopperStairs,
        CutCopperStairsNorth,
        UpperCutCopperStairs,
        WetCutCopperStairs,
        WetUpperCutCopperStairs
    ),
    (
        ExposedCutCopper,
        1,
        ExposedCutCopperStairs,
        ExposedCutCopperStairsNorth,
        UpperExposedCutCopperStairs,
        WetExposedCutCopperStairs,
        WetUpperExposedCutCopperStairs
    ),
    (
        WeatheredCutCopper,
        2,
        WeatheredCutCopperStairs,
        WeatheredCutCopperStairsNorth,
        UpperWeatheredCutCopperStairs,
        WetWeatheredCutCopperStairs,
        WetUpperWeatheredCutCopperStairs
    ),
    (
        OxidizedCutCopper,
        3,
        OxidizedCutCopperStairs,
        OxidizedCutCopperStairsNorth,
        UpperOxidizedCutCopperStairs,
        WetOxidizedCutCopperStairs,
        WetUpperOxidizedCutCopperStairs
    ),
    (
        WaxedCutCopper,
        4,
        WaxedCutCopperStairs,
        WaxedCutCopperStairsNorth,
        UpperWaxedCutCopperStairs,
        WetWaxedCutCopperStairs,
        WetUpperWaxedCutCopperStairs
    ),
    (
        WaxedExposedCutCopper,
        5,
        WaxedExposedCutCopperStairs,
        WaxedExposedCutCopperStairsNorth,
        UpperWaxedExposedCutCopperStairs,
        WetWaxedExposedCutCopperStairs,
        WetUpperWaxedExposedCutCopperStairs
    ),
    (
        WaxedWeatheredCutCopper,
        6,
        WaxedWeatheredCutCopperStairs,
        WaxedWeatheredCutCopperStairsNorth,
        UpperWaxedWeatheredCutCopperStairs,
        WetWaxedWeatheredCutCopperStairs,
        WetUpperWaxedWeatheredCutCopperStairs
    ),
    (
        WaxedOxidizedCutCopper,
        7,
        WaxedOxidizedCutCopperStairs,
        WaxedOxidizedCutCopperStairsNorth,
        UpperWaxedOxidizedCutCopperStairs,
        WetWaxedOxidizedCutCopperStairs,
        WetUpperWaxedOxidizedCutCopperStairs
    ),
    (
        MudBricks,
        0,
        MudBrickStairs,
        MudBrickStairsNorth,
        UpperMudBrickStairs,
        WetMudBrickStairs,
        WetUpperMudBrickStairs
    ),
    (
        Prismarine,
        0,
        PrismarineStairs,
        PrismarineStairsNorth,
        UpperPrismarineStairs,
        WetPrismarineStairs,
        WetUpperPrismarineStairs
    ),
    (
        PrismarineBricks,
        0,
        PrismarineBrickStairs,
        PrismarineBrickStairsNorth,
        UpperPrismarineBrickStairs,
        WetPrismarineBrickStairs,
        WetUpperPrismarineBrickStairs
    ),
    (
        PackedIceBricks,
        0,
        PackedIceBrickStairs,
        PackedIceBrickStairsNorth,
        UpperPackedIceBrickStairs,
        WetPackedIceBrickStairs,
        WetUpperPackedIceBrickStairs
    ),
    (
        SnowBricks,
        0,
        SnowBrickStairs,
        SnowBrickStairsNorth,
        UpperSnowBrickStairs,
        WetSnowBrickStairs,
        WetUpperSnowBrickStairs
    ),
    (
        DarkPrismarine,
        0,
        DarkPrismarineStairs,
        DarkPrismarineStairsNorth,
        UpperDarkPrismarineStairs,
        WetDarkPrismarineStairs,
        WetUpperDarkPrismarineStairs
    ),
    (
        Cinnabar,
        0,
        CinnabarStairs,
        CinnabarStairsNorth,
        UpperCinnabarStairs,
        WetCinnabarStairs,
        WetUpperCinnabarStairs
    ),
    (
        PolishedCinnabar,
        0,
        PolishedCinnabarStairs,
        PolishedCinnabarStairsNorth,
        UpperPolishedCinnabarStairs,
        WetPolishedCinnabarStairs,
        WetUpperPolishedCinnabarStairs
    ),
    (
        CinnabarBricks,
        0,
        CinnabarBrickStairs,
        CinnabarBrickStairsNorth,
        UpperCinnabarBrickStairs,
        WetCinnabarBrickStairs,
        WetUpperCinnabarBrickStairs
    ),
    (
        Sulfur,
        0,
        SulfurStairs,
        SulfurStairsNorth,
        UpperSulfurStairs,
        WetSulfurStairs,
        WetUpperSulfurStairs
    ),
    (
        PolishedSulfur,
        0,
        PolishedSulfurStairs,
        PolishedSulfurStairsNorth,
        UpperPolishedSulfurStairs,
        WetPolishedSulfurStairs,
        WetUpperPolishedSulfurStairs
    ),
    (
        SulfurBricks,
        0,
        SulfurBrickStairs,
        SulfurBrickStairsNorth,
        UpperSulfurBrickStairs,
        WetSulfurBrickStairs,
        WetUpperSulfurBrickStairs
    ),
    (
        PurpurBlock,
        0,
        PurpurStairs,
        PurpurStairsNorth,
        UpperPurpurStairs,
        WetPurpurStairs,
        WetUpperPurpurStairs
    ),
    (
        ResinBricks,
        0,
        ResinBrickStairs,
        ResinBrickStairsNorth,
        UpperResinBrickStairs,
        WetResinBrickStairs,
        WetUpperResinBrickStairs
    ),
];

/// Facing is the high side, clockwise from north. The top half is
/// solid on inverted stairs. Either half can hold a water source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stair {
    kind: u8,
    pub facing: u8,
    pub upper: bool,
    pub wet: bool,
}

impl Stair {
    pub const fn source(self) -> Block {
        MATERIALS[self.kind as usize].source
    }

    pub const fn item(self) -> Block {
        MATERIALS[self.kind as usize].lower
    }

    pub const fn meta(self) -> u8 {
        MATERIALS[self.kind as usize].meta
    }

    pub const fn block(self, facing: u8, upper: bool, wet: bool) -> Block {
        let material = &MATERIALS[self.kind as usize];
        let turn = [1, 2, 0, 3][facing as usize];
        let start = match (upper, wet) {
            (false, false) if turn == 0 => return material.lower,
            (false, false) => return Block::ALL[material.north as usize + turn - 1],
            (true, false) => material.upper,
            (false, true) => material.wet,
            (true, true) => material.wet_upper,
        };
        Block::ALL[start as usize + turn]
    }

    /// The low nibble covers the bottom layer, the high one the top.
    pub fn octants(self, neighbors: [Block; 4]) -> u8 {
        let quarters = self.quadrants(neighbors);
        if self.upper {
            0xf0 | quarters
        } else {
            0x0f | (quarters << 4)
        }
    }

    /// Quadrants of the partial layer, in NW, NE, SW, SE bit order.
    /// Side guards avoid notching a straight run. A turn at the high
    /// end removes a quarter before any turn at the low end adds one.
    pub fn quadrants(self, neighbors: [Block; 4]) -> u8 {
        const HALVES: [u8; 4] = [0b0011, 0b1010, 0b1100, 0b0101];
        // Neighbor order in shape::at is west, east, north, south.
        let same_half = |turn: u8| {
            neighbors[[2, 1, 3, 0][turn as usize]]
                .stair()
                .filter(|s| s.upper == self.upper)
                .map(|s| s.facing)
        };
        let side = self.facing;
        let straight = HALVES[side as usize];
        for (end, outer) in [(side, true), (side ^ 2, false)] {
            if let Some(turn) = same_half(end)
                && (turn ^ side) & 1 == 1
                && same_half(if outer { turn ^ 2 } else { turn }) != Some(side)
            {
                let other = HALVES[turn as usize];
                return if outer {
                    straight & other
                } else {
                    straight | other
                };
            }
        }
        straight
    }
}

// Build once, including the five sparse legacy groups. World queries
// never scan the material list, even in a column full of stairs.
static STAIRS: [Option<Stair>; Block::ALL.len()] = {
    let mut table = [None; Block::ALL.len()];
    let mut i = 0;
    while i < MATERIALS.len() * 16 {
        let stair = Stair {
            kind: (i / 16) as u8,
            facing: (i % 4) as u8,
            upper: i & 4 != 0,
            wet: i & 8 != 0,
        };
        let block = stair.block(stair.facing, stair.upper, stair.wet);
        assert!(block.launch_id() == stair.item().launch_id());
        assert!(table[block as usize].is_none());
        table[block as usize] = Some(stair);
        i += 1;
    }
    table
};

impl Block {
    pub const fn stair(self) -> Option<Stair> {
        STAIRS[self as usize]
    }

    pub const fn is_upper_stair(self) -> bool {
        matches!(self.stair(), Some(s) if s.upper)
    }

    pub const fn is_lower_stair(self) -> bool {
        matches!(self.stair(), Some(s) if !s.upper)
    }
}

#[test]
fn all_neighborhoods_rotate_consistently_and_only_join_matching_halves() {
    let material = OakStairs.stair().unwrap();
    let step = BrickStairs.stair().unwrap();
    let rotate = |q: u8| ((q & 1) << 1) | ((q & 2) << 2) | ((q & 8) >> 1) | ((q & 4) >> 2);
    for upper in [true, false] {
        for dir in 0..4 {
            let center = material.block(dir, upper, false).stair().unwrap();
            let turned = material.block((dir + 1) % 4, upper, true).stair().unwrap();
            let mut counts = [0; 5];
            for mut code in 0..9usize.pow(4) {
                let mut sides = [Air; 4];
                let mut next = [Air; 4];
                for (i, j) in [(2, 1), (1, 3), (3, 0), (0, 2)] {
                    let kind = (code % 9) as u8;
                    code /= 9;
                    if kind < 8 {
                        sides[i] = step.block(kind % 4, kind >= 4, true);
                        next[j] = step.block((kind + 1) % 4, kind >= 4, false);
                    }
                }
                let q = center.quadrants(sides);
                assert_eq!(turned.quadrants(next), rotate(q));
                let high = [3, 10, 12, 5][dir as usize];
                let right = rotate(high);
                let left = 15 ^ right;
                let choices = [high, high | right, high | left, high & right, high & left];
                counts[choices.iter().position(|&m| m == q).unwrap()] += 1;
            }
            // 9^4 assignments = absent, four aligned and four opposite half
            // orientations for each neighbor. Side guards veto straight runs.
            assert_eq!(counts, [4241, 512, 512, 648, 648]);
        }
    }
}
