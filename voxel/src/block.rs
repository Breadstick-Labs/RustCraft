//! Material IDs in the on-disk voxel format are append-only. Launch IDs are also
//! carried here so item stacks, crafting recipes and drops share one vocabulary.
macro_rules! materials {
    (
        Air = 0, $($name:ident = $launch:literal),+;
        $($state:ident = $base:ident),+;
        $($extra:ident = $id:literal => [$($level:ident),*]),+;
        $($new:ident = $origin:ident),+;
        $(
            $($material:ident = $key:literal => [$($variant:ident),*]),+;
            $($form:ident = $stack:ident => [$($part:ident),*]),*;
        )+
    ) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum Block {
            #[default] Air,
            $($name,)+
            $($state,)+
            $($extra, $($level,)*)+
            $($new,)+
            $(
                $($material, $($variant,)*)+
                $($form, $($part,)*)*
            )+
        }

        impl Block {
            pub const ALL: &'static [Self] = &[
                Self::Air,
                $(Self::$name,)+
                $(Self::$state,)+
                $(Self::$extra, $(Self::$level,)*)+
                $(Self::$new,)+
                $(
                    $(Self::$material, $(Self::$variant,)*)+
                    $(Self::$form, $(Self::$part,)*)*
                )+
            ];

            pub const fn launch_id(self) -> u16 {
                match self {
                    Self::Air => 0,
                    $(Self::$name => $launch,)+
                    $(Self::$state => Self::$base.launch_id(),)+
                    $(Self::$extra $(| Self::$level)* => $id,)+
                    $(Self::$new => Self::$origin.launch_id(),)+
                    $(
                        $(Self::$material $(| Self::$variant)* => $key,)+
                        $(Self::$form $(| Self::$part)* => Self::$stack.launch_id(),)*
                    )+
                }
            }

            pub const fn from_launch_id(id: u16) -> Option<Self> {
                match id {
                    0 => Some(Self::Air),
                    $($launch => Some(Self::$name),)+
                    $($id => Some(Self::$extra),)+
                    $($($key => Some(Self::$material),)+)+
                    _ => None,
                }
            }

            /// New palettes follow the original saved states, in item metadata order.
            const fn original_palette(id: u16) -> &'static [Self] {
                match id {
                    $($($key => &[Self::$material, $(Self::$variant,)*],)+)+
                    _ => &[],
                }
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/boards.rs"));

with_boards! {{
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
    WoodStairsNorth = WoodStairs,
    WoodStairsEast = WoodStairs,
    WoodStairsWest = WoodStairs,
    CobbleStairsNorth = CobbleStairs,
    CobbleStairsEast = CobbleStairs,
    CobbleStairsWest = CobbleStairs,
    BrickStairsNorth = BrickStairs,
    BrickStairsEast = BrickStairs,
    BrickStairsWest = BrickStairs,
    StoneBrickStairsNorth = StoneBrickStairs,
    StoneBrickStairsEast = StoneBrickStairs,
    StoneBrickStairsWest = StoneBrickStairs,
    NetherStairsNorth = NetherStairs,
    NetherStairsEast = NetherStairs,
    NetherStairsWest = NetherStairs,
    WoodDoorEast = WoodDoor,
    OpenWoodDoorEast = WoodDoor,
    UpperWoodDoorEast = WoodDoor,
    UpperOpenWoodDoorEast = WoodDoor,
    WoodDoorSouth = WoodDoor,
    OpenWoodDoorSouth = WoodDoor,
    UpperWoodDoorSouth = WoodDoor,
    UpperOpenWoodDoorSouth = WoodDoor,
    WoodDoorWest = WoodDoor,
    OpenWoodDoorWest = WoodDoor,
    UpperWoodDoorWest = WoodDoor,
    UpperOpenWoodDoorWest = WoodDoor,
    IronDoorEast = IronDoor,
    OpenIronDoorEast = IronDoor,
    UpperIronDoorEast = IronDoor,
    UpperOpenIronDoorEast = IronDoor,
    IronDoorSouth = IronDoor,
    OpenIronDoorSouth = IronDoor,
    UpperIronDoorSouth = IronDoor,
    UpperOpenIronDoorSouth = IronDoor,
    IronDoorWest = IronDoor,
    OpenIronDoorWest = IronDoor,
    UpperIronDoorWest = IronDoor,
    UpperOpenIronDoorWest = IronDoor,
    CrossGate = FenceGate,
    OpenGate = FenceGate,
    OpenCrossGate = FenceGate,
    LadderEast = Ladder,
    LadderSouth = Ladder,
    LadderWest = Ladder,
    WallTorchNorth = Torch,
    WallTorchEast = Torch,
    WallTorchSouth = Torch,
    WallTorchWest = Torch,
    BedFootNorth = Bed,
    BedHeadNorth = Bed,
    BedFootEast = Bed,
    BedHeadEast = Bed,
    BedFootSouth = Bed,
    BedHeadSouth = Bed,
    BedFootWest = Bed,
    BedHeadWest = Bed,
    TrapdoorNorth = Trapdoor,
    OpenTrapdoorNorth = Trapdoor,
    TrapdoorEast = Trapdoor,
    OpenTrapdoorEast = Trapdoor,
    TrapdoorSouth = Trapdoor,
    OpenTrapdoorSouth = Trapdoor,
    TrapdoorWest = Trapdoor,
    OpenTrapdoorWest = Trapdoor,
    FurnaceNorth = Furnace,
    LitFurnaceNorth = LitFurnace,
    FurnaceEast = Furnace,
    LitFurnaceEast = LitFurnace,
    FurnaceWest = Furnace,
    LitFurnaceWest = LitFurnace;

    // New materials and their technical states go after the whole v1 registry.
    Tideglass = 123 => [Tideglass1, Tideglass2, Tideglass3, Tideglass4, Tideglass5,
        Tideglass6, Tideglass7, Tideglass8, Tideglass9, Tideglass10, Tideglass11,
        Tideglass12, Tideglass13, Tideglass14, Tideglass15],
    Sunreed = 124 => [],
    MillCounter = 125 => [HallCoffer],
    Waylamp = 126 => [TideSeal],
    Dayglass = 127 => [SunSeal];

    // Keep every 1.2 state ID stable. The original FlowingWater is the first step.
    WaterFlow2 = FlowingWater,
    WaterFlow3 = FlowingWater,
    WaterFlow4 = FlowingWater,
    WaterFlow5 = FlowingWater,
    WaterFlow6 = FlowingWater,
    WaterFlow7 = FlowingWater,
    FallingWater = FlowingWater,
    PlacedLeaves = Leaves,
    PlacedSpruceLeaves = Leaves,
    PlacedBirchLeaves = Leaves,
    Wheat0 = Wheat,
    Wheat1 = Wheat,
    Wheat2 = Wheat,
    Wheat3 = Wheat,
    Wheat4 = Wheat,
    Wheat5 = Wheat,
    Wheat6 = Wheat,
    // Six-axis devices use the same order as machines::NEIGHBORS. The
    // unqualified states from earlier saves have no stored visual direction.
    DispenserEast = Dispenser,
    DispenserWest = Dispenser,
    DispenserUp = Dispenser,
    DispenserDown = Dispenser,
    DispenserSouth = Dispenser,
    DispenserNorth = Dispenser,
    StickyPistonEast = StickyPiston,
    StickyPistonWest = StickyPiston,
    StickyPistonUp = StickyPiston,
    StickyPistonDown = StickyPiston,
    StickyPistonSouth = StickyPiston,
    StickyPistonNorth = StickyPiston,
    PistonEast = Piston,
    PistonWest = Piston,
    PistonUp = Piston,
    PistonDown = Piston,
    PistonSouth = Piston,
    PistonNorth = Piston,
    CakeOne = Cake,
    CakeTwo = Cake,
    CakeThree = Cake,
    CakeFour = Cake,
    CakeFive = Cake,
    // Direction is in the terrain patch even when the base is in the
    // next chunk. State 34 stays readable as an undirected legacy head.
    PistonHeadEast = PistonHead,
    PistonHeadWest = PistonHead,
    PistonHeadUp = PistonHead,
    PistonHeadDown = PistonHead,
    PistonHeadSouth = PistonHead,
    PistonHeadNorth = PistonHead,
    CauldronOne = Cauldron,
    CauldronTwo = Cauldron,
    CauldronFull = Cauldron,
    SprucePlanks = Planks,
    BirchPlanks = Planks,
    // Eight contiguous states per new bed, in item metadata order. The
    // original red pairs keep their older IDs. See orientation::bed_state.
    OrangeBedFootNorth = Bed,
    OrangeBedHeadNorth = Bed,
    OrangeBedFootEast = Bed,
    OrangeBedHeadEast = Bed,
    OrangeBedFootSouth = Bed,
    OrangeBedHeadSouth = Bed,
    OrangeBedFootWest = Bed,
    OrangeBedHeadWest = Bed,
    MagentaBedFootNorth = Bed,
    MagentaBedHeadNorth = Bed,
    MagentaBedFootEast = Bed,
    MagentaBedHeadEast = Bed,
    MagentaBedFootSouth = Bed,
    MagentaBedHeadSouth = Bed,
    MagentaBedFootWest = Bed,
    MagentaBedHeadWest = Bed,
    LightBlueBedFootNorth = Bed,
    LightBlueBedHeadNorth = Bed,
    LightBlueBedFootEast = Bed,
    LightBlueBedHeadEast = Bed,
    LightBlueBedFootSouth = Bed,
    LightBlueBedHeadSouth = Bed,
    LightBlueBedFootWest = Bed,
    LightBlueBedHeadWest = Bed,
    YellowBedFootNorth = Bed,
    YellowBedHeadNorth = Bed,
    YellowBedFootEast = Bed,
    YellowBedHeadEast = Bed,
    YellowBedFootSouth = Bed,
    YellowBedHeadSouth = Bed,
    YellowBedFootWest = Bed,
    YellowBedHeadWest = Bed,
    LimeBedFootNorth = Bed,
    LimeBedHeadNorth = Bed,
    LimeBedFootEast = Bed,
    LimeBedHeadEast = Bed,
    LimeBedFootSouth = Bed,
    LimeBedHeadSouth = Bed,
    LimeBedFootWest = Bed,
    LimeBedHeadWest = Bed,
    PinkBedFootNorth = Bed,
    PinkBedHeadNorth = Bed,
    PinkBedFootEast = Bed,
    PinkBedHeadEast = Bed,
    PinkBedFootSouth = Bed,
    PinkBedHeadSouth = Bed,
    PinkBedFootWest = Bed,
    PinkBedHeadWest = Bed,
    GrayBedFootNorth = Bed,
    GrayBedHeadNorth = Bed,
    GrayBedFootEast = Bed,
    GrayBedHeadEast = Bed,
    GrayBedFootSouth = Bed,
    GrayBedHeadSouth = Bed,
    GrayBedFootWest = Bed,
    GrayBedHeadWest = Bed,
    LightGrayBedFootNorth = Bed,
    LightGrayBedHeadNorth = Bed,
    LightGrayBedFootEast = Bed,
    LightGrayBedHeadEast = Bed,
    LightGrayBedFootSouth = Bed,
    LightGrayBedHeadSouth = Bed,
    LightGrayBedFootWest = Bed,
    LightGrayBedHeadWest = Bed,
    CyanBedFootNorth = Bed,
    CyanBedHeadNorth = Bed,
    CyanBedFootEast = Bed,
    CyanBedHeadEast = Bed,
    CyanBedFootSouth = Bed,
    CyanBedHeadSouth = Bed,
    CyanBedFootWest = Bed,
    CyanBedHeadWest = Bed,
    PurpleBedFootNorth = Bed,
    PurpleBedHeadNorth = Bed,
    PurpleBedFootEast = Bed,
    PurpleBedHeadEast = Bed,
    PurpleBedFootSouth = Bed,
    PurpleBedHeadSouth = Bed,
    PurpleBedFootWest = Bed,
    PurpleBedHeadWest = Bed,
    BlueBedFootNorth = Bed,
    BlueBedHeadNorth = Bed,
    BlueBedFootEast = Bed,
    BlueBedHeadEast = Bed,
    BlueBedFootSouth = Bed,
    BlueBedHeadSouth = Bed,
    BlueBedFootWest = Bed,
    BlueBedHeadWest = Bed,
    BrownBedFootNorth = Bed,
    BrownBedHeadNorth = Bed,
    BrownBedFootEast = Bed,
    BrownBedHeadEast = Bed,
    BrownBedFootSouth = Bed,
    BrownBedHeadSouth = Bed,
    BrownBedFootWest = Bed,
    BrownBedHeadWest = Bed,
    GreenBedFootNorth = Bed,
    GreenBedHeadNorth = Bed,
    GreenBedFootEast = Bed,
    GreenBedHeadEast = Bed,
    GreenBedFootSouth = Bed,
    GreenBedHeadSouth = Bed,
    GreenBedFootWest = Bed,
    GreenBedHeadWest = Bed,
    WhiteBedFootNorth = Bed,
    WhiteBedHeadNorth = Bed,
    WhiteBedFootEast = Bed,
    WhiteBedHeadEast = Bed,
    WhiteBedFootSouth = Bed,
    WhiteBedHeadSouth = Bed,
    WhiteBedFootWest = Bed,
    WhiteBedHeadWest = Bed,
    BlackBedFootNorth = Bed,
    BlackBedHeadNorth = Bed,
    BlackBedFootEast = Bed,
    BlackBedHeadEast = Bed,
    BlackBedFootSouth = Bed,
    BlackBedHeadSouth = Bed,
    BlackBedFootWest = Bed,
    BlackBedHeadWest = Bed,
    // Generated and older spawners infer their residents from the site.
    // Player-placed cages start empty and store the selected mob here.
    EmptySpawner = Spawner,
    PigSpawner = Spawner,
    SheepSpawner = Spawner,
    CowSpawner = Spawner,
    ChickenSpawner = Spawner,
    MooshroomSpawner = Spawner,
    WolfSpawner = Spawner,
    SquidSpawner = Spawner,
    SnowGolemSpawner = Spawner,
    VillagerSpawner = Spawner,
    ZombieSpawner = Spawner,
    SkeletonSpawner = Spawner,
    CreeperSpawner = Spawner,
    SpiderSpawner = Spawner,
    CaveSpiderSpawner = Spawner,
    SilverfishSpawner = Spawner,
    SlimeSpawner = Spawner,
    EndermanSpawner = Spawner,
    BlazeSpawner = Spawner,
    GhastSpawner = Spawner,
    PigmanSpawner = Spawner,
    MagmaCubeSpawner = Spawner;
    WhiteConcrete = 251 => [
        OrangeConcrete, MagentaConcrete, LightBlueConcrete,
        YellowConcrete, LimeConcrete, PinkConcrete,
        GrayConcrete, LightGrayConcrete, CyanConcrete,
        PurpleConcrete, BlueConcrete, BrownConcrete,
        GreenConcrete, RedConcrete, BlackConcrete
    ],
    WhiteConcretePowder = 252 => [
        OrangeConcretePowder, MagentaConcretePowder, LightBlueConcretePowder,
        YellowConcretePowder, LimeConcretePowder, PinkConcretePowder,
        GrayConcretePowder, LightGrayConcretePowder, CyanConcretePowder,
        PurpleConcretePowder, BlueConcretePowder, BrownConcretePowder,
        GreenConcretePowder, RedConcretePowder, BlackConcretePowder
    ],
    Terracotta = 172 => [],
    WhiteTerracotta = 159 => [
        OrangeTerracotta, MagentaTerracotta, LightBlueTerracotta,
        YellowTerracotta, LimeTerracotta, PinkTerracotta,
        GrayTerracotta, LightGrayTerracotta, CyanTerracotta,
        PurpleTerracotta, BlueTerracotta, BrownTerracotta,
        GreenTerracotta, RedTerracotta, BlackTerracotta
    ],
    WhiteGlazedTerracotta = 235 => [
        OrangeGlazedTerracotta, MagentaGlazedTerracotta, LightBlueGlazedTerracotta,
        YellowGlazedTerracotta, LimeGlazedTerracotta, PinkGlazedTerracotta,
        GrayGlazedTerracotta, LightGrayGlazedTerracotta, CyanGlazedTerracotta,
        PurpleGlazedTerracotta, BlueGlazedTerracotta, BrownGlazedTerracotta,
        GreenGlazedTerracotta, RedGlazedTerracotta, BlackGlazedTerracotta,
        WhiteGlazedTerracottaEast, OrangeGlazedTerracottaEast, MagentaGlazedTerracottaEast,
        LightBlueGlazedTerracottaEast, YellowGlazedTerracottaEast, LimeGlazedTerracottaEast,
        PinkGlazedTerracottaEast, GrayGlazedTerracottaEast, LightGrayGlazedTerracottaEast,
        CyanGlazedTerracottaEast, PurpleGlazedTerracottaEast, BlueGlazedTerracottaEast,
        BrownGlazedTerracottaEast, GreenGlazedTerracottaEast, RedGlazedTerracottaEast,
        BlackGlazedTerracottaEast, WhiteGlazedTerracottaSouth, OrangeGlazedTerracottaSouth,
        MagentaGlazedTerracottaSouth, LightBlueGlazedTerracottaSouth, YellowGlazedTerracottaSouth,
        LimeGlazedTerracottaSouth, PinkGlazedTerracottaSouth, GrayGlazedTerracottaSouth,
        LightGrayGlazedTerracottaSouth, CyanGlazedTerracottaSouth, PurpleGlazedTerracottaSouth,
        BlueGlazedTerracottaSouth, BrownGlazedTerracottaSouth, GreenGlazedTerracottaSouth,
        RedGlazedTerracottaSouth, BlackGlazedTerracottaSouth, WhiteGlazedTerracottaWest,
        OrangeGlazedTerracottaWest, MagentaGlazedTerracottaWest, LightBlueGlazedTerracottaWest,
        YellowGlazedTerracottaWest, LimeGlazedTerracottaWest, PinkGlazedTerracottaWest,
        GrayGlazedTerracottaWest, LightGrayGlazedTerracottaWest, CyanGlazedTerracottaWest,
        PurpleGlazedTerracottaWest, BlueGlazedTerracottaWest, BrownGlazedTerracottaWest,
        GreenGlazedTerracottaWest, RedGlazedTerracottaWest, BlackGlazedTerracottaWest
    ],
    WhiteStainedGlass = 253 => [
        OrangeStainedGlass, MagentaStainedGlass, LightBlueStainedGlass,
        YellowStainedGlass, LimeStainedGlass, PinkStainedGlass,
        GrayStainedGlass, LightGrayStainedGlass, CyanStainedGlass,
        PurpleStainedGlass, BlueStainedGlass, BrownStainedGlass,
        GreenStainedGlass, RedStainedGlass, BlackStainedGlass
    ],
    WhiteStainedGlassPane = 160 => [
        OrangeStainedGlassPane, MagentaStainedGlassPane, LightBlueStainedGlassPane,
        YellowStainedGlassPane, LimeStainedGlassPane, PinkStainedGlassPane,
        GrayStainedGlassPane, LightGrayStainedGlassPane, CyanStainedGlassPane,
        PurpleStainedGlassPane, BlueStainedGlassPane, BrownStainedGlassPane,
        GreenStainedGlassPane, RedStainedGlassPane, BlackStainedGlassPane,
        WhiteStainedGlassPaneWaterlogged, OrangeStainedGlassPaneWaterlogged, MagentaStainedGlassPaneWaterlogged,
        LightBlueStainedGlassPaneWaterlogged, YellowStainedGlassPaneWaterlogged, LimeStainedGlassPaneWaterlogged,
        PinkStainedGlassPaneWaterlogged, GrayStainedGlassPaneWaterlogged, LightGrayStainedGlassPaneWaterlogged,
        CyanStainedGlassPaneWaterlogged, PurpleStainedGlassPaneWaterlogged, BlueStainedGlassPaneWaterlogged,
        BrownStainedGlassPaneWaterlogged, GreenStainedGlassPaneWaterlogged, RedStainedGlassPaneWaterlogged,
        BlackStainedGlassPaneWaterlogged
    ],
    WhiteCarpet = 171 => [
        OrangeCarpet, MagentaCarpet, LightBlueCarpet,
        YellowCarpet, LimeCarpet, PinkCarpet,
        GrayCarpet, LightGrayCarpet, CyanCarpet,
        PurpleCarpet, BlueCarpet, BrownCarpet,
        GreenCarpet, RedCarpet, BlackCarpet
    ],
    ChiseledStoneBricks = 128 => [],
    SmoothStone = 129 => [],
    CutSandstone = 130 => [],
    SmoothSandstone = 131 => [],
    ChiseledSandstone = 132 => [],
    EndStoneBricks = 133 => [],
    RedNetherBricks = 134 => [],
    CrackedNetherBricks = 135 => [],
    ChiseledNetherBricks = 136 => [],
    MossyCobblestoneSlab = 137 => [
        MossyStoneBrickSlab, SmoothSandstoneSlab, EndStoneBrickSlab, NetherBrickSlab,
        RedNetherBrickSlab, SmoothStoneSlab, CutSandstoneSlab
    ],
    OakSlab = 138 => [SpruceSlab, BirchSlab];

    // In-world forms follow the stack bank. The first six doubles already
    // have saved IDs and their own historical launch item. Append later
    // groups after this entire bank, never inside one of its palettes.
    UpperSlab = Slab => [WetSlab, WetUpperSlab],
    UpperSandstoneSlab = SandstoneSlab => [WetSandstoneSlab, WetUpperSandstoneSlab],
    UpperWoodenSlab = WoodenSlab => [WetWoodenSlab, WetUpperWoodenSlab],
    UpperCobblestoneSlab = CobblestoneSlab => [WetCobblestoneSlab, WetUpperCobblestoneSlab],
    UpperBrickSlab = BrickSlab => [WetBrickSlab, WetUpperBrickSlab],
    UpperStoneBrickSlab = StoneBrickSlab => [WetStoneBrickSlab, WetUpperStoneBrickSlab],
    UpperMossyCobblestoneSlab = MossyCobblestoneSlab => [WetMossyCobblestoneSlab, WetUpperMossyCobblestoneSlab, DoubleMossyCobblestoneSlab],
    UpperMossyStoneBrickSlab = MossyStoneBrickSlab => [WetMossyStoneBrickSlab, WetUpperMossyStoneBrickSlab, DoubleMossyStoneBrickSlab],
    UpperSmoothSandstoneSlab = SmoothSandstoneSlab => [WetSmoothSandstoneSlab, WetUpperSmoothSandstoneSlab, DoubleSmoothSandstoneSlab],
    UpperEndStoneBrickSlab = EndStoneBrickSlab => [WetEndStoneBrickSlab, WetUpperEndStoneBrickSlab, DoubleEndStoneBrickSlab],
    UpperNetherBrickSlab = NetherBrickSlab => [WetNetherBrickSlab, WetUpperNetherBrickSlab, DoubleNetherBrickSlab],
    UpperRedNetherBrickSlab = RedNetherBrickSlab => [WetRedNetherBrickSlab, WetUpperRedNetherBrickSlab, DoubleRedNetherBrickSlab],
    UpperSmoothStoneSlab = SmoothStoneSlab => [WetSmoothStoneSlab, WetUpperSmoothStoneSlab, DoubleSmoothStoneSlab],
    UpperCutSandstoneSlab = CutSandstoneSlab => [WetCutSandstoneSlab, WetUpperCutSandstoneSlab, DoubleCutSandstoneSlab],
    UpperOakSlab = OakSlab => [WetOakSlab, WetUpperOakSlab, DoubleOakSlab],
    UpperSpruceSlab = SpruceSlab => [WetSpruceSlab, WetUpperSpruceSlab, DoubleSpruceSlab],
    UpperBirchSlab = BirchSlab => [WetBirchSlab, WetUpperBirchSlab, DoubleBirchSlab];

    // Stair item variants. Never insert before existing save banks.
    StoneStairs = 140 => [MossyCobblestoneStairs, MossyStoneBrickStairs, SandstoneStairs, SmoothSandstoneStairs, EndStoneBrickStairs, RedNetherBrickStairs],
    OakStairs = 141 => [SpruceStairs, BirchStairs];

    // Four facings in the historical order south, north, east, west.
    // The original five upright quartets are already saved above.
    StoneStairsNorth = StoneStairs => [StoneStairsEast, StoneStairsWest],
    MossyCobblestoneStairsNorth = MossyCobblestoneStairs => [MossyCobblestoneStairsEast, MossyCobblestoneStairsWest],
    MossyStoneBrickStairsNorth = MossyStoneBrickStairs => [MossyStoneBrickStairsEast, MossyStoneBrickStairsWest],
    SandstoneStairsNorth = SandstoneStairs => [SandstoneStairsEast, SandstoneStairsWest],
    SmoothSandstoneStairsNorth = SmoothSandstoneStairs => [SmoothSandstoneStairsEast, SmoothSandstoneStairsWest],
    EndStoneBrickStairsNorth = EndStoneBrickStairs => [EndStoneBrickStairsEast, EndStoneBrickStairsWest],
    RedNetherBrickStairsNorth = RedNetherBrickStairs => [RedNetherBrickStairsEast, RedNetherBrickStairsWest],
    OakStairsNorth = OakStairs => [OakStairsEast, OakStairsWest],
    SpruceStairsNorth = SpruceStairs => [SpruceStairsEast, SpruceStairsWest],
    BirchStairsNorth = BirchStairs => [BirchStairsEast, BirchStairsWest],
    UpperWoodStairs = WoodStairs => [UpperWoodStairsNorth, UpperWoodStairsEast, UpperWoodStairsWest],
    UpperCobbleStairs = CobbleStairs => [UpperCobbleStairsNorth, UpperCobbleStairsEast, UpperCobbleStairsWest],
    UpperBrickStairs = BrickStairs => [UpperBrickStairsNorth, UpperBrickStairsEast, UpperBrickStairsWest],
    UpperStoneBrickStairs = StoneBrickStairs => [UpperStoneBrickStairsNorth, UpperStoneBrickStairsEast, UpperStoneBrickStairsWest],
    UpperNetherStairs = NetherStairs => [UpperNetherStairsNorth, UpperNetherStairsEast, UpperNetherStairsWest],
    UpperStoneStairs = StoneStairs => [UpperStoneStairsNorth, UpperStoneStairsEast, UpperStoneStairsWest],
    UpperMossyCobblestoneStairs = MossyCobblestoneStairs => [UpperMossyCobblestoneStairsNorth, UpperMossyCobblestoneStairsEast, UpperMossyCobblestoneStairsWest],
    UpperMossyStoneBrickStairs = MossyStoneBrickStairs => [UpperMossyStoneBrickStairsNorth, UpperMossyStoneBrickStairsEast, UpperMossyStoneBrickStairsWest],
    UpperSandstoneStairs = SandstoneStairs => [UpperSandstoneStairsNorth, UpperSandstoneStairsEast, UpperSandstoneStairsWest],
    UpperSmoothSandstoneStairs = SmoothSandstoneStairs => [UpperSmoothSandstoneStairsNorth, UpperSmoothSandstoneStairsEast, UpperSmoothSandstoneStairsWest],
    UpperEndStoneBrickStairs = EndStoneBrickStairs => [UpperEndStoneBrickStairsNorth, UpperEndStoneBrickStairsEast, UpperEndStoneBrickStairsWest],
    UpperRedNetherBrickStairs = RedNetherBrickStairs => [UpperRedNetherBrickStairsNorth, UpperRedNetherBrickStairsEast, UpperRedNetherBrickStairsWest],
    UpperOakStairs = OakStairs => [UpperOakStairsNorth, UpperOakStairsEast, UpperOakStairsWest],
    UpperSpruceStairs = SpruceStairs => [UpperSpruceStairsNorth, UpperSpruceStairsEast, UpperSpruceStairsWest],
    UpperBirchStairs = BirchStairs => [UpperBirchStairsNorth, UpperBirchStairsEast, UpperBirchStairsWest],
    WetWoodStairs = WoodStairs => [WetWoodStairsNorth, WetWoodStairsEast, WetWoodStairsWest],
    WetCobbleStairs = CobbleStairs => [WetCobbleStairsNorth, WetCobbleStairsEast, WetCobbleStairsWest],
    WetBrickStairs = BrickStairs => [WetBrickStairsNorth, WetBrickStairsEast, WetBrickStairsWest],
    WetStoneBrickStairs = StoneBrickStairs => [WetStoneBrickStairsNorth, WetStoneBrickStairsEast, WetStoneBrickStairsWest],
    WetNetherStairs = NetherStairs => [WetNetherStairsNorth, WetNetherStairsEast, WetNetherStairsWest],
    WetStoneStairs = StoneStairs => [WetStoneStairsNorth, WetStoneStairsEast, WetStoneStairsWest],
    WetMossyCobblestoneStairs = MossyCobblestoneStairs => [WetMossyCobblestoneStairsNorth, WetMossyCobblestoneStairsEast, WetMossyCobblestoneStairsWest],
    WetMossyStoneBrickStairs = MossyStoneBrickStairs => [WetMossyStoneBrickStairsNorth, WetMossyStoneBrickStairsEast, WetMossyStoneBrickStairsWest],
    WetSandstoneStairs = SandstoneStairs => [WetSandstoneStairsNorth, WetSandstoneStairsEast, WetSandstoneStairsWest],
    WetSmoothSandstoneStairs = SmoothSandstoneStairs => [WetSmoothSandstoneStairsNorth, WetSmoothSandstoneStairsEast, WetSmoothSandstoneStairsWest],
    WetEndStoneBrickStairs = EndStoneBrickStairs => [WetEndStoneBrickStairsNorth, WetEndStoneBrickStairsEast, WetEndStoneBrickStairsWest],
    WetRedNetherBrickStairs = RedNetherBrickStairs => [WetRedNetherBrickStairsNorth, WetRedNetherBrickStairsEast, WetRedNetherBrickStairsWest],
    WetOakStairs = OakStairs => [WetOakStairsNorth, WetOakStairsEast, WetOakStairsWest],
    WetSpruceStairs = SpruceStairs => [WetSpruceStairsNorth, WetSpruceStairsEast, WetSpruceStairsWest],
    WetBirchStairs = BirchStairs => [WetBirchStairsNorth, WetBirchStairsEast, WetBirchStairsWest],
    WetUpperWoodStairs = WoodStairs => [WetUpperWoodStairsNorth, WetUpperWoodStairsEast, WetUpperWoodStairsWest],
    WetUpperCobbleStairs = CobbleStairs => [WetUpperCobbleStairsNorth, WetUpperCobbleStairsEast, WetUpperCobbleStairsWest],
    WetUpperBrickStairs = BrickStairs => [WetUpperBrickStairsNorth, WetUpperBrickStairsEast, WetUpperBrickStairsWest],
    WetUpperStoneBrickStairs = StoneBrickStairs => [WetUpperStoneBrickStairsNorth, WetUpperStoneBrickStairsEast, WetUpperStoneBrickStairsWest],
    WetUpperNetherStairs = NetherStairs => [WetUpperNetherStairsNorth, WetUpperNetherStairsEast, WetUpperNetherStairsWest],
    WetUpperStoneStairs = StoneStairs => [WetUpperStoneStairsNorth, WetUpperStoneStairsEast, WetUpperStoneStairsWest],
    WetUpperMossyCobblestoneStairs = MossyCobblestoneStairs => [WetUpperMossyCobblestoneStairsNorth, WetUpperMossyCobblestoneStairsEast, WetUpperMossyCobblestoneStairsWest],
    WetUpperMossyStoneBrickStairs = MossyStoneBrickStairs => [WetUpperMossyStoneBrickStairsNorth, WetUpperMossyStoneBrickStairsEast, WetUpperMossyStoneBrickStairsWest],
    WetUpperSandstoneStairs = SandstoneStairs => [WetUpperSandstoneStairsNorth, WetUpperSandstoneStairsEast, WetUpperSandstoneStairsWest],
    WetUpperSmoothSandstoneStairs = SmoothSandstoneStairs => [WetUpperSmoothSandstoneStairsNorth, WetUpperSmoothSandstoneStairsEast, WetUpperSmoothSandstoneStairsWest],
    WetUpperEndStoneBrickStairs = EndStoneBrickStairs => [WetUpperEndStoneBrickStairsNorth, WetUpperEndStoneBrickStairsEast, WetUpperEndStoneBrickStairsWest],
    WetUpperRedNetherBrickStairs = RedNetherBrickStairs => [WetUpperRedNetherBrickStairsNorth, WetUpperRedNetherBrickStairsEast, WetUpperRedNetherBrickStairsWest],
    WetUpperOakStairs = OakStairs => [WetUpperOakStairsNorth, WetUpperOakStairsEast, WetUpperOakStairsWest],
    WetUpperSpruceStairs = SpruceStairs => [WetUpperSpruceStairsNorth, WetUpperSpruceStairsEast, WetUpperSpruceStairsWest],
    WetUpperBirchStairs = BirchStairs => [WetUpperBirchStairsNorth, WetUpperBirchStairsEast, WetUpperBirchStairsWest];

    EmeraldOre = 142 => [],
    DeepslateEmeraldOre = 143 => [],
    EmeraldBlock = 144 => [];
    ;

    // Append-only color banks. Inventory metadata follows the wool palette.
    WhiteConcreteSlab = 145 => [
        OrangeConcreteSlab, MagentaConcreteSlab, LightBlueConcreteSlab,
        YellowConcreteSlab, LimeConcreteSlab, PinkConcreteSlab,
        GrayConcreteSlab, LightGrayConcreteSlab, CyanConcreteSlab,
        PurpleConcreteSlab, BlueConcreteSlab, BrownConcreteSlab,
        GreenConcreteSlab, RedConcreteSlab, BlackConcreteSlab
    ],
    WhiteConcreteStairs = 146 => [
        OrangeConcreteStairs, MagentaConcreteStairs, LightBlueConcreteStairs,
        YellowConcreteStairs, LimeConcreteStairs, PinkConcreteStairs,
        GrayConcreteStairs, LightGrayConcreteStairs, CyanConcreteStairs,
        PurpleConcreteStairs, BlueConcreteStairs, BrownConcreteStairs,
        GreenConcreteStairs, RedConcreteStairs, BlackConcreteStairs
    ],
    WhiteWoolSlab = 147 => [
        OrangeWoolSlab, MagentaWoolSlab, LightBlueWoolSlab,
        YellowWoolSlab, LimeWoolSlab, PinkWoolSlab,
        GrayWoolSlab, LightGrayWoolSlab, CyanWoolSlab,
        PurpleWoolSlab, BlueWoolSlab, BrownWoolSlab,
        GreenWoolSlab, RedWoolSlab, BlackWoolSlab
    ],
    WhiteWoolStairs = 148 => [
        OrangeWoolStairs, MagentaWoolStairs, LightBlueWoolStairs,
        YellowWoolStairs, LimeWoolStairs, PinkWoolStairs,
        GrayWoolStairs, LightGrayWoolStairs, CyanWoolStairs,
        PurpleWoolStairs, BlueWoolStairs, BrownWoolStairs,
        GreenWoolStairs, RedWoolStairs, BlackWoolStairs
    ];

    // Save the additional slab and stair forms under their portable item.
    UpperWhiteConcreteSlab = WhiteConcreteSlab => [WetWhiteConcreteSlab, WetUpperWhiteConcreteSlab, DoubleWhiteConcreteSlab],
    UpperOrangeConcreteSlab = OrangeConcreteSlab => [WetOrangeConcreteSlab, WetUpperOrangeConcreteSlab, DoubleOrangeConcreteSlab],
    UpperMagentaConcreteSlab = MagentaConcreteSlab => [WetMagentaConcreteSlab, WetUpperMagentaConcreteSlab, DoubleMagentaConcreteSlab],
    UpperLightBlueConcreteSlab = LightBlueConcreteSlab => [WetLightBlueConcreteSlab, WetUpperLightBlueConcreteSlab, DoubleLightBlueConcreteSlab],
    UpperYellowConcreteSlab = YellowConcreteSlab => [WetYellowConcreteSlab, WetUpperYellowConcreteSlab, DoubleYellowConcreteSlab],
    UpperLimeConcreteSlab = LimeConcreteSlab => [WetLimeConcreteSlab, WetUpperLimeConcreteSlab, DoubleLimeConcreteSlab],
    UpperPinkConcreteSlab = PinkConcreteSlab => [WetPinkConcreteSlab, WetUpperPinkConcreteSlab, DoublePinkConcreteSlab],
    UpperGrayConcreteSlab = GrayConcreteSlab => [WetGrayConcreteSlab, WetUpperGrayConcreteSlab, DoubleGrayConcreteSlab],
    UpperLightGrayConcreteSlab = LightGrayConcreteSlab => [WetLightGrayConcreteSlab, WetUpperLightGrayConcreteSlab, DoubleLightGrayConcreteSlab],
    UpperCyanConcreteSlab = CyanConcreteSlab => [WetCyanConcreteSlab, WetUpperCyanConcreteSlab, DoubleCyanConcreteSlab],
    UpperPurpleConcreteSlab = PurpleConcreteSlab => [WetPurpleConcreteSlab, WetUpperPurpleConcreteSlab, DoublePurpleConcreteSlab],
    UpperBlueConcreteSlab = BlueConcreteSlab => [WetBlueConcreteSlab, WetUpperBlueConcreteSlab, DoubleBlueConcreteSlab],
    UpperBrownConcreteSlab = BrownConcreteSlab => [WetBrownConcreteSlab, WetUpperBrownConcreteSlab, DoubleBrownConcreteSlab],
    UpperGreenConcreteSlab = GreenConcreteSlab => [WetGreenConcreteSlab, WetUpperGreenConcreteSlab, DoubleGreenConcreteSlab],
    UpperRedConcreteSlab = RedConcreteSlab => [WetRedConcreteSlab, WetUpperRedConcreteSlab, DoubleRedConcreteSlab],
    UpperBlackConcreteSlab = BlackConcreteSlab => [WetBlackConcreteSlab, WetUpperBlackConcreteSlab, DoubleBlackConcreteSlab],
    WhiteConcreteStairsNorth = WhiteConcreteStairs => [WhiteConcreteStairsEast, WhiteConcreteStairsWest],
    UpperWhiteConcreteStairs = WhiteConcreteStairs => [UpperWhiteConcreteStairsNorth, UpperWhiteConcreteStairsEast, UpperWhiteConcreteStairsWest],
    WetWhiteConcreteStairs = WhiteConcreteStairs => [WetWhiteConcreteStairsNorth, WetWhiteConcreteStairsEast, WetWhiteConcreteStairsWest],
    WetUpperWhiteConcreteStairs = WhiteConcreteStairs => [WetUpperWhiteConcreteStairsNorth, WetUpperWhiteConcreteStairsEast, WetUpperWhiteConcreteStairsWest],
    OrangeConcreteStairsNorth = OrangeConcreteStairs => [OrangeConcreteStairsEast, OrangeConcreteStairsWest],
    UpperOrangeConcreteStairs = OrangeConcreteStairs => [UpperOrangeConcreteStairsNorth, UpperOrangeConcreteStairsEast, UpperOrangeConcreteStairsWest],
    WetOrangeConcreteStairs = OrangeConcreteStairs => [WetOrangeConcreteStairsNorth, WetOrangeConcreteStairsEast, WetOrangeConcreteStairsWest],
    WetUpperOrangeConcreteStairs = OrangeConcreteStairs => [WetUpperOrangeConcreteStairsNorth, WetUpperOrangeConcreteStairsEast, WetUpperOrangeConcreteStairsWest],
    MagentaConcreteStairsNorth = MagentaConcreteStairs => [MagentaConcreteStairsEast, MagentaConcreteStairsWest],
    UpperMagentaConcreteStairs = MagentaConcreteStairs => [UpperMagentaConcreteStairsNorth, UpperMagentaConcreteStairsEast, UpperMagentaConcreteStairsWest],
    WetMagentaConcreteStairs = MagentaConcreteStairs => [WetMagentaConcreteStairsNorth, WetMagentaConcreteStairsEast, WetMagentaConcreteStairsWest],
    WetUpperMagentaConcreteStairs = MagentaConcreteStairs => [WetUpperMagentaConcreteStairsNorth, WetUpperMagentaConcreteStairsEast, WetUpperMagentaConcreteStairsWest],
    LightBlueConcreteStairsNorth = LightBlueConcreteStairs => [LightBlueConcreteStairsEast, LightBlueConcreteStairsWest],
    UpperLightBlueConcreteStairs = LightBlueConcreteStairs => [UpperLightBlueConcreteStairsNorth, UpperLightBlueConcreteStairsEast, UpperLightBlueConcreteStairsWest],
    WetLightBlueConcreteStairs = LightBlueConcreteStairs => [WetLightBlueConcreteStairsNorth, WetLightBlueConcreteStairsEast, WetLightBlueConcreteStairsWest],
    WetUpperLightBlueConcreteStairs = LightBlueConcreteStairs => [WetUpperLightBlueConcreteStairsNorth, WetUpperLightBlueConcreteStairsEast, WetUpperLightBlueConcreteStairsWest],
    YellowConcreteStairsNorth = YellowConcreteStairs => [YellowConcreteStairsEast, YellowConcreteStairsWest],
    UpperYellowConcreteStairs = YellowConcreteStairs => [UpperYellowConcreteStairsNorth, UpperYellowConcreteStairsEast, UpperYellowConcreteStairsWest],
    WetYellowConcreteStairs = YellowConcreteStairs => [WetYellowConcreteStairsNorth, WetYellowConcreteStairsEast, WetYellowConcreteStairsWest],
    WetUpperYellowConcreteStairs = YellowConcreteStairs => [WetUpperYellowConcreteStairsNorth, WetUpperYellowConcreteStairsEast, WetUpperYellowConcreteStairsWest],
    LimeConcreteStairsNorth = LimeConcreteStairs => [LimeConcreteStairsEast, LimeConcreteStairsWest],
    UpperLimeConcreteStairs = LimeConcreteStairs => [UpperLimeConcreteStairsNorth, UpperLimeConcreteStairsEast, UpperLimeConcreteStairsWest],
    WetLimeConcreteStairs = LimeConcreteStairs => [WetLimeConcreteStairsNorth, WetLimeConcreteStairsEast, WetLimeConcreteStairsWest],
    WetUpperLimeConcreteStairs = LimeConcreteStairs => [WetUpperLimeConcreteStairsNorth, WetUpperLimeConcreteStairsEast, WetUpperLimeConcreteStairsWest],
    PinkConcreteStairsNorth = PinkConcreteStairs => [PinkConcreteStairsEast, PinkConcreteStairsWest],
    UpperPinkConcreteStairs = PinkConcreteStairs => [UpperPinkConcreteStairsNorth, UpperPinkConcreteStairsEast, UpperPinkConcreteStairsWest],
    WetPinkConcreteStairs = PinkConcreteStairs => [WetPinkConcreteStairsNorth, WetPinkConcreteStairsEast, WetPinkConcreteStairsWest],
    WetUpperPinkConcreteStairs = PinkConcreteStairs => [WetUpperPinkConcreteStairsNorth, WetUpperPinkConcreteStairsEast, WetUpperPinkConcreteStairsWest],
    GrayConcreteStairsNorth = GrayConcreteStairs => [GrayConcreteStairsEast, GrayConcreteStairsWest],
    UpperGrayConcreteStairs = GrayConcreteStairs => [UpperGrayConcreteStairsNorth, UpperGrayConcreteStairsEast, UpperGrayConcreteStairsWest],
    WetGrayConcreteStairs = GrayConcreteStairs => [WetGrayConcreteStairsNorth, WetGrayConcreteStairsEast, WetGrayConcreteStairsWest],
    WetUpperGrayConcreteStairs = GrayConcreteStairs => [WetUpperGrayConcreteStairsNorth, WetUpperGrayConcreteStairsEast, WetUpperGrayConcreteStairsWest],
    LightGrayConcreteStairsNorth = LightGrayConcreteStairs => [LightGrayConcreteStairsEast, LightGrayConcreteStairsWest],
    UpperLightGrayConcreteStairs = LightGrayConcreteStairs => [UpperLightGrayConcreteStairsNorth, UpperLightGrayConcreteStairsEast, UpperLightGrayConcreteStairsWest],
    WetLightGrayConcreteStairs = LightGrayConcreteStairs => [WetLightGrayConcreteStairsNorth, WetLightGrayConcreteStairsEast, WetLightGrayConcreteStairsWest],
    WetUpperLightGrayConcreteStairs = LightGrayConcreteStairs => [WetUpperLightGrayConcreteStairsNorth, WetUpperLightGrayConcreteStairsEast, WetUpperLightGrayConcreteStairsWest],
    CyanConcreteStairsNorth = CyanConcreteStairs => [CyanConcreteStairsEast, CyanConcreteStairsWest],
    UpperCyanConcreteStairs = CyanConcreteStairs => [UpperCyanConcreteStairsNorth, UpperCyanConcreteStairsEast, UpperCyanConcreteStairsWest],
    WetCyanConcreteStairs = CyanConcreteStairs => [WetCyanConcreteStairsNorth, WetCyanConcreteStairsEast, WetCyanConcreteStairsWest],
    WetUpperCyanConcreteStairs = CyanConcreteStairs => [WetUpperCyanConcreteStairsNorth, WetUpperCyanConcreteStairsEast, WetUpperCyanConcreteStairsWest],
    PurpleConcreteStairsNorth = PurpleConcreteStairs => [PurpleConcreteStairsEast, PurpleConcreteStairsWest],
    UpperPurpleConcreteStairs = PurpleConcreteStairs => [UpperPurpleConcreteStairsNorth, UpperPurpleConcreteStairsEast, UpperPurpleConcreteStairsWest],
    WetPurpleConcreteStairs = PurpleConcreteStairs => [WetPurpleConcreteStairsNorth, WetPurpleConcreteStairsEast, WetPurpleConcreteStairsWest],
    WetUpperPurpleConcreteStairs = PurpleConcreteStairs => [WetUpperPurpleConcreteStairsNorth, WetUpperPurpleConcreteStairsEast, WetUpperPurpleConcreteStairsWest],
    BlueConcreteStairsNorth = BlueConcreteStairs => [BlueConcreteStairsEast, BlueConcreteStairsWest],
    UpperBlueConcreteStairs = BlueConcreteStairs => [UpperBlueConcreteStairsNorth, UpperBlueConcreteStairsEast, UpperBlueConcreteStairsWest],
    WetBlueConcreteStairs = BlueConcreteStairs => [WetBlueConcreteStairsNorth, WetBlueConcreteStairsEast, WetBlueConcreteStairsWest],
    WetUpperBlueConcreteStairs = BlueConcreteStairs => [WetUpperBlueConcreteStairsNorth, WetUpperBlueConcreteStairsEast, WetUpperBlueConcreteStairsWest],
    BrownConcreteStairsNorth = BrownConcreteStairs => [BrownConcreteStairsEast, BrownConcreteStairsWest],
    UpperBrownConcreteStairs = BrownConcreteStairs => [UpperBrownConcreteStairsNorth, UpperBrownConcreteStairsEast, UpperBrownConcreteStairsWest],
    WetBrownConcreteStairs = BrownConcreteStairs => [WetBrownConcreteStairsNorth, WetBrownConcreteStairsEast, WetBrownConcreteStairsWest],
    WetUpperBrownConcreteStairs = BrownConcreteStairs => [WetUpperBrownConcreteStairsNorth, WetUpperBrownConcreteStairsEast, WetUpperBrownConcreteStairsWest],
    GreenConcreteStairsNorth = GreenConcreteStairs => [GreenConcreteStairsEast, GreenConcreteStairsWest],
    UpperGreenConcreteStairs = GreenConcreteStairs => [UpperGreenConcreteStairsNorth, UpperGreenConcreteStairsEast, UpperGreenConcreteStairsWest],
    WetGreenConcreteStairs = GreenConcreteStairs => [WetGreenConcreteStairsNorth, WetGreenConcreteStairsEast, WetGreenConcreteStairsWest],
    WetUpperGreenConcreteStairs = GreenConcreteStairs => [WetUpperGreenConcreteStairsNorth, WetUpperGreenConcreteStairsEast, WetUpperGreenConcreteStairsWest],
    RedConcreteStairsNorth = RedConcreteStairs => [RedConcreteStairsEast, RedConcreteStairsWest],
    UpperRedConcreteStairs = RedConcreteStairs => [UpperRedConcreteStairsNorth, UpperRedConcreteStairsEast, UpperRedConcreteStairsWest],
    WetRedConcreteStairs = RedConcreteStairs => [WetRedConcreteStairsNorth, WetRedConcreteStairsEast, WetRedConcreteStairsWest],
    WetUpperRedConcreteStairs = RedConcreteStairs => [WetUpperRedConcreteStairsNorth, WetUpperRedConcreteStairsEast, WetUpperRedConcreteStairsWest],
    BlackConcreteStairsNorth = BlackConcreteStairs => [BlackConcreteStairsEast, BlackConcreteStairsWest],
    UpperBlackConcreteStairs = BlackConcreteStairs => [UpperBlackConcreteStairsNorth, UpperBlackConcreteStairsEast, UpperBlackConcreteStairsWest],
    WetBlackConcreteStairs = BlackConcreteStairs => [WetBlackConcreteStairsNorth, WetBlackConcreteStairsEast, WetBlackConcreteStairsWest],
    WetUpperBlackConcreteStairs = BlackConcreteStairs => [WetUpperBlackConcreteStairsNorth, WetUpperBlackConcreteStairsEast, WetUpperBlackConcreteStairsWest],
    UpperWhiteWoolSlab = WhiteWoolSlab => [WetWhiteWoolSlab, WetUpperWhiteWoolSlab, DoubleWhiteWoolSlab],
    UpperOrangeWoolSlab = OrangeWoolSlab => [WetOrangeWoolSlab, WetUpperOrangeWoolSlab, DoubleOrangeWoolSlab],
    UpperMagentaWoolSlab = MagentaWoolSlab => [WetMagentaWoolSlab, WetUpperMagentaWoolSlab, DoubleMagentaWoolSlab],
    UpperLightBlueWoolSlab = LightBlueWoolSlab => [WetLightBlueWoolSlab, WetUpperLightBlueWoolSlab, DoubleLightBlueWoolSlab],
    UpperYellowWoolSlab = YellowWoolSlab => [WetYellowWoolSlab, WetUpperYellowWoolSlab, DoubleYellowWoolSlab],
    UpperLimeWoolSlab = LimeWoolSlab => [WetLimeWoolSlab, WetUpperLimeWoolSlab, DoubleLimeWoolSlab],
    UpperPinkWoolSlab = PinkWoolSlab => [WetPinkWoolSlab, WetUpperPinkWoolSlab, DoublePinkWoolSlab],
    UpperGrayWoolSlab = GrayWoolSlab => [WetGrayWoolSlab, WetUpperGrayWoolSlab, DoubleGrayWoolSlab],
    UpperLightGrayWoolSlab = LightGrayWoolSlab => [WetLightGrayWoolSlab, WetUpperLightGrayWoolSlab, DoubleLightGrayWoolSlab],
    UpperCyanWoolSlab = CyanWoolSlab => [WetCyanWoolSlab, WetUpperCyanWoolSlab, DoubleCyanWoolSlab],
    UpperPurpleWoolSlab = PurpleWoolSlab => [WetPurpleWoolSlab, WetUpperPurpleWoolSlab, DoublePurpleWoolSlab],
    UpperBlueWoolSlab = BlueWoolSlab => [WetBlueWoolSlab, WetUpperBlueWoolSlab, DoubleBlueWoolSlab],
    UpperBrownWoolSlab = BrownWoolSlab => [WetBrownWoolSlab, WetUpperBrownWoolSlab, DoubleBrownWoolSlab],
    UpperGreenWoolSlab = GreenWoolSlab => [WetGreenWoolSlab, WetUpperGreenWoolSlab, DoubleGreenWoolSlab],
    UpperRedWoolSlab = RedWoolSlab => [WetRedWoolSlab, WetUpperRedWoolSlab, DoubleRedWoolSlab],
    UpperBlackWoolSlab = BlackWoolSlab => [WetBlackWoolSlab, WetUpperBlackWoolSlab, DoubleBlackWoolSlab],
    WhiteWoolStairsNorth = WhiteWoolStairs => [WhiteWoolStairsEast, WhiteWoolStairsWest],
    UpperWhiteWoolStairs = WhiteWoolStairs => [UpperWhiteWoolStairsNorth, UpperWhiteWoolStairsEast, UpperWhiteWoolStairsWest],
    WetWhiteWoolStairs = WhiteWoolStairs => [WetWhiteWoolStairsNorth, WetWhiteWoolStairsEast, WetWhiteWoolStairsWest],
    WetUpperWhiteWoolStairs = WhiteWoolStairs => [WetUpperWhiteWoolStairsNorth, WetUpperWhiteWoolStairsEast, WetUpperWhiteWoolStairsWest],
    OrangeWoolStairsNorth = OrangeWoolStairs => [OrangeWoolStairsEast, OrangeWoolStairsWest],
    UpperOrangeWoolStairs = OrangeWoolStairs => [UpperOrangeWoolStairsNorth, UpperOrangeWoolStairsEast, UpperOrangeWoolStairsWest],
    WetOrangeWoolStairs = OrangeWoolStairs => [WetOrangeWoolStairsNorth, WetOrangeWoolStairsEast, WetOrangeWoolStairsWest],
    WetUpperOrangeWoolStairs = OrangeWoolStairs => [WetUpperOrangeWoolStairsNorth, WetUpperOrangeWoolStairsEast, WetUpperOrangeWoolStairsWest],
    MagentaWoolStairsNorth = MagentaWoolStairs => [MagentaWoolStairsEast, MagentaWoolStairsWest],
    UpperMagentaWoolStairs = MagentaWoolStairs => [UpperMagentaWoolStairsNorth, UpperMagentaWoolStairsEast, UpperMagentaWoolStairsWest],
    WetMagentaWoolStairs = MagentaWoolStairs => [WetMagentaWoolStairsNorth, WetMagentaWoolStairsEast, WetMagentaWoolStairsWest],
    WetUpperMagentaWoolStairs = MagentaWoolStairs => [WetUpperMagentaWoolStairsNorth, WetUpperMagentaWoolStairsEast, WetUpperMagentaWoolStairsWest],
    LightBlueWoolStairsNorth = LightBlueWoolStairs => [LightBlueWoolStairsEast, LightBlueWoolStairsWest],
    UpperLightBlueWoolStairs = LightBlueWoolStairs => [UpperLightBlueWoolStairsNorth, UpperLightBlueWoolStairsEast, UpperLightBlueWoolStairsWest],
    WetLightBlueWoolStairs = LightBlueWoolStairs => [WetLightBlueWoolStairsNorth, WetLightBlueWoolStairsEast, WetLightBlueWoolStairsWest],
    WetUpperLightBlueWoolStairs = LightBlueWoolStairs => [WetUpperLightBlueWoolStairsNorth, WetUpperLightBlueWoolStairsEast, WetUpperLightBlueWoolStairsWest],
    YellowWoolStairsNorth = YellowWoolStairs => [YellowWoolStairsEast, YellowWoolStairsWest],
    UpperYellowWoolStairs = YellowWoolStairs => [UpperYellowWoolStairsNorth, UpperYellowWoolStairsEast, UpperYellowWoolStairsWest],
    WetYellowWoolStairs = YellowWoolStairs => [WetYellowWoolStairsNorth, WetYellowWoolStairsEast, WetYellowWoolStairsWest],
    WetUpperYellowWoolStairs = YellowWoolStairs => [WetUpperYellowWoolStairsNorth, WetUpperYellowWoolStairsEast, WetUpperYellowWoolStairsWest],
    LimeWoolStairsNorth = LimeWoolStairs => [LimeWoolStairsEast, LimeWoolStairsWest],
    UpperLimeWoolStairs = LimeWoolStairs => [UpperLimeWoolStairsNorth, UpperLimeWoolStairsEast, UpperLimeWoolStairsWest],
    WetLimeWoolStairs = LimeWoolStairs => [WetLimeWoolStairsNorth, WetLimeWoolStairsEast, WetLimeWoolStairsWest],
    WetUpperLimeWoolStairs = LimeWoolStairs => [WetUpperLimeWoolStairsNorth, WetUpperLimeWoolStairsEast, WetUpperLimeWoolStairsWest],
    PinkWoolStairsNorth = PinkWoolStairs => [PinkWoolStairsEast, PinkWoolStairsWest],
    UpperPinkWoolStairs = PinkWoolStairs => [UpperPinkWoolStairsNorth, UpperPinkWoolStairsEast, UpperPinkWoolStairsWest],
    WetPinkWoolStairs = PinkWoolStairs => [WetPinkWoolStairsNorth, WetPinkWoolStairsEast, WetPinkWoolStairsWest],
    WetUpperPinkWoolStairs = PinkWoolStairs => [WetUpperPinkWoolStairsNorth, WetUpperPinkWoolStairsEast, WetUpperPinkWoolStairsWest],
    GrayWoolStairsNorth = GrayWoolStairs => [GrayWoolStairsEast, GrayWoolStairsWest],
    UpperGrayWoolStairs = GrayWoolStairs => [UpperGrayWoolStairsNorth, UpperGrayWoolStairsEast, UpperGrayWoolStairsWest],
    WetGrayWoolStairs = GrayWoolStairs => [WetGrayWoolStairsNorth, WetGrayWoolStairsEast, WetGrayWoolStairsWest],
    WetUpperGrayWoolStairs = GrayWoolStairs => [WetUpperGrayWoolStairsNorth, WetUpperGrayWoolStairsEast, WetUpperGrayWoolStairsWest],
    LightGrayWoolStairsNorth = LightGrayWoolStairs => [LightGrayWoolStairsEast, LightGrayWoolStairsWest],
    UpperLightGrayWoolStairs = LightGrayWoolStairs => [UpperLightGrayWoolStairsNorth, UpperLightGrayWoolStairsEast, UpperLightGrayWoolStairsWest],
    WetLightGrayWoolStairs = LightGrayWoolStairs => [WetLightGrayWoolStairsNorth, WetLightGrayWoolStairsEast, WetLightGrayWoolStairsWest],
    WetUpperLightGrayWoolStairs = LightGrayWoolStairs => [WetUpperLightGrayWoolStairsNorth, WetUpperLightGrayWoolStairsEast, WetUpperLightGrayWoolStairsWest],
    CyanWoolStairsNorth = CyanWoolStairs => [CyanWoolStairsEast, CyanWoolStairsWest],
    UpperCyanWoolStairs = CyanWoolStairs => [UpperCyanWoolStairsNorth, UpperCyanWoolStairsEast, UpperCyanWoolStairsWest],
    WetCyanWoolStairs = CyanWoolStairs => [WetCyanWoolStairsNorth, WetCyanWoolStairsEast, WetCyanWoolStairsWest],
    WetUpperCyanWoolStairs = CyanWoolStairs => [WetUpperCyanWoolStairsNorth, WetUpperCyanWoolStairsEast, WetUpperCyanWoolStairsWest],
    PurpleWoolStairsNorth = PurpleWoolStairs => [PurpleWoolStairsEast, PurpleWoolStairsWest],
    UpperPurpleWoolStairs = PurpleWoolStairs => [UpperPurpleWoolStairsNorth, UpperPurpleWoolStairsEast, UpperPurpleWoolStairsWest],
    WetPurpleWoolStairs = PurpleWoolStairs => [WetPurpleWoolStairsNorth, WetPurpleWoolStairsEast, WetPurpleWoolStairsWest],
    WetUpperPurpleWoolStairs = PurpleWoolStairs => [WetUpperPurpleWoolStairsNorth, WetUpperPurpleWoolStairsEast, WetUpperPurpleWoolStairsWest],
    BlueWoolStairsNorth = BlueWoolStairs => [BlueWoolStairsEast, BlueWoolStairsWest],
    UpperBlueWoolStairs = BlueWoolStairs => [UpperBlueWoolStairsNorth, UpperBlueWoolStairsEast, UpperBlueWoolStairsWest],
    WetBlueWoolStairs = BlueWoolStairs => [WetBlueWoolStairsNorth, WetBlueWoolStairsEast, WetBlueWoolStairsWest],
    WetUpperBlueWoolStairs = BlueWoolStairs => [WetUpperBlueWoolStairsNorth, WetUpperBlueWoolStairsEast, WetUpperBlueWoolStairsWest],
    BrownWoolStairsNorth = BrownWoolStairs => [BrownWoolStairsEast, BrownWoolStairsWest],
    UpperBrownWoolStairs = BrownWoolStairs => [UpperBrownWoolStairsNorth, UpperBrownWoolStairsEast, UpperBrownWoolStairsWest],
    WetBrownWoolStairs = BrownWoolStairs => [WetBrownWoolStairsNorth, WetBrownWoolStairsEast, WetBrownWoolStairsWest],
    WetUpperBrownWoolStairs = BrownWoolStairs => [WetUpperBrownWoolStairsNorth, WetUpperBrownWoolStairsEast, WetUpperBrownWoolStairsWest],
    GreenWoolStairsNorth = GreenWoolStairs => [GreenWoolStairsEast, GreenWoolStairsWest],
    UpperGreenWoolStairs = GreenWoolStairs => [UpperGreenWoolStairsNorth, UpperGreenWoolStairsEast, UpperGreenWoolStairsWest],
    WetGreenWoolStairs = GreenWoolStairs => [WetGreenWoolStairsNorth, WetGreenWoolStairsEast, WetGreenWoolStairsWest],
    WetUpperGreenWoolStairs = GreenWoolStairs => [WetUpperGreenWoolStairsNorth, WetUpperGreenWoolStairsEast, WetUpperGreenWoolStairsWest],
    RedWoolStairsNorth = RedWoolStairs => [RedWoolStairsEast, RedWoolStairsWest],
    UpperRedWoolStairs = RedWoolStairs => [UpperRedWoolStairsNorth, UpperRedWoolStairsEast, UpperRedWoolStairsWest],
    WetRedWoolStairs = RedWoolStairs => [WetRedWoolStairsNorth, WetRedWoolStairsEast, WetRedWoolStairsWest],
    WetUpperRedWoolStairs = RedWoolStairs => [WetUpperRedWoolStairsNorth, WetUpperRedWoolStairsEast, WetUpperRedWoolStairsWest],
    BlackWoolStairsNorth = BlackWoolStairs => [BlackWoolStairsEast, BlackWoolStairsWest],
    UpperBlackWoolStairs = BlackWoolStairs => [UpperBlackWoolStairsNorth, UpperBlackWoolStairsEast, UpperBlackWoolStairsWest],
    WetBlackWoolStairs = BlackWoolStairs => [WetBlackWoolStairsNorth, WetBlackWoolStairsEast, WetBlackWoolStairsWest],
    WetUpperBlackWoolStairs = BlackWoolStairs => [WetUpperBlackWoolStairsNorth, WetUpperBlackWoolStairsEast, WetUpperBlackWoolStairsWest];

    Stonecutter = 149 => [];
    StonecutterEast = Stonecutter => [StonecutterSouth, StonecutterWest];

    BrickWall = 150 => [
        CobblestoneWall,
        EndStoneBrickWall,
        MossyCobblestoneWall,
        MossyStoneBrickWall,
        NetherBrickWall,
        RedNetherBrickWall,
        SandstoneWall,
        StoneBrickWall
    ];
    WetBrickWall = BrickWall => [],
    WetCobblestoneWall = CobblestoneWall => [],
    WetEndStoneBrickWall = EndStoneBrickWall => [],
    WetMossyCobblestoneWall = MossyCobblestoneWall => [],
    WetMossyStoneBrickWall = MossyStoneBrickWall => [],
    WetNetherBrickWall = NetherBrickWall => [],
    WetRedNetherBrickWall = RedNetherBrickWall => [],
    WetSandstoneWall = SandstoneWall => [],
    WetStoneBrickWall = StoneBrickWall => [];

    StrippedOakLog = 151 => [
        StrippedSpruceLog, StrippedBirchLog, StrippedJungleLog, StrippedAcaciaLog, StrippedDarkOakLog, StrippedMangroveLog, StrippedCherryLog, StrippedPaleOakLog, StrippedPoplarLog, StrippedCrimsonStem, StrippedWarpedStem
    ],
    OakWood = 152 => [
        SpruceWood, BirchWood, JungleWood, AcaciaWood, DarkOakWood, MangroveWood, CherryWood, PaleOakWood, PoplarWood, CrimsonHyphae, WarpedHyphae
    ],
    StrippedOakWood = 153 => [
        StrippedSpruceWood, StrippedBirchWood, StrippedJungleWood, StrippedAcaciaWood, StrippedDarkOakWood, StrippedMangroveWood, StrippedCherryWood, StrippedPaleOakWood, StrippedPoplarWood, StrippedCrimsonHyphae, StrippedWarpedHyphae
    ];
    JungleLog = Log => [AcaciaLog, DarkOakLog, MangroveLog, CherryLog, PaleOakLog, PoplarLog, CrimsonStem, WarpedStem],
    JunglePlanks = Planks => [AcaciaPlanks, DarkOakPlanks, MangrovePlanks, CherryPlanks, PaleOakPlanks, PoplarPlanks, CrimsonPlanks, WarpedPlanks],
    LogX = Log => [LogZ],
    SpruceLogX = SpruceLog => [SpruceLogZ],
    BirchLogX = BirchLog => [BirchLogZ],
    JungleLogX = JungleLog => [JungleLogZ],
    AcaciaLogX = AcaciaLog => [AcaciaLogZ],
    DarkOakLogX = DarkOakLog => [DarkOakLogZ],
    MangroveLogX = MangroveLog => [MangroveLogZ],
    CherryLogX = CherryLog => [CherryLogZ],
    PaleOakLogX = PaleOakLog => [PaleOakLogZ],
    PoplarLogX = PoplarLog => [PoplarLogZ],
    CrimsonStemX = CrimsonStem => [CrimsonStemZ],
    WarpedStemX = WarpedStem => [WarpedStemZ],
    StrippedOakLogX = StrippedOakLog => [StrippedOakLogZ],
    StrippedSpruceLogX = StrippedSpruceLog => [StrippedSpruceLogZ],
    StrippedBirchLogX = StrippedBirchLog => [StrippedBirchLogZ],
    StrippedJungleLogX = StrippedJungleLog => [StrippedJungleLogZ],
    StrippedAcaciaLogX = StrippedAcaciaLog => [StrippedAcaciaLogZ],
    StrippedDarkOakLogX = StrippedDarkOakLog => [StrippedDarkOakLogZ],
    StrippedMangroveLogX = StrippedMangroveLog => [StrippedMangroveLogZ],
    StrippedCherryLogX = StrippedCherryLog => [StrippedCherryLogZ],
    StrippedPaleOakLogX = StrippedPaleOakLog => [StrippedPaleOakLogZ],
    StrippedPoplarLogX = StrippedPoplarLog => [StrippedPoplarLogZ],
    StrippedCrimsonStemX = StrippedCrimsonStem => [StrippedCrimsonStemZ],
    StrippedWarpedStemX = StrippedWarpedStem => [StrippedWarpedStemZ],
    OakWoodX = OakWood => [OakWoodZ],
    SpruceWoodX = SpruceWood => [SpruceWoodZ],
    BirchWoodX = BirchWood => [BirchWoodZ],
    JungleWoodX = JungleWood => [JungleWoodZ],
    AcaciaWoodX = AcaciaWood => [AcaciaWoodZ],
    DarkOakWoodX = DarkOakWood => [DarkOakWoodZ],
    MangroveWoodX = MangroveWood => [MangroveWoodZ],
    CherryWoodX = CherryWood => [CherryWoodZ],
    PaleOakWoodX = PaleOakWood => [PaleOakWoodZ],
    PoplarWoodX = PoplarWood => [PoplarWoodZ],
    CrimsonHyphaeX = CrimsonHyphae => [CrimsonHyphaeZ],
    WarpedHyphaeX = WarpedHyphae => [WarpedHyphaeZ],
    StrippedOakWoodX = StrippedOakWood => [StrippedOakWoodZ],
    StrippedSpruceWoodX = StrippedSpruceWood => [StrippedSpruceWoodZ],
    StrippedBirchWoodX = StrippedBirchWood => [StrippedBirchWoodZ],
    StrippedJungleWoodX = StrippedJungleWood => [StrippedJungleWoodZ],
    StrippedAcaciaWoodX = StrippedAcaciaWood => [StrippedAcaciaWoodZ],
    StrippedDarkOakWoodX = StrippedDarkOakWood => [StrippedDarkOakWoodZ],
    StrippedMangroveWoodX = StrippedMangroveWood => [StrippedMangroveWoodZ],
    StrippedCherryWoodX = StrippedCherryWood => [StrippedCherryWoodZ],
    StrippedPaleOakWoodX = StrippedPaleOakWood => [StrippedPaleOakWoodZ],
    StrippedPoplarWoodX = StrippedPoplarWood => [StrippedPoplarWoodZ],
    StrippedCrimsonHyphaeX = StrippedCrimsonHyphae => [StrippedCrimsonHyphaeZ],
    StrippedWarpedHyphaeX = StrippedWarpedHyphae => [StrippedWarpedHyphaeZ],
    JungleSapling = Sapling => [AcaciaSapling, DarkOakSapling, MangrovePropagule, CherrySapling, PaleOakSapling, PoplarSapling],
    JungleLeaves = Leaves => [AcaciaLeaves, DarkOakLeaves, MangroveLeaves, CherryLeaves, PaleOakLeaves, YellowPoplarLeaves, OrangePoplarLeaves, RedPoplarLeaves],
    PlacedJungleLeaves = Leaves => [PlacedAcaciaLeaves, PlacedDarkOakLeaves, PlacedMangroveLeaves, PlacedCherryLeaves, PlacedPaleOakLeaves, PlacedYellowPoplarLeaves, PlacedOrangePoplarLeaves, PlacedRedPoplarLeaves];
    MangroveRoots = 154 => [],
    MuddyMangroveRoots = 155 => [],
    Mud = 156 => [];
    WetMangroveRoots = MangroveRoots => [],
    MuddyMangroveRootsX = MuddyMangroveRoots => [MuddyMangroveRootsZ],
    WetMangrovePropagule = MangrovePropagule => [],
    HangingPropagule0 = MangrovePropagule => [HangingPropagule1, HangingPropagule2, HangingPropagule3, HangingPropagule4],
    WetHangingPropagule0 = MangrovePropagule => [WetHangingPropagule1, WetHangingPropagule2, WetHangingPropagule3, WetHangingPropagule4];
    CrimsonNylium = 157 => [WarpedNylium, NetherWartBlock, WarpedWartBlock, Shroomlight],
    CrimsonFungus = 158 => [WarpedFungus, CrimsonRoots, WarpedRoots, NetherSprouts, WeepingVines, TwistingVines];
    WeepingVinesPlant = WeepingVines => [WeepingVines1, WeepingVines2, WeepingVines3, WeepingVines4, WeepingVines5, WeepingVines6, WeepingVines7, WeepingVines8, WeepingVines9, WeepingVines10, WeepingVines11, WeepingVines12, WeepingVines13, WeepingVines14, WeepingVines15, WeepingVines16, WeepingVines17, WeepingVines18, WeepingVines19, WeepingVines20, WeepingVines21, WeepingVines22, WeepingVines23, WeepingVines24, WeepingVines25],
    TwistingVinesPlant = TwistingVines => [TwistingVines1, TwistingVines2, TwistingVines3, TwistingVines4, TwistingVines5, TwistingVines6, TwistingVines7, TwistingVines8, TwistingVines9, TwistingVines10, TwistingVines11, TwistingVines12, TwistingVines13, TwistingVines14, TwistingVines15, TwistingVines16, TwistingVines17, TwistingVines18, TwistingVines19, TwistingVines20, TwistingVines21, TwistingVines22, TwistingVines23, TwistingVines24, TwistingVines25],
    JungleSlab = OakSlab => [UpperJungleSlab, DoubleJungleSlab, WetJungleSlab, WetUpperJungleSlab],
    JungleStairs = OakStairs => [JungleStairsNorth, JungleStairsEast, JungleStairsWest, UpperJungleStairs, UpperJungleStairsNorth, UpperJungleStairsEast, UpperJungleStairsWest, WetJungleStairs, WetJungleStairsNorth, WetJungleStairsEast, WetJungleStairsWest, WetUpperJungleStairs, WetUpperJungleStairsNorth, WetUpperJungleStairsEast, WetUpperJungleStairsWest],
    AcaciaSlab = OakSlab => [UpperAcaciaSlab, DoubleAcaciaSlab, WetAcaciaSlab, WetUpperAcaciaSlab],
    AcaciaStairs = OakStairs => [AcaciaStairsNorth, AcaciaStairsEast, AcaciaStairsWest, UpperAcaciaStairs, UpperAcaciaStairsNorth, UpperAcaciaStairsEast, UpperAcaciaStairsWest, WetAcaciaStairs, WetAcaciaStairsNorth, WetAcaciaStairsEast, WetAcaciaStairsWest, WetUpperAcaciaStairs, WetUpperAcaciaStairsNorth, WetUpperAcaciaStairsEast, WetUpperAcaciaStairsWest],
    DarkOakSlab = OakSlab => [UpperDarkOakSlab, DoubleDarkOakSlab, WetDarkOakSlab, WetUpperDarkOakSlab],
    DarkOakStairs = OakStairs => [DarkOakStairsNorth, DarkOakStairsEast, DarkOakStairsWest, UpperDarkOakStairs, UpperDarkOakStairsNorth, UpperDarkOakStairsEast, UpperDarkOakStairsWest, WetDarkOakStairs, WetDarkOakStairsNorth, WetDarkOakStairsEast, WetDarkOakStairsWest, WetUpperDarkOakStairs, WetUpperDarkOakStairsNorth, WetUpperDarkOakStairsEast, WetUpperDarkOakStairsWest],
    MangroveSlab = OakSlab => [UpperMangroveSlab, DoubleMangroveSlab, WetMangroveSlab, WetUpperMangroveSlab],
    MangroveStairs = OakStairs => [MangroveStairsNorth, MangroveStairsEast, MangroveStairsWest, UpperMangroveStairs, UpperMangroveStairsNorth, UpperMangroveStairsEast, UpperMangroveStairsWest, WetMangroveStairs, WetMangroveStairsNorth, WetMangroveStairsEast, WetMangroveStairsWest, WetUpperMangroveStairs, WetUpperMangroveStairsNorth, WetUpperMangroveStairsEast, WetUpperMangroveStairsWest],
    CherrySlab = OakSlab => [UpperCherrySlab, DoubleCherrySlab, WetCherrySlab, WetUpperCherrySlab],
    CherryStairs = OakStairs => [CherryStairsNorth, CherryStairsEast, CherryStairsWest, UpperCherryStairs, UpperCherryStairsNorth, UpperCherryStairsEast, UpperCherryStairsWest, WetCherryStairs, WetCherryStairsNorth, WetCherryStairsEast, WetCherryStairsWest, WetUpperCherryStairs, WetUpperCherryStairsNorth, WetUpperCherryStairsEast, WetUpperCherryStairsWest],
    PaleOakSlab = OakSlab => [UpperPaleOakSlab, DoublePaleOakSlab, WetPaleOakSlab, WetUpperPaleOakSlab],
    PaleOakStairs = OakStairs => [PaleOakStairsNorth, PaleOakStairsEast, PaleOakStairsWest, UpperPaleOakStairs, UpperPaleOakStairsNorth, UpperPaleOakStairsEast, UpperPaleOakStairsWest, WetPaleOakStairs, WetPaleOakStairsNorth, WetPaleOakStairsEast, WetPaleOakStairsWest, WetUpperPaleOakStairs, WetUpperPaleOakStairsNorth, WetUpperPaleOakStairsEast, WetUpperPaleOakStairsWest],
    PoplarSlab = OakSlab => [UpperPoplarSlab, DoublePoplarSlab, WetPoplarSlab, WetUpperPoplarSlab],
    PoplarStairs = OakStairs => [PoplarStairsNorth, PoplarStairsEast, PoplarStairsWest, UpperPoplarStairs, UpperPoplarStairsNorth, UpperPoplarStairsEast, UpperPoplarStairsWest, WetPoplarStairs, WetPoplarStairsNorth, WetPoplarStairsEast, WetPoplarStairsWest, WetUpperPoplarStairs, WetUpperPoplarStairsNorth, WetUpperPoplarStairsEast, WetUpperPoplarStairsWest],
    CrimsonSlab = OakSlab => [UpperCrimsonSlab, DoubleCrimsonSlab, WetCrimsonSlab, WetUpperCrimsonSlab],
    CrimsonStairs = OakStairs => [CrimsonStairsNorth, CrimsonStairsEast, CrimsonStairsWest, UpperCrimsonStairs, UpperCrimsonStairsNorth, UpperCrimsonStairsEast, UpperCrimsonStairsWest, WetCrimsonStairs, WetCrimsonStairsNorth, WetCrimsonStairsEast, WetCrimsonStairsWest, WetUpperCrimsonStairs, WetUpperCrimsonStairsNorth, WetUpperCrimsonStairsEast, WetUpperCrimsonStairsWest],
    WarpedSlab = OakSlab => [UpperWarpedSlab, DoubleWarpedSlab, WetWarpedSlab, WetUpperWarpedSlab],
    WarpedStairs = OakStairs => [WarpedStairsNorth, WarpedStairsEast, WarpedStairsWest, UpperWarpedStairs, UpperWarpedStairsNorth, UpperWarpedStairsEast, UpperWarpedStairsWest, WetWarpedStairs, WetWarpedStairsNorth, WetWarpedStairsEast, WetWarpedStairsWest, WetUpperWarpedStairs, WetUpperWarpedStairsNorth, WetUpperWarpedStairsEast, WetUpperWarpedStairsWest];

    // Quarry — quartz, sandstone and igneous rock.
    Granite = 161 => [Diorite, Andesite, PolishedGranite, PolishedDiorite, PolishedAndesite],
    QuartzBlock = 162 => [ChiseledQuartzBlock, QuartzPillar, QuartzBricks, SmoothQuartz, NetherQuartzOre],
    RedSand = 163 => [RedSandstone, ChiseledRedSandstone, CutRedSandstone, SmoothRedSandstone],
    AndesiteSlab = 164 => [DioriteSlab, GraniteSlab, PolishedAndesiteSlab, PolishedDioriteSlab, PolishedGraniteSlab, QuartzSlab, SmoothQuartzSlab, CutRedSandstoneSlab, RedSandstoneSlab, SmoothRedSandstoneSlab],
    AndesiteStairs = 165 => [DioriteStairs, GraniteStairs, PolishedAndesiteStairs, PolishedDioriteStairs, PolishedGraniteStairs, QuartzStairs, SmoothQuartzStairs, RedSandstoneStairs, SmoothRedSandstoneStairs],
    AndesiteWall = 166 => [DioriteWall, GraniteWall, RedSandstoneWall];
    QuartzPillarX = QuartzPillar => [QuartzPillarZ],
    UpperAndesiteSlab = AndesiteSlab => [DoubleAndesiteSlab, WetAndesiteSlab, WetUpperAndesiteSlab],
    UpperDioriteSlab = DioriteSlab => [DoubleDioriteSlab, WetDioriteSlab, WetUpperDioriteSlab],
    UpperGraniteSlab = GraniteSlab => [DoubleGraniteSlab, WetGraniteSlab, WetUpperGraniteSlab],
    UpperPolishedAndesiteSlab = PolishedAndesiteSlab => [DoublePolishedAndesiteSlab, WetPolishedAndesiteSlab, WetUpperPolishedAndesiteSlab],
    UpperPolishedDioriteSlab = PolishedDioriteSlab => [DoublePolishedDioriteSlab, WetPolishedDioriteSlab, WetUpperPolishedDioriteSlab],
    UpperPolishedGraniteSlab = PolishedGraniteSlab => [DoublePolishedGraniteSlab, WetPolishedGraniteSlab, WetUpperPolishedGraniteSlab],
    UpperQuartzSlab = QuartzSlab => [DoubleQuartzSlab, WetQuartzSlab, WetUpperQuartzSlab],
    UpperSmoothQuartzSlab = SmoothQuartzSlab => [DoubleSmoothQuartzSlab, WetSmoothQuartzSlab, WetUpperSmoothQuartzSlab],
    UpperCutRedSandstoneSlab = CutRedSandstoneSlab => [DoubleCutRedSandstoneSlab, WetCutRedSandstoneSlab, WetUpperCutRedSandstoneSlab],
    UpperRedSandstoneSlab = RedSandstoneSlab => [DoubleRedSandstoneSlab, WetRedSandstoneSlab, WetUpperRedSandstoneSlab],
    UpperSmoothRedSandstoneSlab = SmoothRedSandstoneSlab => [DoubleSmoothRedSandstoneSlab, WetSmoothRedSandstoneSlab, WetUpperSmoothRedSandstoneSlab],
    AndesiteStairsNorth = AndesiteStairs => [AndesiteStairsEast, AndesiteStairsWest],
    UpperAndesiteStairs = AndesiteStairs => [UpperAndesiteStairsNorth, UpperAndesiteStairsEast, UpperAndesiteStairsWest],
    WetAndesiteStairs = AndesiteStairs => [WetAndesiteStairsNorth, WetAndesiteStairsEast, WetAndesiteStairsWest],
    WetUpperAndesiteStairs = AndesiteStairs => [WetUpperAndesiteStairsNorth, WetUpperAndesiteStairsEast, WetUpperAndesiteStairsWest],
    DioriteStairsNorth = DioriteStairs => [DioriteStairsEast, DioriteStairsWest],
    UpperDioriteStairs = DioriteStairs => [UpperDioriteStairsNorth, UpperDioriteStairsEast, UpperDioriteStairsWest],
    WetDioriteStairs = DioriteStairs => [WetDioriteStairsNorth, WetDioriteStairsEast, WetDioriteStairsWest],
    WetUpperDioriteStairs = DioriteStairs => [WetUpperDioriteStairsNorth, WetUpperDioriteStairsEast, WetUpperDioriteStairsWest],
    GraniteStairsNorth = GraniteStairs => [GraniteStairsEast, GraniteStairsWest],
    UpperGraniteStairs = GraniteStairs => [UpperGraniteStairsNorth, UpperGraniteStairsEast, UpperGraniteStairsWest],
    WetGraniteStairs = GraniteStairs => [WetGraniteStairsNorth, WetGraniteStairsEast, WetGraniteStairsWest],
    WetUpperGraniteStairs = GraniteStairs => [WetUpperGraniteStairsNorth, WetUpperGraniteStairsEast, WetUpperGraniteStairsWest],
    PolishedAndesiteStairsNorth = PolishedAndesiteStairs => [PolishedAndesiteStairsEast, PolishedAndesiteStairsWest],
    UpperPolishedAndesiteStairs = PolishedAndesiteStairs => [UpperPolishedAndesiteStairsNorth, UpperPolishedAndesiteStairsEast, UpperPolishedAndesiteStairsWest],
    WetPolishedAndesiteStairs = PolishedAndesiteStairs => [WetPolishedAndesiteStairsNorth, WetPolishedAndesiteStairsEast, WetPolishedAndesiteStairsWest],
    WetUpperPolishedAndesiteStairs = PolishedAndesiteStairs => [WetUpperPolishedAndesiteStairsNorth, WetUpperPolishedAndesiteStairsEast, WetUpperPolishedAndesiteStairsWest],
    PolishedDioriteStairsNorth = PolishedDioriteStairs => [PolishedDioriteStairsEast, PolishedDioriteStairsWest],
    UpperPolishedDioriteStairs = PolishedDioriteStairs => [UpperPolishedDioriteStairsNorth, UpperPolishedDioriteStairsEast, UpperPolishedDioriteStairsWest],
    WetPolishedDioriteStairs = PolishedDioriteStairs => [WetPolishedDioriteStairsNorth, WetPolishedDioriteStairsEast, WetPolishedDioriteStairsWest],
    WetUpperPolishedDioriteStairs = PolishedDioriteStairs => [WetUpperPolishedDioriteStairsNorth, WetUpperPolishedDioriteStairsEast, WetUpperPolishedDioriteStairsWest],
    PolishedGraniteStairsNorth = PolishedGraniteStairs => [PolishedGraniteStairsEast, PolishedGraniteStairsWest],
    UpperPolishedGraniteStairs = PolishedGraniteStairs => [UpperPolishedGraniteStairsNorth, UpperPolishedGraniteStairsEast, UpperPolishedGraniteStairsWest],
    WetPolishedGraniteStairs = PolishedGraniteStairs => [WetPolishedGraniteStairsNorth, WetPolishedGraniteStairsEast, WetPolishedGraniteStairsWest],
    WetUpperPolishedGraniteStairs = PolishedGraniteStairs => [WetUpperPolishedGraniteStairsNorth, WetUpperPolishedGraniteStairsEast, WetUpperPolishedGraniteStairsWest],
    QuartzStairsNorth = QuartzStairs => [QuartzStairsEast, QuartzStairsWest],
    UpperQuartzStairs = QuartzStairs => [UpperQuartzStairsNorth, UpperQuartzStairsEast, UpperQuartzStairsWest],
    WetQuartzStairs = QuartzStairs => [WetQuartzStairsNorth, WetQuartzStairsEast, WetQuartzStairsWest],
    WetUpperQuartzStairs = QuartzStairs => [WetUpperQuartzStairsNorth, WetUpperQuartzStairsEast, WetUpperQuartzStairsWest],
    SmoothQuartzStairsNorth = SmoothQuartzStairs => [SmoothQuartzStairsEast, SmoothQuartzStairsWest],
    UpperSmoothQuartzStairs = SmoothQuartzStairs => [UpperSmoothQuartzStairsNorth, UpperSmoothQuartzStairsEast, UpperSmoothQuartzStairsWest],
    WetSmoothQuartzStairs = SmoothQuartzStairs => [WetSmoothQuartzStairsNorth, WetSmoothQuartzStairsEast, WetSmoothQuartzStairsWest],
    WetUpperSmoothQuartzStairs = SmoothQuartzStairs => [WetUpperSmoothQuartzStairsNorth, WetUpperSmoothQuartzStairsEast, WetUpperSmoothQuartzStairsWest],
    RedSandstoneStairsNorth = RedSandstoneStairs => [RedSandstoneStairsEast, RedSandstoneStairsWest],
    UpperRedSandstoneStairs = RedSandstoneStairs => [UpperRedSandstoneStairsNorth, UpperRedSandstoneStairsEast, UpperRedSandstoneStairsWest],
    WetRedSandstoneStairs = RedSandstoneStairs => [WetRedSandstoneStairsNorth, WetRedSandstoneStairsEast, WetRedSandstoneStairsWest],
    WetUpperRedSandstoneStairs = RedSandstoneStairs => [WetUpperRedSandstoneStairsNorth, WetUpperRedSandstoneStairsEast, WetUpperRedSandstoneStairsWest],
    SmoothRedSandstoneStairsNorth = SmoothRedSandstoneStairs => [SmoothRedSandstoneStairsEast, SmoothRedSandstoneStairsWest],
    UpperSmoothRedSandstoneStairs = SmoothRedSandstoneStairs => [UpperSmoothRedSandstoneStairsNorth, UpperSmoothRedSandstoneStairsEast, UpperSmoothRedSandstoneStairsWest],
    WetSmoothRedSandstoneStairs = SmoothRedSandstoneStairs => [WetSmoothRedSandstoneStairsNorth, WetSmoothRedSandstoneStairsEast, WetSmoothRedSandstoneStairsWest],
    WetUpperSmoothRedSandstoneStairs = SmoothRedSandstoneStairs => [WetUpperSmoothRedSandstoneStairsNorth, WetUpperSmoothRedSandstoneStairsEast, WetUpperSmoothRedSandstoneStairsWest],
    WetAndesiteWall = AndesiteWall => [],
    WetDioriteWall = DioriteWall => [],
    WetGraniteWall = GraniteWall => [],
    WetRedSandstoneWall = RedSandstoneWall => [];

    // Quarry — deepslate, tuff and calcite.
    Deepslate = 167 => [CobbledDeepslate, PolishedDeepslate, DeepslateBricks, DeepslateTiles, CrackedDeepslateBricks, CrackedDeepslateTiles, ChiseledDeepslate],
    Tuff = 168 => [PolishedTuff, TuffBricks, ChiseledTuff, ChiseledTuffBricks, Calcite, CalcitePillar, PolishedCalcite, PolishedCalciteBricks],
    CobbledDeepslateSlab = 169 => [DeepslateBrickSlab, DeepslateTileSlab, PolishedDeepslateSlab, PolishedTuffSlab, TuffBrickSlab, TuffSlab, CalciteSlab, PolishedCalciteBrickSlab, PolishedCalciteSlab],
    CobbledDeepslateStairs = 170 => [DeepslateBrickStairs, DeepslateTileStairs, PolishedDeepslateStairs, PolishedTuffStairs, TuffBrickStairs, TuffStairs, CalciteStairs, PolishedCalciteBrickStairs, PolishedCalciteStairs],
    CobbledDeepslateWall = 173 => [DeepslateBrickWall, DeepslateTileWall, PolishedDeepslateWall, PolishedTuffWall, TuffBrickWall, TuffWall, CalciteWall, PolishedCalciteBrickWall, PolishedCalciteWall];
    DeepslateX = Deepslate => [DeepslateZ],
    CalcitePillarX = CalcitePillar => [CalcitePillarZ],
    UpperCobbledDeepslateSlab = CobbledDeepslateSlab => [DoubleCobbledDeepslateSlab, WetCobbledDeepslateSlab, WetUpperCobbledDeepslateSlab],
    UpperDeepslateBrickSlab = DeepslateBrickSlab => [DoubleDeepslateBrickSlab, WetDeepslateBrickSlab, WetUpperDeepslateBrickSlab],
    UpperDeepslateTileSlab = DeepslateTileSlab => [DoubleDeepslateTileSlab, WetDeepslateTileSlab, WetUpperDeepslateTileSlab],
    UpperPolishedDeepslateSlab = PolishedDeepslateSlab => [DoublePolishedDeepslateSlab, WetPolishedDeepslateSlab, WetUpperPolishedDeepslateSlab],
    UpperPolishedTuffSlab = PolishedTuffSlab => [DoublePolishedTuffSlab, WetPolishedTuffSlab, WetUpperPolishedTuffSlab],
    UpperTuffBrickSlab = TuffBrickSlab => [DoubleTuffBrickSlab, WetTuffBrickSlab, WetUpperTuffBrickSlab],
    UpperTuffSlab = TuffSlab => [DoubleTuffSlab, WetTuffSlab, WetUpperTuffSlab],
    UpperCalciteSlab = CalciteSlab => [DoubleCalciteSlab, WetCalciteSlab, WetUpperCalciteSlab],
    UpperPolishedCalciteBrickSlab = PolishedCalciteBrickSlab => [DoublePolishedCalciteBrickSlab, WetPolishedCalciteBrickSlab, WetUpperPolishedCalciteBrickSlab],
    UpperPolishedCalciteSlab = PolishedCalciteSlab => [DoublePolishedCalciteSlab, WetPolishedCalciteSlab, WetUpperPolishedCalciteSlab],
    CobbledDeepslateStairsNorth = CobbledDeepslateStairs => [CobbledDeepslateStairsEast, CobbledDeepslateStairsWest],
    UpperCobbledDeepslateStairs = CobbledDeepslateStairs => [UpperCobbledDeepslateStairsNorth, UpperCobbledDeepslateStairsEast, UpperCobbledDeepslateStairsWest],
    WetCobbledDeepslateStairs = CobbledDeepslateStairs => [WetCobbledDeepslateStairsNorth, WetCobbledDeepslateStairsEast, WetCobbledDeepslateStairsWest],
    WetUpperCobbledDeepslateStairs = CobbledDeepslateStairs => [WetUpperCobbledDeepslateStairsNorth, WetUpperCobbledDeepslateStairsEast, WetUpperCobbledDeepslateStairsWest],
    DeepslateBrickStairsNorth = DeepslateBrickStairs => [DeepslateBrickStairsEast, DeepslateBrickStairsWest],
    UpperDeepslateBrickStairs = DeepslateBrickStairs => [UpperDeepslateBrickStairsNorth, UpperDeepslateBrickStairsEast, UpperDeepslateBrickStairsWest],
    WetDeepslateBrickStairs = DeepslateBrickStairs => [WetDeepslateBrickStairsNorth, WetDeepslateBrickStairsEast, WetDeepslateBrickStairsWest],
    WetUpperDeepslateBrickStairs = DeepslateBrickStairs => [WetUpperDeepslateBrickStairsNorth, WetUpperDeepslateBrickStairsEast, WetUpperDeepslateBrickStairsWest],
    DeepslateTileStairsNorth = DeepslateTileStairs => [DeepslateTileStairsEast, DeepslateTileStairsWest],
    UpperDeepslateTileStairs = DeepslateTileStairs => [UpperDeepslateTileStairsNorth, UpperDeepslateTileStairsEast, UpperDeepslateTileStairsWest],
    WetDeepslateTileStairs = DeepslateTileStairs => [WetDeepslateTileStairsNorth, WetDeepslateTileStairsEast, WetDeepslateTileStairsWest],
    WetUpperDeepslateTileStairs = DeepslateTileStairs => [WetUpperDeepslateTileStairsNorth, WetUpperDeepslateTileStairsEast, WetUpperDeepslateTileStairsWest],
    PolishedDeepslateStairsNorth = PolishedDeepslateStairs => [PolishedDeepslateStairsEast, PolishedDeepslateStairsWest],
    UpperPolishedDeepslateStairs = PolishedDeepslateStairs => [UpperPolishedDeepslateStairsNorth, UpperPolishedDeepslateStairsEast, UpperPolishedDeepslateStairsWest],
    WetPolishedDeepslateStairs = PolishedDeepslateStairs => [WetPolishedDeepslateStairsNorth, WetPolishedDeepslateStairsEast, WetPolishedDeepslateStairsWest],
    WetUpperPolishedDeepslateStairs = PolishedDeepslateStairs => [WetUpperPolishedDeepslateStairsNorth, WetUpperPolishedDeepslateStairsEast, WetUpperPolishedDeepslateStairsWest],
    PolishedTuffStairsNorth = PolishedTuffStairs => [PolishedTuffStairsEast, PolishedTuffStairsWest],
    UpperPolishedTuffStairs = PolishedTuffStairs => [UpperPolishedTuffStairsNorth, UpperPolishedTuffStairsEast, UpperPolishedTuffStairsWest],
    WetPolishedTuffStairs = PolishedTuffStairs => [WetPolishedTuffStairsNorth, WetPolishedTuffStairsEast, WetPolishedTuffStairsWest],
    WetUpperPolishedTuffStairs = PolishedTuffStairs => [WetUpperPolishedTuffStairsNorth, WetUpperPolishedTuffStairsEast, WetUpperPolishedTuffStairsWest],
    TuffBrickStairsNorth = TuffBrickStairs => [TuffBrickStairsEast, TuffBrickStairsWest],
    UpperTuffBrickStairs = TuffBrickStairs => [UpperTuffBrickStairsNorth, UpperTuffBrickStairsEast, UpperTuffBrickStairsWest],
    WetTuffBrickStairs = TuffBrickStairs => [WetTuffBrickStairsNorth, WetTuffBrickStairsEast, WetTuffBrickStairsWest],
    WetUpperTuffBrickStairs = TuffBrickStairs => [WetUpperTuffBrickStairsNorth, WetUpperTuffBrickStairsEast, WetUpperTuffBrickStairsWest],
    TuffStairsNorth = TuffStairs => [TuffStairsEast, TuffStairsWest],
    UpperTuffStairs = TuffStairs => [UpperTuffStairsNorth, UpperTuffStairsEast, UpperTuffStairsWest],
    WetTuffStairs = TuffStairs => [WetTuffStairsNorth, WetTuffStairsEast, WetTuffStairsWest],
    WetUpperTuffStairs = TuffStairs => [WetUpperTuffStairsNorth, WetUpperTuffStairsEast, WetUpperTuffStairsWest],
    CalciteStairsNorth = CalciteStairs => [CalciteStairsEast, CalciteStairsWest],
    UpperCalciteStairs = CalciteStairs => [UpperCalciteStairsNorth, UpperCalciteStairsEast, UpperCalciteStairsWest],
    WetCalciteStairs = CalciteStairs => [WetCalciteStairsNorth, WetCalciteStairsEast, WetCalciteStairsWest],
    WetUpperCalciteStairs = CalciteStairs => [WetUpperCalciteStairsNorth, WetUpperCalciteStairsEast, WetUpperCalciteStairsWest],
    PolishedCalciteBrickStairsNorth = PolishedCalciteBrickStairs => [PolishedCalciteBrickStairsEast, PolishedCalciteBrickStairsWest],
    UpperPolishedCalciteBrickStairs = PolishedCalciteBrickStairs => [UpperPolishedCalciteBrickStairsNorth, UpperPolishedCalciteBrickStairsEast, UpperPolishedCalciteBrickStairsWest],
    WetPolishedCalciteBrickStairs = PolishedCalciteBrickStairs => [WetPolishedCalciteBrickStairsNorth, WetPolishedCalciteBrickStairsEast, WetPolishedCalciteBrickStairsWest],
    WetUpperPolishedCalciteBrickStairs = PolishedCalciteBrickStairs => [WetUpperPolishedCalciteBrickStairsNorth, WetUpperPolishedCalciteBrickStairsEast, WetUpperPolishedCalciteBrickStairsWest],
    PolishedCalciteStairsNorth = PolishedCalciteStairs => [PolishedCalciteStairsEast, PolishedCalciteStairsWest],
    UpperPolishedCalciteStairs = PolishedCalciteStairs => [UpperPolishedCalciteStairsNorth, UpperPolishedCalciteStairsEast, UpperPolishedCalciteStairsWest],
    WetPolishedCalciteStairs = PolishedCalciteStairs => [WetPolishedCalciteStairsNorth, WetPolishedCalciteStairsEast, WetPolishedCalciteStairsWest],
    WetUpperPolishedCalciteStairs = PolishedCalciteStairs => [WetUpperPolishedCalciteStairsNorth, WetUpperPolishedCalciteStairsEast, WetUpperPolishedCalciteStairsWest],
    WetCobbledDeepslateWall = CobbledDeepslateWall => [],
    WetDeepslateBrickWall = DeepslateBrickWall => [],
    WetDeepslateTileWall = DeepslateTileWall => [],
    WetPolishedDeepslateWall = PolishedDeepslateWall => [],
    WetPolishedTuffWall = PolishedTuffWall => [],
    WetTuffBrickWall = TuffBrickWall => [],
    WetTuffWall = TuffWall => [],
    WetCalciteWall = CalciteWall => [],
    WetPolishedCalciteBrickWall = PolishedCalciteBrickWall => [],
    WetPolishedCalciteWall = PolishedCalciteWall => [];

    // Quarry — basalt and blackstone.
    Basalt = 174 => [PolishedBasalt, SmoothBasalt, Blackstone, GildedBlackstone, PolishedBlackstone, PolishedBlackstoneBricks, CrackedPolishedBlackstoneBricks, ChiseledPolishedBlackstone],
    BlackstoneSlab = 175 => [PolishedBlackstoneBrickSlab, PolishedBlackstoneSlab],
    BlackstoneStairs = 176 => [PolishedBlackstoneBrickStairs, PolishedBlackstoneStairs],
    BlackstoneWall = 177 => [PolishedBlackstoneBrickWall, PolishedBlackstoneWall],
    PolishedBlackstoneButton = 178 => [],
    PolishedBlackstonePressurePlate = 179 => [];
    BasaltX = Basalt => [BasaltZ],
    PolishedBasaltX = PolishedBasalt => [PolishedBasaltZ],
    UpperBlackstoneSlab = BlackstoneSlab => [DoubleBlackstoneSlab, WetBlackstoneSlab, WetUpperBlackstoneSlab],
    UpperPolishedBlackstoneBrickSlab = PolishedBlackstoneBrickSlab => [DoublePolishedBlackstoneBrickSlab, WetPolishedBlackstoneBrickSlab, WetUpperPolishedBlackstoneBrickSlab],
    UpperPolishedBlackstoneSlab = PolishedBlackstoneSlab => [DoublePolishedBlackstoneSlab, WetPolishedBlackstoneSlab, WetUpperPolishedBlackstoneSlab],
    BlackstoneStairsNorth = BlackstoneStairs => [BlackstoneStairsEast, BlackstoneStairsWest],
    UpperBlackstoneStairs = BlackstoneStairs => [UpperBlackstoneStairsNorth, UpperBlackstoneStairsEast, UpperBlackstoneStairsWest],
    WetBlackstoneStairs = BlackstoneStairs => [WetBlackstoneStairsNorth, WetBlackstoneStairsEast, WetBlackstoneStairsWest],
    WetUpperBlackstoneStairs = BlackstoneStairs => [WetUpperBlackstoneStairsNorth, WetUpperBlackstoneStairsEast, WetUpperBlackstoneStairsWest],
    PolishedBlackstoneBrickStairsNorth = PolishedBlackstoneBrickStairs => [PolishedBlackstoneBrickStairsEast, PolishedBlackstoneBrickStairsWest],
    UpperPolishedBlackstoneBrickStairs = PolishedBlackstoneBrickStairs => [UpperPolishedBlackstoneBrickStairsNorth, UpperPolishedBlackstoneBrickStairsEast, UpperPolishedBlackstoneBrickStairsWest],
    WetPolishedBlackstoneBrickStairs = PolishedBlackstoneBrickStairs => [WetPolishedBlackstoneBrickStairsNorth, WetPolishedBlackstoneBrickStairsEast, WetPolishedBlackstoneBrickStairsWest],
    WetUpperPolishedBlackstoneBrickStairs = PolishedBlackstoneBrickStairs => [WetUpperPolishedBlackstoneBrickStairsNorth, WetUpperPolishedBlackstoneBrickStairsEast, WetUpperPolishedBlackstoneBrickStairsWest],
    PolishedBlackstoneStairsNorth = PolishedBlackstoneStairs => [PolishedBlackstoneStairsEast, PolishedBlackstoneStairsWest],
    UpperPolishedBlackstoneStairs = PolishedBlackstoneStairs => [UpperPolishedBlackstoneStairsNorth, UpperPolishedBlackstoneStairsEast, UpperPolishedBlackstoneStairsWest],
    WetPolishedBlackstoneStairs = PolishedBlackstoneStairs => [WetPolishedBlackstoneStairsNorth, WetPolishedBlackstoneStairsEast, WetPolishedBlackstoneStairsWest],
    WetUpperPolishedBlackstoneStairs = PolishedBlackstoneStairs => [WetUpperPolishedBlackstoneStairsNorth, WetUpperPolishedBlackstoneStairsEast, WetUpperPolishedBlackstoneStairsWest],
    WetBlackstoneWall = BlackstoneWall => [],
    WetPolishedBlackstoneBrickWall = PolishedBlackstoneBrickWall => [],
    WetPolishedBlackstoneWall = PolishedBlackstoneWall => [],
    PolishedBlackstoneButtonFloorEast = PolishedBlackstoneButton => [PolishedBlackstoneButtonFloorSouth, PolishedBlackstoneButtonFloorWest, PolishedBlackstoneButtonWallNorth, PolishedBlackstoneButtonWallEast, PolishedBlackstoneButtonWallSouth, PolishedBlackstoneButtonWallWest, PolishedBlackstoneButtonCeilingNorth, PolishedBlackstoneButtonCeilingEast, PolishedBlackstoneButtonCeilingSouth, PolishedBlackstoneButtonCeilingWest, DownPolishedBlackstoneButtonFloorNorth, DownPolishedBlackstoneButtonFloorEast, DownPolishedBlackstoneButtonFloorSouth, DownPolishedBlackstoneButtonFloorWest, DownPolishedBlackstoneButtonWallNorth, DownPolishedBlackstoneButtonWallEast, DownPolishedBlackstoneButtonWallSouth, DownPolishedBlackstoneButtonWallWest, DownPolishedBlackstoneButtonCeilingNorth, DownPolishedBlackstoneButtonCeilingEast, DownPolishedBlackstoneButtonCeilingSouth, DownPolishedBlackstoneButtonCeilingWest],
    DownPolishedBlackstonePressurePlate = PolishedBlackstonePressurePlate => [];

    // Growth stages are terrain states. The one plantable carrot
    // never carries its source crop's age as inventory metadata.
    Carrots = 180 => [];
    Carrots1 = Carrots => [Carrots2, Carrots3, Carrots4, Carrots5, Carrots6, Carrots7];
    SlimeBlock = 181 => [];
    ;

    // Bamboo uses one inventory ID for all shoot and stalk stages.
    Bamboo = 203 => [],
    BambooBlock = 204 => [StrippedBambooBlock],
    BambooMosaic = 205 => [];
    BambooShoot = Bamboo => [BambooSmall, BambooLarge, BambooFinal, BambooSmallFinal, BambooLargeFinal, ThickBamboo, ThickBambooSmall, ThickBambooLarge, ThickBambooFinal, ThickBambooSmallFinal, ThickBambooLargeFinal],
    BambooBlockX = BambooBlock => [BambooBlockZ],
    StrippedBambooBlockX = StrippedBambooBlock => [StrippedBambooBlockZ],
    BambooPlanks = Planks => [],
    BambooSlab = OakSlab => [UpperBambooSlab, DoubleBambooSlab, WetBambooSlab, WetUpperBambooSlab],
    BambooStairs = OakStairs => [BambooStairsNorth, BambooStairsEast, BambooStairsWest, UpperBambooStairs, UpperBambooStairsNorth, UpperBambooStairsEast, UpperBambooStairsWest, WetBambooStairs, WetBambooStairsNorth, WetBambooStairsEast, WetBambooStairsWest, WetUpperBambooStairs, WetUpperBambooStairsNorth, WetUpperBambooStairsEast, WetUpperBambooStairsWest],
    BambooMosaicSlab = OakSlab => [UpperBambooMosaicSlab, DoubleBambooMosaicSlab, WetBambooMosaicSlab, WetUpperBambooMosaicSlab],
    BambooMosaicStairs = OakStairs => [BambooMosaicStairsNorth, BambooMosaicStairsEast, BambooMosaicStairsWest, UpperBambooMosaicStairs, UpperBambooMosaicStairsNorth, UpperBambooMosaicStairsEast, UpperBambooMosaicStairsWest, WetBambooMosaicStairs, WetBambooMosaicStairsNorth, WetBambooMosaicStairsEast, WetBambooMosaicStairsWest, WetUpperBambooMosaicStairs, WetUpperBambooMosaicStairsNorth, WetUpperBambooMosaicStairsEast, WetUpperBambooMosaicStairsWest],
    WetOakFence = Fence => [],
    SpruceFence = Fence => [WetSpruceFence],
    BirchFence = Fence => [WetBirchFence],
    JungleFence = Fence => [WetJungleFence],
    AcaciaFence = Fence => [WetAcaciaFence],
    DarkOakFence = Fence => [WetDarkOakFence],
    MangroveFence = Fence => [WetMangroveFence],
    CherryFence = Fence => [WetCherryFence],
    PaleOakFence = Fence => [WetPaleOakFence],
    PoplarFence = Fence => [WetPoplarFence],
    CrimsonFence = Fence => [WetCrimsonFence],
    WarpedFence = Fence => [WetWarpedFence],
    BambooFence = Fence => [WetBambooFence],
    OakGateSouth = FenceGate => [OpenOakGateSouth, OakGateWest, OpenOakGateWest],
    SpruceGateNorth = FenceGate => [OpenSpruceGateNorth, SpruceGateEast, OpenSpruceGateEast, SpruceGateSouth, OpenSpruceGateSouth, SpruceGateWest, OpenSpruceGateWest],
    BirchGateNorth = FenceGate => [OpenBirchGateNorth, BirchGateEast, OpenBirchGateEast, BirchGateSouth, OpenBirchGateSouth, BirchGateWest, OpenBirchGateWest],
    JungleGateNorth = FenceGate => [OpenJungleGateNorth, JungleGateEast, OpenJungleGateEast, JungleGateSouth, OpenJungleGateSouth, JungleGateWest, OpenJungleGateWest],
    AcaciaGateNorth = FenceGate => [OpenAcaciaGateNorth, AcaciaGateEast, OpenAcaciaGateEast, AcaciaGateSouth, OpenAcaciaGateSouth, AcaciaGateWest, OpenAcaciaGateWest],
    DarkOakGateNorth = FenceGate => [OpenDarkOakGateNorth, DarkOakGateEast, OpenDarkOakGateEast, DarkOakGateSouth, OpenDarkOakGateSouth, DarkOakGateWest, OpenDarkOakGateWest],
    MangroveGateNorth = FenceGate => [OpenMangroveGateNorth, MangroveGateEast, OpenMangroveGateEast, MangroveGateSouth, OpenMangroveGateSouth, MangroveGateWest, OpenMangroveGateWest],
    CherryGateNorth = FenceGate => [OpenCherryGateNorth, CherryGateEast, OpenCherryGateEast, CherryGateSouth, OpenCherryGateSouth, CherryGateWest, OpenCherryGateWest],
    PaleOakGateNorth = FenceGate => [OpenPaleOakGateNorth, PaleOakGateEast, OpenPaleOakGateEast, PaleOakGateSouth, OpenPaleOakGateSouth, PaleOakGateWest, OpenPaleOakGateWest],
    PoplarGateNorth = FenceGate => [OpenPoplarGateNorth, PoplarGateEast, OpenPoplarGateEast, PoplarGateSouth, OpenPoplarGateSouth, PoplarGateWest, OpenPoplarGateWest],
    CrimsonGateNorth = FenceGate => [OpenCrimsonGateNorth, CrimsonGateEast, OpenCrimsonGateEast, CrimsonGateSouth, OpenCrimsonGateSouth, CrimsonGateWest, OpenCrimsonGateWest],
    WarpedGateNorth = FenceGate => [OpenWarpedGateNorth, WarpedGateEast, OpenWarpedGateEast, WarpedGateSouth, OpenWarpedGateSouth, WarpedGateWest, OpenWarpedGateWest],
    BambooGateNorth = FenceGate => [OpenBambooGateNorth, BambooGateEast, OpenBambooGateEast, BambooGateSouth, OpenBambooGateSouth, BambooGateWest, OpenBambooGateWest],
    OakLeftDoorNorth = WoodDoor => [OpenOakLeftDoorNorth, UpperOakLeftDoorNorth, UpperOpenOakLeftDoorNorth, OakLeftDoorEast, OpenOakLeftDoorEast, UpperOakLeftDoorEast, UpperOpenOakLeftDoorEast, OakLeftDoorSouth, OpenOakLeftDoorSouth, UpperOakLeftDoorSouth, UpperOpenOakLeftDoorSouth, OakLeftDoorWest, OpenOakLeftDoorWest, UpperOakLeftDoorWest, UpperOpenOakLeftDoorWest],
    SpruceDoorNorth = WoodDoor => [OpenSpruceDoorNorth, UpperSpruceDoorNorth, UpperOpenSpruceDoorNorth, SpruceDoorEast, OpenSpruceDoorEast, UpperSpruceDoorEast, UpperOpenSpruceDoorEast, SpruceDoorSouth, OpenSpruceDoorSouth, UpperSpruceDoorSouth, UpperOpenSpruceDoorSouth, SpruceDoorWest, OpenSpruceDoorWest, UpperSpruceDoorWest, UpperOpenSpruceDoorWest, SpruceLeftDoorNorth, OpenSpruceLeftDoorNorth, UpperSpruceLeftDoorNorth, UpperOpenSpruceLeftDoorNorth, SpruceLeftDoorEast, OpenSpruceLeftDoorEast, UpperSpruceLeftDoorEast, UpperOpenSpruceLeftDoorEast, SpruceLeftDoorSouth, OpenSpruceLeftDoorSouth, UpperSpruceLeftDoorSouth, UpperOpenSpruceLeftDoorSouth, SpruceLeftDoorWest, OpenSpruceLeftDoorWest, UpperSpruceLeftDoorWest, UpperOpenSpruceLeftDoorWest],
    BirchDoorNorth = WoodDoor => [OpenBirchDoorNorth, UpperBirchDoorNorth, UpperOpenBirchDoorNorth, BirchDoorEast, OpenBirchDoorEast, UpperBirchDoorEast, UpperOpenBirchDoorEast, BirchDoorSouth, OpenBirchDoorSouth, UpperBirchDoorSouth, UpperOpenBirchDoorSouth, BirchDoorWest, OpenBirchDoorWest, UpperBirchDoorWest, UpperOpenBirchDoorWest, BirchLeftDoorNorth, OpenBirchLeftDoorNorth, UpperBirchLeftDoorNorth, UpperOpenBirchLeftDoorNorth, BirchLeftDoorEast, OpenBirchLeftDoorEast, UpperBirchLeftDoorEast, UpperOpenBirchLeftDoorEast, BirchLeftDoorSouth, OpenBirchLeftDoorSouth, UpperBirchLeftDoorSouth, UpperOpenBirchLeftDoorSouth, BirchLeftDoorWest, OpenBirchLeftDoorWest, UpperBirchLeftDoorWest, UpperOpenBirchLeftDoorWest],
    JungleDoorNorth = WoodDoor => [OpenJungleDoorNorth, UpperJungleDoorNorth, UpperOpenJungleDoorNorth, JungleDoorEast, OpenJungleDoorEast, UpperJungleDoorEast, UpperOpenJungleDoorEast, JungleDoorSouth, OpenJungleDoorSouth, UpperJungleDoorSouth, UpperOpenJungleDoorSouth, JungleDoorWest, OpenJungleDoorWest, UpperJungleDoorWest, UpperOpenJungleDoorWest, JungleLeftDoorNorth, OpenJungleLeftDoorNorth, UpperJungleLeftDoorNorth, UpperOpenJungleLeftDoorNorth, JungleLeftDoorEast, OpenJungleLeftDoorEast, UpperJungleLeftDoorEast, UpperOpenJungleLeftDoorEast, JungleLeftDoorSouth, OpenJungleLeftDoorSouth, UpperJungleLeftDoorSouth, UpperOpenJungleLeftDoorSouth, JungleLeftDoorWest, OpenJungleLeftDoorWest, UpperJungleLeftDoorWest, UpperOpenJungleLeftDoorWest],
    AcaciaDoorNorth = WoodDoor => [OpenAcaciaDoorNorth, UpperAcaciaDoorNorth, UpperOpenAcaciaDoorNorth, AcaciaDoorEast, OpenAcaciaDoorEast, UpperAcaciaDoorEast, UpperOpenAcaciaDoorEast, AcaciaDoorSouth, OpenAcaciaDoorSouth, UpperAcaciaDoorSouth, UpperOpenAcaciaDoorSouth, AcaciaDoorWest, OpenAcaciaDoorWest, UpperAcaciaDoorWest, UpperOpenAcaciaDoorWest, AcaciaLeftDoorNorth, OpenAcaciaLeftDoorNorth, UpperAcaciaLeftDoorNorth, UpperOpenAcaciaLeftDoorNorth, AcaciaLeftDoorEast, OpenAcaciaLeftDoorEast, UpperAcaciaLeftDoorEast, UpperOpenAcaciaLeftDoorEast, AcaciaLeftDoorSouth, OpenAcaciaLeftDoorSouth, UpperAcaciaLeftDoorSouth, UpperOpenAcaciaLeftDoorSouth, AcaciaLeftDoorWest, OpenAcaciaLeftDoorWest, UpperAcaciaLeftDoorWest, UpperOpenAcaciaLeftDoorWest],
    DarkOakDoorNorth = WoodDoor => [OpenDarkOakDoorNorth, UpperDarkOakDoorNorth, UpperOpenDarkOakDoorNorth, DarkOakDoorEast, OpenDarkOakDoorEast, UpperDarkOakDoorEast, UpperOpenDarkOakDoorEast, DarkOakDoorSouth, OpenDarkOakDoorSouth, UpperDarkOakDoorSouth, UpperOpenDarkOakDoorSouth, DarkOakDoorWest, OpenDarkOakDoorWest, UpperDarkOakDoorWest, UpperOpenDarkOakDoorWest, DarkOakLeftDoorNorth, OpenDarkOakLeftDoorNorth, UpperDarkOakLeftDoorNorth, UpperOpenDarkOakLeftDoorNorth, DarkOakLeftDoorEast, OpenDarkOakLeftDoorEast, UpperDarkOakLeftDoorEast, UpperOpenDarkOakLeftDoorEast, DarkOakLeftDoorSouth, OpenDarkOakLeftDoorSouth, UpperDarkOakLeftDoorSouth, UpperOpenDarkOakLeftDoorSouth, DarkOakLeftDoorWest, OpenDarkOakLeftDoorWest, UpperDarkOakLeftDoorWest, UpperOpenDarkOakLeftDoorWest],
    MangroveDoorNorth = WoodDoor => [OpenMangroveDoorNorth, UpperMangroveDoorNorth, UpperOpenMangroveDoorNorth, MangroveDoorEast, OpenMangroveDoorEast, UpperMangroveDoorEast, UpperOpenMangroveDoorEast, MangroveDoorSouth, OpenMangroveDoorSouth, UpperMangroveDoorSouth, UpperOpenMangroveDoorSouth, MangroveDoorWest, OpenMangroveDoorWest, UpperMangroveDoorWest, UpperOpenMangroveDoorWest, MangroveLeftDoorNorth, OpenMangroveLeftDoorNorth, UpperMangroveLeftDoorNorth, UpperOpenMangroveLeftDoorNorth, MangroveLeftDoorEast, OpenMangroveLeftDoorEast, UpperMangroveLeftDoorEast, UpperOpenMangroveLeftDoorEast, MangroveLeftDoorSouth, OpenMangroveLeftDoorSouth, UpperMangroveLeftDoorSouth, UpperOpenMangroveLeftDoorSouth, MangroveLeftDoorWest, OpenMangroveLeftDoorWest, UpperMangroveLeftDoorWest, UpperOpenMangroveLeftDoorWest],
    CherryDoorNorth = WoodDoor => [OpenCherryDoorNorth, UpperCherryDoorNorth, UpperOpenCherryDoorNorth, CherryDoorEast, OpenCherryDoorEast, UpperCherryDoorEast, UpperOpenCherryDoorEast, CherryDoorSouth, OpenCherryDoorSouth, UpperCherryDoorSouth, UpperOpenCherryDoorSouth, CherryDoorWest, OpenCherryDoorWest, UpperCherryDoorWest, UpperOpenCherryDoorWest, CherryLeftDoorNorth, OpenCherryLeftDoorNorth, UpperCherryLeftDoorNorth, UpperOpenCherryLeftDoorNorth, CherryLeftDoorEast, OpenCherryLeftDoorEast, UpperCherryLeftDoorEast, UpperOpenCherryLeftDoorEast, CherryLeftDoorSouth, OpenCherryLeftDoorSouth, UpperCherryLeftDoorSouth, UpperOpenCherryLeftDoorSouth, CherryLeftDoorWest, OpenCherryLeftDoorWest, UpperCherryLeftDoorWest, UpperOpenCherryLeftDoorWest],
    PaleOakDoorNorth = WoodDoor => [OpenPaleOakDoorNorth, UpperPaleOakDoorNorth, UpperOpenPaleOakDoorNorth, PaleOakDoorEast, OpenPaleOakDoorEast, UpperPaleOakDoorEast, UpperOpenPaleOakDoorEast, PaleOakDoorSouth, OpenPaleOakDoorSouth, UpperPaleOakDoorSouth, UpperOpenPaleOakDoorSouth, PaleOakDoorWest, OpenPaleOakDoorWest, UpperPaleOakDoorWest, UpperOpenPaleOakDoorWest, PaleOakLeftDoorNorth, OpenPaleOakLeftDoorNorth, UpperPaleOakLeftDoorNorth, UpperOpenPaleOakLeftDoorNorth, PaleOakLeftDoorEast, OpenPaleOakLeftDoorEast, UpperPaleOakLeftDoorEast, UpperOpenPaleOakLeftDoorEast, PaleOakLeftDoorSouth, OpenPaleOakLeftDoorSouth, UpperPaleOakLeftDoorSouth, UpperOpenPaleOakLeftDoorSouth, PaleOakLeftDoorWest, OpenPaleOakLeftDoorWest, UpperPaleOakLeftDoorWest, UpperOpenPaleOakLeftDoorWest],
    PoplarDoorNorth = WoodDoor => [OpenPoplarDoorNorth, UpperPoplarDoorNorth, UpperOpenPoplarDoorNorth, PoplarDoorEast, OpenPoplarDoorEast, UpperPoplarDoorEast, UpperOpenPoplarDoorEast, PoplarDoorSouth, OpenPoplarDoorSouth, UpperPoplarDoorSouth, UpperOpenPoplarDoorSouth, PoplarDoorWest, OpenPoplarDoorWest, UpperPoplarDoorWest, UpperOpenPoplarDoorWest, PoplarLeftDoorNorth, OpenPoplarLeftDoorNorth, UpperPoplarLeftDoorNorth, UpperOpenPoplarLeftDoorNorth, PoplarLeftDoorEast, OpenPoplarLeftDoorEast, UpperPoplarLeftDoorEast, UpperOpenPoplarLeftDoorEast, PoplarLeftDoorSouth, OpenPoplarLeftDoorSouth, UpperPoplarLeftDoorSouth, UpperOpenPoplarLeftDoorSouth, PoplarLeftDoorWest, OpenPoplarLeftDoorWest, UpperPoplarLeftDoorWest, UpperOpenPoplarLeftDoorWest],
    CrimsonDoorNorth = WoodDoor => [OpenCrimsonDoorNorth, UpperCrimsonDoorNorth, UpperOpenCrimsonDoorNorth, CrimsonDoorEast, OpenCrimsonDoorEast, UpperCrimsonDoorEast, UpperOpenCrimsonDoorEast, CrimsonDoorSouth, OpenCrimsonDoorSouth, UpperCrimsonDoorSouth, UpperOpenCrimsonDoorSouth, CrimsonDoorWest, OpenCrimsonDoorWest, UpperCrimsonDoorWest, UpperOpenCrimsonDoorWest, CrimsonLeftDoorNorth, OpenCrimsonLeftDoorNorth, UpperCrimsonLeftDoorNorth, UpperOpenCrimsonLeftDoorNorth, CrimsonLeftDoorEast, OpenCrimsonLeftDoorEast, UpperCrimsonLeftDoorEast, UpperOpenCrimsonLeftDoorEast, CrimsonLeftDoorSouth, OpenCrimsonLeftDoorSouth, UpperCrimsonLeftDoorSouth, UpperOpenCrimsonLeftDoorSouth, CrimsonLeftDoorWest, OpenCrimsonLeftDoorWest, UpperCrimsonLeftDoorWest, UpperOpenCrimsonLeftDoorWest],
    WarpedDoorNorth = WoodDoor => [OpenWarpedDoorNorth, UpperWarpedDoorNorth, UpperOpenWarpedDoorNorth, WarpedDoorEast, OpenWarpedDoorEast, UpperWarpedDoorEast, UpperOpenWarpedDoorEast, WarpedDoorSouth, OpenWarpedDoorSouth, UpperWarpedDoorSouth, UpperOpenWarpedDoorSouth, WarpedDoorWest, OpenWarpedDoorWest, UpperWarpedDoorWest, UpperOpenWarpedDoorWest, WarpedLeftDoorNorth, OpenWarpedLeftDoorNorth, UpperWarpedLeftDoorNorth, UpperOpenWarpedLeftDoorNorth, WarpedLeftDoorEast, OpenWarpedLeftDoorEast, UpperWarpedLeftDoorEast, UpperOpenWarpedLeftDoorEast, WarpedLeftDoorSouth, OpenWarpedLeftDoorSouth, UpperWarpedLeftDoorSouth, UpperOpenWarpedLeftDoorSouth, WarpedLeftDoorWest, OpenWarpedLeftDoorWest, UpperWarpedLeftDoorWest, UpperOpenWarpedLeftDoorWest],
    BambooDoorNorth = WoodDoor => [OpenBambooDoorNorth, UpperBambooDoorNorth, UpperOpenBambooDoorNorth, BambooDoorEast, OpenBambooDoorEast, UpperBambooDoorEast, UpperOpenBambooDoorEast, BambooDoorSouth, OpenBambooDoorSouth, UpperBambooDoorSouth, UpperOpenBambooDoorSouth, BambooDoorWest, OpenBambooDoorWest, UpperBambooDoorWest, UpperOpenBambooDoorWest, BambooLeftDoorNorth, OpenBambooLeftDoorNorth, UpperBambooLeftDoorNorth, UpperOpenBambooLeftDoorNorth, BambooLeftDoorEast, OpenBambooLeftDoorEast, UpperBambooLeftDoorEast, UpperOpenBambooLeftDoorEast, BambooLeftDoorSouth, OpenBambooLeftDoorSouth, UpperBambooLeftDoorSouth, UpperOpenBambooLeftDoorSouth, BambooLeftDoorWest, OpenBambooLeftDoorWest, UpperBambooLeftDoorWest, UpperOpenBambooLeftDoorWest],
    UpperOakTrapdoorNorth = Trapdoor => [UpperOpenOakTrapdoorNorth, UpperOakTrapdoorEast, UpperOpenOakTrapdoorEast, UpperOakTrapdoorSouth, UpperOpenOakTrapdoorSouth, UpperOakTrapdoorWest, UpperOpenOakTrapdoorWest, WetOakTrapdoorNorth, WetOpenOakTrapdoorNorth, WetOakTrapdoorEast, WetOpenOakTrapdoorEast, WetOakTrapdoorSouth, WetOpenOakTrapdoorSouth, WetOakTrapdoorWest, WetOpenOakTrapdoorWest, WetUpperOakTrapdoorNorth, WetUpperOpenOakTrapdoorNorth, WetUpperOakTrapdoorEast, WetUpperOpenOakTrapdoorEast, WetUpperOakTrapdoorSouth, WetUpperOpenOakTrapdoorSouth, WetUpperOakTrapdoorWest, WetUpperOpenOakTrapdoorWest],
    SpruceTrapdoorNorth = Trapdoor => [OpenSpruceTrapdoorNorth, SpruceTrapdoorEast, OpenSpruceTrapdoorEast, SpruceTrapdoorSouth, OpenSpruceTrapdoorSouth, SpruceTrapdoorWest, OpenSpruceTrapdoorWest, UpperSpruceTrapdoorNorth, UpperOpenSpruceTrapdoorNorth, UpperSpruceTrapdoorEast, UpperOpenSpruceTrapdoorEast, UpperSpruceTrapdoorSouth, UpperOpenSpruceTrapdoorSouth, UpperSpruceTrapdoorWest, UpperOpenSpruceTrapdoorWest, WetSpruceTrapdoorNorth, WetOpenSpruceTrapdoorNorth, WetSpruceTrapdoorEast, WetOpenSpruceTrapdoorEast, WetSpruceTrapdoorSouth, WetOpenSpruceTrapdoorSouth, WetSpruceTrapdoorWest, WetOpenSpruceTrapdoorWest, WetUpperSpruceTrapdoorNorth, WetUpperOpenSpruceTrapdoorNorth, WetUpperSpruceTrapdoorEast, WetUpperOpenSpruceTrapdoorEast, WetUpperSpruceTrapdoorSouth, WetUpperOpenSpruceTrapdoorSouth, WetUpperSpruceTrapdoorWest, WetUpperOpenSpruceTrapdoorWest],
    BirchTrapdoorNorth = Trapdoor => [OpenBirchTrapdoorNorth, BirchTrapdoorEast, OpenBirchTrapdoorEast, BirchTrapdoorSouth, OpenBirchTrapdoorSouth, BirchTrapdoorWest, OpenBirchTrapdoorWest, UpperBirchTrapdoorNorth, UpperOpenBirchTrapdoorNorth, UpperBirchTrapdoorEast, UpperOpenBirchTrapdoorEast, UpperBirchTrapdoorSouth, UpperOpenBirchTrapdoorSouth, UpperBirchTrapdoorWest, UpperOpenBirchTrapdoorWest, WetBirchTrapdoorNorth, WetOpenBirchTrapdoorNorth, WetBirchTrapdoorEast, WetOpenBirchTrapdoorEast, WetBirchTrapdoorSouth, WetOpenBirchTrapdoorSouth, WetBirchTrapdoorWest, WetOpenBirchTrapdoorWest, WetUpperBirchTrapdoorNorth, WetUpperOpenBirchTrapdoorNorth, WetUpperBirchTrapdoorEast, WetUpperOpenBirchTrapdoorEast, WetUpperBirchTrapdoorSouth, WetUpperOpenBirchTrapdoorSouth, WetUpperBirchTrapdoorWest, WetUpperOpenBirchTrapdoorWest],
    JungleTrapdoorNorth = Trapdoor => [OpenJungleTrapdoorNorth, JungleTrapdoorEast, OpenJungleTrapdoorEast, JungleTrapdoorSouth, OpenJungleTrapdoorSouth, JungleTrapdoorWest, OpenJungleTrapdoorWest, UpperJungleTrapdoorNorth, UpperOpenJungleTrapdoorNorth, UpperJungleTrapdoorEast, UpperOpenJungleTrapdoorEast, UpperJungleTrapdoorSouth, UpperOpenJungleTrapdoorSouth, UpperJungleTrapdoorWest, UpperOpenJungleTrapdoorWest, WetJungleTrapdoorNorth, WetOpenJungleTrapdoorNorth, WetJungleTrapdoorEast, WetOpenJungleTrapdoorEast, WetJungleTrapdoorSouth, WetOpenJungleTrapdoorSouth, WetJungleTrapdoorWest, WetOpenJungleTrapdoorWest, WetUpperJungleTrapdoorNorth, WetUpperOpenJungleTrapdoorNorth, WetUpperJungleTrapdoorEast, WetUpperOpenJungleTrapdoorEast, WetUpperJungleTrapdoorSouth, WetUpperOpenJungleTrapdoorSouth, WetUpperJungleTrapdoorWest, WetUpperOpenJungleTrapdoorWest],
    AcaciaTrapdoorNorth = Trapdoor => [OpenAcaciaTrapdoorNorth, AcaciaTrapdoorEast, OpenAcaciaTrapdoorEast, AcaciaTrapdoorSouth, OpenAcaciaTrapdoorSouth, AcaciaTrapdoorWest, OpenAcaciaTrapdoorWest, UpperAcaciaTrapdoorNorth, UpperOpenAcaciaTrapdoorNorth, UpperAcaciaTrapdoorEast, UpperOpenAcaciaTrapdoorEast, UpperAcaciaTrapdoorSouth, UpperOpenAcaciaTrapdoorSouth, UpperAcaciaTrapdoorWest, UpperOpenAcaciaTrapdoorWest, WetAcaciaTrapdoorNorth, WetOpenAcaciaTrapdoorNorth, WetAcaciaTrapdoorEast, WetOpenAcaciaTrapdoorEast, WetAcaciaTrapdoorSouth, WetOpenAcaciaTrapdoorSouth, WetAcaciaTrapdoorWest, WetOpenAcaciaTrapdoorWest, WetUpperAcaciaTrapdoorNorth, WetUpperOpenAcaciaTrapdoorNorth, WetUpperAcaciaTrapdoorEast, WetUpperOpenAcaciaTrapdoorEast, WetUpperAcaciaTrapdoorSouth, WetUpperOpenAcaciaTrapdoorSouth, WetUpperAcaciaTrapdoorWest, WetUpperOpenAcaciaTrapdoorWest],
    DarkOakTrapdoorNorth = Trapdoor => [OpenDarkOakTrapdoorNorth, DarkOakTrapdoorEast, OpenDarkOakTrapdoorEast, DarkOakTrapdoorSouth, OpenDarkOakTrapdoorSouth, DarkOakTrapdoorWest, OpenDarkOakTrapdoorWest, UpperDarkOakTrapdoorNorth, UpperOpenDarkOakTrapdoorNorth, UpperDarkOakTrapdoorEast, UpperOpenDarkOakTrapdoorEast, UpperDarkOakTrapdoorSouth, UpperOpenDarkOakTrapdoorSouth, UpperDarkOakTrapdoorWest, UpperOpenDarkOakTrapdoorWest, WetDarkOakTrapdoorNorth, WetOpenDarkOakTrapdoorNorth, WetDarkOakTrapdoorEast, WetOpenDarkOakTrapdoorEast, WetDarkOakTrapdoorSouth, WetOpenDarkOakTrapdoorSouth, WetDarkOakTrapdoorWest, WetOpenDarkOakTrapdoorWest, WetUpperDarkOakTrapdoorNorth, WetUpperOpenDarkOakTrapdoorNorth, WetUpperDarkOakTrapdoorEast, WetUpperOpenDarkOakTrapdoorEast, WetUpperDarkOakTrapdoorSouth, WetUpperOpenDarkOakTrapdoorSouth, WetUpperDarkOakTrapdoorWest, WetUpperOpenDarkOakTrapdoorWest],
    MangroveTrapdoorNorth = Trapdoor => [OpenMangroveTrapdoorNorth, MangroveTrapdoorEast, OpenMangroveTrapdoorEast, MangroveTrapdoorSouth, OpenMangroveTrapdoorSouth, MangroveTrapdoorWest, OpenMangroveTrapdoorWest, UpperMangroveTrapdoorNorth, UpperOpenMangroveTrapdoorNorth, UpperMangroveTrapdoorEast, UpperOpenMangroveTrapdoorEast, UpperMangroveTrapdoorSouth, UpperOpenMangroveTrapdoorSouth, UpperMangroveTrapdoorWest, UpperOpenMangroveTrapdoorWest, WetMangroveTrapdoorNorth, WetOpenMangroveTrapdoorNorth, WetMangroveTrapdoorEast, WetOpenMangroveTrapdoorEast, WetMangroveTrapdoorSouth, WetOpenMangroveTrapdoorSouth, WetMangroveTrapdoorWest, WetOpenMangroveTrapdoorWest, WetUpperMangroveTrapdoorNorth, WetUpperOpenMangroveTrapdoorNorth, WetUpperMangroveTrapdoorEast, WetUpperOpenMangroveTrapdoorEast, WetUpperMangroveTrapdoorSouth, WetUpperOpenMangroveTrapdoorSouth, WetUpperMangroveTrapdoorWest, WetUpperOpenMangroveTrapdoorWest],
    CherryTrapdoorNorth = Trapdoor => [OpenCherryTrapdoorNorth, CherryTrapdoorEast, OpenCherryTrapdoorEast, CherryTrapdoorSouth, OpenCherryTrapdoorSouth, CherryTrapdoorWest, OpenCherryTrapdoorWest, UpperCherryTrapdoorNorth, UpperOpenCherryTrapdoorNorth, UpperCherryTrapdoorEast, UpperOpenCherryTrapdoorEast, UpperCherryTrapdoorSouth, UpperOpenCherryTrapdoorSouth, UpperCherryTrapdoorWest, UpperOpenCherryTrapdoorWest, WetCherryTrapdoorNorth, WetOpenCherryTrapdoorNorth, WetCherryTrapdoorEast, WetOpenCherryTrapdoorEast, WetCherryTrapdoorSouth, WetOpenCherryTrapdoorSouth, WetCherryTrapdoorWest, WetOpenCherryTrapdoorWest, WetUpperCherryTrapdoorNorth, WetUpperOpenCherryTrapdoorNorth, WetUpperCherryTrapdoorEast, WetUpperOpenCherryTrapdoorEast, WetUpperCherryTrapdoorSouth, WetUpperOpenCherryTrapdoorSouth, WetUpperCherryTrapdoorWest, WetUpperOpenCherryTrapdoorWest],
    PaleOakTrapdoorNorth = Trapdoor => [OpenPaleOakTrapdoorNorth, PaleOakTrapdoorEast, OpenPaleOakTrapdoorEast, PaleOakTrapdoorSouth, OpenPaleOakTrapdoorSouth, PaleOakTrapdoorWest, OpenPaleOakTrapdoorWest, UpperPaleOakTrapdoorNorth, UpperOpenPaleOakTrapdoorNorth, UpperPaleOakTrapdoorEast, UpperOpenPaleOakTrapdoorEast, UpperPaleOakTrapdoorSouth, UpperOpenPaleOakTrapdoorSouth, UpperPaleOakTrapdoorWest, UpperOpenPaleOakTrapdoorWest, WetPaleOakTrapdoorNorth, WetOpenPaleOakTrapdoorNorth, WetPaleOakTrapdoorEast, WetOpenPaleOakTrapdoorEast, WetPaleOakTrapdoorSouth, WetOpenPaleOakTrapdoorSouth, WetPaleOakTrapdoorWest, WetOpenPaleOakTrapdoorWest, WetUpperPaleOakTrapdoorNorth, WetUpperOpenPaleOakTrapdoorNorth, WetUpperPaleOakTrapdoorEast, WetUpperOpenPaleOakTrapdoorEast, WetUpperPaleOakTrapdoorSouth, WetUpperOpenPaleOakTrapdoorSouth, WetUpperPaleOakTrapdoorWest, WetUpperOpenPaleOakTrapdoorWest],
    PoplarTrapdoorNorth = Trapdoor => [OpenPoplarTrapdoorNorth, PoplarTrapdoorEast, OpenPoplarTrapdoorEast, PoplarTrapdoorSouth, OpenPoplarTrapdoorSouth, PoplarTrapdoorWest, OpenPoplarTrapdoorWest, UpperPoplarTrapdoorNorth, UpperOpenPoplarTrapdoorNorth, UpperPoplarTrapdoorEast, UpperOpenPoplarTrapdoorEast, UpperPoplarTrapdoorSouth, UpperOpenPoplarTrapdoorSouth, UpperPoplarTrapdoorWest, UpperOpenPoplarTrapdoorWest, WetPoplarTrapdoorNorth, WetOpenPoplarTrapdoorNorth, WetPoplarTrapdoorEast, WetOpenPoplarTrapdoorEast, WetPoplarTrapdoorSouth, WetOpenPoplarTrapdoorSouth, WetPoplarTrapdoorWest, WetOpenPoplarTrapdoorWest, WetUpperPoplarTrapdoorNorth, WetUpperOpenPoplarTrapdoorNorth, WetUpperPoplarTrapdoorEast, WetUpperOpenPoplarTrapdoorEast, WetUpperPoplarTrapdoorSouth, WetUpperOpenPoplarTrapdoorSouth, WetUpperPoplarTrapdoorWest, WetUpperOpenPoplarTrapdoorWest],
    CrimsonTrapdoorNorth = Trapdoor => [OpenCrimsonTrapdoorNorth, CrimsonTrapdoorEast, OpenCrimsonTrapdoorEast, CrimsonTrapdoorSouth, OpenCrimsonTrapdoorSouth, CrimsonTrapdoorWest, OpenCrimsonTrapdoorWest, UpperCrimsonTrapdoorNorth, UpperOpenCrimsonTrapdoorNorth, UpperCrimsonTrapdoorEast, UpperOpenCrimsonTrapdoorEast, UpperCrimsonTrapdoorSouth, UpperOpenCrimsonTrapdoorSouth, UpperCrimsonTrapdoorWest, UpperOpenCrimsonTrapdoorWest, WetCrimsonTrapdoorNorth, WetOpenCrimsonTrapdoorNorth, WetCrimsonTrapdoorEast, WetOpenCrimsonTrapdoorEast, WetCrimsonTrapdoorSouth, WetOpenCrimsonTrapdoorSouth, WetCrimsonTrapdoorWest, WetOpenCrimsonTrapdoorWest, WetUpperCrimsonTrapdoorNorth, WetUpperOpenCrimsonTrapdoorNorth, WetUpperCrimsonTrapdoorEast, WetUpperOpenCrimsonTrapdoorEast, WetUpperCrimsonTrapdoorSouth, WetUpperOpenCrimsonTrapdoorSouth, WetUpperCrimsonTrapdoorWest, WetUpperOpenCrimsonTrapdoorWest],
    WarpedTrapdoorNorth = Trapdoor => [OpenWarpedTrapdoorNorth, WarpedTrapdoorEast, OpenWarpedTrapdoorEast, WarpedTrapdoorSouth, OpenWarpedTrapdoorSouth, WarpedTrapdoorWest, OpenWarpedTrapdoorWest, UpperWarpedTrapdoorNorth, UpperOpenWarpedTrapdoorNorth, UpperWarpedTrapdoorEast, UpperOpenWarpedTrapdoorEast, UpperWarpedTrapdoorSouth, UpperOpenWarpedTrapdoorSouth, UpperWarpedTrapdoorWest, UpperOpenWarpedTrapdoorWest, WetWarpedTrapdoorNorth, WetOpenWarpedTrapdoorNorth, WetWarpedTrapdoorEast, WetOpenWarpedTrapdoorEast, WetWarpedTrapdoorSouth, WetOpenWarpedTrapdoorSouth, WetWarpedTrapdoorWest, WetOpenWarpedTrapdoorWest, WetUpperWarpedTrapdoorNorth, WetUpperOpenWarpedTrapdoorNorth, WetUpperWarpedTrapdoorEast, WetUpperOpenWarpedTrapdoorEast, WetUpperWarpedTrapdoorSouth, WetUpperOpenWarpedTrapdoorSouth, WetUpperWarpedTrapdoorWest, WetUpperOpenWarpedTrapdoorWest],
    BambooTrapdoorNorth = Trapdoor => [OpenBambooTrapdoorNorth, BambooTrapdoorEast, OpenBambooTrapdoorEast, BambooTrapdoorSouth, OpenBambooTrapdoorSouth, BambooTrapdoorWest, OpenBambooTrapdoorWest, UpperBambooTrapdoorNorth, UpperOpenBambooTrapdoorNorth, UpperBambooTrapdoorEast, UpperOpenBambooTrapdoorEast, UpperBambooTrapdoorSouth, UpperOpenBambooTrapdoorSouth, UpperBambooTrapdoorWest, UpperOpenBambooTrapdoorWest, WetBambooTrapdoorNorth, WetOpenBambooTrapdoorNorth, WetBambooTrapdoorEast, WetOpenBambooTrapdoorEast, WetBambooTrapdoorSouth, WetOpenBambooTrapdoorSouth, WetBambooTrapdoorWest, WetOpenBambooTrapdoorWest, WetUpperBambooTrapdoorNorth, WetUpperOpenBambooTrapdoorNorth, WetUpperBambooTrapdoorEast, WetUpperOpenBambooTrapdoorEast, WetUpperBambooTrapdoorSouth, WetUpperOpenBambooTrapdoorSouth, WetUpperBambooTrapdoorWest, WetUpperOpenBambooTrapdoorWest],
    // The empty stand keeps 117. Bit order is left, middle, right.
    BrewLeft = BrewingStand => [BrewMiddle, BrewLeftMiddle, BrewRight, BrewLeftRight, BrewMiddleRight, BrewFull];

    // Buttons retain both the mounting face and look direction. Weighted plates store power.
    OakButton = 206 => [];
    DownOakButton = OakButton => [OakButtonFloorEast, DownOakButtonFloorEast, OakButtonFloorSouth, DownOakButtonFloorSouth, OakButtonFloorWest, DownOakButtonFloorWest, OakButtonWallNorth, DownOakButtonWallNorth, OakButtonWallEast, DownOakButtonWallEast, OakButtonWallSouth, DownOakButtonWallSouth, OakButtonWallWest, DownOakButtonWallWest, OakButtonCeilingNorth, DownOakButtonCeilingNorth, OakButtonCeilingEast, DownOakButtonCeilingEast, OakButtonCeilingSouth, DownOakButtonCeilingSouth, OakButtonCeilingWest, DownOakButtonCeilingWest],
    SpruceButton = OakButton => [DownSpruceButton, SpruceButtonFloorEast, DownSpruceButtonFloorEast, SpruceButtonFloorSouth, DownSpruceButtonFloorSouth, SpruceButtonFloorWest, DownSpruceButtonFloorWest, SpruceButtonWallNorth, DownSpruceButtonWallNorth, SpruceButtonWallEast, DownSpruceButtonWallEast, SpruceButtonWallSouth, DownSpruceButtonWallSouth, SpruceButtonWallWest, DownSpruceButtonWallWest, SpruceButtonCeilingNorth, DownSpruceButtonCeilingNorth, SpruceButtonCeilingEast, DownSpruceButtonCeilingEast, SpruceButtonCeilingSouth, DownSpruceButtonCeilingSouth, SpruceButtonCeilingWest, DownSpruceButtonCeilingWest],
    BirchButton = OakButton => [DownBirchButton, BirchButtonFloorEast, DownBirchButtonFloorEast, BirchButtonFloorSouth, DownBirchButtonFloorSouth, BirchButtonFloorWest, DownBirchButtonFloorWest, BirchButtonWallNorth, DownBirchButtonWallNorth, BirchButtonWallEast, DownBirchButtonWallEast, BirchButtonWallSouth, DownBirchButtonWallSouth, BirchButtonWallWest, DownBirchButtonWallWest, BirchButtonCeilingNorth, DownBirchButtonCeilingNorth, BirchButtonCeilingEast, DownBirchButtonCeilingEast, BirchButtonCeilingSouth, DownBirchButtonCeilingSouth, BirchButtonCeilingWest, DownBirchButtonCeilingWest],
    JungleButton = OakButton => [DownJungleButton, JungleButtonFloorEast, DownJungleButtonFloorEast, JungleButtonFloorSouth, DownJungleButtonFloorSouth, JungleButtonFloorWest, DownJungleButtonFloorWest, JungleButtonWallNorth, DownJungleButtonWallNorth, JungleButtonWallEast, DownJungleButtonWallEast, JungleButtonWallSouth, DownJungleButtonWallSouth, JungleButtonWallWest, DownJungleButtonWallWest, JungleButtonCeilingNorth, DownJungleButtonCeilingNorth, JungleButtonCeilingEast, DownJungleButtonCeilingEast, JungleButtonCeilingSouth, DownJungleButtonCeilingSouth, JungleButtonCeilingWest, DownJungleButtonCeilingWest],
    AcaciaButton = OakButton => [DownAcaciaButton, AcaciaButtonFloorEast, DownAcaciaButtonFloorEast, AcaciaButtonFloorSouth, DownAcaciaButtonFloorSouth, AcaciaButtonFloorWest, DownAcaciaButtonFloorWest, AcaciaButtonWallNorth, DownAcaciaButtonWallNorth, AcaciaButtonWallEast, DownAcaciaButtonWallEast, AcaciaButtonWallSouth, DownAcaciaButtonWallSouth, AcaciaButtonWallWest, DownAcaciaButtonWallWest, AcaciaButtonCeilingNorth, DownAcaciaButtonCeilingNorth, AcaciaButtonCeilingEast, DownAcaciaButtonCeilingEast, AcaciaButtonCeilingSouth, DownAcaciaButtonCeilingSouth, AcaciaButtonCeilingWest, DownAcaciaButtonCeilingWest],
    DarkOakButton = OakButton => [DownDarkOakButton, DarkOakButtonFloorEast, DownDarkOakButtonFloorEast, DarkOakButtonFloorSouth, DownDarkOakButtonFloorSouth, DarkOakButtonFloorWest, DownDarkOakButtonFloorWest, DarkOakButtonWallNorth, DownDarkOakButtonWallNorth, DarkOakButtonWallEast, DownDarkOakButtonWallEast, DarkOakButtonWallSouth, DownDarkOakButtonWallSouth, DarkOakButtonWallWest, DownDarkOakButtonWallWest, DarkOakButtonCeilingNorth, DownDarkOakButtonCeilingNorth, DarkOakButtonCeilingEast, DownDarkOakButtonCeilingEast, DarkOakButtonCeilingSouth, DownDarkOakButtonCeilingSouth, DarkOakButtonCeilingWest, DownDarkOakButtonCeilingWest],
    MangroveButton = OakButton => [DownMangroveButton, MangroveButtonFloorEast, DownMangroveButtonFloorEast, MangroveButtonFloorSouth, DownMangroveButtonFloorSouth, MangroveButtonFloorWest, DownMangroveButtonFloorWest, MangroveButtonWallNorth, DownMangroveButtonWallNorth, MangroveButtonWallEast, DownMangroveButtonWallEast, MangroveButtonWallSouth, DownMangroveButtonWallSouth, MangroveButtonWallWest, DownMangroveButtonWallWest, MangroveButtonCeilingNorth, DownMangroveButtonCeilingNorth, MangroveButtonCeilingEast, DownMangroveButtonCeilingEast, MangroveButtonCeilingSouth, DownMangroveButtonCeilingSouth, MangroveButtonCeilingWest, DownMangroveButtonCeilingWest],
    CherryButton = OakButton => [DownCherryButton, CherryButtonFloorEast, DownCherryButtonFloorEast, CherryButtonFloorSouth, DownCherryButtonFloorSouth, CherryButtonFloorWest, DownCherryButtonFloorWest, CherryButtonWallNorth, DownCherryButtonWallNorth, CherryButtonWallEast, DownCherryButtonWallEast, CherryButtonWallSouth, DownCherryButtonWallSouth, CherryButtonWallWest, DownCherryButtonWallWest, CherryButtonCeilingNorth, DownCherryButtonCeilingNorth, CherryButtonCeilingEast, DownCherryButtonCeilingEast, CherryButtonCeilingSouth, DownCherryButtonCeilingSouth, CherryButtonCeilingWest, DownCherryButtonCeilingWest],
    PaleOakButton = OakButton => [DownPaleOakButton, PaleOakButtonFloorEast, DownPaleOakButtonFloorEast, PaleOakButtonFloorSouth, DownPaleOakButtonFloorSouth, PaleOakButtonFloorWest, DownPaleOakButtonFloorWest, PaleOakButtonWallNorth, DownPaleOakButtonWallNorth, PaleOakButtonWallEast, DownPaleOakButtonWallEast, PaleOakButtonWallSouth, DownPaleOakButtonWallSouth, PaleOakButtonWallWest, DownPaleOakButtonWallWest, PaleOakButtonCeilingNorth, DownPaleOakButtonCeilingNorth, PaleOakButtonCeilingEast, DownPaleOakButtonCeilingEast, PaleOakButtonCeilingSouth, DownPaleOakButtonCeilingSouth, PaleOakButtonCeilingWest, DownPaleOakButtonCeilingWest],
    PoplarButton = OakButton => [DownPoplarButton, PoplarButtonFloorEast, DownPoplarButtonFloorEast, PoplarButtonFloorSouth, DownPoplarButtonFloorSouth, PoplarButtonFloorWest, DownPoplarButtonFloorWest, PoplarButtonWallNorth, DownPoplarButtonWallNorth, PoplarButtonWallEast, DownPoplarButtonWallEast, PoplarButtonWallSouth, DownPoplarButtonWallSouth, PoplarButtonWallWest, DownPoplarButtonWallWest, PoplarButtonCeilingNorth, DownPoplarButtonCeilingNorth, PoplarButtonCeilingEast, DownPoplarButtonCeilingEast, PoplarButtonCeilingSouth, DownPoplarButtonCeilingSouth, PoplarButtonCeilingWest, DownPoplarButtonCeilingWest],
    CrimsonButton = OakButton => [DownCrimsonButton, CrimsonButtonFloorEast, DownCrimsonButtonFloorEast, CrimsonButtonFloorSouth, DownCrimsonButtonFloorSouth, CrimsonButtonFloorWest, DownCrimsonButtonFloorWest, CrimsonButtonWallNorth, DownCrimsonButtonWallNorth, CrimsonButtonWallEast, DownCrimsonButtonWallEast, CrimsonButtonWallSouth, DownCrimsonButtonWallSouth, CrimsonButtonWallWest, DownCrimsonButtonWallWest, CrimsonButtonCeilingNorth, DownCrimsonButtonCeilingNorth, CrimsonButtonCeilingEast, DownCrimsonButtonCeilingEast, CrimsonButtonCeilingSouth, DownCrimsonButtonCeilingSouth, CrimsonButtonCeilingWest, DownCrimsonButtonCeilingWest],
    WarpedButton = OakButton => [DownWarpedButton, WarpedButtonFloorEast, DownWarpedButtonFloorEast, WarpedButtonFloorSouth, DownWarpedButtonFloorSouth, WarpedButtonFloorWest, DownWarpedButtonFloorWest, WarpedButtonWallNorth, DownWarpedButtonWallNorth, WarpedButtonWallEast, DownWarpedButtonWallEast, WarpedButtonWallSouth, DownWarpedButtonWallSouth, WarpedButtonWallWest, DownWarpedButtonWallWest, WarpedButtonCeilingNorth, DownWarpedButtonCeilingNorth, WarpedButtonCeilingEast, DownWarpedButtonCeilingEast, WarpedButtonCeilingSouth, DownWarpedButtonCeilingSouth, WarpedButtonCeilingWest, DownWarpedButtonCeilingWest],
    BambooButton = OakButton => [DownBambooButton, BambooButtonFloorEast, DownBambooButtonFloorEast, BambooButtonFloorSouth, DownBambooButtonFloorSouth, BambooButtonFloorWest, DownBambooButtonFloorWest, BambooButtonWallNorth, DownBambooButtonWallNorth, BambooButtonWallEast, DownBambooButtonWallEast, BambooButtonWallSouth, DownBambooButtonWallSouth, BambooButtonWallWest, DownBambooButtonWallWest, BambooButtonCeilingNorth, DownBambooButtonCeilingNorth, BambooButtonCeilingEast, DownBambooButtonCeilingEast, BambooButtonCeilingSouth, DownBambooButtonCeilingSouth, BambooButtonCeilingWest, DownBambooButtonCeilingWest],
    SprucePressurePlate = WoodPlate => [DownSprucePressurePlate],
    BirchPressurePlate = WoodPlate => [DownBirchPressurePlate],
    JunglePressurePlate = WoodPlate => [DownJunglePressurePlate],
    AcaciaPressurePlate = WoodPlate => [DownAcaciaPressurePlate],
    DarkOakPressurePlate = WoodPlate => [DownDarkOakPressurePlate],
    MangrovePressurePlate = WoodPlate => [DownMangrovePressurePlate],
    CherryPressurePlate = WoodPlate => [DownCherryPressurePlate],
    PaleOakPressurePlate = WoodPlate => [DownPaleOakPressurePlate],
    PoplarPressurePlate = WoodPlate => [DownPoplarPressurePlate],
    CrimsonPressurePlate = WoodPlate => [DownCrimsonPressurePlate],
    WarpedPressurePlate = WoodPlate => [DownWarpedPressurePlate],
    BambooPressurePlate = WoodPlate => [DownBambooPressurePlate];
    LightWeightedPressurePlate = 207 => [];
    LightWeightedPressurePlate1 = LightWeightedPressurePlate => [LightWeightedPressurePlate2, LightWeightedPressurePlate3, LightWeightedPressurePlate4, LightWeightedPressurePlate5, LightWeightedPressurePlate6, LightWeightedPressurePlate7, LightWeightedPressurePlate8, LightWeightedPressurePlate9, LightWeightedPressurePlate10, LightWeightedPressurePlate11, LightWeightedPressurePlate12, LightWeightedPressurePlate13, LightWeightedPressurePlate14, LightWeightedPressurePlate15];
    HeavyWeightedPressurePlate = 208 => [];
    HeavyWeightedPressurePlate1 = HeavyWeightedPressurePlate => [HeavyWeightedPressurePlate2, HeavyWeightedPressurePlate3, HeavyWeightedPressurePlate4, HeavyWeightedPressurePlate5, HeavyWeightedPressurePlate6, HeavyWeightedPressurePlate7, HeavyWeightedPressurePlate8, HeavyWeightedPressurePlate9, HeavyWeightedPressurePlate10, HeavyWeightedPressurePlate11, HeavyWeightedPressurePlate12, HeavyWeightedPressurePlate13, HeavyWeightedPressurePlate14, HeavyWeightedPressurePlate15];
    // Soil, undergrowth and cave plants.
    RootedDirt = 182 => [],
    CoarseDirt = 183 => [],
    Podzol = 184 => [],
    DirtPath = 185 => [],
    MossBlock = 186 => [],
    PaleMossBlock = 187 => [],
    MossCarpet = 188 => [],
    PaleMossCarpet = 189 => [],
    PaleHangingMoss = 190 => [],
    Azalea = 191 => [],
    FloweringAzalea = 192 => [],
    AzaleaLeaves = 193 => [],
    FloweringAzaleaLeaves = 194 => [],
    HangingRoots = 195 => [],
    SporeBlossom = 196 => [],
    Bush = 197 => [],
    LeafLitter = 198 => [],
    CaveVines = 199 => [],
    SmallDripleaf = 200 => [],
    BigDripleaf = 201 => [];
    PaleMossFringe = PaleMossCarpet => [],
    PaleHangingMossPlant = PaleHangingMoss => [],
    PlacedAzaleaLeaves = AzaleaLeaves => [WetAzaleaLeaves, WetPlacedAzaleaLeaves],
    PlacedFloweringAzaleaLeaves = FloweringAzaleaLeaves => [WetFloweringAzaleaLeaves, WetPlacedFloweringAzaleaLeaves],
    WetHangingRoots = HangingRoots => [],
    LeafLitterEast = LeafLitter => [
        LeafLitterSouth, LeafLitterWest, LeafLitterTwo, LeafLitterTwoEast,
        LeafLitterTwoSouth, LeafLitterTwoWest, LeafLitterThree, LeafLitterThreeEast,
        LeafLitterThreeSouth, LeafLitterThreeWest, LeafLitterFour, LeafLitterFourEast,
        LeafLitterFourSouth, LeafLitterFourWest
    ],
    CaveVines1 = CaveVines => [
        CaveVines2, CaveVines3, CaveVines4, CaveVines5,
        CaveVines6, CaveVines7, CaveVines8, CaveVines9,
        CaveVines10, CaveVines11, CaveVines12, CaveVines13,
        CaveVines14, CaveVines15, CaveVines16, CaveVines17,
        CaveVines18, CaveVines19, CaveVines20, CaveVines21,
        CaveVines22, CaveVines23, CaveVines24, CaveVines25,
        CaveVinesPlant, FruitCaveVines, FruitCaveVines1, FruitCaveVines2,
        FruitCaveVines3, FruitCaveVines4, FruitCaveVines5, FruitCaveVines6,
        FruitCaveVines7, FruitCaveVines8, FruitCaveVines9, FruitCaveVines10,
        FruitCaveVines11, FruitCaveVines12, FruitCaveVines13, FruitCaveVines14,
        FruitCaveVines15, FruitCaveVines16, FruitCaveVines17, FruitCaveVines18,
        FruitCaveVines19, FruitCaveVines20, FruitCaveVines21, FruitCaveVines22,
        FruitCaveVines23, FruitCaveVines24, FruitCaveVines25, FruitCaveVinesPlant
    ],
    SmallDripleafEast = SmallDripleaf => [
        SmallDripleafSouth, SmallDripleafWest, UpperSmallDripleaf, UpperSmallDripleafEast,
        UpperSmallDripleafSouth, UpperSmallDripleafWest, WetSmallDripleaf, WetSmallDripleafEast,
        WetSmallDripleafSouth, WetSmallDripleafWest, WetUpperSmallDripleaf, WetUpperSmallDripleafEast,
        WetUpperSmallDripleafSouth, WetUpperSmallDripleafWest
    ],
    BigDripleafEast = BigDripleaf => [
        BigDripleafSouth, BigDripleafWest, BigDripleafUnstable, BigDripleafUnstableEast,
        BigDripleafUnstableSouth, BigDripleafUnstableWest, BigDripleafPartial, BigDripleafPartialEast,
        BigDripleafPartialSouth, BigDripleafPartialWest, BigDripleafFull, BigDripleafFullEast,
        BigDripleafFullSouth, BigDripleafFullWest, BigDripleafStem, BigDripleafStemEast,
        BigDripleafStemSouth, BigDripleafStemWest, WetBigDripleaf, WetBigDripleafEast,
        WetBigDripleafSouth, WetBigDripleafWest, WetBigDripleafUnstable, WetBigDripleafUnstableEast,
        WetBigDripleafUnstableSouth, WetBigDripleafUnstableWest, WetBigDripleafPartial, WetBigDripleafPartialEast,
        WetBigDripleafPartialSouth, WetBigDripleafPartialWest, WetBigDripleafFull, WetBigDripleafFullEast,
        WetBigDripleafFullSouth, WetBigDripleafFullWest, WetBigDripleafStem, WetBigDripleafStemEast,
        WetBigDripleafStemSouth, WetBigDripleafStemWest
    ];

    Hopper = 210 => [];
    HopperNorth = Hopper => [HopperSouth, HopperWest, HopperEast,
        DisabledHopper, DisabledHopperNorth, DisabledHopperSouth, DisabledHopperWest, DisabledHopperEast];

    ActivatorRail = 211 => [];
    ActivatorRailEastWest = ActivatorRail => [
        ActivatorRailUpEast, ActivatorRailUpWest, ActivatorRailUpSouth,
        ActivatorRailUpNorth, ActiveActivatorRail, ActiveActivatorRailEastWest,
        ActiveActivatorRailUpEast, ActiveActivatorRailUpWest, ActiveActivatorRailUpSouth,
        ActiveActivatorRailUpNorth, WetActivatorRail, WetActivatorRailEastWest,
        WetActivatorRailUpEast, WetActivatorRailUpWest, WetActivatorRailUpSouth,
        WetActivatorRailUpNorth, WetActiveActivatorRail, WetActiveActivatorRailEastWest,
        WetActiveActivatorRailUpEast, WetActiveActivatorRailUpWest, WetActiveActivatorRailUpSouth,
        WetActiveActivatorRailUpNorth
    ];
} {
    TubeCoral = 215 => [
        BrainCoral, BubbleCoral, FireCoral,
        HornCoral, DeadTubeCoral, DeadBrainCoral,
        DeadBubbleCoral, DeadFireCoral, DeadHornCoral
    ],
    TubeCoralBlock = 216 => [
        BrainCoralBlock, BubbleCoralBlock, FireCoralBlock,
        HornCoralBlock, DeadTubeCoralBlock, DeadBrainCoralBlock,
        DeadBubbleCoralBlock, DeadFireCoralBlock, DeadHornCoralBlock
    ],
    TubeCoralFan = 217 => [
        BrainCoralFan, BubbleCoralFan, FireCoralFan,
        HornCoralFan, DeadTubeCoralFan, DeadBrainCoralFan,
        DeadBubbleCoralFan, DeadFireCoralFan, DeadHornCoralFan
    ];
    WetTubeCoral = TubeCoral => [
        WetBrainCoral, WetBubbleCoral, WetFireCoral,
        WetHornCoral, WetDeadTubeCoral, WetDeadBrainCoral,
        WetDeadBubbleCoral, WetDeadFireCoral, WetDeadHornCoral
    ],
    WetTubeCoralFan = TubeCoralFan => [
        WetBrainCoralFan, WetBubbleCoralFan, WetFireCoralFan,
        WetHornCoralFan, WetDeadTubeCoralFan, WetDeadBrainCoralFan,
        WetDeadBubbleCoralFan, WetDeadFireCoralFan, WetDeadHornCoralFan
    ],
    TubeCoralWallFanNorth = TubeCoralFan => [
        BrainCoralWallFanNorth, BubbleCoralWallFanNorth, FireCoralWallFanNorth,
        HornCoralWallFanNorth, DeadTubeCoralWallFanNorth, DeadBrainCoralWallFanNorth,
        DeadBubbleCoralWallFanNorth, DeadFireCoralWallFanNorth, DeadHornCoralWallFanNorth
    ],
    TubeCoralWallFanEast = TubeCoralFan => [
        BrainCoralWallFanEast, BubbleCoralWallFanEast, FireCoralWallFanEast,
        HornCoralWallFanEast, DeadTubeCoralWallFanEast, DeadBrainCoralWallFanEast,
        DeadBubbleCoralWallFanEast, DeadFireCoralWallFanEast, DeadHornCoralWallFanEast
    ],
    TubeCoralWallFanSouth = TubeCoralFan => [
        BrainCoralWallFanSouth, BubbleCoralWallFanSouth, FireCoralWallFanSouth,
        HornCoralWallFanSouth, DeadTubeCoralWallFanSouth, DeadBrainCoralWallFanSouth,
        DeadBubbleCoralWallFanSouth, DeadFireCoralWallFanSouth, DeadHornCoralWallFanSouth
    ],
    TubeCoralWallFanWest = TubeCoralFan => [
        BrainCoralWallFanWest, BubbleCoralWallFanWest, FireCoralWallFanWest,
        HornCoralWallFanWest, DeadTubeCoralWallFanWest, DeadBrainCoralWallFanWest,
        DeadBubbleCoralWallFanWest, DeadFireCoralWallFanWest, DeadHornCoralWallFanWest
    ],
    WetTubeCoralWallFanNorth = TubeCoralFan => [
        WetBrainCoralWallFanNorth, WetBubbleCoralWallFanNorth, WetFireCoralWallFanNorth,
        WetHornCoralWallFanNorth, WetDeadTubeCoralWallFanNorth, WetDeadBrainCoralWallFanNorth,
        WetDeadBubbleCoralWallFanNorth, WetDeadFireCoralWallFanNorth, WetDeadHornCoralWallFanNorth
    ],
    WetTubeCoralWallFanEast = TubeCoralFan => [
        WetBrainCoralWallFanEast, WetBubbleCoralWallFanEast, WetFireCoralWallFanEast,
        WetHornCoralWallFanEast, WetDeadTubeCoralWallFanEast, WetDeadBrainCoralWallFanEast,
        WetDeadBubbleCoralWallFanEast, WetDeadFireCoralWallFanEast, WetDeadHornCoralWallFanEast
    ],
    WetTubeCoralWallFanSouth = TubeCoralFan => [
        WetBrainCoralWallFanSouth, WetBubbleCoralWallFanSouth, WetFireCoralWallFanSouth,
        WetHornCoralWallFanSouth, WetDeadTubeCoralWallFanSouth, WetDeadBrainCoralWallFanSouth,
        WetDeadBubbleCoralWallFanSouth, WetDeadFireCoralWallFanSouth, WetDeadHornCoralWallFanSouth
    ],
    WetTubeCoralWallFanWest = TubeCoralFan => [
        WetBrainCoralWallFanWest, WetBubbleCoralWallFanWest, WetFireCoralWallFanWest,
        WetHornCoralWallFanWest, WetDeadTubeCoralWallFanWest, WetDeadBrainCoralWallFanWest,
        WetDeadBubbleCoralWallFanWest, WetDeadFireCoralWallFanWest, WetDeadHornCoralWallFanWest
    ];
    CopperOre = 218 => [DeepslateCopperOre, RawCopperBlock],
    CopperBlock = 219 => [ExposedCopper, WeatheredCopper, OxidizedCopper,
        WaxedCopperBlock, WaxedExposedCopper, WaxedWeatheredCopper, WaxedOxidizedCopper];
    ;

    CopperTorch = 223 => [];
    CopperWallTorchNorth = CopperTorch => [CopperWallTorchEast, CopperWallTorchSouth, CopperWallTorchWest];

    HoneycombBlock = 222 => [];
    ;

    // Stable rod order: water, signal, facing, wax, then oxidation.
    LightningRod = 221 => [
        ExposedLightningRod,
        WeatheredLightningRod,
        OxidizedLightningRod,
        WaxedLightningRod,
        WaxedExposedLightningRod,
        WaxedWeatheredLightningRod,
        WaxedOxidizedLightningRod];
    LightningRodDown = LightningRod => [
        ExposedLightningRodDown,
        WeatheredLightningRodDown,
        OxidizedLightningRodDown,
        WaxedLightningRodDown,
        WaxedExposedLightningRodDown,
        WaxedWeatheredLightningRodDown,
        WaxedOxidizedLightningRodDown],
    LightningRodNorth = LightningRod => [
        ExposedLightningRodNorth,
        WeatheredLightningRodNorth,
        OxidizedLightningRodNorth,
        WaxedLightningRodNorth,
        WaxedExposedLightningRodNorth,
        WaxedWeatheredLightningRodNorth,
        WaxedOxidizedLightningRodNorth],
    LightningRodEast = LightningRod => [
        ExposedLightningRodEast,
        WeatheredLightningRodEast,
        OxidizedLightningRodEast,
        WaxedLightningRodEast,
        WaxedExposedLightningRodEast,
        WaxedWeatheredLightningRodEast,
        WaxedOxidizedLightningRodEast],
    LightningRodSouth = LightningRod => [
        ExposedLightningRodSouth,
        WeatheredLightningRodSouth,
        OxidizedLightningRodSouth,
        WaxedLightningRodSouth,
        WaxedExposedLightningRodSouth,
        WaxedWeatheredLightningRodSouth,
        WaxedOxidizedLightningRodSouth],
    LightningRodWest = LightningRod => [
        ExposedLightningRodWest,
        WeatheredLightningRodWest,
        OxidizedLightningRodWest,
        WaxedLightningRodWest,
        WaxedExposedLightningRodWest,
        WaxedWeatheredLightningRodWest,
        WaxedOxidizedLightningRodWest],
    ChargedLightningRod = LightningRod => [
        ChargedExposedLightningRod,
        ChargedWeatheredLightningRod,
        ChargedOxidizedLightningRod,
        ChargedWaxedLightningRod,
        ChargedWaxedExposedLightningRod,
        ChargedWaxedWeatheredLightningRod,
        ChargedWaxedOxidizedLightningRod],
    ChargedLightningRodDown = LightningRod => [
        ChargedExposedLightningRodDown,
        ChargedWeatheredLightningRodDown,
        ChargedOxidizedLightningRodDown,
        ChargedWaxedLightningRodDown,
        ChargedWaxedExposedLightningRodDown,
        ChargedWaxedWeatheredLightningRodDown,
        ChargedWaxedOxidizedLightningRodDown],
    ChargedLightningRodNorth = LightningRod => [
        ChargedExposedLightningRodNorth,
        ChargedWeatheredLightningRodNorth,
        ChargedOxidizedLightningRodNorth,
        ChargedWaxedLightningRodNorth,
        ChargedWaxedExposedLightningRodNorth,
        ChargedWaxedWeatheredLightningRodNorth,
        ChargedWaxedOxidizedLightningRodNorth],
    ChargedLightningRodEast = LightningRod => [
        ChargedExposedLightningRodEast,
        ChargedWeatheredLightningRodEast,
        ChargedOxidizedLightningRodEast,
        ChargedWaxedLightningRodEast,
        ChargedWaxedExposedLightningRodEast,
        ChargedWaxedWeatheredLightningRodEast,
        ChargedWaxedOxidizedLightningRodEast],
    ChargedLightningRodSouth = LightningRod => [
        ChargedExposedLightningRodSouth,
        ChargedWeatheredLightningRodSouth,
        ChargedOxidizedLightningRodSouth,
        ChargedWaxedLightningRodSouth,
        ChargedWaxedExposedLightningRodSouth,
        ChargedWaxedWeatheredLightningRodSouth,
        ChargedWaxedOxidizedLightningRodSouth],
    ChargedLightningRodWest = LightningRod => [
        ChargedExposedLightningRodWest,
        ChargedWeatheredLightningRodWest,
        ChargedOxidizedLightningRodWest,
        ChargedWaxedLightningRodWest,
        ChargedWaxedExposedLightningRodWest,
        ChargedWaxedWeatheredLightningRodWest,
        ChargedWaxedOxidizedLightningRodWest],
    WetLightningRod = LightningRod => [
        WetExposedLightningRod,
        WetWeatheredLightningRod,
        WetOxidizedLightningRod,
        WetWaxedLightningRod,
        WetWaxedExposedLightningRod,
        WetWaxedWeatheredLightningRod,
        WetWaxedOxidizedLightningRod],
    WetLightningRodDown = LightningRod => [
        WetExposedLightningRodDown,
        WetWeatheredLightningRodDown,
        WetOxidizedLightningRodDown,
        WetWaxedLightningRodDown,
        WetWaxedExposedLightningRodDown,
        WetWaxedWeatheredLightningRodDown,
        WetWaxedOxidizedLightningRodDown],
    WetLightningRodNorth = LightningRod => [
        WetExposedLightningRodNorth,
        WetWeatheredLightningRodNorth,
        WetOxidizedLightningRodNorth,
        WetWaxedLightningRodNorth,
        WetWaxedExposedLightningRodNorth,
        WetWaxedWeatheredLightningRodNorth,
        WetWaxedOxidizedLightningRodNorth],
    WetLightningRodEast = LightningRod => [
        WetExposedLightningRodEast,
        WetWeatheredLightningRodEast,
        WetOxidizedLightningRodEast,
        WetWaxedLightningRodEast,
        WetWaxedExposedLightningRodEast,
        WetWaxedWeatheredLightningRodEast,
        WetWaxedOxidizedLightningRodEast],
    WetLightningRodSouth = LightningRod => [
        WetExposedLightningRodSouth,
        WetWeatheredLightningRodSouth,
        WetOxidizedLightningRodSouth,
        WetWaxedLightningRodSouth,
        WetWaxedExposedLightningRodSouth,
        WetWaxedWeatheredLightningRodSouth,
        WetWaxedOxidizedLightningRodSouth],
    WetLightningRodWest = LightningRod => [
        WetExposedLightningRodWest,
        WetWeatheredLightningRodWest,
        WetOxidizedLightningRodWest,
        WetWaxedLightningRodWest,
        WetWaxedExposedLightningRodWest,
        WetWaxedWeatheredLightningRodWest,
        WetWaxedOxidizedLightningRodWest],
    WetChargedLightningRod = LightningRod => [
        WetChargedExposedLightningRod,
        WetChargedWeatheredLightningRod,
        WetChargedOxidizedLightningRod,
        WetChargedWaxedLightningRod,
        WetChargedWaxedExposedLightningRod,
        WetChargedWaxedWeatheredLightningRod,
        WetChargedWaxedOxidizedLightningRod],
    WetChargedLightningRodDown = LightningRod => [
        WetChargedExposedLightningRodDown,
        WetChargedWeatheredLightningRodDown,
        WetChargedOxidizedLightningRodDown,
        WetChargedWaxedLightningRodDown,
        WetChargedWaxedExposedLightningRodDown,
        WetChargedWaxedWeatheredLightningRodDown,
        WetChargedWaxedOxidizedLightningRodDown],
    WetChargedLightningRodNorth = LightningRod => [
        WetChargedExposedLightningRodNorth,
        WetChargedWeatheredLightningRodNorth,
        WetChargedOxidizedLightningRodNorth,
        WetChargedWaxedLightningRodNorth,
        WetChargedWaxedExposedLightningRodNorth,
        WetChargedWaxedWeatheredLightningRodNorth,
        WetChargedWaxedOxidizedLightningRodNorth],
    WetChargedLightningRodEast = LightningRod => [
        WetChargedExposedLightningRodEast,
        WetChargedWeatheredLightningRodEast,
        WetChargedOxidizedLightningRodEast,
        WetChargedWaxedLightningRodEast,
        WetChargedWaxedExposedLightningRodEast,
        WetChargedWaxedWeatheredLightningRodEast,
        WetChargedWaxedOxidizedLightningRodEast],
    WetChargedLightningRodSouth = LightningRod => [
        WetChargedExposedLightningRodSouth,
        WetChargedWeatheredLightningRodSouth,
        WetChargedOxidizedLightningRodSouth,
        WetChargedWaxedLightningRodSouth,
        WetChargedWaxedExposedLightningRodSouth,
        WetChargedWaxedWeatheredLightningRodSouth,
        WetChargedWaxedOxidizedLightningRodSouth],
    WetChargedLightningRodWest = LightningRod => [
        WetChargedExposedLightningRodWest,
        WetChargedWeatheredLightningRodWest,
        WetChargedOxidizedLightningRodWest,
        WetChargedWaxedLightningRodWest,
        WetChargedWaxedExposedLightningRodWest,
        WetChargedWaxedWeatheredLightningRodWest,
        WetChargedWaxedOxidizedLightningRodWest];

    // Cut and chiseled each repeat the eight copper finishes in stack order.
    CutCopper = 220 => [
        ExposedCutCopper,
        WeatheredCutCopper,
        OxidizedCutCopper,
        WaxedCutCopper,
        WaxedExposedCutCopper,
        WaxedWeatheredCutCopper,
        WaxedOxidizedCutCopper,
        ChiseledCopper,
        ExposedChiseledCopper,
        WeatheredChiseledCopper,
        OxidizedChiseledCopper,
        WaxedChiseledCopper,
        WaxedExposedChiseledCopper,
        WaxedWeatheredChiseledCopper,
        WaxedOxidizedChiseledCopper];
    ;

    // Eight matching finishes per shape. A wet double slab has no ordinary item or placement.
    CutCopperSlab = 224 => [
        ExposedCutCopperSlab,
        WeatheredCutCopperSlab,
        OxidizedCutCopperSlab,
        WaxedCutCopperSlab,
        WaxedExposedCutCopperSlab,
        WaxedWeatheredCutCopperSlab,
        WaxedOxidizedCutCopperSlab],
    CutCopperStairs = 225 => [
        ExposedCutCopperStairs,
        WeatheredCutCopperStairs,
        OxidizedCutCopperStairs,
        WaxedCutCopperStairs,
        WaxedExposedCutCopperStairs,
        WaxedWeatheredCutCopperStairs,
        WaxedOxidizedCutCopperStairs];
    UpperCutCopperSlab = CutCopperSlab => [
        DoubleCutCopperSlab,
        WetCutCopperSlab,
        WetUpperCutCopperSlab],
    UpperExposedCutCopperSlab = ExposedCutCopperSlab => [
        DoubleExposedCutCopperSlab,
        WetExposedCutCopperSlab,
        WetUpperExposedCutCopperSlab],
    UpperWeatheredCutCopperSlab = WeatheredCutCopperSlab => [
        DoubleWeatheredCutCopperSlab,
        WetWeatheredCutCopperSlab,
        WetUpperWeatheredCutCopperSlab],
    UpperOxidizedCutCopperSlab = OxidizedCutCopperSlab => [
        DoubleOxidizedCutCopperSlab,
        WetOxidizedCutCopperSlab,
        WetUpperOxidizedCutCopperSlab],
    UpperWaxedCutCopperSlab = WaxedCutCopperSlab => [
        DoubleWaxedCutCopperSlab,
        WetWaxedCutCopperSlab,
        WetUpperWaxedCutCopperSlab],
    UpperWaxedExposedCutCopperSlab = WaxedExposedCutCopperSlab => [
        DoubleWaxedExposedCutCopperSlab,
        WetWaxedExposedCutCopperSlab,
        WetUpperWaxedExposedCutCopperSlab],
    UpperWaxedWeatheredCutCopperSlab = WaxedWeatheredCutCopperSlab => [
        DoubleWaxedWeatheredCutCopperSlab,
        WetWaxedWeatheredCutCopperSlab,
        WetUpperWaxedWeatheredCutCopperSlab],
    UpperWaxedOxidizedCutCopperSlab = WaxedOxidizedCutCopperSlab => [
        DoubleWaxedOxidizedCutCopperSlab,
        WetWaxedOxidizedCutCopperSlab,
        WetUpperWaxedOxidizedCutCopperSlab],
    CutCopperStairsNorth = CutCopperStairs => [
        CutCopperStairsEast,
        CutCopperStairsWest,
        UpperCutCopperStairs,
        UpperCutCopperStairsNorth,
        UpperCutCopperStairsEast,
        UpperCutCopperStairsWest,
        WetCutCopperStairs,
        WetCutCopperStairsNorth,
        WetCutCopperStairsEast,
        WetCutCopperStairsWest,
        WetUpperCutCopperStairs,
        WetUpperCutCopperStairsNorth,
        WetUpperCutCopperStairsEast,
        WetUpperCutCopperStairsWest],
    ExposedCutCopperStairsNorth = ExposedCutCopperStairs => [
        ExposedCutCopperStairsEast,
        ExposedCutCopperStairsWest,
        UpperExposedCutCopperStairs,
        UpperExposedCutCopperStairsNorth,
        UpperExposedCutCopperStairsEast,
        UpperExposedCutCopperStairsWest,
        WetExposedCutCopperStairs,
        WetExposedCutCopperStairsNorth,
        WetExposedCutCopperStairsEast,
        WetExposedCutCopperStairsWest,
        WetUpperExposedCutCopperStairs,
        WetUpperExposedCutCopperStairsNorth,
        WetUpperExposedCutCopperStairsEast,
        WetUpperExposedCutCopperStairsWest],
    WeatheredCutCopperStairsNorth = WeatheredCutCopperStairs => [
        WeatheredCutCopperStairsEast,
        WeatheredCutCopperStairsWest,
        UpperWeatheredCutCopperStairs,
        UpperWeatheredCutCopperStairsNorth,
        UpperWeatheredCutCopperStairsEast,
        UpperWeatheredCutCopperStairsWest,
        WetWeatheredCutCopperStairs,
        WetWeatheredCutCopperStairsNorth,
        WetWeatheredCutCopperStairsEast,
        WetWeatheredCutCopperStairsWest,
        WetUpperWeatheredCutCopperStairs,
        WetUpperWeatheredCutCopperStairsNorth,
        WetUpperWeatheredCutCopperStairsEast,
        WetUpperWeatheredCutCopperStairsWest],
    OxidizedCutCopperStairsNorth = OxidizedCutCopperStairs => [
        OxidizedCutCopperStairsEast,
        OxidizedCutCopperStairsWest,
        UpperOxidizedCutCopperStairs,
        UpperOxidizedCutCopperStairsNorth,
        UpperOxidizedCutCopperStairsEast,
        UpperOxidizedCutCopperStairsWest,
        WetOxidizedCutCopperStairs,
        WetOxidizedCutCopperStairsNorth,
        WetOxidizedCutCopperStairsEast,
        WetOxidizedCutCopperStairsWest,
        WetUpperOxidizedCutCopperStairs,
        WetUpperOxidizedCutCopperStairsNorth,
        WetUpperOxidizedCutCopperStairsEast,
        WetUpperOxidizedCutCopperStairsWest],
    WaxedCutCopperStairsNorth = WaxedCutCopperStairs => [
        WaxedCutCopperStairsEast,
        WaxedCutCopperStairsWest,
        UpperWaxedCutCopperStairs,
        UpperWaxedCutCopperStairsNorth,
        UpperWaxedCutCopperStairsEast,
        UpperWaxedCutCopperStairsWest,
        WetWaxedCutCopperStairs,
        WetWaxedCutCopperStairsNorth,
        WetWaxedCutCopperStairsEast,
        WetWaxedCutCopperStairsWest,
        WetUpperWaxedCutCopperStairs,
        WetUpperWaxedCutCopperStairsNorth,
        WetUpperWaxedCutCopperStairsEast,
        WetUpperWaxedCutCopperStairsWest],
    WaxedExposedCutCopperStairsNorth = WaxedExposedCutCopperStairs => [
        WaxedExposedCutCopperStairsEast,
        WaxedExposedCutCopperStairsWest,
        UpperWaxedExposedCutCopperStairs,
        UpperWaxedExposedCutCopperStairsNorth,
        UpperWaxedExposedCutCopperStairsEast,
        UpperWaxedExposedCutCopperStairsWest,
        WetWaxedExposedCutCopperStairs,
        WetWaxedExposedCutCopperStairsNorth,
        WetWaxedExposedCutCopperStairsEast,
        WetWaxedExposedCutCopperStairsWest,
        WetUpperWaxedExposedCutCopperStairs,
        WetUpperWaxedExposedCutCopperStairsNorth,
        WetUpperWaxedExposedCutCopperStairsEast,
        WetUpperWaxedExposedCutCopperStairsWest],
    WaxedWeatheredCutCopperStairsNorth = WaxedWeatheredCutCopperStairs => [
        WaxedWeatheredCutCopperStairsEast,
        WaxedWeatheredCutCopperStairsWest,
        UpperWaxedWeatheredCutCopperStairs,
        UpperWaxedWeatheredCutCopperStairsNorth,
        UpperWaxedWeatheredCutCopperStairsEast,
        UpperWaxedWeatheredCutCopperStairsWest,
        WetWaxedWeatheredCutCopperStairs,
        WetWaxedWeatheredCutCopperStairsNorth,
        WetWaxedWeatheredCutCopperStairsEast,
        WetWaxedWeatheredCutCopperStairsWest,
        WetUpperWaxedWeatheredCutCopperStairs,
        WetUpperWaxedWeatheredCutCopperStairsNorth,
        WetUpperWaxedWeatheredCutCopperStairsEast,
        WetUpperWaxedWeatheredCutCopperStairsWest],
    WaxedOxidizedCutCopperStairsNorth = WaxedOxidizedCutCopperStairs => [
        WaxedOxidizedCutCopperStairsEast,
        WaxedOxidizedCutCopperStairsWest,
        UpperWaxedOxidizedCutCopperStairs,
        UpperWaxedOxidizedCutCopperStairsNorth,
        UpperWaxedOxidizedCutCopperStairsEast,
        UpperWaxedOxidizedCutCopperStairsWest,
        WetWaxedOxidizedCutCopperStairs,
        WetWaxedOxidizedCutCopperStairsNorth,
        WetWaxedOxidizedCutCopperStairsEast,
        WetWaxedOxidizedCutCopperStairsWest,
        WetUpperWaxedOxidizedCutCopperStairs,
        WetUpperWaxedOxidizedCutCopperStairsNorth,
        WetUpperWaxedOxidizedCutCopperStairsEast,
        WetUpperWaxedOxidizedCutCopperStairsWest];

    // Bars derive joins from neighbors. Only a source changes either saved material.
    CopperBars = 226 => [
        ExposedCopperBars,
        WeatheredCopperBars,
        OxidizedCopperBars,
        WaxedCopperBars,
        WaxedExposedCopperBars,
        WaxedWeatheredCopperBars,
        WaxedOxidizedCopperBars],
    CopperGrate = 227 => [
        ExposedCopperGrate,
        WeatheredCopperGrate,
        OxidizedCopperGrate,
        WaxedCopperGrate,
        WaxedExposedCopperGrate,
        WaxedWeatheredCopperGrate,
        WaxedOxidizedCopperGrate];
    WetCopperBars = CopperBars => [
        WetExposedCopperBars,
        WetWeatheredCopperBars,
        WetOxidizedCopperBars,
        WetWaxedCopperBars,
        WetWaxedExposedCopperBars,
        WetWaxedWeatheredCopperBars,
        WetWaxedOxidizedCopperBars],
    WetCopperGrate = CopperGrate => [
        WetExposedCopperGrate,
        WetWeatheredCopperGrate,
        WetOxidizedCopperGrate,
        WetWaxedCopperGrate,
        WetWaxedExposedCopperGrate,
        WetWaxedWeatheredCopperGrate,
        WetWaxedOxidizedCopperGrate];
} {
    BeeNest = 236 => [BeeNest1, BeeNest2, BeeNest3, BeeNest4, BeeNest5];
    BeeNestEast = BeeNest => [BeeNestEast1, BeeNestEast2, BeeNestEast3, BeeNestEast4, BeeNestEast5],
    BeeNestSouth = BeeNest => [BeeNestSouth1, BeeNestSouth2, BeeNestSouth3, BeeNestSouth4, BeeNestSouth5],
    BeeNestWest = BeeNest => [BeeNestWest1, BeeNestWest2, BeeNestWest3, BeeNestWest4, BeeNestWest5];

    Beehive = 237 => [Beehive1, Beehive2, Beehive3, Beehive4, Beehive5];
    BeehiveEast = Beehive => [BeehiveEast1, BeehiveEast2, BeehiveEast3, BeehiveEast4, BeehiveEast5],
    BeehiveSouth = Beehive => [BeehiveSouth1, BeehiveSouth2, BeehiveSouth3, BeehiveSouth4, BeehiveSouth5],
    BeehiveWest = Beehive => [BeehiveWest1, BeehiveWest2, BeehiveWest3, BeehiveWest4, BeehiveWest5],
    BeeSpawner = Spawner => [];
    HoneyBlock = 238 => [];
    ;
    TrappedChest = 239 => [], EnderChest = 240 => [],
    CopperChest = 241 => [
        ExposedCopperChest, WeatheredCopperChest, OxidizedCopperChest, WaxedCopperChest,
        WaxedExposedCopperChest, WaxedWeatheredCopperChest, WaxedOxidizedCopperChest
    ];
    ChestPose0 = Chest => [
        ChestPose1, ChestPose2, ChestPose3, ChestPose4, ChestPose5, ChestPose6, ChestPose7,
        ChestPose8, ChestPose9, ChestPose10, ChestPose11
    ],
    TrappedChestPose0 = TrappedChest => [
        TrappedChestPose1, TrappedChestPose2, TrappedChestPose3, TrappedChestPose4,
        TrappedChestPose5, TrappedChestPose6, TrappedChestPose7, TrappedChestPose8,
        TrappedChestPose9, TrappedChestPose10, TrappedChestPose11
    ],
    EnderChestPose0 = EnderChest => [
        EnderChestPose1, EnderChestPose2, EnderChestPose3
    ],
    CopperChestPose0 = CopperChest => [
        CopperChestPose1, CopperChestPose2, CopperChestPose3, CopperChestPose4,
        CopperChestPose5, CopperChestPose6, CopperChestPose7, CopperChestPose8,
        CopperChestPose9, CopperChestPose10, CopperChestPose11, CopperChestPose12,
        CopperChestPose13, CopperChestPose14, CopperChestPose15, CopperChestPose16,
        CopperChestPose17, CopperChestPose18, CopperChestPose19, CopperChestPose20,
        CopperChestPose21, CopperChestPose22, CopperChestPose23, CopperChestPose24,
        CopperChestPose25, CopperChestPose26, CopperChestPose27, CopperChestPose28,
        CopperChestPose29, CopperChestPose30, CopperChestPose31, CopperChestPose32,
        CopperChestPose33, CopperChestPose34, CopperChestPose35, CopperChestPose36,
        CopperChestPose37, CopperChestPose38, CopperChestPose39, CopperChestPose40,
        CopperChestPose41, CopperChestPose42, CopperChestPose43, CopperChestPose44,
        CopperChestPose45, CopperChestPose46, CopperChestPose47, CopperChestPose48,
        CopperChestPose49, CopperChestPose50, CopperChestPose51, CopperChestPose52,
        CopperChestPose53, CopperChestPose54, CopperChestPose55, CopperChestPose56,
        CopperChestPose57, CopperChestPose58, CopperChestPose59, CopperChestPose60,
        CopperChestPose61, CopperChestPose62, CopperChestPose63, CopperChestPose64,
        CopperChestPose65, CopperChestPose66, CopperChestPose67, CopperChestPose68,
        CopperChestPose69, CopperChestPose70, CopperChestPose71, CopperChestPose72,
        CopperChestPose73, CopperChestPose74, CopperChestPose75, CopperChestPose76,
        CopperChestPose77, CopperChestPose78, CopperChestPose79, CopperChestPose80,
        CopperChestPose81, CopperChestPose82, CopperChestPose83, CopperChestPose84,
        CopperChestPose85, CopperChestPose86, CopperChestPose87, CopperChestPose88,
        CopperChestPose89, CopperChestPose90, CopperChestPose91, CopperChestPose92,
        CopperChestPose93, CopperChestPose94, CopperChestPose95
    ],
    TrialZombieSpawner = Spawner => [
        TrialHuskSpawner,
        TrialSpiderSpawner,
        TrialCaveSpiderSpawner,
        TrialSilverfishSpawner,
        TrialSlimeSpawner,
        TrialBabyZombieSpawner,
        TrialSkeletonSpawner,
        TrialStraySpawner,
        TrialBoggedSpawner,
        TrialSlowSkeletonSpawner,
        TrialSlowStraySpawner,
        TrialSlowBoggedSpawner,
        TrialBreezeSpawner
    ];

    PackedMud = 242 => [],
    MudBricks = 243 => [],
    MudBrickSlab = 244 => [],
    MudBrickStairs = 245 => [],
    MudBrickWall = 246 => [];
    UpperMudBrickSlab = MudBrickSlab => [DoubleMudBrickSlab, WetMudBrickSlab, WetUpperMudBrickSlab],
    MudBrickStairsNorth = MudBrickStairs => [MudBrickStairsEast, MudBrickStairsWest],
    UpperMudBrickStairs = MudBrickStairs => [UpperMudBrickStairsNorth, UpperMudBrickStairsEast, UpperMudBrickStairsWest],
    WetMudBrickStairs = MudBrickStairs => [WetMudBrickStairsNorth, WetMudBrickStairsEast, WetMudBrickStairsWest],
    WetUpperMudBrickStairs = MudBrickStairs => [WetUpperMudBrickStairsNorth, WetUpperMudBrickStairsEast, WetUpperMudBrickStairsWest],
    WetMudBrickWall = MudBrickWall => [];

    TripwireHook = 247 => [];
    TripwireHookEast = TripwireHook => [
        TripwireHookSouth, TripwireHookWest,
        AttachedHook, AttachedHookEast, AttachedHookSouth, AttachedHookWest,
        PoweredHook, PoweredHookEast, PoweredHookSouth, PoweredHookWest
    ];
    Tripwire = 248 => [];
    AttachedTripwire = Tripwire => [PoweredTripwire, PoweredAttachedTripwire];
    FlowerPot = 249 => [];
    PottedDandelion = FlowerPot => [
        PottedOakSapling, PottedSpruceSapling, PottedBirchSapling,
        PottedJungleSapling, PottedAcaciaSapling, PottedDarkOakSapling,
        PottedMangrovePropagule, PottedCherrySapling, PottedPaleOakSapling,
        PottedPoplarSapling, PottedAzaleaBush, PottedFloweringAzaleaBush,
        PottedBamboo, PottedCactus, PottedDeadBush,
        PottedFern, PottedBrownMushroom, PottedRedMushroom,
        PottedCrimsonFungus, PottedWarpedFungus, PottedCrimsonRoots,
        PottedWarpedRoots
    ];

    Allium = 250 => [
        AzureBluet, BlueOrchid, Cornflower, GoldenDandelion, LilyOfTheValley,
        OrangeTulip, OxeyeDaisy, PinkTulip, Poppy, RedTulip, WhiteTulip, WitherRose
    ];
    PottedAllium = FlowerPot => [
        PottedAzureBluet, PottedBlueOrchid, PottedCornflower, PottedGoldenDandelion,
        PottedLilyOfTheValley, PottedOrangeTulip, PottedOxeyeDaisy, PottedPinkTulip,
        PottedPoppy, PottedRedTulip, PottedWhiteTulip, PottedWitherRose
    ];

    CoalBlock = 4096 => [];
    ;

    BoneBlock = 4097 => [];
    BoneBlockX = BoneBlock => [BoneBlockZ];
    DriedKelpBlock = 4098 => [],
    HayBlock = 4099 => [];
    HayBlockX = HayBlock => [HayBlockZ];
    NetheriteBlock = 4100 => [],
    RawGoldBlock = 4101 => [],
    RawIronBlock = 4102 => [];
    ;

    // Each axis repeats the portable finishes, first dry then waterlogged.
    CopperChain = 254 => [
        ExposedCopperChain, WeatheredCopperChain,
        OxidizedCopperChain, WaxedCopperChain,
        WaxedExposedCopperChain, WaxedWeatheredCopperChain,
        WaxedOxidizedCopperChain
    ];
    CopperChainX = CopperChain => [
        ExposedCopperChainX, WeatheredCopperChainX,
        OxidizedCopperChainX, WaxedCopperChainX,
        WaxedExposedCopperChainX, WaxedWeatheredCopperChainX,
        WaxedOxidizedCopperChainX, CopperChainZ,
        ExposedCopperChainZ, WeatheredCopperChainZ,
        OxidizedCopperChainZ, WaxedCopperChainZ,
        WaxedExposedCopperChainZ, WaxedWeatheredCopperChainZ,
        WaxedOxidizedCopperChainZ, WetCopperChain,
        WetExposedCopperChain, WetWeatheredCopperChain,
        WetOxidizedCopperChain, WetWaxedCopperChain,
        WetWaxedExposedCopperChain, WetWaxedWeatheredCopperChain,
        WetWaxedOxidizedCopperChain, WetCopperChainX,
        WetExposedCopperChainX, WetWeatheredCopperChainX,
        WetOxidizedCopperChainX, WetWaxedCopperChainX,
        WetWaxedExposedCopperChainX, WetWaxedWeatheredCopperChainX,
        WetWaxedOxidizedCopperChainX, WetCopperChainZ,
        WetExposedCopperChainZ, WetWeatheredCopperChainZ,
        WetOxidizedCopperChainZ, WetWaxedCopperChainZ,
        WetWaxedExposedCopperChainZ, WetWaxedWeatheredCopperChainZ,
        WetWaxedOxidizedCopperChainZ
    ];

    AncientDebris = 4103 => [],
    DeepslateCoalOre = 4104 => [],
    DeepslateDiamondOre = 4105 => [],
    DeepslateGoldOre = 4106 => [],
    DeepslateIronOre = 4107 => [],
    DeepslateLapisOre = 4108 => [],
    DeepslateRedstoneOre = 4109 => [];
    DeepslateGlowingOre = DeepslateRedstoneOre => [];
    NetherGoldOre = 4110 => [];
    ;

    Prismarine = 4111 => [],
    PrismarineBricks = 4112 => [],
    DarkPrismarine = 4113 => [],
    SeaLantern = 4114 => [],
    PrismarineSlab = 4115 => [],
    PrismarineBrickSlab = 4116 => [],
    DarkPrismarineSlab = 4117 => [],
    PrismarineStairs = 4118 => [],
    PrismarineBrickStairs = 4119 => [],
    DarkPrismarineStairs = 4120 => [],
    PrismarineWall = 4121 => [];
    UpperPrismarineSlab = PrismarineSlab => [DoublePrismarineSlab, WetPrismarineSlab, WetUpperPrismarineSlab],
    UpperPrismarineBrickSlab = PrismarineBrickSlab => [DoublePrismarineBrickSlab, WetPrismarineBrickSlab, WetUpperPrismarineBrickSlab],
    UpperDarkPrismarineSlab = DarkPrismarineSlab => [DoubleDarkPrismarineSlab, WetDarkPrismarineSlab, WetUpperDarkPrismarineSlab],
    PrismarineStairsNorth = PrismarineStairs => [PrismarineStairsEast, PrismarineStairsWest],
    UpperPrismarineStairs = PrismarineStairs => [UpperPrismarineStairsNorth, UpperPrismarineStairsEast, UpperPrismarineStairsWest],
    WetPrismarineStairs = PrismarineStairs => [WetPrismarineStairsNorth, WetPrismarineStairsEast, WetPrismarineStairsWest],
    WetUpperPrismarineStairs = PrismarineStairs => [WetUpperPrismarineStairsNorth, WetUpperPrismarineStairsEast, WetUpperPrismarineStairsWest],
    PrismarineBrickStairsNorth = PrismarineBrickStairs => [PrismarineBrickStairsEast, PrismarineBrickStairsWest],
    UpperPrismarineBrickStairs = PrismarineBrickStairs => [UpperPrismarineBrickStairsNorth, UpperPrismarineBrickStairsEast, UpperPrismarineBrickStairsWest],
    WetPrismarineBrickStairs = PrismarineBrickStairs => [WetPrismarineBrickStairsNorth, WetPrismarineBrickStairsEast, WetPrismarineBrickStairsWest],
    WetUpperPrismarineBrickStairs = PrismarineBrickStairs => [WetUpperPrismarineBrickStairsNorth, WetUpperPrismarineBrickStairsEast, WetUpperPrismarineBrickStairsWest],
    DarkPrismarineStairsNorth = DarkPrismarineStairs => [DarkPrismarineStairsEast, DarkPrismarineStairsWest],
    UpperDarkPrismarineStairs = DarkPrismarineStairs => [UpperDarkPrismarineStairsNorth, UpperDarkPrismarineStairsEast, UpperDarkPrismarineStairsWest],
    WetDarkPrismarineStairs = DarkPrismarineStairs => [WetDarkPrismarineStairsNorth, WetDarkPrismarineStairsEast, WetDarkPrismarineStairsWest],
    WetUpperDarkPrismarineStairs = DarkPrismarineStairs => [WetUpperDarkPrismarineStairsNorth, WetUpperDarkPrismarineStairsEast, WetUpperDarkPrismarineStairsWest],
    WetPrismarineWall = PrismarineWall => [];

    Cinnabar = 4122 => [],
    PolishedCinnabar = 4123 => [],
    CinnabarBricks = 4124 => [],
    ChiseledCinnabar = 4125 => [],
    CinnabarSlab = 4126 => [],
    PolishedCinnabarSlab = 4127 => [],
    CinnabarBrickSlab = 4128 => [],
    CinnabarStairs = 4129 => [],
    PolishedCinnabarStairs = 4130 => [],
    CinnabarBrickStairs = 4131 => [],
    CinnabarWall = 4132 => [],
    PolishedCinnabarWall = 4133 => [],
    CinnabarBrickWall = 4134 => [];
    UpperCinnabarSlab = CinnabarSlab => [DoubleCinnabarSlab, WetCinnabarSlab, WetUpperCinnabarSlab],
    UpperPolishedCinnabarSlab = PolishedCinnabarSlab => [DoublePolishedCinnabarSlab, WetPolishedCinnabarSlab, WetUpperPolishedCinnabarSlab],
    UpperCinnabarBrickSlab = CinnabarBrickSlab => [DoubleCinnabarBrickSlab, WetCinnabarBrickSlab, WetUpperCinnabarBrickSlab],
    CinnabarStairsNorth = CinnabarStairs => [CinnabarStairsEast, CinnabarStairsWest],
    UpperCinnabarStairs = CinnabarStairs => [UpperCinnabarStairsNorth, UpperCinnabarStairsEast, UpperCinnabarStairsWest],
    WetCinnabarStairs = CinnabarStairs => [WetCinnabarStairsNorth, WetCinnabarStairsEast, WetCinnabarStairsWest],
    WetUpperCinnabarStairs = CinnabarStairs => [WetUpperCinnabarStairsNorth, WetUpperCinnabarStairsEast, WetUpperCinnabarStairsWest],
    PolishedCinnabarStairsNorth = PolishedCinnabarStairs => [PolishedCinnabarStairsEast, PolishedCinnabarStairsWest],
    UpperPolishedCinnabarStairs = PolishedCinnabarStairs => [UpperPolishedCinnabarStairsNorth, UpperPolishedCinnabarStairsEast, UpperPolishedCinnabarStairsWest],
    WetPolishedCinnabarStairs = PolishedCinnabarStairs => [WetPolishedCinnabarStairsNorth, WetPolishedCinnabarStairsEast, WetPolishedCinnabarStairsWest],
    WetUpperPolishedCinnabarStairs = PolishedCinnabarStairs => [WetUpperPolishedCinnabarStairsNorth, WetUpperPolishedCinnabarStairsEast, WetUpperPolishedCinnabarStairsWest],
    CinnabarBrickStairsNorth = CinnabarBrickStairs => [CinnabarBrickStairsEast, CinnabarBrickStairsWest],
    UpperCinnabarBrickStairs = CinnabarBrickStairs => [UpperCinnabarBrickStairsNorth, UpperCinnabarBrickStairsEast, UpperCinnabarBrickStairsWest],
    WetCinnabarBrickStairs = CinnabarBrickStairs => [WetCinnabarBrickStairsNorth, WetCinnabarBrickStairsEast, WetCinnabarBrickStairsWest],
    WetUpperCinnabarBrickStairs = CinnabarBrickStairs => [WetUpperCinnabarBrickStairsNorth, WetUpperCinnabarBrickStairsEast, WetUpperCinnabarBrickStairsWest],
    WetCinnabarWall = CinnabarWall => [],
    WetPolishedCinnabarWall = PolishedCinnabarWall => [],
    WetCinnabarBrickWall = CinnabarBrickWall => [];

    Sulfur = 4135 => [],
    PolishedSulfur = 4136 => [],
    SulfurBricks = 4137 => [],
    ChiseledSulfur = 4138 => [],
    SulfurSlab = 4139 => [],
    PolishedSulfurSlab = 4140 => [],
    SulfurBrickSlab = 4141 => [],
    SulfurStairs = 4142 => [],
    PolishedSulfurStairs = 4143 => [],
    SulfurBrickStairs = 4144 => [],
    SulfurWall = 4145 => [],
    PolishedSulfurWall = 4146 => [],
    SulfurBrickWall = 4147 => [];
    UpperSulfurSlab = SulfurSlab => [DoubleSulfurSlab, WetSulfurSlab, WetUpperSulfurSlab],
    UpperPolishedSulfurSlab = PolishedSulfurSlab => [DoublePolishedSulfurSlab, WetPolishedSulfurSlab, WetUpperPolishedSulfurSlab],
    UpperSulfurBrickSlab = SulfurBrickSlab => [DoubleSulfurBrickSlab, WetSulfurBrickSlab, WetUpperSulfurBrickSlab],
    SulfurStairsNorth = SulfurStairs => [SulfurStairsEast, SulfurStairsWest],
    UpperSulfurStairs = SulfurStairs => [UpperSulfurStairsNorth, UpperSulfurStairsEast, UpperSulfurStairsWest],
    WetSulfurStairs = SulfurStairs => [WetSulfurStairsNorth, WetSulfurStairsEast, WetSulfurStairsWest],
    WetUpperSulfurStairs = SulfurStairs => [WetUpperSulfurStairsNorth, WetUpperSulfurStairsEast, WetUpperSulfurStairsWest],
    PolishedSulfurStairsNorth = PolishedSulfurStairs => [PolishedSulfurStairsEast, PolishedSulfurStairsWest],
    UpperPolishedSulfurStairs = PolishedSulfurStairs => [UpperPolishedSulfurStairsNorth, UpperPolishedSulfurStairsEast, UpperPolishedSulfurStairsWest],
    WetPolishedSulfurStairs = PolishedSulfurStairs => [WetPolishedSulfurStairsNorth, WetPolishedSulfurStairsEast, WetPolishedSulfurStairsWest],
    WetUpperPolishedSulfurStairs = PolishedSulfurStairs => [WetUpperPolishedSulfurStairsNorth, WetUpperPolishedSulfurStairsEast, WetUpperPolishedSulfurStairsWest],
    SulfurBrickStairsNorth = SulfurBrickStairs => [SulfurBrickStairsEast, SulfurBrickStairsWest],
    UpperSulfurBrickStairs = SulfurBrickStairs => [UpperSulfurBrickStairsNorth, UpperSulfurBrickStairsEast, UpperSulfurBrickStairsWest],
    WetSulfurBrickStairs = SulfurBrickStairs => [WetSulfurBrickStairsNorth, WetSulfurBrickStairsEast, WetSulfurBrickStairsWest],
    WetUpperSulfurBrickStairs = SulfurBrickStairs => [WetUpperSulfurBrickStairsNorth, WetUpperSulfurBrickStairsEast, WetUpperSulfurBrickStairsWest],
    WetSulfurWall = SulfurWall => [],
    WetPolishedSulfurWall = PolishedSulfurWall => [],
    WetSulfurBrickWall = SulfurBrickWall => [];
    // The existing 44:2 slab is a craftable mixed-wood block. Keep its
    // saves and recipes separate from the stone-like petrified slab.
    PurpurBlock = 4148 => [],
    PurpurPillar = 4149 => [],
    PurpurSlab = 4150 => [],
    PurpurStairs = 4151 => [],
    ChiseledSoulshale = 4152 => [],
    PetrifiedOakSlab = 4153 => [];
    PurpurPillarX = PurpurPillar => [PurpurPillarZ],
    UpperPurpurSlab = PurpurSlab => [DoublePurpurSlab, WetPurpurSlab, WetUpperPurpurSlab],
    PurpurStairsNorth = PurpurStairs => [PurpurStairsEast, PurpurStairsWest],
    UpperPurpurStairs = PurpurStairs => [UpperPurpurStairsNorth, UpperPurpurStairsEast, UpperPurpurStairsWest],
    WetPurpurStairs = PurpurStairs => [WetPurpurStairsNorth, WetPurpurStairsEast, WetPurpurStairsWest],
    WetUpperPurpurStairs = PurpurStairs => [WetUpperPurpurStairsNorth, WetUpperPurpurStairsEast, WetUpperPurpurStairsWest],
    UpperPetrifiedOakSlab = PetrifiedOakSlab => [DoublePetrifiedOakSlab, WetPetrifiedOakSlab, WetUpperPetrifiedOakSlab];

    ChiseledPackedIce = 4154 => [],
    PackedIceBricks = 4155 => [],
    PackedIceBrickSlab = 4156 => [],
    PackedIceBrickStairs = 4157 => [],
    PackedIceBrickWall = 4158 => [],
    SnowBricks = 4159 => [],
    SnowBrickSlab = 4160 => [],
    SnowBrickStairs = 4161 => [],
    SnowBrickWall = 4162 => [],
    PackedIce = 4171 => [],
    BlueIce = 4172 => [];
    UpperPackedIceBrickSlab = PackedIceBrickSlab => [DoublePackedIceBrickSlab, WetPackedIceBrickSlab, WetUpperPackedIceBrickSlab],
    PackedIceBrickStairsNorth = PackedIceBrickStairs => [PackedIceBrickStairsEast, PackedIceBrickStairsWest],
    UpperPackedIceBrickStairs = PackedIceBrickStairs => [UpperPackedIceBrickStairsNorth, UpperPackedIceBrickStairsEast, UpperPackedIceBrickStairsWest],
    WetPackedIceBrickStairs = PackedIceBrickStairs => [WetPackedIceBrickStairsNorth, WetPackedIceBrickStairsEast, WetPackedIceBrickStairsWest],
    WetUpperPackedIceBrickStairs = PackedIceBrickStairs => [WetUpperPackedIceBrickStairsNorth, WetUpperPackedIceBrickStairsEast, WetUpperPackedIceBrickStairsWest],
    WetPackedIceBrickWall = PackedIceBrickWall => [],
    UpperSnowBrickSlab = SnowBrickSlab => [DoubleSnowBrickSlab, WetSnowBrickSlab, WetUpperSnowBrickSlab],
    SnowBrickStairsNorth = SnowBrickStairs => [SnowBrickStairsEast, SnowBrickStairsWest],
    UpperSnowBrickStairs = SnowBrickStairs => [UpperSnowBrickStairsNorth, UpperSnowBrickStairsEast, UpperSnowBrickStairsWest],
    WetSnowBrickStairs = SnowBrickStairs => [WetSnowBrickStairsNorth, WetSnowBrickStairsEast, WetSnowBrickStairsWest],
    WetUpperSnowBrickStairs = SnowBrickStairs => [WetUpperSnowBrickStairsNorth, WetUpperSnowBrickStairsEast, WetUpperSnowBrickStairsWest],
    WetSnowBrickWall = SnowBrickWall => [];
    CopperBulb = 4163 => [];
    PoweredCopperBulb = CopperBulb => [LitCopperBulb, LitPoweredCopperBulb];
    ExposedCopperBulb = 4164 => [];
    PoweredExposedCopperBulb = ExposedCopperBulb => [LitExposedCopperBulb, LitPoweredExposedCopperBulb];
    WeatheredCopperBulb = 4165 => [];
    PoweredWeatheredCopperBulb = WeatheredCopperBulb => [LitWeatheredCopperBulb, LitPoweredWeatheredCopperBulb];
    OxidizedCopperBulb = 4166 => [];
    PoweredOxidizedCopperBulb = OxidizedCopperBulb => [LitOxidizedCopperBulb, LitPoweredOxidizedCopperBulb];
    WaxedCopperBulb = 4167 => [];
    PoweredWaxedCopperBulb = WaxedCopperBulb => [LitWaxedCopperBulb, LitPoweredWaxedCopperBulb];
    WaxedExposedCopperBulb = 4168 => [];
    PoweredWaxedExposedCopperBulb = WaxedExposedCopperBulb => [LitWaxedExposedCopperBulb, LitPoweredWaxedExposedCopperBulb];
    WaxedWeatheredCopperBulb = 4169 => [];
    PoweredWaxedWeatheredCopperBulb = WaxedWeatheredCopperBulb => [LitWaxedWeatheredCopperBulb, LitPoweredWaxedWeatheredCopperBulb];
    WaxedOxidizedCopperBulb = 4170 => [];
    PoweredWaxedOxidizedCopperBulb = WaxedOxidizedCopperBulb => [LitWaxedOxidizedCopperBulb, LitPoweredWaxedOxidizedCopperBulb];
    StrawBedFootNorth = 4173 => [];
    StrawBedHeadNorth = StrawBedFootNorth => [
        StrawBedFootEast, StrawBedHeadEast, StrawBedFootSouth, StrawBedHeadSouth,
        StrawBedFootWest, StrawBedHeadWest
    ];

    Lantern = 4174 => [],
    SoulLantern = 4175 => [],
    SoulTorch = 4176 => [],
    EndRod = 4177 => [];
    HangingLantern = Lantern => [WetLantern, WetHangingLantern],
    HangingSoulLantern = SoulLantern => [WetSoulLantern, WetHangingSoulLantern],
    SoulWallTorchNorth = SoulTorch => [SoulWallTorchEast, SoulWallTorchSouth, SoulWallTorchWest],
    EndRodDown = EndRod => [EndRodNorth, EndRodEast, EndRodSouth, EndRodWest];

    CopperLantern = 4179 => [];
    HangingCopperLantern = CopperLantern => [WetCopperLantern, WetHangingCopperLantern];
    ExposedCopperLantern = 4180 => [];
    HangingExposedCopperLantern = ExposedCopperLantern => [WetExposedCopperLantern, WetHangingExposedCopperLantern];
    WeatheredCopperLantern = 4181 => [];
    HangingWeatheredCopperLantern = WeatheredCopperLantern => [WetWeatheredCopperLantern, WetHangingWeatheredCopperLantern];
    OxidizedCopperLantern = 4182 => [];
    HangingOxidizedCopperLantern = OxidizedCopperLantern => [WetOxidizedCopperLantern, WetHangingOxidizedCopperLantern];
    WaxedCopperLantern = 4183 => [];
    HangingWaxedCopperLantern = WaxedCopperLantern => [WetWaxedCopperLantern, WetHangingWaxedCopperLantern];
    WaxedExposedCopperLantern = 4184 => [];
    HangingWaxedExposedCopperLantern = WaxedExposedCopperLantern => [WetWaxedExposedCopperLantern, WetHangingWaxedExposedCopperLantern];
    WaxedWeatheredCopperLantern = 4185 => [];
    HangingWaxedWeatheredCopperLantern = WaxedWeatheredCopperLantern => [WetWaxedWeatheredCopperLantern, WetHangingWaxedWeatheredCopperLantern];
    WaxedOxidizedCopperLantern = 4186 => [];
    HangingWaxedOxidizedCopperLantern = WaxedOxidizedCopperLantern => [WetWaxedOxidizedCopperLantern, WetHangingWaxedOxidizedCopperLantern];
    PowderSnow = 4178 => [];
    PowderCauldronOne = Cauldron => [PowderCauldronTwo, PowderCauldronFull];

    CactusFlower = 4187 => [],
    FireflyBush = 4188 => [],
    LargeFern = 4189 => [],
    Lilac = 4190 => [],
    Peony = 4191 => [],
    PinkPetals = 4192 => [],
    RedShrub = 4193 => [],
    RoseBush = 4194 => [],
    ShortDryGrass = 4195 => [],
    Sunflower = 4196 => [],
    TallDryGrass = 4197 => [],
    DoubleTallGrass = 4198 => [],
    Wildflowers = 4199 => [];
    LargeFernUpper = LargeFern => [],
    LilacUpper = Lilac => [],
    PeonyUpper = Peony => [],
    PinkPetalsEast = PinkPetals => [
        PinkPetalsSouth, PinkPetalsWest,
        PinkPetals2North, PinkPetals2East, PinkPetals2South, PinkPetals2West,
        PinkPetals3North, PinkPetals3East, PinkPetals3South, PinkPetals3West,
        PinkPetals4North, PinkPetals4East, PinkPetals4South, PinkPetals4West
    ],
    RoseBushUpper = RoseBush => [],
    SunflowerUpper = Sunflower => [],
    DoubleTallGrassUpper = DoubleTallGrass => [],
    WildflowersEast = Wildflowers => [
        WildflowersSouth, WildflowersWest,
        Wildflowers2North, Wildflowers2East, Wildflowers2South, Wildflowers2West,
        Wildflowers3North, Wildflowers3East, Wildflowers3South, Wildflowers3West,
        Wildflowers4North, Wildflowers4East, Wildflowers4South, Wildflowers4West
    ];

    // Each wax color has four counts, first dry, then lit, then waterlogged.
    Candle = 4200 => [];
    TwoCandle = Candle => [
        ThreeCandle, FourCandle,
        LitCandle, LitTwoCandle, LitThreeCandle, LitFourCandle,
        WetCandle, WetTwoCandle, WetThreeCandle, WetFourCandle
    ];
    WhiteCandle = 4201 => [];
    TwoWhiteCandle = WhiteCandle => [
        ThreeWhiteCandle, FourWhiteCandle,
        LitWhiteCandle, LitTwoWhiteCandle, LitThreeWhiteCandle, LitFourWhiteCandle,
        WetWhiteCandle, WetTwoWhiteCandle, WetThreeWhiteCandle, WetFourWhiteCandle
    ];
    OrangeCandle = 4202 => [];
    TwoOrangeCandle = OrangeCandle => [
        ThreeOrangeCandle, FourOrangeCandle,
        LitOrangeCandle, LitTwoOrangeCandle, LitThreeOrangeCandle, LitFourOrangeCandle,
        WetOrangeCandle, WetTwoOrangeCandle, WetThreeOrangeCandle, WetFourOrangeCandle
    ];
    MagentaCandle = 4203 => [];
    TwoMagentaCandle = MagentaCandle => [
        ThreeMagentaCandle, FourMagentaCandle,
        LitMagentaCandle, LitTwoMagentaCandle, LitThreeMagentaCandle, LitFourMagentaCandle,
        WetMagentaCandle, WetTwoMagentaCandle, WetThreeMagentaCandle, WetFourMagentaCandle
    ];
    LightBlueCandle = 4204 => [];
    TwoLightBlueCandle = LightBlueCandle => [
        ThreeLightBlueCandle, FourLightBlueCandle,
        LitLightBlueCandle, LitTwoLightBlueCandle, LitThreeLightBlueCandle, LitFourLightBlueCandle,
        WetLightBlueCandle, WetTwoLightBlueCandle, WetThreeLightBlueCandle, WetFourLightBlueCandle
    ];
    YellowCandle = 4205 => [];
    TwoYellowCandle = YellowCandle => [
        ThreeYellowCandle, FourYellowCandle,
        LitYellowCandle, LitTwoYellowCandle, LitThreeYellowCandle, LitFourYellowCandle,
        WetYellowCandle, WetTwoYellowCandle, WetThreeYellowCandle, WetFourYellowCandle
    ];
    LimeCandle = 4206 => [];
    TwoLimeCandle = LimeCandle => [
        ThreeLimeCandle, FourLimeCandle,
        LitLimeCandle, LitTwoLimeCandle, LitThreeLimeCandle, LitFourLimeCandle,
        WetLimeCandle, WetTwoLimeCandle, WetThreeLimeCandle, WetFourLimeCandle
    ];
    PinkCandle = 4207 => [];
    TwoPinkCandle = PinkCandle => [
        ThreePinkCandle, FourPinkCandle,
        LitPinkCandle, LitTwoPinkCandle, LitThreePinkCandle, LitFourPinkCandle,
        WetPinkCandle, WetTwoPinkCandle, WetThreePinkCandle, WetFourPinkCandle
    ];
    GrayCandle = 4208 => [];
    TwoGrayCandle = GrayCandle => [
        ThreeGrayCandle, FourGrayCandle,
        LitGrayCandle, LitTwoGrayCandle, LitThreeGrayCandle, LitFourGrayCandle,
        WetGrayCandle, WetTwoGrayCandle, WetThreeGrayCandle, WetFourGrayCandle
    ];
    LightGrayCandle = 4209 => [];
    TwoLightGrayCandle = LightGrayCandle => [
        ThreeLightGrayCandle, FourLightGrayCandle,
        LitLightGrayCandle, LitTwoLightGrayCandle, LitThreeLightGrayCandle, LitFourLightGrayCandle,
        WetLightGrayCandle, WetTwoLightGrayCandle, WetThreeLightGrayCandle, WetFourLightGrayCandle
    ];
    CyanCandle = 4210 => [];
    TwoCyanCandle = CyanCandle => [
        ThreeCyanCandle, FourCyanCandle,
        LitCyanCandle, LitTwoCyanCandle, LitThreeCyanCandle, LitFourCyanCandle,
        WetCyanCandle, WetTwoCyanCandle, WetThreeCyanCandle, WetFourCyanCandle
    ];
    PurpleCandle = 4211 => [];
    TwoPurpleCandle = PurpleCandle => [
        ThreePurpleCandle, FourPurpleCandle,
        LitPurpleCandle, LitTwoPurpleCandle, LitThreePurpleCandle, LitFourPurpleCandle,
        WetPurpleCandle, WetTwoPurpleCandle, WetThreePurpleCandle, WetFourPurpleCandle
    ];
    BlueCandle = 4212 => [];
    TwoBlueCandle = BlueCandle => [
        ThreeBlueCandle, FourBlueCandle,
        LitBlueCandle, LitTwoBlueCandle, LitThreeBlueCandle, LitFourBlueCandle,
        WetBlueCandle, WetTwoBlueCandle, WetThreeBlueCandle, WetFourBlueCandle
    ];
    BrownCandle = 4213 => [];
    TwoBrownCandle = BrownCandle => [
        ThreeBrownCandle, FourBrownCandle,
        LitBrownCandle, LitTwoBrownCandle, LitThreeBrownCandle, LitFourBrownCandle,
        WetBrownCandle, WetTwoBrownCandle, WetThreeBrownCandle, WetFourBrownCandle
    ];
    GreenCandle = 4214 => [];
    TwoGreenCandle = GreenCandle => [
        ThreeGreenCandle, FourGreenCandle,
        LitGreenCandle, LitTwoGreenCandle, LitThreeGreenCandle, LitFourGreenCandle,
        WetGreenCandle, WetTwoGreenCandle, WetThreeGreenCandle, WetFourGreenCandle
    ];
    RedCandle = 4215 => [];
    TwoRedCandle = RedCandle => [
        ThreeRedCandle, FourRedCandle,
        LitRedCandle, LitTwoRedCandle, LitThreeRedCandle, LitFourRedCandle,
        WetRedCandle, WetTwoRedCandle, WetThreeRedCandle, WetFourRedCandle
    ];
    BlackCandle = 4216 => [];
    TwoBlackCandle = BlackCandle => [
        ThreeBlackCandle, FourBlackCandle,
        LitBlackCandle, LitTwoBlackCandle, LitThreeBlackCandle, LitFourBlackCandle,
        WetBlackCandle, WetTwoBlackCandle, WetThreeBlackCandle, WetFourBlackCandle
    ],

    // A candle decorates an existing whole cake. Neither pose has its own item.
    CandleCake = Cake => [LitCandleCake],
    WhiteCandleCake = Cake => [LitWhiteCandleCake],
    OrangeCandleCake = Cake => [LitOrangeCandleCake],
    MagentaCandleCake = Cake => [LitMagentaCandleCake],
    LightBlueCandleCake = Cake => [LitLightBlueCandleCake],
    YellowCandleCake = Cake => [LitYellowCandleCake],
    LimeCandleCake = Cake => [LitLimeCandleCake],
    PinkCandleCake = Cake => [LitPinkCandleCake],
    GrayCandleCake = Cake => [LitGrayCandleCake],
    LightGrayCandleCake = Cake => [LitLightGrayCandleCake],
    CyanCandleCake = Cake => [LitCyanCandleCake],
    PurpleCandleCake = Cake => [LitPurpleCandleCake],
    BlueCandleCake = Cake => [LitBlueCandleCake],
    BrownCandleCake = Cake => [LitBrownCandleCake],
    GreenCandleCake = Cake => [LitGreenCandleCake],
    RedCandleCake = Cake => [LitRedCandleCake],
    BlackCandleCake = Cake => [LitBlackCandleCake];
    ChiseledResinBricks = 4217 => [],
    ResinBlock = 4218 => [],
    ResinBrickSlab = 4219 => [],
    ResinBrickStairs = 4220 => [],
    ResinBrickWall = 4221 => [],
    ResinBricks = 4222 => [];
    UpperResinBrickSlab = ResinBrickSlab => [DoubleResinBrickSlab, WetResinBrickSlab, WetUpperResinBrickSlab],
    ResinBrickStairsNorth = ResinBrickStairs => [ResinBrickStairsEast, ResinBrickStairsWest],
    UpperResinBrickStairs = ResinBrickStairs => [UpperResinBrickStairsNorth, UpperResinBrickStairsEast, UpperResinBrickStairsWest],
    WetResinBrickStairs = ResinBrickStairs => [WetResinBrickStairsNorth, WetResinBrickStairsEast, WetResinBrickStairsWest],
    WetUpperResinBrickStairs = ResinBrickStairs => [WetUpperResinBrickStairsNorth, WetUpperResinBrickStairsEast, WetUpperResinBrickStairsWest],
    WetResinBrickWall = ResinBrickWall => [];
    CryingObsidian = 4223 => [],
    OchreFroglight = 4224 => [],
    PearlescentFroglight = 4225 => [],
    ReinforcedDeepslate = 4226 => [],
    TintedGlass = 4227 => [],
    VerdantFroglight = 4228 => [];
    OchreFroglightX = OchreFroglight => [OchreFroglightZ],
    PearlescentFroglightX = PearlescentFroglight => [PearlescentFroglightZ],
    VerdantFroglightX = VerdantFroglight => [VerdantFroglightZ];
    BubbleColumn = 4229 => [],
    MagmaBlock = 4230 => [],
    SoulSoil = 4231 => [],
    WetSponge = 4232 => [],
    SoulFire = 4233 => [];
    BubbleColumnDown = BubbleColumn => [];

    AmethystBlock = 4234 => [],
    BuddingAmethyst = 4236 => [],
    SmallAmethystBud = 4239 => [],
    MediumAmethystBud = 4238 => [],
    LargeAmethystBud = 4237 => [],
    AmethystCluster = 4235 => [];
    SmallAmethystBudDown = SmallAmethystBud => [],
    MediumAmethystBudDown = MediumAmethystBud => [],
    LargeAmethystBudDown = LargeAmethystBud => [],
    AmethystClusterDown = AmethystCluster => [],
    SmallAmethystBudNorth = SmallAmethystBud => [],
    MediumAmethystBudNorth = MediumAmethystBud => [],
    LargeAmethystBudNorth = LargeAmethystBud => [],
    AmethystClusterNorth = AmethystCluster => [],
    SmallAmethystBudEast = SmallAmethystBud => [],
    MediumAmethystBudEast = MediumAmethystBud => [],
    LargeAmethystBudEast = LargeAmethystBud => [],
    AmethystClusterEast = AmethystCluster => [],
    SmallAmethystBudSouth = SmallAmethystBud => [],
    MediumAmethystBudSouth = MediumAmethystBud => [],
    LargeAmethystBudSouth = LargeAmethystBud => [],
    AmethystClusterSouth = AmethystCluster => [],
    SmallAmethystBudWest = SmallAmethystBud => [],
    MediumAmethystBudWest = MediumAmethystBud => [],
    LargeAmethystBudWest = LargeAmethystBud => [],
    AmethystClusterWest = AmethystCluster => [],
    WetSmallAmethystBud = SmallAmethystBud => [],
    WetMediumAmethystBud = MediumAmethystBud => [],
    WetLargeAmethystBud = LargeAmethystBud => [],
    WetAmethystCluster = AmethystCluster => [],
    WetSmallAmethystBudDown = SmallAmethystBud => [],
    WetMediumAmethystBudDown = MediumAmethystBud => [],
    WetLargeAmethystBudDown = LargeAmethystBud => [],
    WetAmethystClusterDown = AmethystCluster => [],
    WetSmallAmethystBudNorth = SmallAmethystBud => [],
    WetMediumAmethystBudNorth = MediumAmethystBud => [],
    WetLargeAmethystBudNorth = LargeAmethystBud => [],
    WetAmethystClusterNorth = AmethystCluster => [],
    WetSmallAmethystBudEast = SmallAmethystBud => [],
    WetMediumAmethystBudEast = MediumAmethystBud => [],
    WetLargeAmethystBudEast = LargeAmethystBud => [],
    WetAmethystClusterEast = AmethystCluster => [],
    WetSmallAmethystBudSouth = SmallAmethystBud => [],
    WetMediumAmethystBudSouth = MediumAmethystBud => [],
    WetLargeAmethystBudSouth = LargeAmethystBud => [],
    WetAmethystClusterSouth = AmethystCluster => [],
    WetSmallAmethystBudWest = SmallAmethystBud => [],
    WetMediumAmethystBudWest = MediumAmethystBud => [],
    WetLargeAmethystBudWest = LargeAmethystBud => [],
    WetAmethystClusterWest = AmethystCluster => [];
    InfestedChiseledStoneBricks = 4240 => [],
    InfestedCobblestone = 4241 => [],
    InfestedCrackedStoneBricks = 4242 => [],
    InfestedDeepslate = 4243 => [],
    InfestedMossyStoneBricks = 4244 => [],
    InfestedStoneBricks = 4245 => [];
    InfestedDeepslateX = InfestedDeepslate => [InfestedDeepslateZ];
    Campfire = 4246 => [];
    CampfireEast = Campfire => [
        CampfireSouth, CampfireWest,
        UnlitCampfire, UnlitCampfireEast, UnlitCampfireSouth, UnlitCampfireWest,
        WetCampfire, WetCampfireEast, WetCampfireSouth, WetCampfireWest,
        SignalCampfire, SignalCampfireEast, SignalCampfireSouth, SignalCampfireWest,
        UnlitSignalCampfire, UnlitSignalCampfireEast, UnlitSignalCampfireSouth, UnlitSignalCampfireWest,
        WetSignalCampfire, WetSignalCampfireEast, WetSignalCampfireSouth, WetSignalCampfireWest
    ];
    SoulCampfire = 4247 => [];
    SoulCampfireEast = SoulCampfire => [
        SoulCampfireSouth, SoulCampfireWest,
        UnlitSoulCampfire, UnlitSoulCampfireEast, UnlitSoulCampfireSouth, UnlitSoulCampfireWest,
        WetSoulCampfire, WetSoulCampfireEast, WetSoulCampfireSouth, WetSoulCampfireWest,
        SignalSoulCampfire, SignalSoulCampfireEast, SignalSoulCampfireSouth, SignalSoulCampfireWest,
        UnlitSignalSoulCampfire, UnlitSignalSoulCampfireEast, UnlitSignalSoulCampfireSouth, UnlitSignalSoulCampfireWest,
        WetSignalSoulCampfire, WetSignalSoulCampfireEast, WetSignalSoulCampfireSouth, WetSignalSoulCampfireWest
    ];
    PotentSulfur = 4248 => [],
    SulfurSpike = 4249 => [];
    SulfurSpikeMerge = SulfurSpike => [
        SulfurSpikeFrustum, SulfurSpikeMiddle, SulfurSpikeBase,
        HangingSulfurSpike, HangingSulfurSpikeMerge, HangingSulfurSpikeFrustum,
        HangingSulfurSpikeMiddle, HangingSulfurSpikeBase,
        WetSulfurSpike, WetSulfurSpikeMerge, WetSulfurSpikeFrustum, WetSulfurSpikeMiddle, WetSulfurSpikeBase,
        WetHangingSulfurSpike, WetHangingSulfurSpikeMerge, WetHangingSulfurSpikeFrustum,
        WetHangingSulfurSpikeMiddle, WetHangingSulfurSpikeBase
    ],
    WetPotentSulfur = PotentSulfur => [DormantPotentSulfur, EruptingPotentSulfur, ContinuousPotentSulfur];
    Barrel = 4250 => [];
    BarrelEast = Barrel => [
        BarrelSouth, BarrelWest, BarrelUp, BarrelDown,
        OpenBarrel, OpenBarrelEast, OpenBarrelSouth, OpenBarrelWest, OpenBarrelUp, OpenBarrelDown
    ];
    DripstoneBlock = 4251 => [],
    PointedDripstone = 4252 => [];
    PointedDripstoneMerge = PointedDripstone => [
        PointedDripstoneFrustum, PointedDripstoneMiddle, PointedDripstoneBase,
        HangingPointedDripstone, HangingPointedDripstoneMerge, HangingPointedDripstoneFrustum,
        HangingPointedDripstoneMiddle, HangingPointedDripstoneBase,
        WetPointedDripstone, WetPointedDripstoneMerge, WetPointedDripstoneFrustum,
        WetPointedDripstoneMiddle, WetPointedDripstoneBase,
        WetHangingPointedDripstone, WetHangingPointedDripstoneMerge, WetHangingPointedDripstoneFrustum,
        WetHangingPointedDripstoneMiddle, WetHangingPointedDripstoneBase
    ],
    LavaCauldron = Cauldron => [];
    // These ages are world poses. Only the harvested produce is portable.
    SweetBerryBush = 4253 => [];
    SweetBerryBush1 = SweetBerryBush => [SweetBerryBush2, SweetBerryBush3];
    Cocoa = 4254 => [];
    CocoaEast = Cocoa => [
        CocoaSouth, CocoaWest,
        Cocoa1North, Cocoa1East, Cocoa1South, Cocoa1West,
        Cocoa2North, Cocoa2East, Cocoa2South, Cocoa2West
    ];
    Potatoes = 4255 => [];
    Potatoes1 = Potatoes => [Potatoes2, Potatoes3, Potatoes4, Potatoes5, Potatoes6, Potatoes7];
    CarvedPumpkin = 4256 => [],
    AttachedMelonStem = 4273 => [],
    AttachedPumpkinStem = 4274 => [];
    CarvedPumpkinEast = CarvedPumpkin => [CarvedPumpkinSouth, CarvedPumpkinWest],
    AttachedMelonStemEast = AttachedMelonStem => [AttachedMelonStemSouth, AttachedMelonStemWest],
    AttachedPumpkinStemEast = AttachedPumpkinStem => [AttachedPumpkinStemSouth, AttachedPumpkinStemWest];
} { // Generated banners.
    IronTrapdoor = 4275 => [];
    OpenIronTrapdoor = IronTrapdoor => [
        UpperIronTrapdoor, UpperOpenIronTrapdoor,
        IronTrapdoorEast, OpenIronTrapdoorEast, UpperIronTrapdoorEast, UpperOpenIronTrapdoorEast,
        IronTrapdoorSouth, OpenIronTrapdoorSouth, UpperIronTrapdoorSouth, UpperOpenIronTrapdoorSouth,
        IronTrapdoorWest, OpenIronTrapdoorWest, UpperIronTrapdoorWest, UpperOpenIronTrapdoorWest,
        PoweredIronTrapdoor, PoweredOpenIronTrapdoor, PoweredUpperIronTrapdoor, PoweredUpperOpenIronTrapdoor,
        PoweredIronTrapdoorEast, PoweredOpenIronTrapdoorEast, PoweredUpperIronTrapdoorEast, PoweredUpperOpenIronTrapdoorEast,
        PoweredIronTrapdoorSouth, PoweredOpenIronTrapdoorSouth, PoweredUpperIronTrapdoorSouth, PoweredUpperOpenIronTrapdoorSouth,
        PoweredIronTrapdoorWest, PoweredOpenIronTrapdoorWest, PoweredUpperIronTrapdoorWest, PoweredUpperOpenIronTrapdoorWest,
        WetIronTrapdoor, WetOpenIronTrapdoor, WetUpperIronTrapdoor, WetUpperOpenIronTrapdoor,
        WetIronTrapdoorEast, WetOpenIronTrapdoorEast, WetUpperIronTrapdoorEast, WetUpperOpenIronTrapdoorEast,
        WetIronTrapdoorSouth, WetOpenIronTrapdoorSouth, WetUpperIronTrapdoorSouth, WetUpperOpenIronTrapdoorSouth,
        WetIronTrapdoorWest, WetOpenIronTrapdoorWest, WetUpperIronTrapdoorWest, WetUpperOpenIronTrapdoorWest,
        WetPoweredIronTrapdoor, WetPoweredOpenIronTrapdoor, WetPoweredUpperIronTrapdoor, WetPoweredUpperOpenIronTrapdoor,
        WetPoweredIronTrapdoorEast, WetPoweredOpenIronTrapdoorEast, WetPoweredUpperIronTrapdoorEast, WetPoweredUpperOpenIronTrapdoorEast,
        WetPoweredIronTrapdoorSouth, WetPoweredOpenIronTrapdoorSouth, WetPoweredUpperIronTrapdoorSouth, WetPoweredUpperOpenIronTrapdoorSouth,
        WetPoweredIronTrapdoorWest, WetPoweredOpenIronTrapdoorWest, WetPoweredUpperIronTrapdoorWest, WetPoweredUpperOpenIronTrapdoorWest
    ];
    RedstoneBlock = 4276 => [],
    RedstoneLamp = 4277 => [];
    LitRedstoneLamp = RedstoneLamp => [],
    RedstoneWallTorchNorth = RedstoneTorch => [
        RedstoneWallTorchEast, RedstoneWallTorchSouth, RedstoneWallTorchWest
    ],
    UnlitRedstoneWallTorchNorth = UnlitRedstoneTorch => [
        UnlitRedstoneWallTorchEast, UnlitRedstoneWallTorchSouth, UnlitRedstoneWallTorchWest
    ];
    // Nonempty face masks 1..=63, first dry, then waterlogged.
    GlowLichen = 4278 => [];
    GlowLichen2 = GlowLichen => [
        GlowLichen3, GlowLichen4, GlowLichen5, GlowLichen6, GlowLichen7,
        GlowLichen8, GlowLichen9, GlowLichen10, GlowLichen11, GlowLichen12,
        GlowLichen13, GlowLichen14, GlowLichen15, GlowLichen16, GlowLichen17,
        GlowLichen18, GlowLichen19, GlowLichen20, GlowLichen21, GlowLichen22,
        GlowLichen23, GlowLichen24, GlowLichen25, GlowLichen26, GlowLichen27,
        GlowLichen28, GlowLichen29, GlowLichen30, GlowLichen31, GlowLichen32,
        GlowLichen33, GlowLichen34, GlowLichen35, GlowLichen36, GlowLichen37,
        GlowLichen38, GlowLichen39, GlowLichen40, GlowLichen41, GlowLichen42,
        GlowLichen43, GlowLichen44, GlowLichen45, GlowLichen46, GlowLichen47,
        GlowLichen48, GlowLichen49, GlowLichen50, GlowLichen51, GlowLichen52,
        GlowLichen53, GlowLichen54, GlowLichen55, GlowLichen56, GlowLichen57,
        GlowLichen58, GlowLichen59, GlowLichen60, GlowLichen61, GlowLichen62,
        GlowLichen63
    ],
    WetGlowLichen = GlowLichen => [
        WetGlowLichen2, WetGlowLichen3, WetGlowLichen4, WetGlowLichen5, WetGlowLichen6,
        WetGlowLichen7, WetGlowLichen8, WetGlowLichen9, WetGlowLichen10, WetGlowLichen11,
        WetGlowLichen12, WetGlowLichen13, WetGlowLichen14, WetGlowLichen15, WetGlowLichen16,
        WetGlowLichen17, WetGlowLichen18, WetGlowLichen19, WetGlowLichen20, WetGlowLichen21,
        WetGlowLichen22, WetGlowLichen23, WetGlowLichen24, WetGlowLichen25, WetGlowLichen26,
        WetGlowLichen27, WetGlowLichen28, WetGlowLichen29, WetGlowLichen30, WetGlowLichen31,
        WetGlowLichen32, WetGlowLichen33, WetGlowLichen34, WetGlowLichen35, WetGlowLichen36,
        WetGlowLichen37, WetGlowLichen38, WetGlowLichen39, WetGlowLichen40, WetGlowLichen41,
        WetGlowLichen42, WetGlowLichen43, WetGlowLichen44, WetGlowLichen45, WetGlowLichen46,
        WetGlowLichen47, WetGlowLichen48, WetGlowLichen49, WetGlowLichen50, WetGlowLichen51,
        WetGlowLichen52, WetGlowLichen53, WetGlowLichen54, WetGlowLichen55, WetGlowLichen56,
        WetGlowLichen57, WetGlowLichen58, WetGlowLichen59, WetGlowLichen60, WetGlowLichen61,
        WetGlowLichen62, WetGlowLichen63
    ];
    Kelp = 4279 => [];
    Kelp1 = Kelp => [
        Kelp2, Kelp3, Kelp4, Kelp5, Kelp6,
        Kelp7, Kelp8, Kelp9, Kelp10, Kelp11,
        Kelp12, Kelp13, Kelp14, Kelp15, Kelp16,
        Kelp17, Kelp18, Kelp19, Kelp20, Kelp21,
        Kelp22, Kelp23, Kelp24, Kelp25
    ];
    KelpPlant = 4280 => [],
    SeaPickle = 4281 => [];
    SeaPickle2 = SeaPickle => [SeaPickle3, SeaPickle4],
    WetSeaPickle = SeaPickle => [WetSeaPickle2, WetSeaPickle3, WetSeaPickle4];
    Seagrass = 4282 => [],
    TallSeagrass = 4283 => [];
    TallSeagrassUpper = TallSeagrass => [];
    Comparator = 4284 => [];
    ComparatorEast = Comparator => [
        ComparatorNorth, ComparatorWest, SubtractComparator,
        SubtractComparatorEast, SubtractComparatorNorth, SubtractComparatorWest,
        PoweredComparator, PoweredComparatorEast, PoweredComparatorNorth,
        PoweredComparatorWest, PoweredSubtractComparator, PoweredSubtractComparatorEast,
        PoweredSubtractComparatorNorth, PoweredSubtractComparatorWest
    ];
    DaylightDetector = 4285 => [];
    DaylightDetector1 = DaylightDetector => [
        DaylightDetector2, DaylightDetector3, DaylightDetector4,
        DaylightDetector5, DaylightDetector6, DaylightDetector7,
        DaylightDetector8, DaylightDetector9, DaylightDetector10,
        DaylightDetector11, DaylightDetector12, DaylightDetector13,
        DaylightDetector14, DaylightDetector15, InvertedDaylightDetector,
        InvertedDaylightDetector1, InvertedDaylightDetector2, InvertedDaylightDetector3,
        InvertedDaylightDetector4, InvertedDaylightDetector5, InvertedDaylightDetector6,
        InvertedDaylightDetector7, InvertedDaylightDetector8, InvertedDaylightDetector9,
        InvertedDaylightDetector10, InvertedDaylightDetector11, InvertedDaylightDetector12,
        InvertedDaylightDetector13, InvertedDaylightDetector14, InvertedDaylightDetector15
    ];
    Observer = 4286 => [];
    ObserverWest = Observer => [
        ObserverNorth, ObserverEast, ObserverUp,
        ObserverDown, PoweredObserver, PoweredObserverWest,
        PoweredObserverNorth, PoweredObserverEast, PoweredObserverUp,
        PoweredObserverDown
    ];
    Target = 4287 => [];
    Target1 = Target => [
        Target2, Target3, Target4,
        Target5, Target6, Target7,
        Target8, Target9, Target10,
        Target11, Target12, Target13,
        Target14, Target15
    ];
    Bell = 4288 => [];
    BellEast = Bell => [
        BellSouth, BellWest,
        CeilingBell, CeilingBellEast, CeilingBellSouth, CeilingBellWest,
        WallBell, WallBellEast, WallBellSouth, WallBellWest,
        DoubleWallBell, DoubleWallBellEast, DoubleWallBellSouth, DoubleWallBellWest,
        PoweredBell, PoweredBellEast, PoweredBellSouth, PoweredBellWest,
        PoweredCeilingBell, PoweredCeilingBellEast, PoweredCeilingBellSouth, PoweredCeilingBellWest,
        PoweredWallBell, PoweredWallBellEast, PoweredWallBellSouth, PoweredWallBellWest,
        PoweredDoubleWallBell, PoweredDoubleWallBellEast, PoweredDoubleWallBellSouth, PoweredDoubleWallBellWest
    ];
    Composter = 4289 => [];
    ComposterOne = Composter => [
        ComposterTwo, ComposterThree, ComposterFour, ComposterFive, ComposterSix, ComposterFull, ComposterReady
    ];
    Lectern = 4290 => [];
    LecternEast = Lectern => [
        LecternSouth, LecternWest,
        ReadingLectern, ReadingLecternEast, ReadingLecternSouth, ReadingLecternWest,
        PoweredLectern, PoweredLecternEast, PoweredLecternSouth, PoweredLecternWest,
        PoweredReadingLectern, PoweredReadingLecternEast, PoweredReadingLecternSouth, PoweredReadingLecternWest
    ];
    CartographyTable = 4291 => [],
    FletchingTable = 4292 => [],
    Loom = 4293 => [];
    LoomEast = Loom => [LoomSouth, LoomWest];
    // Facing and heat are world states, never inventory variants.
    BlastFurnace = 4294 => [],
    Smoker = 4295 => [];
    LitBlastFurnace = BlastFurnace => [
        BlastFurnaceEast, LitBlastFurnaceEast,
        BlastFurnaceSouth, LitBlastFurnaceSouth,
        BlastFurnaceWest, LitBlastFurnaceWest
    ],
    LitSmoker = Smoker => [
        SmokerEast, LitSmokerEast,
        SmokerSouth, LitSmokerSouth,
        SmokerWest, LitSmokerWest
    ];
    Anvil = 4296 => [],
    ChippedAnvil = 4297 => [],
    DamagedAnvil = 4298 => [],
    Grindstone = 4299 => [],
    SmithingTable = 4300 => [];
    AnvilEast = Anvil => [AnvilSouth, AnvilWest],
    ChippedAnvilEast = ChippedAnvil => [ChippedAnvilSouth, ChippedAnvilWest],
    DamagedAnvilEast = DamagedAnvil => [DamagedAnvilSouth, DamagedAnvilWest],
    GrindstoneEast = Grindstone => [
        GrindstoneSouth, GrindstoneWest,
        GrindstoneWallNorth, GrindstoneWallEast, GrindstoneWallSouth, GrindstoneWallWest,
        GrindstoneCeilingNorth, GrindstoneCeilingEast, GrindstoneCeilingSouth, GrindstoneCeilingWest
    ];
    ChorusFlower = 4301 => [],
    ChorusPlant = 4302 => [],
    MushroomStem = 4303 => [],
    ShelfMushroom = 4304 => [];
    ChorusFlower1 = ChorusFlower => [ChorusFlower2, ChorusFlower3, ChorusFlower4, DeadChorusFlower],
    MushroomStem1 = MushroomStem => [
        MushroomStem2, MushroomStem3, MushroomStem4, MushroomStem5, MushroomStem6,
        MushroomStem7, MushroomStem8, MushroomStem9, MushroomStem10, MushroomStem11,
        MushroomStem12, MushroomStem13, MushroomStem14, MushroomStem15, MushroomStem16,
        MushroomStem17, MushroomStem18, MushroomStem19, MushroomStem20, MushroomStem21,
        MushroomStem22, MushroomStem23, MushroomStem24, MushroomStem25, MushroomStem26,
        MushroomStem27, MushroomStem28, MushroomStem29, MushroomStem30, MushroomStem31,
        MushroomStem32, MushroomStem33, MushroomStem34, MushroomStem35, MushroomStem36,
        MushroomStem37, MushroomStem38, MushroomStem39, MushroomStem40, MushroomStem41,
        MushroomStem42, MushroomStem43, MushroomStem44, MushroomStem45, MushroomStem46,
        MushroomStem47, MushroomStem48, MushroomStem49, MushroomStem50, MushroomStem51,
        MushroomStem52, MushroomStem53, MushroomStem54, MushroomStem55, MushroomStem56,
        MushroomStem57, MushroomStem58, MushroomStem59, MushroomStem60, MushroomStem61,
        MushroomStem62, MushroomStem63
    ],
    ShelfMushroomEast = ShelfMushroom => [
        ShelfMushroomSouth, ShelfMushroomWest, LargeShelfMushroom,
        LargeShelfMushroomEast, LargeShelfMushroomSouth, LargeShelfMushroomWest
    ];

    ClosedEyeblossom = 4305 => [],
    OpenEyeblossom = 4306 => [],
    CreakingHeart = 4307 => [];
    PottedClosedEyeblossom = FlowerPot => [PottedOpenEyeblossom],
    CreakingHeartX = CreakingHeart => [
        CreakingHeartZ, DormantCreakingHeart, DormantCreakingHeartX, DormantCreakingHeartZ,
        AwakeCreakingHeart, AwakeCreakingHeartX, AwakeCreakingHeartZ, NaturalCreakingHeart,
        NaturalCreakingHeartX, NaturalCreakingHeartZ, NaturalDormantCreakingHeart, NaturalDormantCreakingHeartX,
        NaturalDormantCreakingHeartZ, NaturalAwakeCreakingHeart, NaturalAwakeCreakingHeartX, NaturalAwakeCreakingHeartZ
    ];
    // Face masks 1..=63, followed by the same masks holding a source.
    ResinClump = 4308 => [];
    ResinClump2 = ResinClump => [
        ResinClump3, ResinClump4, ResinClump5, ResinClump6,
        ResinClump7, ResinClump8, ResinClump9, ResinClump10,
        ResinClump11, ResinClump12, ResinClump13, ResinClump14,
        ResinClump15, ResinClump16, ResinClump17, ResinClump18,
        ResinClump19, ResinClump20, ResinClump21, ResinClump22,
        ResinClump23, ResinClump24, ResinClump25, ResinClump26,
        ResinClump27, ResinClump28, ResinClump29, ResinClump30,
        ResinClump31, ResinClump32, ResinClump33, ResinClump34,
        ResinClump35, ResinClump36, ResinClump37, ResinClump38,
        ResinClump39, ResinClump40, ResinClump41, ResinClump42,
        ResinClump43, ResinClump44, ResinClump45, ResinClump46,
        ResinClump47, ResinClump48, ResinClump49, ResinClump50,
        ResinClump51, ResinClump52, ResinClump53, ResinClump54,
        ResinClump55, ResinClump56, ResinClump57, ResinClump58,
        ResinClump59, ResinClump60, ResinClump61, ResinClump62,
        ResinClump63, WetResinClump, WetResinClump2, WetResinClump3,
        WetResinClump4, WetResinClump5, WetResinClump6, WetResinClump7,
        WetResinClump8, WetResinClump9, WetResinClump10, WetResinClump11,
        WetResinClump12, WetResinClump13, WetResinClump14, WetResinClump15,
        WetResinClump16, WetResinClump17, WetResinClump18, WetResinClump19,
        WetResinClump20, WetResinClump21, WetResinClump22, WetResinClump23,
        WetResinClump24, WetResinClump25, WetResinClump26, WetResinClump27,
        WetResinClump28, WetResinClump29, WetResinClump30, WetResinClump31,
        WetResinClump32, WetResinClump33, WetResinClump34, WetResinClump35,
        WetResinClump36, WetResinClump37, WetResinClump38, WetResinClump39,
        WetResinClump40, WetResinClump41, WetResinClump42, WetResinClump43,
        WetResinClump44, WetResinClump45, WetResinClump46, WetResinClump47,
        WetResinClump48, WetResinClump49, WetResinClump50, WetResinClump51,
        WetResinClump52, WetResinClump53, WetResinClump54, WetResinClump55,
        WetResinClump56, WetResinClump57, WetResinClump58, WetResinClump59,
        WetResinClump60, WetResinClump61, WetResinClump62, WetResinClump63
    ];
    // Four portable poses, then the other three turns and all four wet turns.
    CopperGolemStatue = 4309 => [SittingCopperGolemStatue, RunningCopperGolemStatue, StarCopperGolemStatue];
    CopperGolemStatueEast = CopperGolemStatue => [
        SittingCopperGolemStatueEast, RunningCopperGolemStatueEast,
        StarCopperGolemStatueEast, CopperGolemStatueSouth,
        SittingCopperGolemStatueSouth, RunningCopperGolemStatueSouth,
        StarCopperGolemStatueSouth, CopperGolemStatueWest,
        SittingCopperGolemStatueWest, RunningCopperGolemStatueWest,
        StarCopperGolemStatueWest, WetCopperGolemStatue,
        WetSittingCopperGolemStatue, WetRunningCopperGolemStatue,
        WetStarCopperGolemStatue, WetCopperGolemStatueEast,
        WetSittingCopperGolemStatueEast, WetRunningCopperGolemStatueEast,
        WetStarCopperGolemStatueEast, WetCopperGolemStatueSouth,
        WetSittingCopperGolemStatueSouth, WetRunningCopperGolemStatueSouth,
        WetStarCopperGolemStatueSouth, WetCopperGolemStatueWest,
        WetSittingCopperGolemStatueWest, WetRunningCopperGolemStatueWest,
        WetStarCopperGolemStatueWest
    ];
    ExposedCopperGolemStatue = 4310 => [SittingExposedCopperGolemStatue, RunningExposedCopperGolemStatue, StarExposedCopperGolemStatue];
    ExposedCopperGolemStatueEast = ExposedCopperGolemStatue => [
        SittingExposedCopperGolemStatueEast, RunningExposedCopperGolemStatueEast,
        StarExposedCopperGolemStatueEast, ExposedCopperGolemStatueSouth,
        SittingExposedCopperGolemStatueSouth, RunningExposedCopperGolemStatueSouth,
        StarExposedCopperGolemStatueSouth, ExposedCopperGolemStatueWest,
        SittingExposedCopperGolemStatueWest, RunningExposedCopperGolemStatueWest,
        StarExposedCopperGolemStatueWest, WetExposedCopperGolemStatue,
        WetSittingExposedCopperGolemStatue, WetRunningExposedCopperGolemStatue,
        WetStarExposedCopperGolemStatue, WetExposedCopperGolemStatueEast,
        WetSittingExposedCopperGolemStatueEast, WetRunningExposedCopperGolemStatueEast,
        WetStarExposedCopperGolemStatueEast, WetExposedCopperGolemStatueSouth,
        WetSittingExposedCopperGolemStatueSouth, WetRunningExposedCopperGolemStatueSouth,
        WetStarExposedCopperGolemStatueSouth, WetExposedCopperGolemStatueWest,
        WetSittingExposedCopperGolemStatueWest, WetRunningExposedCopperGolemStatueWest,
        WetStarExposedCopperGolemStatueWest
    ];
    WeatheredCopperGolemStatue = 4311 => [SittingWeatheredCopperGolemStatue, RunningWeatheredCopperGolemStatue, StarWeatheredCopperGolemStatue];
    WeatheredCopperGolemStatueEast = WeatheredCopperGolemStatue => [
        SittingWeatheredCopperGolemStatueEast, RunningWeatheredCopperGolemStatueEast,
        StarWeatheredCopperGolemStatueEast, WeatheredCopperGolemStatueSouth,
        SittingWeatheredCopperGolemStatueSouth, RunningWeatheredCopperGolemStatueSouth,
        StarWeatheredCopperGolemStatueSouth, WeatheredCopperGolemStatueWest,
        SittingWeatheredCopperGolemStatueWest, RunningWeatheredCopperGolemStatueWest,
        StarWeatheredCopperGolemStatueWest, WetWeatheredCopperGolemStatue,
        WetSittingWeatheredCopperGolemStatue, WetRunningWeatheredCopperGolemStatue,
        WetStarWeatheredCopperGolemStatue, WetWeatheredCopperGolemStatueEast,
        WetSittingWeatheredCopperGolemStatueEast, WetRunningWeatheredCopperGolemStatueEast,
        WetStarWeatheredCopperGolemStatueEast, WetWeatheredCopperGolemStatueSouth,
        WetSittingWeatheredCopperGolemStatueSouth, WetRunningWeatheredCopperGolemStatueSouth,
        WetStarWeatheredCopperGolemStatueSouth, WetWeatheredCopperGolemStatueWest,
        WetSittingWeatheredCopperGolemStatueWest, WetRunningWeatheredCopperGolemStatueWest,
        WetStarWeatheredCopperGolemStatueWest
    ];
    OxidizedCopperGolemStatue = 4312 => [SittingOxidizedCopperGolemStatue, RunningOxidizedCopperGolemStatue, StarOxidizedCopperGolemStatue];
    OxidizedCopperGolemStatueEast = OxidizedCopperGolemStatue => [
        SittingOxidizedCopperGolemStatueEast, RunningOxidizedCopperGolemStatueEast,
        StarOxidizedCopperGolemStatueEast, OxidizedCopperGolemStatueSouth,
        SittingOxidizedCopperGolemStatueSouth, RunningOxidizedCopperGolemStatueSouth,
        StarOxidizedCopperGolemStatueSouth, OxidizedCopperGolemStatueWest,
        SittingOxidizedCopperGolemStatueWest, RunningOxidizedCopperGolemStatueWest,
        StarOxidizedCopperGolemStatueWest, WetOxidizedCopperGolemStatue,
        WetSittingOxidizedCopperGolemStatue, WetRunningOxidizedCopperGolemStatue,
        WetStarOxidizedCopperGolemStatue, WetOxidizedCopperGolemStatueEast,
        WetSittingOxidizedCopperGolemStatueEast, WetRunningOxidizedCopperGolemStatueEast,
        WetStarOxidizedCopperGolemStatueEast, WetOxidizedCopperGolemStatueSouth,
        WetSittingOxidizedCopperGolemStatueSouth, WetRunningOxidizedCopperGolemStatueSouth,
        WetStarOxidizedCopperGolemStatueSouth, WetOxidizedCopperGolemStatueWest,
        WetSittingOxidizedCopperGolemStatueWest, WetRunningOxidizedCopperGolemStatueWest,
        WetStarOxidizedCopperGolemStatueWest
    ];
    WaxedCopperGolemStatue = 4313 => [SittingWaxedCopperGolemStatue, RunningWaxedCopperGolemStatue, StarWaxedCopperGolemStatue];
    WaxedCopperGolemStatueEast = WaxedCopperGolemStatue => [
        SittingWaxedCopperGolemStatueEast, RunningWaxedCopperGolemStatueEast,
        StarWaxedCopperGolemStatueEast, WaxedCopperGolemStatueSouth,
        SittingWaxedCopperGolemStatueSouth, RunningWaxedCopperGolemStatueSouth,
        StarWaxedCopperGolemStatueSouth, WaxedCopperGolemStatueWest,
        SittingWaxedCopperGolemStatueWest, RunningWaxedCopperGolemStatueWest,
        StarWaxedCopperGolemStatueWest, WetWaxedCopperGolemStatue,
        WetSittingWaxedCopperGolemStatue, WetRunningWaxedCopperGolemStatue,
        WetStarWaxedCopperGolemStatue, WetWaxedCopperGolemStatueEast,
        WetSittingWaxedCopperGolemStatueEast, WetRunningWaxedCopperGolemStatueEast,
        WetStarWaxedCopperGolemStatueEast, WetWaxedCopperGolemStatueSouth,
        WetSittingWaxedCopperGolemStatueSouth, WetRunningWaxedCopperGolemStatueSouth,
        WetStarWaxedCopperGolemStatueSouth, WetWaxedCopperGolemStatueWest,
        WetSittingWaxedCopperGolemStatueWest, WetRunningWaxedCopperGolemStatueWest,
        WetStarWaxedCopperGolemStatueWest
    ];
    WaxedExposedCopperGolemStatue = 4314 => [SittingWaxedExposedCopperGolemStatue, RunningWaxedExposedCopperGolemStatue, StarWaxedExposedCopperGolemStatue];
    WaxedExposedCopperGolemStatueEast = WaxedExposedCopperGolemStatue => [
        SittingWaxedExposedCopperGolemStatueEast, RunningWaxedExposedCopperGolemStatueEast,
        StarWaxedExposedCopperGolemStatueEast, WaxedExposedCopperGolemStatueSouth,
        SittingWaxedExposedCopperGolemStatueSouth, RunningWaxedExposedCopperGolemStatueSouth,
        StarWaxedExposedCopperGolemStatueSouth, WaxedExposedCopperGolemStatueWest,
        SittingWaxedExposedCopperGolemStatueWest, RunningWaxedExposedCopperGolemStatueWest,
        StarWaxedExposedCopperGolemStatueWest, WetWaxedExposedCopperGolemStatue,
        WetSittingWaxedExposedCopperGolemStatue, WetRunningWaxedExposedCopperGolemStatue,
        WetStarWaxedExposedCopperGolemStatue, WetWaxedExposedCopperGolemStatueEast,
        WetSittingWaxedExposedCopperGolemStatueEast, WetRunningWaxedExposedCopperGolemStatueEast,
        WetStarWaxedExposedCopperGolemStatueEast, WetWaxedExposedCopperGolemStatueSouth,
        WetSittingWaxedExposedCopperGolemStatueSouth, WetRunningWaxedExposedCopperGolemStatueSouth,
        WetStarWaxedExposedCopperGolemStatueSouth, WetWaxedExposedCopperGolemStatueWest,
        WetSittingWaxedExposedCopperGolemStatueWest, WetRunningWaxedExposedCopperGolemStatueWest,
        WetStarWaxedExposedCopperGolemStatueWest
    ];
    WaxedWeatheredCopperGolemStatue = 4315 => [SittingWaxedWeatheredCopperGolemStatue, RunningWaxedWeatheredCopperGolemStatue, StarWaxedWeatheredCopperGolemStatue];
    WaxedWeatheredCopperGolemStatueEast = WaxedWeatheredCopperGolemStatue => [
        SittingWaxedWeatheredCopperGolemStatueEast, RunningWaxedWeatheredCopperGolemStatueEast,
        StarWaxedWeatheredCopperGolemStatueEast, WaxedWeatheredCopperGolemStatueSouth,
        SittingWaxedWeatheredCopperGolemStatueSouth, RunningWaxedWeatheredCopperGolemStatueSouth,
        StarWaxedWeatheredCopperGolemStatueSouth, WaxedWeatheredCopperGolemStatueWest,
        SittingWaxedWeatheredCopperGolemStatueWest, RunningWaxedWeatheredCopperGolemStatueWest,
        StarWaxedWeatheredCopperGolemStatueWest, WetWaxedWeatheredCopperGolemStatue,
        WetSittingWaxedWeatheredCopperGolemStatue, WetRunningWaxedWeatheredCopperGolemStatue,
        WetStarWaxedWeatheredCopperGolemStatue, WetWaxedWeatheredCopperGolemStatueEast,
        WetSittingWaxedWeatheredCopperGolemStatueEast, WetRunningWaxedWeatheredCopperGolemStatueEast,
        WetStarWaxedWeatheredCopperGolemStatueEast, WetWaxedWeatheredCopperGolemStatueSouth,
        WetSittingWaxedWeatheredCopperGolemStatueSouth, WetRunningWaxedWeatheredCopperGolemStatueSouth,
        WetStarWaxedWeatheredCopperGolemStatueSouth, WetWaxedWeatheredCopperGolemStatueWest,
        WetSittingWaxedWeatheredCopperGolemStatueWest, WetRunningWaxedWeatheredCopperGolemStatueWest,
        WetStarWaxedWeatheredCopperGolemStatueWest
    ];
    WaxedOxidizedCopperGolemStatue = 4316 => [SittingWaxedOxidizedCopperGolemStatue, RunningWaxedOxidizedCopperGolemStatue, StarWaxedOxidizedCopperGolemStatue];
    WaxedOxidizedCopperGolemStatueEast = WaxedOxidizedCopperGolemStatue => [
        SittingWaxedOxidizedCopperGolemStatueEast, RunningWaxedOxidizedCopperGolemStatueEast,
        StarWaxedOxidizedCopperGolemStatueEast, WaxedOxidizedCopperGolemStatueSouth,
        SittingWaxedOxidizedCopperGolemStatueSouth, RunningWaxedOxidizedCopperGolemStatueSouth,
        StarWaxedOxidizedCopperGolemStatueSouth, WaxedOxidizedCopperGolemStatueWest,
        SittingWaxedOxidizedCopperGolemStatueWest, RunningWaxedOxidizedCopperGolemStatueWest,
        StarWaxedOxidizedCopperGolemStatueWest, WetWaxedOxidizedCopperGolemStatue,
        WetSittingWaxedOxidizedCopperGolemStatue, WetRunningWaxedOxidizedCopperGolemStatue,
        WetStarWaxedOxidizedCopperGolemStatue, WetWaxedOxidizedCopperGolemStatueEast,
        WetSittingWaxedOxidizedCopperGolemStatueEast, WetRunningWaxedOxidizedCopperGolemStatueEast,
        WetStarWaxedOxidizedCopperGolemStatueEast, WetWaxedOxidizedCopperGolemStatueSouth,
        WetSittingWaxedOxidizedCopperGolemStatueSouth, WetRunningWaxedOxidizedCopperGolemStatueSouth,
        WetStarWaxedOxidizedCopperGolemStatueSouth, WetWaxedOxidizedCopperGolemStatueWest,
        WetSittingWaxedOxidizedCopperGolemStatueWest, WetRunningWaxedOxidizedCopperGolemStatueWest,
        WetStarWaxedOxidizedCopperGolemStatueWest
    ];
    HeavyCore = 4317 => [];
    WetHeavyCore = HeavyCore => [];
    TrialSpawner = 4318 => [];
    OminousTrialSpawner = TrialSpawner => [
        ZombieTrialReady, ZombieTrialActive, ZombieTrialComplete, ZombieTrialEjecting,
        ZombieTrialCooldown, OminousZombieTrialReady, OminousZombieTrialActive, OminousZombieTrialComplete,
        OminousZombieTrialEjecting, OminousZombieTrialCooldown, HuskTrialReady, HuskTrialActive,
        HuskTrialComplete, HuskTrialEjecting, HuskTrialCooldown, OminousHuskTrialReady,
        OminousHuskTrialActive, OminousHuskTrialComplete, OminousHuskTrialEjecting, OminousHuskTrialCooldown,
        SpiderTrialReady, SpiderTrialActive, SpiderTrialComplete, SpiderTrialEjecting,
        SpiderTrialCooldown, OminousSpiderTrialReady, OminousSpiderTrialActive, OminousSpiderTrialComplete,
        OminousSpiderTrialEjecting, OminousSpiderTrialCooldown, CaveSpiderTrialReady, CaveSpiderTrialActive,
        CaveSpiderTrialComplete, CaveSpiderTrialEjecting, CaveSpiderTrialCooldown, OminousCaveSpiderTrialReady,
        OminousCaveSpiderTrialActive, OminousCaveSpiderTrialComplete, OminousCaveSpiderTrialEjecting, OminousCaveSpiderTrialCooldown,
        SilverfishTrialReady, SilverfishTrialActive, SilverfishTrialComplete, SilverfishTrialEjecting,
        SilverfishTrialCooldown, OminousSilverfishTrialReady, OminousSilverfishTrialActive, OminousSilverfishTrialComplete,
        OminousSilverfishTrialEjecting, OminousSilverfishTrialCooldown, SlimeTrialReady, SlimeTrialActive,
        SlimeTrialComplete, SlimeTrialEjecting, SlimeTrialCooldown, OminousSlimeTrialReady,
        OminousSlimeTrialActive, OminousSlimeTrialComplete, OminousSlimeTrialEjecting, OminousSlimeTrialCooldown,
        BabyZombieTrialReady, BabyZombieTrialActive, BabyZombieTrialComplete, BabyZombieTrialEjecting,
        BabyZombieTrialCooldown, OminousBabyZombieTrialReady, OminousBabyZombieTrialActive, OminousBabyZombieTrialComplete,
        OminousBabyZombieTrialEjecting, OminousBabyZombieTrialCooldown, SkeletonTrialReady, SkeletonTrialActive,
        SkeletonTrialComplete, SkeletonTrialEjecting, SkeletonTrialCooldown, OminousSkeletonTrialReady,
        OminousSkeletonTrialActive, OminousSkeletonTrialComplete, OminousSkeletonTrialEjecting, OminousSkeletonTrialCooldown,
        StrayTrialReady, StrayTrialActive, StrayTrialComplete, StrayTrialEjecting,
        StrayTrialCooldown, OminousStrayTrialReady, OminousStrayTrialActive, OminousStrayTrialComplete,
        OminousStrayTrialEjecting, OminousStrayTrialCooldown, BoggedTrialReady, BoggedTrialActive,
        BoggedTrialComplete, BoggedTrialEjecting, BoggedTrialCooldown, OminousBoggedTrialReady,
        OminousBoggedTrialActive, OminousBoggedTrialComplete, OminousBoggedTrialEjecting, OminousBoggedTrialCooldown,
        SlowSkeletonTrialReady, SlowSkeletonTrialActive, SlowSkeletonTrialComplete, SlowSkeletonTrialEjecting,
        SlowSkeletonTrialCooldown, OminousSlowSkeletonTrialReady, OminousSlowSkeletonTrialActive, OminousSlowSkeletonTrialComplete,
        OminousSlowSkeletonTrialEjecting, OminousSlowSkeletonTrialCooldown, SlowStrayTrialReady, SlowStrayTrialActive,
        SlowStrayTrialComplete, SlowStrayTrialEjecting, SlowStrayTrialCooldown, OminousSlowStrayTrialReady,
        OminousSlowStrayTrialActive, OminousSlowStrayTrialComplete, OminousSlowStrayTrialEjecting, OminousSlowStrayTrialCooldown,
        SlowBoggedTrialReady, SlowBoggedTrialActive, SlowBoggedTrialComplete, SlowBoggedTrialEjecting,
        SlowBoggedTrialCooldown, OminousSlowBoggedTrialReady, OminousSlowBoggedTrialActive, OminousSlowBoggedTrialComplete,
        OminousSlowBoggedTrialEjecting, OminousSlowBoggedTrialCooldown, BreezeTrialReady, BreezeTrialActive,
        BreezeTrialComplete, BreezeTrialEjecting, BreezeTrialCooldown, OminousBreezeTrialReady,
        OminousBreezeTrialActive, OminousBreezeTrialComplete, OminousBreezeTrialEjecting, OminousBreezeTrialCooldown,
        CustomTrialReady, CustomTrialActive, CustomTrialComplete, CustomTrialEjecting,
        CustomTrialCooldown, OminousCustomTrialReady, OminousCustomTrialActive, OminousCustomTrialComplete,
        OminousCustomTrialEjecting, OminousCustomTrialCooldown
    ];
    Vault = 4319 => [];
    VaultEast = Vault => [
        VaultSouth, VaultWest, OminousVault, OminousVaultEast,
        OminousVaultSouth, OminousVaultWest, ActiveVault, ActiveVaultEast,
        ActiveVaultSouth, ActiveVaultWest, OminousActiveVault, OminousActiveVaultEast,
        OminousActiveVaultSouth, OminousActiveVaultWest, UnlockingVault, UnlockingVaultEast,
        UnlockingVaultSouth, UnlockingVaultWest, OminousUnlockingVault, OminousUnlockingVaultEast,
        OminousUnlockingVaultSouth, OminousUnlockingVaultWest, EjectingVault, EjectingVaultEast,
        EjectingVaultSouth, EjectingVaultWest, OminousEjectingVault, OminousEjectingVaultEast,
        OminousEjectingVaultSouth, OminousEjectingVaultWest
    ];
    // Heads keep twenty placements per power state, all sharing one stack.
    CreeperHead = 4320 => [];
    CreeperHeadSsw = CreeperHead => [
        CreeperHeadSw, CreeperHeadWsw,
        CreeperHeadW, CreeperHeadWnw, CreeperHeadNw, CreeperHeadNnw,
        CreeperHeadN, CreeperHeadNne, CreeperHeadNe, CreeperHeadEne,
        CreeperHeadE, CreeperHeadEse, CreeperHeadSe, CreeperHeadSse,
        CreeperWallHeadS, CreeperWallHeadW, CreeperWallHeadN, CreeperWallHeadE,
        PoweredCreeperHead, PoweredCreeperHeadSsw, PoweredCreeperHeadSw, PoweredCreeperHeadWsw,
        PoweredCreeperHeadW, PoweredCreeperHeadWnw, PoweredCreeperHeadNw, PoweredCreeperHeadNnw,
        PoweredCreeperHeadN, PoweredCreeperHeadNne, PoweredCreeperHeadNe, PoweredCreeperHeadEne,
        PoweredCreeperHeadE, PoweredCreeperHeadEse, PoweredCreeperHeadSe, PoweredCreeperHeadSse,
        PoweredCreeperWallHeadS, PoweredCreeperWallHeadW, PoweredCreeperWallHeadN, PoweredCreeperWallHeadE
    ];
    DragonHead = 4321 => [];
    DragonHeadSsw = DragonHead => [
        DragonHeadSw, DragonHeadWsw,
        DragonHeadW, DragonHeadWnw, DragonHeadNw, DragonHeadNnw,
        DragonHeadN, DragonHeadNne, DragonHeadNe, DragonHeadEne,
        DragonHeadE, DragonHeadEse, DragonHeadSe, DragonHeadSse,
        DragonWallHeadS, DragonWallHeadW, DragonWallHeadN, DragonWallHeadE,
        PoweredDragonHead, PoweredDragonHeadSsw, PoweredDragonHeadSw, PoweredDragonHeadWsw,
        PoweredDragonHeadW, PoweredDragonHeadWnw, PoweredDragonHeadNw, PoweredDragonHeadNnw,
        PoweredDragonHeadN, PoweredDragonHeadNne, PoweredDragonHeadNe, PoweredDragonHeadEne,
        PoweredDragonHeadE, PoweredDragonHeadEse, PoweredDragonHeadSe, PoweredDragonHeadSse,
        PoweredDragonWallHeadS, PoweredDragonWallHeadW, PoweredDragonWallHeadN, PoweredDragonWallHeadE
    ];
    PiglinHead = 4322 => [];
    PiglinHeadSsw = PiglinHead => [
        PiglinHeadSw, PiglinHeadWsw,
        PiglinHeadW, PiglinHeadWnw, PiglinHeadNw, PiglinHeadNnw,
        PiglinHeadN, PiglinHeadNne, PiglinHeadNe, PiglinHeadEne,
        PiglinHeadE, PiglinHeadEse, PiglinHeadSe, PiglinHeadSse,
        PiglinWallHeadS, PiglinWallHeadW, PiglinWallHeadN, PiglinWallHeadE,
        PoweredPiglinHead, PoweredPiglinHeadSsw, PoweredPiglinHeadSw, PoweredPiglinHeadWsw,
        PoweredPiglinHeadW, PoweredPiglinHeadWnw, PoweredPiglinHeadNw, PoweredPiglinHeadNnw,
        PoweredPiglinHeadN, PoweredPiglinHeadNne, PoweredPiglinHeadNe, PoweredPiglinHeadEne,
        PoweredPiglinHeadE, PoweredPiglinHeadEse, PoweredPiglinHeadSe, PoweredPiglinHeadSse,
        PoweredPiglinWallHeadS, PoweredPiglinWallHeadW, PoweredPiglinWallHeadN, PoweredPiglinWallHeadE
    ];
    PlayerHead = 4323 => [];
    PlayerHeadSsw = PlayerHead => [
        PlayerHeadSw, PlayerHeadWsw,
        PlayerHeadW, PlayerHeadWnw, PlayerHeadNw, PlayerHeadNnw,
        PlayerHeadN, PlayerHeadNne, PlayerHeadNe, PlayerHeadEne,
        PlayerHeadE, PlayerHeadEse, PlayerHeadSe, PlayerHeadSse,
        PlayerWallHeadS, PlayerWallHeadW, PlayerWallHeadN, PlayerWallHeadE,
        PoweredPlayerHead, PoweredPlayerHeadSsw, PoweredPlayerHeadSw, PoweredPlayerHeadWsw,
        PoweredPlayerHeadW, PoweredPlayerHeadWnw, PoweredPlayerHeadNw, PoweredPlayerHeadNnw,
        PoweredPlayerHeadN, PoweredPlayerHeadNne, PoweredPlayerHeadNe, PoweredPlayerHeadEne,
        PoweredPlayerHeadE, PoweredPlayerHeadEse, PoweredPlayerHeadSe, PoweredPlayerHeadSse,
        PoweredPlayerWallHeadS, PoweredPlayerWallHeadW, PoweredPlayerWallHeadN, PoweredPlayerWallHeadE
    ];
    SkeletonSkull = 4324 => [];
    SkeletonSkullSsw = SkeletonSkull => [
        SkeletonSkullSw, SkeletonSkullWsw,
        SkeletonSkullW, SkeletonSkullWnw, SkeletonSkullNw, SkeletonSkullNnw,
        SkeletonSkullN, SkeletonSkullNne, SkeletonSkullNe, SkeletonSkullEne,
        SkeletonSkullE, SkeletonSkullEse, SkeletonSkullSe, SkeletonSkullSse,
        SkeletonWallSkullS, SkeletonWallSkullW, SkeletonWallSkullN, SkeletonWallSkullE,
        PoweredSkeletonSkull, PoweredSkeletonSkullSsw, PoweredSkeletonSkullSw, PoweredSkeletonSkullWsw,
        PoweredSkeletonSkullW, PoweredSkeletonSkullWnw, PoweredSkeletonSkullNw, PoweredSkeletonSkullNnw,
        PoweredSkeletonSkullN, PoweredSkeletonSkullNne, PoweredSkeletonSkullNe, PoweredSkeletonSkullEne,
        PoweredSkeletonSkullE, PoweredSkeletonSkullEse, PoweredSkeletonSkullSe, PoweredSkeletonSkullSse,
        PoweredSkeletonWallSkullS, PoweredSkeletonWallSkullW, PoweredSkeletonWallSkullN, PoweredSkeletonWallSkullE
    ];
    WitherSkeletonSkull = 4325 => [];
    WitherSkeletonSkullSsw = WitherSkeletonSkull => [
        WitherSkeletonSkullSw, WitherSkeletonSkullWsw,
        WitherSkeletonSkullW, WitherSkeletonSkullWnw, WitherSkeletonSkullNw, WitherSkeletonSkullNnw,
        WitherSkeletonSkullN, WitherSkeletonSkullNne, WitherSkeletonSkullNe, WitherSkeletonSkullEne,
        WitherSkeletonSkullE, WitherSkeletonSkullEse, WitherSkeletonSkullSe, WitherSkeletonSkullSse,
        WitherSkeletonWallSkullS, WitherSkeletonWallSkullW, WitherSkeletonWallSkullN, WitherSkeletonWallSkullE,
        PoweredWitherSkeletonSkull, PoweredWitherSkeletonSkullSsw, PoweredWitherSkeletonSkullSw, PoweredWitherSkeletonSkullWsw,
        PoweredWitherSkeletonSkullW, PoweredWitherSkeletonSkullWnw, PoweredWitherSkeletonSkullNw, PoweredWitherSkeletonSkullNnw,
        PoweredWitherSkeletonSkullN, PoweredWitherSkeletonSkullNne, PoweredWitherSkeletonSkullNe, PoweredWitherSkeletonSkullEne,
        PoweredWitherSkeletonSkullE, PoweredWitherSkeletonSkullEse, PoweredWitherSkeletonSkullSe, PoweredWitherSkeletonSkullSse,
        PoweredWitherSkeletonWallSkullS, PoweredWitherSkeletonWallSkullW, PoweredWitherSkeletonWallSkullN, PoweredWitherSkeletonWallSkullE
    ];
    ZombieHead = 4326 => [];
    ZombieHeadSsw = ZombieHead => [
        ZombieHeadSw, ZombieHeadWsw,
        ZombieHeadW, ZombieHeadWnw, ZombieHeadNw, ZombieHeadNnw,
        ZombieHeadN, ZombieHeadNne, ZombieHeadNe, ZombieHeadEne,
        ZombieHeadE, ZombieHeadEse, ZombieHeadSe, ZombieHeadSse,
        ZombieWallHeadS, ZombieWallHeadW, ZombieWallHeadN, ZombieWallHeadE,
        PoweredZombieHead, PoweredZombieHeadSsw, PoweredZombieHeadSw, PoweredZombieHeadWsw,
        PoweredZombieHeadW, PoweredZombieHeadWnw, PoweredZombieHeadNw, PoweredZombieHeadNnw,
        PoweredZombieHeadN, PoweredZombieHeadNne, PoweredZombieHeadNe, PoweredZombieHeadEne,
        PoweredZombieHeadE, PoweredZombieHeadEse, PoweredZombieHeadSe, PoweredZombieHeadSse,
        PoweredZombieWallHeadS, PoweredZombieWallHeadW, PoweredZombieWallHeadN, PoweredZombieWallHeadE
    ];
} { // Generated shelves and pots.
    CalibratedSculkSensor = 4329 => [];
    CalibratedSculkSensorWet = CalibratedSculkSensor => [
        CalibratedSculkSensorActive, CalibratedSculkSensorWetActive, CalibratedSculkSensorCooldown, CalibratedSculkSensorWetCooldown,
        CalibratedSculkSensorEast, CalibratedSculkSensorWetEast, CalibratedSculkSensorEastActive, CalibratedSculkSensorWetEastActive,
        CalibratedSculkSensorEastCooldown, CalibratedSculkSensorWetEastCooldown, CalibratedSculkSensorSouth, CalibratedSculkSensorWetSouth,
        CalibratedSculkSensorSouthActive, CalibratedSculkSensorWetSouthActive, CalibratedSculkSensorSouthCooldown, CalibratedSculkSensorWetSouthCooldown,
        CalibratedSculkSensorWest, CalibratedSculkSensorWetWest, CalibratedSculkSensorWestActive, CalibratedSculkSensorWetWestActive,
        CalibratedSculkSensorWestCooldown, CalibratedSculkSensorWetWestCooldown
    ];
    Sculk = 4330 => [];;
    SculkCatalyst = 4331 => [];
    SculkCatalystBloom = SculkCatalyst => [];
    SculkSensor = 4332 => [];
    SculkSensorWet = SculkSensor => [
        SculkSensorActive, SculkSensorWetActive, SculkSensorCooldown, SculkSensorWetCooldown
    ];
    SculkShrieker = 4333 => [];
    SculkShriekerWet = SculkShrieker => [
        SculkShriekerActive, SculkShriekerWetActive
    ];
    SculkVein = 4334 => [];
    SculkVeinWetMask1 = SculkVein => [
        SculkVeinMask2, SculkVeinWetMask2, SculkVeinMask3, SculkVeinWetMask3,
        SculkVeinMask4, SculkVeinWetMask4, SculkVeinMask5, SculkVeinWetMask5,
        SculkVeinMask6, SculkVeinWetMask6, SculkVeinMask7, SculkVeinWetMask7,
        SculkVeinMask8, SculkVeinWetMask8, SculkVeinMask9, SculkVeinWetMask9,
        SculkVeinMask10, SculkVeinWetMask10, SculkVeinMask11, SculkVeinWetMask11,
        SculkVeinMask12, SculkVeinWetMask12, SculkVeinMask13, SculkVeinWetMask13,
        SculkVeinMask14, SculkVeinWetMask14, SculkVeinMask15, SculkVeinWetMask15,
        SculkVeinMask16, SculkVeinWetMask16, SculkVeinMask17, SculkVeinWetMask17,
        SculkVeinMask18, SculkVeinWetMask18, SculkVeinMask19, SculkVeinWetMask19,
        SculkVeinMask20, SculkVeinWetMask20, SculkVeinMask21, SculkVeinWetMask21,
        SculkVeinMask22, SculkVeinWetMask22, SculkVeinMask23, SculkVeinWetMask23,
        SculkVeinMask24, SculkVeinWetMask24, SculkVeinMask25, SculkVeinWetMask25,
        SculkVeinMask26, SculkVeinWetMask26, SculkVeinMask27, SculkVeinWetMask27,
        SculkVeinMask28, SculkVeinWetMask28, SculkVeinMask29, SculkVeinWetMask29,
        SculkVeinMask30, SculkVeinWetMask30, SculkVeinMask31, SculkVeinWetMask31,
        SculkVeinMask32, SculkVeinWetMask32, SculkVeinMask33, SculkVeinWetMask33,
        SculkVeinMask34, SculkVeinWetMask34, SculkVeinMask35, SculkVeinWetMask35,
        SculkVeinMask36, SculkVeinWetMask36, SculkVeinMask37, SculkVeinWetMask37,
        SculkVeinMask38, SculkVeinWetMask38, SculkVeinMask39, SculkVeinWetMask39,
        SculkVeinMask40, SculkVeinWetMask40, SculkVeinMask41, SculkVeinWetMask41,
        SculkVeinMask42, SculkVeinWetMask42, SculkVeinMask43, SculkVeinWetMask43,
        SculkVeinMask44, SculkVeinWetMask44, SculkVeinMask45, SculkVeinWetMask45,
        SculkVeinMask46, SculkVeinWetMask46, SculkVeinMask47, SculkVeinWetMask47,
        SculkVeinMask48, SculkVeinWetMask48, SculkVeinMask49, SculkVeinWetMask49,
        SculkVeinMask50, SculkVeinWetMask50, SculkVeinMask51, SculkVeinWetMask51,
        SculkVeinMask52, SculkVeinWetMask52, SculkVeinMask53, SculkVeinWetMask53,
        SculkVeinMask54, SculkVeinWetMask54, SculkVeinMask55, SculkVeinWetMask55,
        SculkVeinMask56, SculkVeinWetMask56, SculkVeinMask57, SculkVeinWetMask57,
        SculkVeinMask58, SculkVeinWetMask58, SculkVeinMask59, SculkVeinWetMask59,
        SculkVeinMask60, SculkVeinWetMask60, SculkVeinMask61, SculkVeinWetMask61,
        SculkVeinMask62, SculkVeinWetMask62, SculkVeinMask63, SculkVeinWetMask63
    ];
    SuspiciousSand = 4335 => [];
    SuspiciousSand1 = SuspiciousSand => [SuspiciousSand2, SuspiciousSand3];
    SuspiciousGravel = 4336 => [];
    SuspiciousGravel1 = SuspiciousGravel => [SuspiciousGravel2, SuspiciousGravel3],
    DesertWellSand = SuspiciousSand => [
        DesertWellSand1Up, DesertWellSand1Down, DesertWellSand1North,
        DesertWellSand1East, DesertWellSand1South, DesertWellSand1West,
        DesertWellSand2Up, DesertWellSand2Down, DesertWellSand2North,
        DesertWellSand2East, DesertWellSand2South, DesertWellSand2West,
        DesertWellSand3Up, DesertWellSand3Down, DesertWellSand3North,
        DesertWellSand3East, DesertWellSand3South, DesertWellSand3West
    ];
    ShulkerBox = 4337 => [],
    WhiteShulkerBox = 4338 => [],
    OrangeShulkerBox = 4339 => [],
    MagentaShulkerBox = 4340 => [],
    LightBlueShulkerBox = 4341 => [],
    YellowShulkerBox = 4342 => [],
    LimeShulkerBox = 4343 => [],
    PinkShulkerBox = 4344 => [],
    GrayShulkerBox = 4345 => [],
    LightGrayShulkerBox = 4346 => [],
    CyanShulkerBox = 4347 => [],
    PurpleShulkerBox = 4348 => [],
    BlueShulkerBox = 4349 => [],
    BrownShulkerBox = 4350 => [],
    GreenShulkerBox = 4351 => [],
    RedShulkerBox = 4352 => [],
    BlackShulkerBox = 4353 => [];
    ShulkerBoxDown = ShulkerBox => [ShulkerBoxNorth, ShulkerBoxEast, ShulkerBoxSouth, ShulkerBoxWest],
    WhiteShulkerBoxDown = WhiteShulkerBox => [WhiteShulkerBoxNorth, WhiteShulkerBoxEast, WhiteShulkerBoxSouth, WhiteShulkerBoxWest],
    OrangeShulkerBoxDown = OrangeShulkerBox => [OrangeShulkerBoxNorth, OrangeShulkerBoxEast, OrangeShulkerBoxSouth, OrangeShulkerBoxWest],
    MagentaShulkerBoxDown = MagentaShulkerBox => [MagentaShulkerBoxNorth, MagentaShulkerBoxEast, MagentaShulkerBoxSouth, MagentaShulkerBoxWest],
    LightBlueShulkerBoxDown = LightBlueShulkerBox => [LightBlueShulkerBoxNorth, LightBlueShulkerBoxEast, LightBlueShulkerBoxSouth, LightBlueShulkerBoxWest],
    YellowShulkerBoxDown = YellowShulkerBox => [YellowShulkerBoxNorth, YellowShulkerBoxEast, YellowShulkerBoxSouth, YellowShulkerBoxWest],
    LimeShulkerBoxDown = LimeShulkerBox => [LimeShulkerBoxNorth, LimeShulkerBoxEast, LimeShulkerBoxSouth, LimeShulkerBoxWest],
    PinkShulkerBoxDown = PinkShulkerBox => [PinkShulkerBoxNorth, PinkShulkerBoxEast, PinkShulkerBoxSouth, PinkShulkerBoxWest],
    GrayShulkerBoxDown = GrayShulkerBox => [GrayShulkerBoxNorth, GrayShulkerBoxEast, GrayShulkerBoxSouth, GrayShulkerBoxWest],
    LightGrayShulkerBoxDown = LightGrayShulkerBox => [LightGrayShulkerBoxNorth, LightGrayShulkerBoxEast, LightGrayShulkerBoxSouth, LightGrayShulkerBoxWest],
    CyanShulkerBoxDown = CyanShulkerBox => [CyanShulkerBoxNorth, CyanShulkerBoxEast, CyanShulkerBoxSouth, CyanShulkerBoxWest],
    PurpleShulkerBoxDown = PurpleShulkerBox => [PurpleShulkerBoxNorth, PurpleShulkerBoxEast, PurpleShulkerBoxSouth, PurpleShulkerBoxWest],
    BlueShulkerBoxDown = BlueShulkerBox => [BlueShulkerBoxNorth, BlueShulkerBoxEast, BlueShulkerBoxSouth, BlueShulkerBoxWest],
    BrownShulkerBoxDown = BrownShulkerBox => [BrownShulkerBoxNorth, BrownShulkerBoxEast, BrownShulkerBoxSouth, BrownShulkerBoxWest],
    GreenShulkerBoxDown = GreenShulkerBox => [GreenShulkerBoxNorth, GreenShulkerBoxEast, GreenShulkerBoxSouth, GreenShulkerBoxWest],
    RedShulkerBoxDown = RedShulkerBox => [RedShulkerBoxNorth, RedShulkerBoxEast, RedShulkerBoxSouth, RedShulkerBoxWest],
    BlackShulkerBoxDown = BlackShulkerBox => [BlackShulkerBoxNorth, BlackShulkerBoxEast, BlackShulkerBoxSouth, BlackShulkerBoxWest];
} // Generated wooden shelves. Append later groups below.
    Beetroots = 4367 => [],
    PitcherCrop = 4368 => [],
    PitcherPlant = 4369 => [],
    Torchflower = 4370 => [],
    TorchflowerCrop = 4371 => [];
    Beetroots1 = Beetroots => [Beetroots2, Beetroots3],
    PitcherCrop1 = PitcherCrop => [PitcherCrop2, PitcherCrop3, PitcherCrop4,
        PitcherCrop3Upper, PitcherCrop4Upper],
    PitcherPlantUpper = PitcherPlant => [],
    TorchflowerCrop1 = TorchflowerCrop => [],
    PottedTorchflower = FlowerPot => [];
    DriedGhast = 4373 => [],
    Frogspawn = 4374 => [],
    SnifferEgg = 4375 => [],
    TurtleEgg = 4376 => [];
    DriedGhastEast = DriedGhast => [
        DriedGhastSouth, DriedGhastWest,
        DriedGhast1, DriedGhast1East, DriedGhast1South, DriedGhast1West,
        DriedGhast2, DriedGhast2East, DriedGhast2South, DriedGhast2West,
        DriedGhast3, DriedGhast3East, DriedGhast3South, DriedGhast3West,
        WetDriedGhast, WetDriedGhastEast, WetDriedGhastSouth, WetDriedGhastWest,
        WetDriedGhast1, WetDriedGhast1East, WetDriedGhast1South, WetDriedGhast1West,
        WetDriedGhast2, WetDriedGhast2East, WetDriedGhast2South, WetDriedGhast2West,
        WetDriedGhast3, WetDriedGhast3East, WetDriedGhast3South, WetDriedGhast3West
    ],
    SnifferEgg1 = SnifferEgg => [SnifferEgg2],
    TurtleEggPair = TurtleEgg => [
        TurtleEggTrio, TurtleEggQuartet,
        TurtleEgg1, TurtleEgg1Pair, TurtleEgg1Trio, TurtleEgg1Quartet,
        TurtleEgg2, TurtleEgg2Pair, TurtleEgg2Trio, TurtleEgg2Quartet
    ];
    Dropper = 4377 => [];
    DropperPose1 = Dropper => [DropperPose2, DropperPose3, DropperPose4, DropperPose5, DropperPose6, DropperPose7, DropperPose8, DropperPose9, DropperPose10, DropperPose11];
    Crafter = 4378 => [];
    CrafterPose1 = Crafter => [CrafterPose2, CrafterPose3, CrafterPose4, CrafterPose5, CrafterPose6, CrafterPose7, CrafterPose8, CrafterPose9, CrafterPose10, CrafterPose11, CrafterPose12, CrafterPose13, CrafterPose14, CrafterPose15, CrafterPose16, CrafterPose17, CrafterPose18, CrafterPose19, CrafterPose20, CrafterPose21, CrafterPose22, CrafterPose23, CrafterPose24, CrafterPose25, CrafterPose26, CrafterPose27, CrafterPose28, CrafterPose29, CrafterPose30, CrafterPose31, CrafterPose32, CrafterPose33, CrafterPose34, CrafterPose35, CrafterPose36, CrafterPose37, CrafterPose38, CrafterPose39, CrafterPose40, CrafterPose41, CrafterPose42, CrafterPose43, CrafterPose44, CrafterPose45, CrafterPose46, CrafterPose47];
    Scaffolding = 4379 => [];
    Scaffolding6 = Scaffolding => [
        Scaffolding5, Scaffolding4, Scaffolding3, Scaffolding2, Scaffolding1, Scaffolding0,
        ScaffoldingBottom7, ScaffoldingBottom6, ScaffoldingBottom5, ScaffoldingBottom4,
        ScaffoldingBottom3, ScaffoldingBottom2, ScaffoldingBottom1, ScaffoldingBottom0,
        WetScaffolding7, WetScaffolding6, WetScaffolding5, WetScaffolding4,
        WetScaffolding3, WetScaffolding2, WetScaffolding1, WetScaffolding0,
        WetScaffoldingBottom7, WetScaffoldingBottom6, WetScaffoldingBottom5, WetScaffoldingBottom4,
        WetScaffoldingBottom3, WetScaffoldingBottom2, WetScaffoldingBottom1, WetScaffoldingBottom0
    ];
    Beacon = 4380 => [],
    Conduit = 4381 => [];
    BeaconSpeed = Beacon => [
        BeaconHaste, BeaconResistance, BeaconJump, BeaconStrength,
        BeaconSpeedII, BeaconHasteII, BeaconResistanceII, BeaconJumpII, BeaconStrengthII,
        BeaconSpeedRegen, BeaconHasteRegen, BeaconResistanceRegen, BeaconJumpRegen, BeaconStrengthRegen
    ],
    WetConduit = Conduit => [];
    EndGateway = 4382 => [], Lodestone = 4383 => [], RespawnAnchor = 4384 => [];
    RespawnAnchor1 = RespawnAnchor => [RespawnAnchor2, RespawnAnchor3, RespawnAnchor4];
    BrittleIce = 4385 => [];
    BrittleIce1 = BrittleIce => [BrittleIce2, BrittleIce3];
    FrostedIce = 4386 => [];
    FrostedIce1 = FrostedIce => [FrostedIce2, FrostedIce3];
    IceCrystal = 4387 => [];
    IceCrystalDown = IceCrystal => [
        IceCrystalNorth, IceCrystalEast, IceCrystalSouth, IceCrystalWest,
        WetIceCrystal, WetIceCrystalDown, WetIceCrystalNorth, WetIceCrystalEast,
        WetIceCrystalSouth, WetIceCrystalWest
    ];
    Icicle = 4388 => [];
    IcicleMerge = Icicle => [
        IcicleFrustum, IcicleMiddle, IcicleBase,
        HangingIcicle, HangingIcicleMerge, HangingIcicleFrustum, HangingIcicleMiddle, HangingIcicleBase,
        WetIcicle, WetIcicleMerge, WetIcicleFrustum, WetIcicleMiddle, WetIcicleBase,
        WetHangingIcicle, WetHangingIcicleMerge, WetHangingIcicleFrustum,
        WetHangingIcicleMiddle, WetHangingIcicleBase
    ];
    Barrier = 4389 => [],
    Light = 4390 => [],
    StructureVoid = 4391 => [],
    CaveAir = 4392 => [],
    VoidAir = 4393 => [];
    WetBarrier = Barrier => [],
    Light0 = Light => [
        Light1, Light2, Light3, Light4, Light5, Light6, Light7,
        Light8, Light9, Light10, Light11, Light12, Light13, Light14, WetLight,
        WetLight0, WetLight1, WetLight2, WetLight3, WetLight4, WetLight5, WetLight6, WetLight7,
        WetLight8, WetLight9, WetLight10, WetLight11, WetLight12, WetLight13, WetLight14
    ];
    CommandBlock = 4394 => [];
    CommandBlock1 = CommandBlock => [
        CommandBlock2, CommandBlock3, CommandBlock4, CommandBlock5, CommandBlock6,
        CommandBlock7, CommandBlock8, CommandBlock9, CommandBlock10, CommandBlock11
    ];
    ChainCommandBlock = 4395 => [];
    ChainCommandBlock1 = ChainCommandBlock => [
        ChainCommandBlock2, ChainCommandBlock3, ChainCommandBlock4, ChainCommandBlock5, ChainCommandBlock6,
        ChainCommandBlock7, ChainCommandBlock8, ChainCommandBlock9, ChainCommandBlock10, ChainCommandBlock11
    ];
    RepeatingCommandBlock = 4396 => [];
    RepeatingCommandBlock1 = RepeatingCommandBlock => [
        RepeatingCommandBlock2, RepeatingCommandBlock3, RepeatingCommandBlock4, RepeatingCommandBlock5, RepeatingCommandBlock6,
        RepeatingCommandBlock7, RepeatingCommandBlock8, RepeatingCommandBlock9, RepeatingCommandBlock10, RepeatingCommandBlock11
    ];
    Jigsaw = 4397 => [];
    Jigsaw1 = Jigsaw => [
        Jigsaw2, Jigsaw3, Jigsaw4, Jigsaw5, Jigsaw6,
        Jigsaw7, Jigsaw8, Jigsaw9, Jigsaw10, Jigsaw11
    ];
    StructureBlock = 4398 => [];
    StructureSave = StructureBlock => [StructureLoad, StructureCorner];
    TestBlock = 4399 => [];
    TestLog = TestBlock => [TestFail, TestAccept];
    TestInstanceBlock = 4400 => [];
    TestRunning = TestInstanceBlock => [TestPassed, TestFailed, TestOptionalFailed],
    WarmRuinSand = SuspiciousSand => [
        WarmRuinSand1Up, WarmRuinSand1Down, WarmRuinSand1North,
        WarmRuinSand1East, WarmRuinSand1South, WarmRuinSand1West,
        WarmRuinSand2Up, WarmRuinSand2Down, WarmRuinSand2North,
        WarmRuinSand2East, WarmRuinSand2South, WarmRuinSand2West,
        WarmRuinSand3Up, WarmRuinSand3Down, WarmRuinSand3North,
        WarmRuinSand3East, WarmRuinSand3South, WarmRuinSand3West
    ],
    // Keep the original one-to-five slice counts at their saved indices.
    CakeSix = Cake => [],
    ColdRuinGravel = SuspiciousGravel => [
        ColdRuinGravel1Up, ColdRuinGravel1Down, ColdRuinGravel1North,
        ColdRuinGravel1East, ColdRuinGravel1South, ColdRuinGravel1West,
        ColdRuinGravel2Up, ColdRuinGravel2Down, ColdRuinGravel2North,
        ColdRuinGravel2East, ColdRuinGravel2South, ColdRuinGravel2West,
        ColdRuinGravel3Up, ColdRuinGravel3Down, ColdRuinGravel3North,
        ColdRuinGravel3East, ColdRuinGravel3South, ColdRuinGravel3West
    ],
    // Placed track. Keep the original unshaped item and world IDs readable.
    RailNorthSouth = Rail => [
        RailEastWest, RailUpEast, RailUpWest,
        RailUpSouth, RailUpNorth, RailSouthEast,
        RailSouthWest, RailNorthEast, RailNorthWest,
        WetRailNorthSouth, WetRailEastWest, WetRailUpEast,
        WetRailUpWest, WetRailUpSouth, WetRailUpNorth,
        WetRailSouthEast, WetRailSouthWest, WetRailNorthEast,
        WetRailNorthWest
    ],
    PoweredRailNorthSouth = PoweredRail => [
        PoweredRailEastWest, PoweredRailUpEast, PoweredRailUpWest,
        PoweredRailUpSouth, PoweredRailUpNorth, ActivePoweredRailNorthSouth,
        ActivePoweredRailEastWest, ActivePoweredRailUpEast, ActivePoweredRailUpWest,
        ActivePoweredRailUpSouth, ActivePoweredRailUpNorth, WetPoweredRailNorthSouth,
        WetPoweredRailEastWest, WetPoweredRailUpEast, WetPoweredRailUpWest,
        WetPoweredRailUpSouth, WetPoweredRailUpNorth, WetActivePoweredRailNorthSouth,
        WetActivePoweredRailEastWest, WetActivePoweredRailUpEast, WetActivePoweredRailUpWest,
        WetActivePoweredRailUpSouth, WetActivePoweredRailUpNorth
    ],
    DetectorRailNorthSouth = DetectorRail => [
        DetectorRailEastWest, DetectorRailUpEast, DetectorRailUpWest,
        DetectorRailUpSouth, DetectorRailUpNorth, ActiveDetectorRailNorthSouth,
        ActiveDetectorRailEastWest, ActiveDetectorRailUpEast, ActiveDetectorRailUpWest,
        ActiveDetectorRailUpSouth, ActiveDetectorRailUpNorth, WetDetectorRailNorthSouth,
        WetDetectorRailEastWest, WetDetectorRailUpEast, WetDetectorRailUpWest,
        WetDetectorRailUpSouth, WetDetectorRailUpNorth, WetActiveDetectorRailNorthSouth,
        WetActiveDetectorRailEastWest, WetActiveDetectorRailUpEast, WetActiveDetectorRailUpWest,
        WetActiveDetectorRailUpSouth, WetActiveDetectorRailUpNorth
    ],
    PumpkinStem0 = PumpkinStem => [
        PumpkinStem1, PumpkinStem2, PumpkinStem3, PumpkinStem4, PumpkinStem5, PumpkinStem6
    ],
    MelonStem0 = MelonStem => [
        MelonStem1, MelonStem2, MelonStem3, MelonStem4, MelonStem5, MelonStem6
    ],
    LavaFlow2 = FlowingLava => [LavaFlow3, LavaFlow4, LavaFlow5, LavaFlow6, LavaFlow7, FallingLava],
    SnowLayer2 = SnowLayer => [SnowLayer3, SnowLayer4, SnowLayer5, SnowLayer6, SnowLayer7, SnowLayer8],
    EndPortalFrameNorth = EndPortalFrame => [EndPortalFrameEast, EndPortalFrameSouth, EndPortalFrameWest],
    Vines1 = Vines => [Vines2, Vines3, Vines8, Vines9, Vines10, Vines11, Vines16,
        Vines17, Vines18, Vines19, Vines24, Vines25, Vines26, Vines27,
        Vines32, Vines33, Vines34, Vines35, Vines40, Vines41, Vines42,
        Vines43, Vines48, Vines49, Vines50, Vines51, Vines56, Vines57,
        Vines58, Vines59],
    TrailGravel = SuspiciousGravel => [
        TrailGravel1Up, TrailGravel1Down, TrailGravel1North,
        TrailGravel1East, TrailGravel1South, TrailGravel1West,
        TrailGravel2Up, TrailGravel2Down, TrailGravel2North,
        TrailGravel2East, TrailGravel2South, TrailGravel2West,
        TrailGravel3Up, TrailGravel3Down, TrailGravel3North,
        TrailGravel3East, TrailGravel3South, TrailGravel3West
    ],
    RareTrailGravel = SuspiciousGravel => [
        RareTrailGravel1Up, RareTrailGravel1Down, RareTrailGravel1North,
        RareTrailGravel1East, RareTrailGravel1South, RareTrailGravel1West,
        RareTrailGravel2Up, RareTrailGravel2Down, RareTrailGravel2North,
        RareTrailGravel2East, RareTrailGravel2South, RareTrailGravel2West,
        RareTrailGravel3Up, RareTrailGravel3Down, RareTrailGravel3North,
        RareTrailGravel3East, RareTrailGravel3South, RareTrailGravel3West
    ],
    DesertPyramidSand = SuspiciousSand => [
        DesertPyramidSand1Up, DesertPyramidSand1Down, DesertPyramidSand1North,
        DesertPyramidSand1East, DesertPyramidSand1South, DesertPyramidSand1West,
        DesertPyramidSand2Up, DesertPyramidSand2Down, DesertPyramidSand2North,
        DesertPyramidSand2East, DesertPyramidSand2South, DesertPyramidSand2West,
        DesertPyramidSand3Up, DesertPyramidSand3Down, DesertPyramidSand3North,
        DesertPyramidSand3East, DesertPyramidSand3South, DesertPyramidSand3West
    ],
    IronLeftDoorNorth = IronDoor => [
        OpenIronLeftDoorNorth, UpperIronLeftDoorNorth, UpperOpenIronLeftDoorNorth,
        IronLeftDoorEast, OpenIronLeftDoorEast, UpperIronLeftDoorEast, UpperOpenIronLeftDoorEast,
        IronLeftDoorSouth, OpenIronLeftDoorSouth, UpperIronLeftDoorSouth, UpperOpenIronLeftDoorSouth,
        IronLeftDoorWest, OpenIronLeftDoorWest, UpperIronLeftDoorWest, UpperOpenIronLeftDoorWest
    ],
    JackOLanternNorth = JackOLantern => [JackOLanternEast, JackOLanternWest],
    LeverFloorNorth = Lever => [
        OnLeverFloorNorth, LeverFloorEast, OnLeverFloorEast,
        LeverFloorSouth, OnLeverFloorSouth, LeverFloorWest, OnLeverFloorWest,
        LeverWallNorth, OnLeverWallNorth, LeverWallEast, OnLeverWallEast,
        LeverWallSouth, OnLeverWallSouth, LeverWallWest, OnLeverWallWest,
        LeverCeilingNorth, OnLeverCeilingNorth, LeverCeilingEast, OnLeverCeilingEast,
        LeverCeilingSouth, OnLeverCeilingSouth, LeverCeilingWest, OnLeverCeilingWest
    ],
    StoneButtonFloorNorth = StoneButton => [
        DownStoneButtonFloorNorth, StoneButtonFloorEast, DownStoneButtonFloorEast,
        StoneButtonFloorSouth, DownStoneButtonFloorSouth, StoneButtonFloorWest, DownStoneButtonFloorWest,
        StoneButtonWallNorth, DownStoneButtonWallNorth, StoneButtonWallEast, DownStoneButtonWallEast,
        StoneButtonWallSouth, DownStoneButtonWallSouth, StoneButtonWallWest, DownStoneButtonWallWest,
        StoneButtonCeilingNorth, DownStoneButtonCeilingNorth, StoneButtonCeilingEast, DownStoneButtonCeilingEast,
        StoneButtonCeilingSouth, DownStoneButtonCeilingSouth, StoneButtonCeilingWest, DownStoneButtonCeilingWest
    ],
    BrownMushroomBlock1 = BrownMushroomBlock => [
        BrownMushroomBlock2, BrownMushroomBlock3, FreshBrownMushroomBlock, BrownMushroomBlock5,
        BrownMushroomBlock6, BrownMushroomBlock7, BrownMushroomBlock8, BrownMushroomBlock9,
        BrownMushroomBlock10, BrownMushroomBlock11, BrownMushroomBlock12, BrownMushroomBlock13,
        BrownMushroomBlock14, BrownMushroomBlock15, BrownMushroomBlock16, BrownMushroomBlock17,
        BrownMushroomBlock18, BrownMushroomBlock19, BrownMushroomBlock20, BrownMushroomBlock21,
        BrownMushroomBlock22, BrownMushroomBlock23, BrownMushroomBlock24, BrownMushroomBlock25,
        BrownMushroomBlock26, BrownMushroomBlock27, BrownMushroomBlock28, BrownMushroomBlock29,
        BrownMushroomBlock30, BrownMushroomBlock31, BrownMushroomBlock32, BrownMushroomBlock33,
        BrownMushroomBlock34, BrownMushroomBlock35, BrownMushroomBlock36, BrownMushroomBlock37,
        BrownMushroomBlock38, BrownMushroomBlock39, BrownMushroomBlock40, BrownMushroomBlock41,
        BrownMushroomBlock42, BrownMushroomBlock43, BrownMushroomBlock44, BrownMushroomBlock45,
        BrownMushroomBlock46, BrownMushroomBlock47, BrownMushroomBlock48, BrownMushroomBlock49,
        BrownMushroomBlock50, BrownMushroomBlock51, BrownMushroomBlock52, BrownMushroomBlock53,
        BrownMushroomBlock54, BrownMushroomBlock55, BrownMushroomBlock56, BrownMushroomBlock57,
        BrownMushroomBlock58, BrownMushroomBlock59, BrownMushroomBlock60, BrownMushroomBlock61,
        BrownMushroomBlock62, BrownMushroomBlock63
    ],
    RedMushroomBlock1 = RedMushroomBlock => [
        RedMushroomBlock2, RedMushroomBlock3, FreshRedMushroomBlock, RedMushroomBlock5,
        RedMushroomBlock6, RedMushroomBlock7, RedMushroomBlock8, RedMushroomBlock9,
        RedMushroomBlock10, RedMushroomBlock11, RedMushroomBlock12, RedMushroomBlock13,
        RedMushroomBlock14, RedMushroomBlock15, RedMushroomBlock16, RedMushroomBlock17,
        RedMushroomBlock18, RedMushroomBlock19, RedMushroomBlock20, RedMushroomBlock21,
        RedMushroomBlock22, RedMushroomBlock23, RedMushroomBlock24, RedMushroomBlock25,
        RedMushroomBlock26, RedMushroomBlock27, RedMushroomBlock28, RedMushroomBlock29,
        RedMushroomBlock30, RedMushroomBlock31, RedMushroomBlock32, RedMushroomBlock33,
        RedMushroomBlock34, RedMushroomBlock35, RedMushroomBlock36, RedMushroomBlock37,
        RedMushroomBlock38, RedMushroomBlock39, RedMushroomBlock40, RedMushroomBlock41,
        RedMushroomBlock42, RedMushroomBlock43, RedMushroomBlock44, RedMushroomBlock45,
        RedMushroomBlock46, RedMushroomBlock47, RedMushroomBlock48, RedMushroomBlock49,
        RedMushroomBlock50, RedMushroomBlock51, RedMushroomBlock52, RedMushroomBlock53,
        RedMushroomBlock54, RedMushroomBlock55, RedMushroomBlock56, RedMushroomBlock57,
        RedMushroomBlock58, RedMushroomBlock59, RedMushroomBlock60, RedMushroomBlock61,
        RedMushroomBlock62, RedMushroomBlock63
    ],
    PaleMossFringe1 = PaleMossCarpet => [
        PaleMossFringe2, PaleMossFringe3, PaleMossFringe4, PaleMossFringe5,
        PaleMossFringe6, PaleMossFringe7, PaleMossFringe8, PaleMossFringe9,
        PaleMossFringe10, PaleMossFringe11, PaleMossFringe12, PaleMossFringe13,
        PaleMossFringe14
    ],
    RedstoneDot = RedstoneWire => [LitRedstoneDot],
    UnstableTnt = Tnt => [],
    Fire1 = Fire => [
        Fire2, Fire3, Fire4, Fire5, Fire6, Fire7, Fire8, Fire9, Fire10, Fire11, Fire12, Fire13, Fire14, Fire15
    ],
    RepeaterNorth = Repeater => [RepeaterEast, RepeaterSouth, RepeaterWest],
    PoweredRepeaterNorth = PoweredRepeater => [
        PoweredRepeaterEast, PoweredRepeaterSouth, PoweredRepeaterWest
    ];
}

impl Block {
    pub const fn is_tnt(self) -> bool {
        matches!(self, Self::Tnt | Self::UnstableTnt)
    }

    pub const fn anchor_charges(self) -> Option<u8> {
        if self.launch_id() == 4384 {
            Some((self as u16 - Self::RespawnAnchor as u16) as u8)
        } else {
            None
        }
    }

    pub const fn respawn_anchor(charges: u8) -> Option<Self> {
        if charges <= 4 {
            Some(Self::ALL[Self::RespawnAnchor as usize + charges as usize])
        } else {
            None
        }
    }
}

mod automation;
mod editor;
mod fire;
pub use editor::PropertyEdit;
mod rime;
pub use automation::Automation;
mod village;
pub use village::BellMount;
mod activator;
mod rail;
pub(crate) use rail::RailShape;
mod amethyst;
mod banner;
pub use banner::Banner;
mod apiary;
mod aquatic;
mod archaeology;
mod bamboo;
mod campfire;
mod candle;
mod chest;
mod coral;
mod relic;
mod sculk;
mod sensors;
mod shulker;
mod wild_growth;
mod workshop;
pub use coral::{Coral, CoralForm};
mod copper;
mod copper_fixture;
pub use copper_fixture::CopperFixture;
mod lantern;
mod rod;
pub use copper::{CopperBulb, CopperMaterial, CopperSound, Patina};
mod earthen;
mod flower_pot;
mod fungus;
mod garden;
pub use garden::{GardenDrop, GardenMaterial, GardenSound, GardenTool, Tilt};
mod head;
pub use head::Head;
mod hopper;
mod incubation;
mod joinery;
mod mangrove;
mod meadow;
mod orchard;
mod orientation;
mod pale;
mod quarry;
pub mod signs;
mod slabs;
mod stairs;
mod statue;
pub use statue::CopperStatue;
mod sulfur;
mod switches;
mod timber;
mod walls;
pub mod wood;
impl Block {
    /// Horizontal support distance, lower frame and water. The portable
    /// state has distance seven until its support is resolved at placement.
    pub const fn scaffolding(self) -> Option<(u8, bool, bool)> {
        if self.launch_id() != 4379 {
            return None;
        }
        let pose = self.pose(Self::Scaffolding6);
        Some((7 - (pose & 7), pose & 8 != 0, pose & 16 != 0))
    }

    pub const fn scaffold(distance: u8, bottom: bool, wet: bool) -> Self {
        assert!(distance <= 7);
        let pose = 7 - distance + bottom as u8 * 8 + wet as u8 * 16;
        Self::Scaffolding.at_pose(Self::Scaffolding6, pose)
    }

    /// Only unworked ice carries sliding momentum. Carving or laying
    /// bricks restores ordinary traction even on a double slab.
    pub const fn ice_friction(self) -> Option<f32> {
        match self {
            Self::Ice | Self::PackedIce => Some(0.98),
            b if matches!(b.launch_id(), 4385 | 4386) => Some(0.98),
            Self::BlueIce => Some(0.989),
            _ => None,
        }
    }

    /// Compact runtime and negotiated wire index. Disk IDs use the saved-state registry.
    pub const fn state_id(self) -> u16 {
        self as u16
    }
    pub fn from_state_id(id: u16) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }

    /// Each serving is part of the terrain. A second player, a new chunk
    /// subscriber and a restored world all see the same remaining portions.
    pub const fn cake(slices: u8) -> Self {
        match slices {
            0 => Self::Air,
            1..=5 => Self::ALL[Self::CakeOne as usize + slices as usize - 1],
            6 => Self::CakeSix,
            7 => Self::Cake,
            _ => panic!("invalid slice count"),
        }
    }
    pub const fn cake_slices(self) -> Option<u8> {
        match self {
            Self::Cake => Some(7),
            _ if self.cake_candle().is_some() => Some(7),
            Self::CakeSix => Some(6),
            Self::CakeOne | Self::CakeTwo | Self::CakeThree | Self::CakeFour | Self::CakeFive => {
                Some((self as u16 - Self::CakeOne as u16 + 1) as u8)
            }
            _ => None,
        }
    }

    /// The undyed candle is followed by the sixteen dye colors in item order.
    pub const fn candle_cake(candle: u16, lit: bool) -> Option<Self> {
        if !matches!(candle, 4200..=4216) {
            return None;
        }
        let offset = (candle - 4200) as usize * 2 + lit as usize;
        Some(Self::ALL[Self::CandleCake as usize + offset])
    }

    /// Portable candle ID and flame state. Serving always removes the candle.
    pub const fn cake_candle(self) -> Option<(u16, bool)> {
        let state = self.state_id();
        if state < Self::CandleCake.state_id() || state > Self::LitBlackCandleCake.state_id() {
            return None;
        }
        let pose = state - Self::CandleCake.state_id();
        Some((4200 + pose / 2, pose % 2 == 1))
    }

    /// (hanging, thickness). In palette order the profiles are tip, joined
    /// tip, frustum, middle and base. The portable item has no pose bits.
    pub const fn pointed_dripstone(self) -> Option<(bool, u8)> {
        if self.launch_id() != 4252 {
            return None;
        }
        let i = (self.state_id() - Self::PointedDripstone.state_id()) % 10;
        Some((i >= 5, (i % 5) as u8))
    }

    pub const fn dripstone(hanging: bool, thickness: u8, wet: bool) -> Self {
        assert!(thickness < 5);
        Self::ALL[Self::PointedDripstone as usize
            + thickness as usize
            + 5 * hanging as usize
            + 10 * wet as usize]
    }

    /// Signal strength and liquid or powder level, including an empty vessel.
    pub const fn cauldron_fill(self) -> Option<u8> {
        match self {
            Self::LavaCauldron => Some(3),
            _ => match self.powder_level() {
                Some(n) => Some(n),
                None => self.cauldron_level(),
            },
        }
    }

    /// Water stays in the terrain patch. The portable item always places
    /// the original empty vessel, even when picked from a filled one.
    pub const fn cauldron(level: u8) -> Self {
        match level {
            0 => Self::Cauldron,
            1 => Self::CauldronOne,
            2 => Self::CauldronTwo,
            3 => Self::CauldronFull,
            _ => panic!("invalid cauldron level"),
        }
    }
    pub const fn cauldron_level(self) -> Option<u8> {
        match self {
            Self::Cauldron => Some(0),
            Self::CauldronOne => Some(1),
            Self::CauldronTwo => Some(2),
            Self::CauldronFull => Some(3),
            _ => None,
        }
    }

    pub const fn powder_cauldron(level: u8) -> Self {
        match level {
            0 => Self::Cauldron,
            1 => Self::PowderCauldronOne,
            2 => Self::PowderCauldronTwo,
            3 => Self::PowderCauldronFull,
            _ => panic!("invalid powder snow level"),
        }
    }

    /// Keep water-only interactions from drawing bottles from powder.
    pub const fn powder_level(self) -> Option<u8> {
        match self {
            Self::PowderCauldronOne => Some(1),
            Self::PowderCauldronTwo => Some(2),
            Self::PowderCauldronFull => Some(3),
            _ => None,
        }
    }

    /// Keep the original forms addressable by saves and protocol IDs only.
    pub const fn is_legacy_millwater(self) -> bool {
        Self::is_legacy_item(self.launch_id())
    }

    pub const fn is_legacy_item(id: u16) -> bool {
        matches!(id, 123..=127)
    }

    pub const fn is_air(self) -> bool {
        matches!(self, Self::Air | Self::CaveAir | Self::VoidAir)
    }

    /// Keep stored air variants distinct in the palette and sparse edits.
    /// Existing game rules treat all three as empty space.
    pub const fn effective(self) -> Self {
        if self.is_air() { Self::Air } else { self }
    }

    /// These stacks require a grant. Ordinary Creative and pick block
    /// must never mint them from a world cell or a palette index.
    pub const fn is_operator_item(id: u16) -> bool {
        matches!(id, 4389..=4391) || Self::requires_operator(id)
    }

    /// Separate from grant-only markers. Operating these devices requires a
    /// Creative owner or a player in the host's trusted operator list.
    pub const fn requires_operator(id: u16) -> bool {
        matches!(id, 836 | 837) || Self::is_logic_item(id)
    }

    /// The caller also checks Creative mode before rendering markers.
    pub const fn operator_indicator(self, held_id: u16) -> bool {
        matches!(held_id, 4389..=4391) && self.launch_id() == held_id
    }

    pub const fn light(level: u8, wet: bool) -> Self {
        assert!(level <= 15);
        Self::Light.at_pose(Self::Light0, (level + 1) % 16 + 16 * wet as u8)
    }

    pub const fn light_level(self) -> Option<u8> {
        if self.launch_id() == 4390 {
            Some((self.pose(Self::Light0) + 15) % 16)
        } else {
            None
        }
    }

    pub const fn tideglass(level: u8) -> Self {
        assert!(level <= 15);
        Self::ALL[Self::Tideglass as usize + level as usize]
    }

    pub fn facing(self, [x, y, z]: [f32; 3]) -> Self {
        if let Some(mut banner) = self.banner() {
            banner.wall = false;
            banner.rotation = signs::turn([x, y, z], 1);
            return banner.block().unwrap();
        }
        if self.is_head() {
            let rotation = if x == 0. && z == 0. {
                0
            } else {
                ((x.atan2(-z) * (8. / std::f32::consts::PI)).round() as i8).rem_euclid(16) as u8
            };
            return self.head_pose(rotation, false, false).unwrap();
        }
        if let Some(device) = self.aimed_device([x, y, z]) {
            return device;
        }
        // Quarter turns from north, clockwise when viewed from above.
        let turn = if x.abs() > z.abs() {
            if x > 0. { 1 } else { 3 }
        } else if z > 0. {
            2
        } else {
            0
        };
        if let Some((_, stage, wet)) = self.dried_ghast_state() {
            return Self::dried_ghast((turn as u8 + 2) % 4, stage, wet);
        }
        if self.is_barrel() {
            let front = if y.abs() > x.abs().max(z.abs()) {
                if y < 0. { 4 } else { 5 }
            } else {
                (turn as u8 + 2) % 4
            };
            return self.barrel_pose(front, false);
        }
        if self.is_chest() {
            return self.chest_pose((turn as u8 + 2) % 4, 0);
        }
        if let Some(stair) = self.stair() {
            return stair.block(turn as u8, stair.upper, stair.wet);
        }
        self.turn_to(turn)
    }
    // Slabs and stairs gained species after their first three saved
    // item forms. Keep all serialized discriminants in their old order.
    const fn palette(id: u16) -> &'static [Self] {
        match id {
            138 => &[
                Self::OakSlab,
                Self::SpruceSlab,
                Self::BirchSlab,
                Self::JungleSlab,
                Self::AcaciaSlab,
                Self::DarkOakSlab,
                Self::MangroveSlab,
                Self::CherrySlab,
                Self::PaleOakSlab,
                Self::PoplarSlab,
                Self::CrimsonSlab,
                Self::WarpedSlab,
                Self::BambooSlab,
                Self::BambooMosaicSlab,
            ],
            141 => &[
                Self::OakStairs,
                Self::SpruceStairs,
                Self::BirchStairs,
                Self::JungleStairs,
                Self::AcaciaStairs,
                Self::DarkOakStairs,
                Self::MangroveStairs,
                Self::CherryStairs,
                Self::PaleOakStairs,
                Self::PoplarStairs,
                Self::CrimsonStairs,
                Self::WarpedStairs,
                Self::BambooStairs,
                Self::BambooMosaicStairs,
            ],
            _ => Self::original_palette(id),
        }
    }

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
            5 => &wood::PLANKS,
            17 => &[
                Self::Log,
                Self::SpruceLog,
                Self::BirchLog,
                Self::JungleLog,
                Self::AcaciaLog,
                Self::DarkOakLog,
                Self::MangroveLog,
                Self::CherryLog,
                Self::PaleOakLog,
                Self::PoplarLog,
                Self::CrimsonStem,
                Self::WarpedStem,
            ],
            18 => &[
                Self::Leaves,
                Self::SpruceLeaves,
                Self::BirchLeaves,
                Self::JungleLeaves,
                Self::AcaciaLeaves,
                Self::DarkOakLeaves,
                Self::MangroveLeaves,
                Self::CherryLeaves,
                Self::PaleOakLeaves,
                Self::YellowPoplarLeaves,
                Self::OrangePoplarLeaves,
                Self::RedPoplarLeaves,
            ],
            6 => &[
                Self::Sapling,
                Self::SpruceSapling,
                Self::BirchSapling,
                Self::JungleSapling,
                Self::AcaciaSapling,
                Self::DarkOakSapling,
                Self::MangrovePropagule,
                Self::CherrySapling,
                Self::PaleOakSapling,
                Self::PoplarSapling,
            ],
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
            _ => Self::palette(id),
        }
    }
    /// Glazed blocks have one color palette per compass direction, starting
    /// at north. Only the color goes into the inventory.
    pub fn glaze_turn(self) -> Option<u8> {
        (self.launch_id() == 235)
            .then(|| ((self as usize - Self::WhiteGlazedTerracotta as usize) / 16) as u8)
    }

    /// Wet panes are a second bank of states, never additional stack colors.
    pub fn with_pane_water(self, wet: bool) -> Self {
        if self.launch_id() == 160 {
            Self::palette(160)[16 * usize::from(wet) + usize::from(self.variant())]
        } else {
            self
        }
    }

    pub fn hardened(self) -> Option<Self> {
        if self.launch_id() != 252 {
            return None;
        }
        Self::from_item(251, u64::from(self.variant()))
    }
    pub fn from_item(id: u16, metadata: u64) -> Option<Self> {
        // An unconfigured light emits 15. Explicit levels 0..=15
        // use metadata 1..=16, distinct from the default item.
        if id == 4390 {
            return match metadata {
                0 => Some(Self::Light),
                1..=16 => Some(Self::light(metadata as u8 - 1, false)),
                _ => None,
            };
        }
        if matches!(id, 4392 | 4393) || Self::is_logic_item(id) && metadata != 0 {
            return None;
        }
        if matches!(id, 4337..=4353) {
            // Zero denotes an empty box. A filled one carries a server-issued
            // serial plus two dimension bits, exact even through JSON numbers.
            if metadata != 0 && (!(4..1 << 53).contains(&metadata) || metadata & 3 == 3) {
                return None;
            }
            return Self::from_launch_id(id);
        }
        if matches!(id, 4178 | 4229 | 4233 | 4273 | 4274 | 4280 | 4283)
            || (matches!(id, 4294 | 4295 | 4317..=4319) && metadata != 0)
        {
            return None;
        }
        if matches!(id, 236 | 237) {
            // A resident record is owned by the simulation. Keep a visible count
            // and level on the item so inventories can render it independently.
            let occupants = (metadata >> 3) & 3;
            let record = metadata >> 5;
            if (occupants == 0) != (record == 0)
                || metadata >= (1 << 53)
                || occupants != 0 && (record < 4 || record & 3 == 3)
            {
                return None;
            }
            return Self::from_launch_id(id)?.with_honey((metadata & 7) as u8);
        }
        if id == 238 {
            return (metadata == 0).then_some(Self::HoneyBlock);
        }
        if id == 214 {
            return (metadata == 0).then_some(Self::IronChain);
        }
        if matches!(
            id,
            63 | 64 | 68 | 72 | 85 | 96 | 107 | 206 | 212 | 213 | 323 | 324 | 600
        ) {
            return wood::get(metadata)?.fixture(id);
        }
        let palette = Self::palette(id);
        if !palette.is_empty() {
            if metadata >= 16 {
                return None;
            }
            return palette.get(usize::try_from(metadata).ok()?).copied();
        }
        if id == 26 && metadata != 0 {
            return (metadata < 16).then(|| Self::bed_state(metadata as usize, 0, false));
        }
        if (matches!(id, 43 | 44) && metadata >= 6)
            || (id == 5 && metadata >= wood::ALL.len() as u64)
            || (matches!(id, 17 | 18) && metadata >= 12)
            || (id == 6 && metadata >= 10)
        {
            return None;
        }
        let variants = Self::variants(id);
        if variants.is_empty() {
            Self::from_launch_id(id)
        } else {
            variants.get(usize::try_from(metadata).ok()?).copied()
        }
    }
    pub fn variant(self) -> u8 {
        if let Some(level) = self.light_level() {
            return if level == 15 { 0 } else { level + 1 };
        }
        if let Some(statue) = self.copper_statue() {
            return statue.pose;
        }
        if self.is_chest() {
            return self.chest_finish();
        }
        if let Some(coral) = self.coral() {
            return coral.variant();
        }
        if let Some(panel) = self.copper_fixture() {
            return panel.finish;
        }
        if let Some(index) = self.lattice_finish() {
            return index;
        }
        if self.bee_home() {
            return 0;
        }
        if self.launch_id() == 221 {
            return self.rod_finish();
        }
        if let Some(sign) = self.sign() {
            return sign.kind;
        }
        if self.is_copper_chain() {
            return self.chain_finish();
        }
        if self.launch_id() == 214 {
            return 0;
        }
        if let Some(kind) = self.fixture_kind() {
            return kind;
        }
        if self.is_garden() {
            return 0;
        }
        if let Some(upright) = self.along(1)
            && self != upright
        {
            return upright.variant();
        }
        if self.launch_id() == 26 {
            return (self.bed_offset() / 8) as u8;
        }
        if self.is_wall() {
            return self.wall_variant();
        }
        if let Some((base, _)) = self.stone_pillar() {
            return Self::palette(base.launch_id())
                .iter()
                .position(|&b| b == base)
                .unwrap() as u8;
        }
        if let Some(stair) = self.stair() {
            return stair.meta();
        }
        if let Some(slab) = self.slab() {
            return slab.meta;
        }
        match self {
            _ if self.nether_vine() < 0 => return 5,
            _ if self.nether_vine() > 0 => return 6,
            _ if self.propagule() => return 6,
            Self::WetMangroveRoots => return 0,
            _ if self.launch_id() == 160 && self.is_waterlogged() => {
                return (self as usize - Self::WhiteStainedGlassPaneWaterlogged as usize) as u8;
            }
            _ if self.launch_id() == 235 => {
                return ((self as usize - Self::WhiteGlazedTerracotta as usize) % 16) as u8;
            }
            Self::PlacedSpruceLeaves => return 1,
            Self::PlacedBirchLeaves => return 2,
            Self::PlacedJungleLeaves => return 3,
            Self::PlacedAcaciaLeaves => return 4,
            Self::PlacedDarkOakLeaves => return 5,
            Self::PlacedMangroveLeaves => return 6,
            Self::PlacedCherryLeaves => return 7,
            Self::PlacedPaleOakLeaves => return 8,
            Self::PlacedYellowPoplarLeaves => return 9,
            Self::PlacedOrangePoplarLeaves => return 10,
            Self::PlacedRedPoplarLeaves => return 11,
            _ => {}
        }
        Self::variants(self.launch_id())
            .iter()
            .position(|b| *b == self)
            .unwrap_or(0) as u8
    }
    /// Built into the hall. Picking one in Creative gives the portable item.
    pub const fn is_hall_fixture(self) -> bool {
        matches!(self, Self::TideSeal | Self::SunSeal | Self::HallCoffer)
    }
    pub fn trial_spawner(self) -> bool {
        (Self::TrialZombieSpawner.state_id()..=Self::TrialBreezeSpawner.state_id())
            .contains(&self.state_id())
    }

    pub const fn configured_spawner(self) -> bool {
        self.launch_id() == 52 && !matches!(self, Self::Spawner | Self::EmptySpawner)
    }

    pub const fn placed(self) -> Self {
        match self {
            Self::BrownMushroomBlock => Self::FreshBrownMushroomBlock,
            Self::RedMushroomBlock => Self::FreshRedMushroomBlock,
            Self::Leaves => Self::PlacedLeaves,
            Self::AzaleaLeaves => Self::PlacedAzaleaLeaves,
            Self::FloweringAzaleaLeaves => Self::PlacedFloweringAzaleaLeaves,
            Self::WetAzaleaLeaves => Self::WetPlacedAzaleaLeaves,
            Self::WetFloweringAzaleaLeaves => Self::WetPlacedFloweringAzaleaLeaves,
            Self::SpruceLeaves => Self::PlacedSpruceLeaves,
            Self::BirchLeaves => Self::PlacedBirchLeaves,
            Self::JungleLeaves => Self::PlacedJungleLeaves,
            Self::AcaciaLeaves => Self::PlacedAcaciaLeaves,
            Self::DarkOakLeaves => Self::PlacedDarkOakLeaves,
            Self::MangroveLeaves => Self::PlacedMangroveLeaves,
            Self::CherryLeaves => Self::PlacedCherryLeaves,
            Self::PaleOakLeaves => Self::PlacedPaleOakLeaves,
            Self::YellowPoplarLeaves => Self::PlacedYellowPoplarLeaves,
            Self::OrangePoplarLeaves => Self::PlacedOrangePoplarLeaves,
            Self::RedPoplarLeaves => Self::PlacedRedPoplarLeaves,
            b => b,
        }
    }
    pub const fn natural_leaves(self) -> bool {
        matches!(
            self,
            Self::Leaves
                | Self::SpruceLeaves
                | Self::BirchLeaves
                | Self::JungleLeaves
                | Self::AcaciaLeaves
                | Self::DarkOakLeaves
                | Self::MangroveLeaves
                | Self::CherryLeaves
                | Self::PaleOakLeaves
                | Self::YellowPoplarLeaves
                | Self::OrangePoplarLeaves
                | Self::RedPoplarLeaves
                | Self::AzaleaLeaves
                | Self::FloweringAzaleaLeaves
                | Self::WetAzaleaLeaves
                | Self::WetFloweringAzaleaLeaves
        )
    }
    /// The original wheat state remains ripe, including generated fields.
    pub const fn wheat(age: u8) -> Self {
        [
            Self::Wheat0,
            Self::Wheat1,
            Self::Wheat2,
            Self::Wheat3,
            Self::Wheat4,
            Self::Wheat5,
            Self::Wheat6,
            Self::Wheat,
        ][age as usize]
    }
    pub const fn wheat_age(self) -> Option<u8> {
        match self {
            Self::Wheat => Some(7),
            b if b.launch_id() == 59 => Some((b.state_id() - Self::Wheat0.state_id()) as u8),
            _ => None,
        }
    }
    pub const fn brewing_stand(wells: u8) -> Option<Self> {
        match wells {
            0 => Some(Self::BrewingStand),
            1 => Some(Self::BrewLeft),
            2 => Some(Self::BrewMiddle),
            3 => Some(Self::BrewLeftMiddle),
            4 => Some(Self::BrewRight),
            5 => Some(Self::BrewLeftRight),
            6 => Some(Self::BrewMiddleRight),
            7 => Some(Self::BrewFull),
            _ => None,
        }
    }

    pub const fn brewing_wells(self) -> Option<u8> {
        match self {
            Self::BrewingStand => Some(0),
            b if b.launch_id() == 117 => Some((b.state_id() - Self::BrewLeft.state_id() + 1) as u8),
            _ => None,
        }
    }

    pub const fn carrots(age: u8) -> Self {
        [
            Self::Carrots,
            Self::Carrots1,
            Self::Carrots2,
            Self::Carrots3,
            Self::Carrots4,
            Self::Carrots5,
            Self::Carrots6,
            Self::Carrots7,
        ][age as usize]
    }
    pub const fn carrot_age(self) -> Option<u8> {
        if self.launch_id() == 180 {
            Some((self.state_id() - Self::Carrots.state_id()) as u8)
        } else {
            None
        }
    }
    pub const fn crop_age(self) -> Option<u8> {
        match self.launch_id() {
            104 | 105 => self.young_stem_age(),
            180 => self.carrot_age(),
            4255 => self.potato_age(),
            4367 => self.beetroot_age(),
            4368 => self.pitcher_age(),
            4371 => self.torchflower_age(),
            _ => self.wheat_age(),
        }
    }

    pub const fn is_lit_redstone_ore(self) -> bool {
        matches!(self, Self::GlowingOre | Self::DeepslateGlowingOre)
    }

    /// Only a dark ore can enter the lit state. Repeated touches leave the
    /// existing random tick registration alone.
    pub const fn light_redstone_ore(self) -> Option<Self> {
        match self {
            Self::RedstoneOre => Some(Self::GlowingOre),
            Self::DeepslateRedstoneOre => Some(Self::DeepslateGlowingOre),
            _ => None,
        }
    }

    /// Plants, ore light, copper, rain collectors, snow and ice share one sampler.
    pub const fn ticks_randomly(self) -> bool {
        self.ticks_as_plant()
            || self.is_eyeblossom()
            || matches!(self, Self::HangingSulfurSpike)
            || matches!(self.pointed_dripstone(), Some((true, _)))
            || self.icicle().is_some()
            || self.can_oxidize()
            || self.is_lit_redstone_ore()
            || self.snow_layers().is_some()
            || matches!(self, Self::Ice | Self::BuddingAmethyst)
            || matches!(self.cauldron_level(), Some(0..=2))
            || matches!(self.powder_level(), Some(1..=2))
    }
    pub const fn ticks_as_plant(self) -> bool {
        self.launch_id() == 203
            || matches!(self.chorus_age(), Some(0..=4))
            || self.natural_leaves()
            || matches!(self.kelp_age(), Some(0..=24))
            || matches!(self.cave_age(), Some(0..=24))
            || self.nylium()
            || matches!(self.vine_age(), Some(0..=24))
            || matches!(
                self.launch_id(),
                2 | 6 | 39 | 40 | 60 | 81 | 83 | 104..=106 | 110 | 115
            )
            || matches!(self.sweet_berry_age(), Some(0..=2))
            || matches!(self.cocoa_age(), Some(0..=1))
            || match self.launch_id() {
                4367 => matches!(self.beetroot_age(), Some(0..=2)),
                4368 => matches!(
                    self,
                    Self::PitcherCrop
                        | Self::PitcherCrop1
                        | Self::PitcherCrop2
                        | Self::PitcherCrop3
                ),
                4371 => true,
                _ => matches!(self.crop_age(), Some(0..=6)),
            }
    }
    pub const fn is_fluid(self) -> bool {
        matches!(self.launch_id(), 8..=11 | 4229)
    }

    pub const fn is_fire(self) -> bool {
        matches!(self.launch_id(), 51 | 4233)
    }
    pub const fn is_hay_bale(self) -> bool {
        matches!(self, Self::HayBlock | Self::HayBlockX | Self::HayBlockZ)
    }

    pub fn is_solid(self) -> bool {
        if self.is_garden() {
            return match self.launch_id() {
                201 => matches!(
                    self.tilt(),
                    Some(Tilt::Flat | Tilt::Unstable | Tilt::Partial)
                ),
                182..=189 | 191..=194 => self.moss_fringe_mask() == 0,
                _ => false,
            };
        }
        !self.is_fluid()
            && !self.is_meadow()
            && !matches!(self.launch_id(), 4253 | 4255 | 4367..=4371 | 4374 | 4379 | 4390..=4393)
            && !self.is_banner()
            && !matches!(self.launch_id(), 4278..=4280 | 4282 | 4283)
            && self.launch_id() != 4334
            && !matches!(
                self.launch_id(),
                6 | 27
                    | 28
                    | 50
                    | 59
                    | 63
                    | 65
                    | 66
                    | 68
                    | 69
                    | 72
                    | 75
                    | 76
                    | 77
                    | 93
                    | 94
                    | 104
                    | 105
                    | 106
                    | 158
                    | 178
                    | 179
                    | 180
                    | 206
                    ..=208
                        | 211
                        | 212
                        | 215
                        | 217
                        | 223
                        | 247
                        | 248
                        | 250
                        | 4176
                        | 4273
                        | 4274
                        | 4305
                        | 4306
                        | 4308
            )
            && self != Self::BambooShoot
            && !self.is_open_door()
            && !self.is_open_gate()
            && !self.is_open_trapdoor()
            && !self.is_fire()
            && !matches!(
                self,
                Self::Air
                    | Self::GrassTuft
                    | Self::Fern
                    | Self::TallGrass
                    | Self::DeadBush
                    | Self::Flower
                    | Self::Rose
                    | Self::BrownMushroom
                    | Self::RedMushroom
                    | Self::RedstoneWire
                    | Self::RedstoneDot
                    | Self::LitRedstoneDot
                    | Self::NetherPortal
                    | Self::EndPortal
                    | Self::EndGateway
                    | Self::SnowLayer
                    | Self::NetherWart
                    | Self::SugarCane
                    | Self::Sunreed
                    | Self::Cobweb
                    | Self::PowderSnow
                    | Self::StonePlate
                    | Self::LitWire
                    | Self::DownStonePlate
            )
    }
    pub const fn emission(self) -> u8 {
        if let Some(level) = self.light_level() {
            return level;
        }
        if let Some((count, true)) = self.candle() {
            return 3 * count;
        }
        if self.berries() {
            return 14;
        }
        if let Some(bulb) = self.copper_bulb() {
            return if bulb.lit {
                [15, 12, 8, 4][bulb.finish as usize % 4]
            } else {
                0
            };
        }
        if self.launch_id() == 123 {
            return (self.state_id() - Self::Tideglass.state_id()) as u8;
        }
        match self {
            Self::Dayglass | Self::SunSeal | Self::TideSeal => 15,
            b if matches!(b.launch_id(), 4380 | 4381) => 15,
            b if b.launch_id() == 4387 => 4,
            b if b.launch_id() == 4235 => 5,
            b if b.launch_id() == 4237 => 4,
            b if b.launch_id() == 4238 => 2,
            b if b.launch_id() == 4239 => 1,
            Self::FireflyBush => 2,
            b if b.launch_id() == 4318 => match b.trial_state() {
                Some((_, _, 1)) => 4,
                Some((_, _, 2..=4)) => 8,
                _ => 0,
            },
            b if b.launch_id() == 4319 => {
                if matches!(b.vault_state(), Some((_, _, 0))) {
                    6
                } else {
                    12
                }
            }
            Self::CryingObsidian => 10,
            Self::RespawnAnchor1 => 3,
            Self::RespawnAnchor2 => 7,
            Self::RespawnAnchor3 => 11,
            Self::RespawnAnchor4 | Self::EndGateway => 15,
            b if matches!(b.launch_id(), 91 | 4224 | 4225 | 4228) => 15,
            Self::MagmaBlock => 3,
            b if b.launch_id() == 4278 => 7,
            b if b.launch_id() == 4281 && b.wet_aquatic() => 3 + 3 * b.pickle_count().unwrap(),
            Self::SoulFire => 10,
            b if b.campfire_lit() => {
                if b.launch_id() == 4246 {
                    15
                } else {
                    10
                }
            }
            b if matches!(b.launch_id(), 4329 | 4332) => 1,
            b if b.launch_id() == 4331 => 6,
            b if matches!(b.launch_id(), 4174 | 4179..=4186) => 15,
            b if matches!(b.launch_id(), 4175 | 4176) => 10,
            b if b.launch_id() == 4177 => 14,
            b if matches!(b.launch_id(), 116 | 240) => 7,
            Self::Waylamp | Self::HallCoffer => 12,
            b if b.is_lava() => 15,
            b if b.launch_id() == 51 => 15,
            Self::LavaCauldron
            | Self::Shroomlight
            | Self::Glowstone
            | Self::SeaLantern
            | Self::EndPortal => 15,
            Self::Torch
            | Self::WallTorchNorth
            | Self::WallTorchEast
            | Self::WallTorchSouth
            | Self::WallTorchWest
            | Self::CopperTorch
            | Self::CopperWallTorchNorth
            | Self::CopperWallTorchEast
            | Self::CopperWallTorchSouth
            | Self::CopperWallTorchWest => 14,
            b if b.is_lit_furnace() => 13,
            Self::NetherPortal => 11,
            _ if matches!(self.cake_candle(), Some((_, true))) => 3,
            _ if self.is_lit_redstone_ore() => 9,
            b if b.launch_id() == 76 => 7,
            Self::LitRedstoneLamp => 15,
            Self::BrownMushroom | Self::DragonEgg => 1,
            b if matches!(b.launch_id(), 117 | 120) => 1,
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
    assert_eq!(Block::CoalOre.state_id(), 10);
    assert_eq!(Block::ALL[5], Block::Water);
}
