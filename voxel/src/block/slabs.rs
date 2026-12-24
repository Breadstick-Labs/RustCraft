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
    JunglePlanks: 3 => [JungleSlab, UpperJungleSlab, DoubleJungleSlab, WetJungleSlab, WetUpperJungleSlab],
    AcaciaPlanks: 4 => [AcaciaSlab, UpperAcaciaSlab, DoubleAcaciaSlab, WetAcaciaSlab, WetUpperAcaciaSlab],
    DarkOakPlanks: 5 => [DarkOakSlab, UpperDarkOakSlab, DoubleDarkOakSlab, WetDarkOakSlab, WetUpperDarkOakSlab],
    MangrovePlanks: 6 => [MangroveSlab, UpperMangroveSlab, DoubleMangroveSlab, WetMangroveSlab, WetUpperMangroveSlab],
    CherryPlanks: 7 => [CherrySlab, UpperCherrySlab, DoubleCherrySlab, WetCherrySlab, WetUpperCherrySlab],
    PaleOakPlanks: 8 => [PaleOakSlab, UpperPaleOakSlab, DoublePaleOakSlab, WetPaleOakSlab, WetUpperPaleOakSlab],
    PoplarPlanks: 9 => [PoplarSlab, UpperPoplarSlab, DoublePoplarSlab, WetPoplarSlab, WetUpperPoplarSlab],
    CrimsonPlanks: 10 => [CrimsonSlab, UpperCrimsonSlab, DoubleCrimsonSlab, WetCrimsonSlab, WetUpperCrimsonSlab],
    WarpedPlanks: 11 => [WarpedSlab, UpperWarpedSlab, DoubleWarpedSlab, WetWarpedSlab, WetUpperWarpedSlab],
    BambooPlanks: 12 => [BambooSlab, UpperBambooSlab, DoubleBambooSlab, WetBambooSlab, WetUpperBambooSlab],
    BambooMosaic: 13 => [BambooMosaicSlab, UpperBambooMosaicSlab, DoubleBambooMosaicSlab, WetBambooMosaicSlab, WetUpperBambooMosaicSlab],
    WhiteConcrete: 0 => [WhiteConcreteSlab, UpperWhiteConcreteSlab, DoubleWhiteConcreteSlab, WetWhiteConcreteSlab, WetUpperWhiteConcreteSlab],
    OrangeConcrete: 1 => [OrangeConcreteSlab, UpperOrangeConcreteSlab, DoubleOrangeConcreteSlab, WetOrangeConcreteSlab, WetUpperOrangeConcreteSlab],
    MagentaConcrete: 2 => [MagentaConcreteSlab, UpperMagentaConcreteSlab, DoubleMagentaConcreteSlab, WetMagentaConcreteSlab, WetUpperMagentaConcreteSlab],
    LightBlueConcrete: 3 => [LightBlueConcreteSlab, UpperLightBlueConcreteSlab, DoubleLightBlueConcreteSlab, WetLightBlueConcreteSlab, WetUpperLightBlueConcreteSlab],
    YellowConcrete: 4 => [YellowConcreteSlab, UpperYellowConcreteSlab, DoubleYellowConcreteSlab, WetYellowConcreteSlab, WetUpperYellowConcreteSlab],
    LimeConcrete: 5 => [LimeConcreteSlab, UpperLimeConcreteSlab, DoubleLimeConcreteSlab, WetLimeConcreteSlab, WetUpperLimeConcreteSlab],
    PinkConcrete: 6 => [PinkConcreteSlab, UpperPinkConcreteSlab, DoublePinkConcreteSlab, WetPinkConcreteSlab, WetUpperPinkConcreteSlab],
    GrayConcrete: 7 => [GrayConcreteSlab, UpperGrayConcreteSlab, DoubleGrayConcreteSlab, WetGrayConcreteSlab, WetUpperGrayConcreteSlab],
    LightGrayConcrete: 8 => [LightGrayConcreteSlab, UpperLightGrayConcreteSlab, DoubleLightGrayConcreteSlab, WetLightGrayConcreteSlab, WetUpperLightGrayConcreteSlab],
    CyanConcrete: 9 => [CyanConcreteSlab, UpperCyanConcreteSlab, DoubleCyanConcreteSlab, WetCyanConcreteSlab, WetUpperCyanConcreteSlab],
    PurpleConcrete: 10 => [PurpleConcreteSlab, UpperPurpleConcreteSlab, DoublePurpleConcreteSlab, WetPurpleConcreteSlab, WetUpperPurpleConcreteSlab],
    BlueConcrete: 11 => [BlueConcreteSlab, UpperBlueConcreteSlab, DoubleBlueConcreteSlab, WetBlueConcreteSlab, WetUpperBlueConcreteSlab],
    BrownConcrete: 12 => [BrownConcreteSlab, UpperBrownConcreteSlab, DoubleBrownConcreteSlab, WetBrownConcreteSlab, WetUpperBrownConcreteSlab],
    GreenConcrete: 13 => [GreenConcreteSlab, UpperGreenConcreteSlab, DoubleGreenConcreteSlab, WetGreenConcreteSlab, WetUpperGreenConcreteSlab],
    RedConcrete: 14 => [RedConcreteSlab, UpperRedConcreteSlab, DoubleRedConcreteSlab, WetRedConcreteSlab, WetUpperRedConcreteSlab],
    BlackConcrete: 15 => [BlackConcreteSlab, UpperBlackConcreteSlab, DoubleBlackConcreteSlab, WetBlackConcreteSlab, WetUpperBlackConcreteSlab],
    Wool: 0 => [WhiteWoolSlab, UpperWhiteWoolSlab, DoubleWhiteWoolSlab, WetWhiteWoolSlab, WetUpperWhiteWoolSlab],
    OrangeWool: 1 => [OrangeWoolSlab, UpperOrangeWoolSlab, DoubleOrangeWoolSlab, WetOrangeWoolSlab, WetUpperOrangeWoolSlab],
    MagentaWool: 2 => [MagentaWoolSlab, UpperMagentaWoolSlab, DoubleMagentaWoolSlab, WetMagentaWoolSlab, WetUpperMagentaWoolSlab],
    LightBlueWool: 3 => [LightBlueWoolSlab, UpperLightBlueWoolSlab, DoubleLightBlueWoolSlab, WetLightBlueWoolSlab, WetUpperLightBlueWoolSlab],
    YellowWool: 4 => [YellowWoolSlab, UpperYellowWoolSlab, DoubleYellowWoolSlab, WetYellowWoolSlab, WetUpperYellowWoolSlab],
    LimeWool: 5 => [LimeWoolSlab, UpperLimeWoolSlab, DoubleLimeWoolSlab, WetLimeWoolSlab, WetUpperLimeWoolSlab],
    PinkWool: 6 => [PinkWoolSlab, UpperPinkWoolSlab, DoublePinkWoolSlab, WetPinkWoolSlab, WetUpperPinkWoolSlab],
    GrayWool: 7 => [GrayWoolSlab, UpperGrayWoolSlab, DoubleGrayWoolSlab, WetGrayWoolSlab, WetUpperGrayWoolSlab],
    LightGrayWool: 8 => [LightGrayWoolSlab, UpperLightGrayWoolSlab, DoubleLightGrayWoolSlab, WetLightGrayWoolSlab, WetUpperLightGrayWoolSlab],
    CyanWool: 9 => [CyanWoolSlab, UpperCyanWoolSlab, DoubleCyanWoolSlab, WetCyanWoolSlab, WetUpperCyanWoolSlab],
    PurpleWool: 10 => [PurpleWoolSlab, UpperPurpleWoolSlab, DoublePurpleWoolSlab, WetPurpleWoolSlab, WetUpperPurpleWoolSlab],
    BlueWool: 11 => [BlueWoolSlab, UpperBlueWoolSlab, DoubleBlueWoolSlab, WetBlueWoolSlab, WetUpperBlueWoolSlab],
    BrownWool: 12 => [BrownWoolSlab, UpperBrownWoolSlab, DoubleBrownWoolSlab, WetBrownWoolSlab, WetUpperBrownWoolSlab],
    GreenWool: 13 => [GreenWoolSlab, UpperGreenWoolSlab, DoubleGreenWoolSlab, WetGreenWoolSlab, WetUpperGreenWoolSlab],
    RedWool: 14 => [RedWoolSlab, UpperRedWoolSlab, DoubleRedWoolSlab, WetRedWoolSlab, WetUpperRedWoolSlab],
    BlackWool: 15 => [BlackWoolSlab, UpperBlackWoolSlab, DoubleBlackWoolSlab, WetBlackWoolSlab, WetUpperBlackWoolSlab],
    Andesite: 0 => [AndesiteSlab, UpperAndesiteSlab, DoubleAndesiteSlab, WetAndesiteSlab, WetUpperAndesiteSlab],
    Diorite: 1 => [DioriteSlab, UpperDioriteSlab, DoubleDioriteSlab, WetDioriteSlab, WetUpperDioriteSlab],
    Granite: 2 => [GraniteSlab, UpperGraniteSlab, DoubleGraniteSlab, WetGraniteSlab, WetUpperGraniteSlab],
    PolishedAndesite: 3 => [PolishedAndesiteSlab, UpperPolishedAndesiteSlab, DoublePolishedAndesiteSlab, WetPolishedAndesiteSlab, WetUpperPolishedAndesiteSlab],
    PolishedDiorite: 4 => [PolishedDioriteSlab, UpperPolishedDioriteSlab, DoublePolishedDioriteSlab, WetPolishedDioriteSlab, WetUpperPolishedDioriteSlab],
    PolishedGranite: 5 => [PolishedGraniteSlab, UpperPolishedGraniteSlab, DoublePolishedGraniteSlab, WetPolishedGraniteSlab, WetUpperPolishedGraniteSlab],
    QuartzBlock: 6 => [QuartzSlab, UpperQuartzSlab, DoubleQuartzSlab, WetQuartzSlab, WetUpperQuartzSlab],
    SmoothQuartz: 7 => [SmoothQuartzSlab, UpperSmoothQuartzSlab, DoubleSmoothQuartzSlab, WetSmoothQuartzSlab, WetUpperSmoothQuartzSlab],
    CutRedSandstone: 8 => [CutRedSandstoneSlab, UpperCutRedSandstoneSlab, DoubleCutRedSandstoneSlab, WetCutRedSandstoneSlab, WetUpperCutRedSandstoneSlab],
    RedSandstone: 9 => [RedSandstoneSlab, UpperRedSandstoneSlab, DoubleRedSandstoneSlab, WetRedSandstoneSlab, WetUpperRedSandstoneSlab],
    SmoothRedSandstone: 10 => [SmoothRedSandstoneSlab, UpperSmoothRedSandstoneSlab, DoubleSmoothRedSandstoneSlab, WetSmoothRedSandstoneSlab, WetUpperSmoothRedSandstoneSlab],
    CobbledDeepslate: 0 => [CobbledDeepslateSlab, UpperCobbledDeepslateSlab, DoubleCobbledDeepslateSlab, WetCobbledDeepslateSlab, WetUpperCobbledDeepslateSlab],
    DeepslateBricks: 1 => [DeepslateBrickSlab, UpperDeepslateBrickSlab, DoubleDeepslateBrickSlab, WetDeepslateBrickSlab, WetUpperDeepslateBrickSlab],
    DeepslateTiles: 2 => [DeepslateTileSlab, UpperDeepslateTileSlab, DoubleDeepslateTileSlab, WetDeepslateTileSlab, WetUpperDeepslateTileSlab],
    PolishedDeepslate: 3 => [PolishedDeepslateSlab, UpperPolishedDeepslateSlab, DoublePolishedDeepslateSlab, WetPolishedDeepslateSlab, WetUpperPolishedDeepslateSlab],
    PolishedTuff: 4 => [PolishedTuffSlab, UpperPolishedTuffSlab, DoublePolishedTuffSlab, WetPolishedTuffSlab, WetUpperPolishedTuffSlab],
    TuffBricks: 5 => [TuffBrickSlab, UpperTuffBrickSlab, DoubleTuffBrickSlab, WetTuffBrickSlab, WetUpperTuffBrickSlab],
    Tuff: 6 => [TuffSlab, UpperTuffSlab, DoubleTuffSlab, WetTuffSlab, WetUpperTuffSlab],
    Calcite: 7 => [CalciteSlab, UpperCalciteSlab, DoubleCalciteSlab, WetCalciteSlab, WetUpperCalciteSlab],
    PolishedCalciteBricks: 8 => [PolishedCalciteBrickSlab, UpperPolishedCalciteBrickSlab, DoublePolishedCalciteBrickSlab, WetPolishedCalciteBrickSlab, WetUpperPolishedCalciteBrickSlab],
    PolishedCalcite: 9 => [PolishedCalciteSlab, UpperPolishedCalciteSlab, DoublePolishedCalciteSlab, WetPolishedCalciteSlab, WetUpperPolishedCalciteSlab],
    Blackstone: 0 => [BlackstoneSlab, UpperBlackstoneSlab, DoubleBlackstoneSlab, WetBlackstoneSlab, WetUpperBlackstoneSlab],
    PolishedBlackstoneBricks: 1 => [PolishedBlackstoneBrickSlab, UpperPolishedBlackstoneBrickSlab, DoublePolishedBlackstoneBrickSlab, WetPolishedBlackstoneBrickSlab, WetUpperPolishedBlackstoneBrickSlab],
    PolishedBlackstone: 2 => [PolishedBlackstoneSlab, UpperPolishedBlackstoneSlab, DoublePolishedBlackstoneSlab, WetPolishedBlackstoneSlab, WetUpperPolishedBlackstoneSlab],
    CutCopper: 0 => [CutCopperSlab, UpperCutCopperSlab, DoubleCutCopperSlab, WetCutCopperSlab, WetUpperCutCopperSlab],
    ExposedCutCopper: 1 => [ExposedCutCopperSlab, UpperExposedCutCopperSlab, DoubleExposedCutCopperSlab, WetExposedCutCopperSlab, WetUpperExposedCutCopperSlab],
    WeatheredCutCopper: 2 => [WeatheredCutCopperSlab, UpperWeatheredCutCopperSlab, DoubleWeatheredCutCopperSlab, WetWeatheredCutCopperSlab, WetUpperWeatheredCutCopperSlab],
    OxidizedCutCopper: 3 => [OxidizedCutCopperSlab, UpperOxidizedCutCopperSlab, DoubleOxidizedCutCopperSlab, WetOxidizedCutCopperSlab, WetUpperOxidizedCutCopperSlab],
    WaxedCutCopper: 4 => [WaxedCutCopperSlab, UpperWaxedCutCopperSlab, DoubleWaxedCutCopperSlab, WetWaxedCutCopperSlab, WetUpperWaxedCutCopperSlab],
    WaxedExposedCutCopper: 5 => [WaxedExposedCutCopperSlab, UpperWaxedExposedCutCopperSlab, DoubleWaxedExposedCutCopperSlab, WetWaxedExposedCutCopperSlab, WetUpperWaxedExposedCutCopperSlab],
    WaxedWeatheredCutCopper: 6 => [WaxedWeatheredCutCopperSlab, UpperWaxedWeatheredCutCopperSlab, DoubleWaxedWeatheredCutCopperSlab, WetWaxedWeatheredCutCopperSlab, WetUpperWaxedWeatheredCutCopperSlab],
    WaxedOxidizedCutCopper: 7 => [WaxedOxidizedCutCopperSlab, UpperWaxedOxidizedCutCopperSlab, DoubleWaxedOxidizedCutCopperSlab, WetWaxedOxidizedCutCopperSlab, WetUpperWaxedOxidizedCutCopperSlab],
    PurpurBlock: 0 => [PurpurSlab, UpperPurpurSlab, DoublePurpurSlab, WetPurpurSlab, WetUpperPurpurSlab],
    Planks: 0 => [PetrifiedOakSlab, UpperPetrifiedOakSlab, DoublePetrifiedOakSlab, WetPetrifiedOakSlab, WetUpperPetrifiedOakSlab],
    MudBricks: 0 => [MudBrickSlab, UpperMudBrickSlab, DoubleMudBrickSlab, WetMudBrickSlab, WetUpperMudBrickSlab],
    Prismarine: 0 => [PrismarineSlab, UpperPrismarineSlab, DoublePrismarineSlab, WetPrismarineSlab, WetUpperPrismarineSlab],
    PrismarineBricks: 0 => [PrismarineBrickSlab, UpperPrismarineBrickSlab, DoublePrismarineBrickSlab, WetPrismarineBrickSlab, WetUpperPrismarineBrickSlab],
    PackedIceBricks: 0 => [PackedIceBrickSlab, UpperPackedIceBrickSlab, DoublePackedIceBrickSlab, WetPackedIceBrickSlab, WetUpperPackedIceBrickSlab],
    SnowBricks: 0 => [SnowBrickSlab, UpperSnowBrickSlab, DoubleSnowBrickSlab, WetSnowBrickSlab, WetUpperSnowBrickSlab],
    DarkPrismarine: 0 => [DarkPrismarineSlab, UpperDarkPrismarineSlab, DoubleDarkPrismarineSlab, WetDarkPrismarineSlab, WetUpperDarkPrismarineSlab],
    Cinnabar: 0 => [CinnabarSlab, UpperCinnabarSlab, DoubleCinnabarSlab, WetCinnabarSlab, WetUpperCinnabarSlab],
    PolishedCinnabar: 0 => [PolishedCinnabarSlab, UpperPolishedCinnabarSlab, DoublePolishedCinnabarSlab, WetPolishedCinnabarSlab, WetUpperPolishedCinnabarSlab],
    CinnabarBricks: 0 => [CinnabarBrickSlab, UpperCinnabarBrickSlab, DoubleCinnabarBrickSlab, WetCinnabarBrickSlab, WetUpperCinnabarBrickSlab],
    Sulfur: 0 => [SulfurSlab, UpperSulfurSlab, DoubleSulfurSlab, WetSulfurSlab, WetUpperSulfurSlab],
    PolishedSulfur: 0 => [PolishedSulfurSlab, UpperPolishedSulfurSlab, DoublePolishedSulfurSlab, WetPolishedSulfurSlab, WetUpperPolishedSulfurSlab],
    SulfurBricks: 0 => [SulfurBrickSlab, UpperSulfurBrickSlab, DoubleSulfurBrickSlab, WetSulfurBrickSlab, WetUpperSulfurBrickSlab],
    ResinBricks: 0 => [ResinBrickSlab, UpperResinBrickSlab, DoubleResinBrickSlab, WetResinBrickSlab, WetUpperResinBrickSlab],
}

