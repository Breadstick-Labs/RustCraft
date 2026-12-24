//! The plant is part of the saved pose. Only the empty pot and its
//! original, ungrown plant are portable.
use super::Block;

macro_rules! contents {
    ($($plant:ident => $pose:ident,)+) => {
        impl Block {
            pub const fn is_flower_pot(self) -> bool {
                self.launch_id() == Self::FlowerPot.launch_id()
            }

            pub const fn in_flower_pot(self) -> Option<Self> {
                match self {
                    $(Self::$plant => Some(Self::$pose),)+
                    _ => None,
                }
            }

            pub const fn potted_plant(self) -> Option<Self> {
                match self {
                    $(Self::$pose => Some(Self::$plant),)+
                    _ => None,
                }
            }
        }
    };
}

contents! {
    ClosedEyeblossom => PottedClosedEyeblossom,
    OpenEyeblossom => PottedOpenEyeblossom,
    Flower => PottedDandelion,
    Sapling => PottedOakSapling,
    SpruceSapling => PottedSpruceSapling,
    BirchSapling => PottedBirchSapling,
    JungleSapling => PottedJungleSapling,
    AcaciaSapling => PottedAcaciaSapling,
    DarkOakSapling => PottedDarkOakSapling,
    MangrovePropagule => PottedMangrovePropagule,
    CherrySapling => PottedCherrySapling,
    PaleOakSapling => PottedPaleOakSapling,
    PoplarSapling => PottedPoplarSapling,
    Azalea => PottedAzaleaBush,
    FloweringAzalea => PottedFloweringAzaleaBush,
    Bamboo => PottedBamboo,
    Cactus => PottedCactus,
    DeadBush => PottedDeadBush,
    Fern => PottedFern,
    BrownMushroom => PottedBrownMushroom,
    RedMushroom => PottedRedMushroom,
    CrimsonFungus => PottedCrimsonFungus,
    WarpedFungus => PottedWarpedFungus,
    CrimsonRoots => PottedCrimsonRoots,
    WarpedRoots => PottedWarpedRoots,
    Allium => PottedAllium,
    AzureBluet => PottedAzureBluet,
    BlueOrchid => PottedBlueOrchid,
    Cornflower => PottedCornflower,
    GoldenDandelion => PottedGoldenDandelion,
    LilyOfTheValley => PottedLilyOfTheValley,
    OrangeTulip => PottedOrangeTulip,
    OxeyeDaisy => PottedOxeyeDaisy,
    PinkTulip => PottedPinkTulip,
    Poppy => PottedPoppy,
    RedTulip => PottedRedTulip,
    WhiteTulip => PottedWhiteTulip,
    WitherRose => PottedWitherRose,
    Torchflower => PottedTorchflower,
}
