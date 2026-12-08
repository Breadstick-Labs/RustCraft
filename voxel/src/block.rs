//! Material IDs in the on-disk voxel format are append-only. Launch IDs are also
//! carried here so item stacks, crafting recipes and drops share one vocabulary.
macro_rules! materials {
    (Air = 0, $($name:ident = $launch:literal),+; $($state:ident = $base:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Block { #[default] Air, $($name),+, $($state),+ }

        impl Block {
            pub const ALL: &'static [Self] = &[Self::Air, $(Self::$name),+, $(Self::$state),+];
            pub const fn launch_id(self) -> u16 {
                match self { Self::Air => 0, $(Self::$name => $launch),+, $(Self::$state => Self::$base.launch_id()),+ }
            }
            pub const fn from_launch_id(id: u16) -> Option<Self> {
                match id { 0 => Some(Self::Air), $($launch => Some(Self::$name),)+ _ => None }
            }
        }
    };
}

materials! {
    Air = 0,
    Stone = 1,
    Dirt = 3,
    Grass = 2,
    Sand = 12,
    Water = 9,
    Bedrock = 7,
    Log = 17,
    Leaves = 18,
    Gravel = 13,
    CoalOre = 16,
    Cobblestone = 4,
    Planks = 5,
    Sapling = 6,
    FlowingWater = 8,
    FlowingLava = 10,
    Lava = 11,
    GoldOre = 14,
    IronOre = 15,
    Sponge = 19,
    Glass = 20,
    LapisOre = 21,
    LapisBlock = 22,
    Dispenser = 23,
    Sandstone = 24,
    NoteBlock = 25,
    Bed = 26,
    PoweredRail = 27,
    DetectorRail = 28,
    StickyPiston = 29,
    Cobweb = 30,
    TallGrass = 31,
    DeadBush = 32,
    Piston = 33,
    PistonHead = 34,
    Wool = 35,
    MovingPiston = 36,
    Flower = 37,
    Rose = 38,
    BrownMushroom = 39,
    RedMushroom = 40,
    GoldBlock = 41,
    IronBlock = 42,
    DoubleSlab = 43,
    Slab = 44,
    Bricks = 45,
    Tnt = 46,
    Bookshelf = 47,
    MossyCobblestone = 48,
    Obsidian = 49,
    Torch = 50,
    Fire = 51,
    Spawner = 52,
    WoodStairs = 53,
    Chest = 54,
    RedstoneWire = 55,
    DiamondOre = 56,
    DiamondBlock = 57,
    CraftingTable = 58,
    Wheat = 59,
    Farmland = 60,
    Furnace = 61,
    LitFurnace = 62,
    StandingSign = 63,
    WoodDoor = 64,
    Ladder = 65,
    Rail = 66,
    CobbleStairs = 67,
    WallSign = 68,
    Lever = 69,
    StonePlate = 70,
    IronDoor = 71,
    WoodPlate = 72,
    RedstoneOre = 73,
    GlowingOre = 74,
    UnlitRedstoneTorch = 75,
    RedstoneTorch = 76,
    StoneButton = 77,
    SnowLayer = 78,
    Ice = 79,
    Snow = 80,
    Cactus = 81,
    Clay = 82,
    SugarCane = 83,
    Jukebox = 84,
    Fence = 85,
    Pumpkin = 86,
    Netherrack = 87,
    SoulSand = 88,
    Glowstone = 89,
    NetherPortal = 90,
    JackOLantern = 91,
    Cake = 92,
    Repeater = 93,
    PoweredRepeater = 94,
    LockedChest = 95,
    Trapdoor = 96,
    InfestedStone = 97,
    StoneBricks = 98,
    BrownMushroomBlock = 99,
    RedMushroomBlock = 100,
    IronBars = 101,
    GlassPane = 102,
    Melon = 103,
    PumpkinStem = 104,
    MelonStem = 105,
    Vines = 106,
    FenceGate = 107,
    BrickStairs = 108,
    StoneBrickStairs = 109,
    Mycelium = 110,
    LilyPad = 111,
    NetherBricks = 112,
    NetherFence = 113,
    NetherStairs = 114,
    NetherWart = 115,
    EnchantingTable = 116,
    BrewingStand = 117,
    Cauldron = 118,
    EndPortal = 119,
    EndPortalFrame = 120,
    EndStone = 121,
    DragonEgg = 122;

    LitWire = RedstoneWire,
    OpenWoodDoor = WoodDoor,
    OpenIronDoor = IronDoor,
    OpenTrapdoor = Trapdoor,
    ActiveRail = PoweredRail,
    ActiveDetectorRail = DetectorRail,
    OnLever = Lever,
    DownButton = StoneButton,
    DownStonePlate = StonePlate,
    DownWoodPlate = WoodPlate,
    UpperWoodDoor = WoodDoor,
    UpperIronDoor = IronDoor,
    UpperOpenWoodDoor = WoodDoor,
    UpperOpenIronDoor = IronDoor,
    OrangeWool = Wool,
    MagentaWool = Wool,
    LightBlueWool = Wool,
    YellowWool = Wool,
    LimeWool = Wool,
    PinkWool = Wool,
    GrayWool = Wool,
    LightGrayWool = Wool,
    CyanWool = Wool,
    PurpleWool = Wool,
    BlueWool = Wool,
    BrownWool = Wool,
    GreenWool = Wool,
    RedWool = Wool,
    BlackWool = Wool,
    SpruceLog = Log,
    BirchLog = Log,
    SpruceLeaves = Leaves,
    BirchLeaves = Leaves,
    SpruceSapling = Sapling,
    BirchSapling = Sapling,
    MossyStoneBricks = StoneBricks,
    CrackedStoneBricks = StoneBricks,
    GrassTuft = TallGrass,
    Fern = TallGrass,
    SandstoneSlab = Slab,
    WoodenSlab = Slab,
    CobblestoneSlab = Slab,
    BrickSlab = Slab,
    StoneBrickSlab = Slab,
    DoubleSandstoneSlab = DoubleSlab,
    DoubleWoodenSlab = DoubleSlab,
    DoubleCobblestoneSlab = DoubleSlab,
    DoubleBrickSlab = DoubleSlab,
    DoubleStoneBrickSlab = DoubleSlab,
}

impl Block {
    fn variants(id: u16) -> &'static [Self] {
        match id {
            35 => &[
                Self::Wool,
                Self::OrangeWool,
                Self::MagentaWool,
                Self::LightBlueWool,
                Self::YellowWool,
                Self::LimeWool,
                Self::PinkWool,
                Self::GrayWool,
                Self::LightGrayWool,
                Self::CyanWool,
                Self::PurpleWool,
                Self::BlueWool,
                Self::BrownWool,
                Self::GreenWool,
                Self::RedWool,
                Self::BlackWool,
            ],
            17 => &[Self::Log, Self::SpruceLog, Self::BirchLog],
            18 => &[Self::Leaves, Self::SpruceLeaves, Self::BirchLeaves],
            6 => &[Self::Sapling, Self::SpruceSapling, Self::BirchSapling],
            98 => &[
                Self::StoneBricks,
                Self::MossyStoneBricks,
                Self::CrackedStoneBricks,
            ],
            31 => &[Self::TallGrass, Self::GrassTuft, Self::Fern],
            44 => &[
                Self::Slab,
                Self::SandstoneSlab,
                Self::WoodenSlab,
                Self::CobblestoneSlab,
                Self::BrickSlab,
                Self::StoneBrickSlab,
            ],
            43 => &[
                Self::DoubleSlab,
                Self::DoubleSandstoneSlab,
                Self::DoubleWoodenSlab,
                Self::DoubleCobblestoneSlab,
                Self::DoubleBrickSlab,
                Self::DoubleStoneBrickSlab,
            ],
            _ => &[],
        }
    }
    pub fn from_item(id: u16, metadata: u64) -> Option<Self> {
        let variants = Self::variants(id);
        if variants.is_empty() {
            Self::from_launch_id(id)
        } else {
            variants.get((metadata & 15) as usize).copied()
        }
    }
    pub fn variant(self) -> u8 {
        Self::variants(self.launch_id())
            .iter()
            .position(|b| *b == self)
            .unwrap_or(0) as u8
    }
    pub fn is_upper_door(self) -> bool {
        matches!(
            self,
            Self::UpperWoodDoor
                | Self::UpperIronDoor
                | Self::UpperOpenWoodDoor
                | Self::UpperOpenIronDoor
        )
    }
    pub fn is_open_door(self) -> bool {
        matches!(
            self,
            Self::OpenWoodDoor
                | Self::OpenIronDoor
                | Self::UpperOpenWoodDoor
                | Self::UpperOpenIronDoor
        )
    }
    pub fn is_fluid(self) -> bool {
        matches!(
            self,
            Self::Water | Self::FlowingWater | Self::Lava | Self::FlowingLava
        )
    }
    pub fn is_solid(self) -> bool {
        !self.is_fluid()
            && !matches!(
                self,
                Self::Air
                    | Self::Torch
                    | Self::Fire
                    | Self::Sapling
                    | Self::BirchSapling
                    | Self::SpruceSapling
                    | Self::GrassTuft
                    | Self::Fern
                    | Self::TallGrass
                    | Self::DeadBush
                    | Self::Flower
                    | Self::Rose
                    | Self::BrownMushroom
                    | Self::RedMushroom
                    | Self::RedstoneWire
                    | Self::Wheat
                    | Self::Rail
                    | Self::PoweredRail
                    | Self::DetectorRail
                    | Self::NetherPortal
                    | Self::EndPortal
                    | Self::Vines
                    | Self::SnowLayer
                    | Self::PumpkinStem
                    | Self::MelonStem
                    | Self::NetherWart
                    | Self::StandingSign
                    | Self::WallSign
                    | Self::Lever
                    | Self::StoneButton
                    | Self::SugarCane
                    | Self::Cobweb
                    | Self::Ladder
                    | Self::RedstoneTorch
                    | Self::UnlitRedstoneTorch
                    | Self::StonePlate
                    | Self::WoodPlate
                    | Self::Repeater
                    | Self::PoweredRepeater
                    | Self::LitWire
                    | Self::OpenWoodDoor
                    | Self::UpperOpenIronDoor
                    | Self::UpperOpenWoodDoor
                    | Self::OpenIronDoor
                    | Self::OpenTrapdoor
                    | Self::ActiveRail
                    | Self::ActiveDetectorRail
                    | Self::OnLever
                    | Self::DownButton
                    | Self::DownStonePlate
                    | Self::DownWoodPlate
            )
    }
    pub const fn emission(self) -> u8 {
        match self {
            Self::Fire
            | Self::Lava
            | Self::FlowingLava
            | Self::Glowstone
            | Self::JackOLantern
            | Self::EndPortal => 15,
            Self::Torch => 14,
            Self::LitFurnace => 13,
            Self::NetherPortal => 11,
            Self::GlowingOre | Self::PoweredRepeater => 9,
            Self::RedstoneTorch => 7,
            Self::BrownMushroom | Self::BrewingStand | Self::EndPortalFrame | Self::DragonEgg => 1,
            _ => 0,
        }
    }
}

#[test]
fn launch_registry_roundtrips_and_preserves_voxel_save_ids() {
    assert_eq!(Block::ALL[123], Block::LitWire);
    for i in 0..=122 {
        assert_eq!(Block::from_launch_id(i).unwrap().launch_id(), i);
    }
    assert_eq!(Block::CoalOre as u8, 10);
    assert_eq!(Block::ALL[5], Block::Water);
}