impl Block {
    pub const fn can_waterlog(self) -> bool {
        self.is_wall()
            || self.amethyst_facing().is_some()
            || self.is_campfire()
            || matches!(
                self.launch_id(),
                4328 | 4373 | 4379 | 4381 | 4387 | 4388 | 4389 | 4390
            )
            || matches!(self.launch_id(), 4329 | 4332..=4334)
            || self.is_wood_shelf()
            || self.lantern_hanging().is_some()
            || self.candle().is_some()
            || self.launch_id() == 4249
            || self.launch_id() == 4252
            || matches!(self.launch_id(), 4278 | 4281)
            || self.launch_id() == 4308
            || self.copper_statue().is_some()
            || matches!(
                self.launch_id(),
                27 | 28 | 63 | 66 | 68 | 85 | 96 | 154 | 160 | 193..=195 | 200 | 201 | 211..=215 | 217 | 221 | 226 | 227 | 229 | 254 | 4275 | 4317
            )
            || self.propagule()
            || self.is_lower_slab()
            || self.is_upper_slab()
            || self.stair().is_some()
    }

    pub fn with_waterlogged(self, wet: bool) -> Self {
        if self.launch_id() == 4389 {
            return if wet { Self::WetBarrier } else { Self::Barrier };
        }
        if let Some(level) = self.light_level() {
            return Self::light(level, wet);
        }
        if let Some((distance, bottom, _)) = self.scaffolding() {
            return Self::scaffold(distance, bottom, wet);
        }
        if self.launch_id() == 4381 {
            return if wet { Self::WetConduit } else { Self::Conduit };
        }
        if let Some((turn, stage, _)) = self.dried_ghast_state() {
            return Self::dried_ghast(turn, stage, wet);
        }
        if self.launch_id() == 4317 {
            return if wet {
                Self::WetHeavyCore
            } else {
                Self::HeavyCore
            };
        }
        if let Some(mut statue) = self.copper_statue() {
            statue.wet = wet;
            return statue.block().unwrap();
        }
        if self.resin_faces() != 0 {
            return Self::resin_clump(self.resin_faces(), wet);
        }
        if let Some((hanging, thickness)) = self.spike_profile() {
            return self.spike_pose(hanging, thickness, wet);
        }
        if let Some(mask) = self.lichen_faces() {
            return Self::lichen(mask, wet);
        }
        if let Some(count) = self.pickle_count() {
            return Self::sea_pickle(count, wet);
        }
        if self.is_wood_shelf() {
            return Self::wood_shelf(
                self.wood_kind().unwrap().meta,
                self.storage_turn(),
                self.shelf_power(),
                wet,
            );
        }
        if self.launch_id() == 4328 {
            return Self::decorated_pot(self.storage_turn(), wet, self.pot_cracked());
        }
        if matches!(self.launch_id(), 4329 | 4332..=4334) {
            return Self::ALL[self as usize - self.wet_sculk() as usize + wet as usize];
        }
        if let Some(coral) = self.coral() {
            return coral.watered(wet);
        }
        if let Some(face) = self.ice_crystal_facing() {
            return Self::ice_crystal_attached(face.map(|v| -v), wet).unwrap();
        }
        if self.amethyst_facing().is_some() {
            return self.amethyst_water(wet);
        }
        if let Some(mut p) = self.copper_fixture()
            && p.hatch
        {
            p.wet = wet;
            return p.block().unwrap();
        }
        if matches!(self.launch_id(), 226 | 227) {
            return self.lattice_water(wet);
        }
        if let Some((count, lit)) = self.candle() {
            return self.with_candles(count, lit && !wet, wet).unwrap();
        }
        if self.is_campfire() {
            return self.campfire_pose(
                self.campfire_turn(),
                self.campfire_lit(),
                self.campfire_signal(),
                wet,
            );
        }
        if let Some(hanging) = self.lantern_hanging() {
            return self.lantern_pose(hanging, wet);
        }
        if self.launch_id() == 221 {
            return self.rod_water(wet);
        }
        if matches!(self.launch_id(), 27 | 28 | 66) {
            return self.rail_water(wet);
        }
        if self.launch_id() == 211 {
            return self.activator_state(self.activator_powered(), wet);
        }
        if let Some(mut board) = self.sign() {
            board.wet = wet;
            return board.block().unwrap();
        }
        if let Some(axis) = self.chain_axis() {
            return self.chain_pose(axis, wet);
        }
        if matches!(self.launch_id(), 85 | 96 | 4275) {
            return self.fixture_water(wet);
        }
        if self.is_garden() {
            return self.garden_water(wet);
        }
        if self.is_wall() {
            return self.with_wall_water(wet);
        }
        if let Some(age) = self.hanging_propagule() {
            return Self::sprout(age, wet);
        }
        if self.propagule() {
            return if wet {
                Self::WetMangrovePropagule
            } else {
                Self::MangrovePropagule
            };
        }
        if self.launch_id() == 154 {
            return if wet {
                Self::WetMangroveRoots
            } else {
                Self::MangroveRoots
            };
        }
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
