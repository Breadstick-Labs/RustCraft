//! Translate the embedded structure palette into saved block states. The caller
//! resolves jigsaw replacements and handles authoring markers before mapping.
//! Joins (stairs, walls, panes, fences) are computed by RustCraft from neighbors.
use super::Materials;
use crate::Block;
use Block::*;

/// Precise properties for previews. Both generator palettes intentionally
/// keep their original snow, fire, door hinges, switches, caps, moss and vines.
pub(super) fn attachment(state: &str, turn: u64) -> Option<Block> {
    let state = state.strip_prefix("rustcraft:").unwrap_or(state);
    if state.starts_with("iron_door[")
        || state.starts_with("stone_button[")
        || state.starts_with("lever[")
        || state.starts_with("red_mushroom_block[")
        || state.starts_with("brown_mushroom_block[")
        || state.starts_with("pale_moss_carpet[")
        || state.starts_with("redstone_wire[")
        || state.starts_with("fire[")
    {
        return Some(mapped(Materials::Extended, state, turn, true));
    }
    if let Some(depth) = state.strip_prefix("snow[layers=") {
        return Block::snow_layer(depth.strip_suffix(']')?.parse().ok()?);
    }
    let flags = state.strip_prefix("vine[")?.strip_suffix(']')?;
    let mut mask = 0;
    for flag in flags.split(',') {
        let Some(name) = flag.strip_suffix("=true") else {
            continue;
        };
        if name == "up" {
            mask |= 8;
        } else {
            let side = ["north", "east", "south", "west"]
                .iter()
                .position(|&s| s == name)?;
            mask |= [16, 2, 32, 1][(side + (turn % 4) as usize) % 4];
        }
    }
    Block::vine(mask)
}

pub(super) fn map(materials: Materials, state: &str, turn: u64) -> Block {
    mapped(materials, state, turn, false)
}

fn mapped(materials: Materials, state: &str, turn: u64, preview: bool) -> Block {
    let state = state.strip_prefix("rustcraft:").unwrap_or(state);
    let Some((name, props)) = state.split_once('[') else {
        return material(materials, state);
    };
    let base = material(materials, name);
    let props = props.trim_end_matches(']');
    let prop = |key: &str| {
        props
            .split(',')
            .find_map(|entry| {
                let (k, v) = entry.split_once('=')?;
                (k == key).then_some(v)
            })
            .unwrap_or("")
    };
    let flag = |key| prop(key) == "true";
    let number = |key| prop(key).parse::<u8>().unwrap_or(0);
    let turn = (turn % 4) as usize;
    let wet = flag("waterlogged");

    // Both generator palettes placed the same fresh flame. Reading the
    // template's age in world generation would change unvisited columns.
    if preview && base == Fire {
        return Block::fire(number("age")).unwrap_or(Fire);
    }
    if base == Tnt && flag("unstable") {
        return UnstableTnt;
    }
    if preview && base == PaleMossCarpet && prop("bottom") == "false" {
        let mut mask = 0;
        for (i, side) in ["north", "east", "south", "west"].into_iter().enumerate() {
            if matches!(prop(side), "low" | "tall") {
                mask |= [4, 2, 8, 1][(i + turn) % 4];
            }
        }
        return Block::moss_fringe(mask).unwrap_or(Air);
    }

    if name.ends_with("_slab") {
        let slab = base.slab().unwrap();
        return match prop("type") {
            "double" => slab.double,
            "top" => slab.upper.with_waterlogged(wet),
            _ => slab.lower.with_waterlogged(wet),
        };
    }
    let axis = prop("axis");
    if !axis.is_empty() {
        let along = match axis {
            "y" => [0, 1, 0],
            _ if (axis == "x") == turn.is_multiple_of(2) => [1, 0, 0],
            _ => [0, 0, 1],
        };
        if base == CreakingHeart {
            let phase = match prop("creaking_heart_state") {
                "dormant" => 1,
                "awake" => 2,
                _ => 0,
            };
            return Block::creaking_heart(
                along.iter().position(|&v| v != 0).unwrap(),
                phase,
                flag("natural"),
            );
        }
        return base.attached(along).unwrap_or(base).with_waterlogged(wet);
    }

    let facing = prop("facing");
    let dir = (turn
        + match facing {
            "east" => 1,
            "south" => 2,
            "west" => 3,
            _ => 0,
        })
        % 4;
    let face = match facing {
        "up" => [0, 1, 0],
        "down" => [0, -1, 0],
        _ => [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][dir],
    };
    let support = face.map(|d| -d);
    let forward = face.map(|d| d as f32);
    let half = prop("half");
    if let Some(stair) = base.stair() {
        return stair.block(dir as u8, half == "top", wet);
    }
    if base.is_chest() {
        // RustCraft side 2 joins the block clockwise of its front.
        let side = match prop("type") {
            "left" => 2,
            "right" => 1,
            _ => 0,
        };
        return base.chest_pose(dir as u8, side);
    }
    if let Some(mut board) = base.sign() {
        board.rotation = ((dir + 2) % 4 * 4) as u8;
        board.wet = wet;
        return board.block().unwrap();
    }
    if let Some(mut bulb) = base.copper_bulb() {
        bulb.lit = flag("lit");
        bulb.powered = flag("powered");
        return bulb.block().unwrap();
    }
    if base.lantern_hanging().is_some() {
        let support = if flag("hanging") { 1 } else { -1 };
        return base
            .attached([0, support, 0])
            .unwrap()
            .with_waterlogged(wet);
    }
    if base.candle().is_some() {
        return base
            .with_candles(number("candles").clamp(1, 4), flag("lit"), wet)
            .unwrap();
    }
    if base.is_campfire() {
        return base.campfire_pose(dir, flag("lit"), flag("signal_fire"), wet);
    }
    if base == PotentSulfur {
        return match prop("potent_sulfur_state") {
            "wet" => WetPotentSulfur,
            "dormant" => DormantPotentSulfur,
            "erupting" => EruptingPotentSulfur,
            "continuous" => ContinuousPotentSulfur,
            _ => PotentSulfur,
        };
    }
    if base.is_barrel() {
        return base.barrel_pose(
            match facing {
                "up" => 4,
                "down" => 5,
                _ => dir as u8,
            },
            flag("open"),
        );
    }
    if base == SulfurSpike || base == PointedDripstone {
        let hanging = prop("vertical_direction") == "down";
        let shape = match prop("thickness") {
            "tip_merge" => 1,
            "frustum" => 2,
            "middle" => 3,
            "base" => 4,
            _ => 0,
        };
        return if base == SulfurSpike {
            Block::spike(hanging, shape, wet)
        } else {
            Block::dripstone(hanging, shape, wet)
        };
    }
    if let Some(mut flag) = base.banner() {
        flag.wall = true;
        flag.rotation = ((dir + 2) % 4 * 4) as u8;
        return flag.block().unwrap();
    }
    match base {
        SweetBerryBush => return Block::sweet_berry_bush(number("age").min(3)),
        Potatoes => return Block::potatoes(number("age").min(7)),
        Cocoa => return Block::cocoa(dir as u8, number("age").min(2)),
        CarvedPumpkin => return Block::carved_pumpkin(dir as u8),
        _ => {}
    }
    match base {
        RedstoneLamp => {
            return if flag("lit") {
                LitRedstoneLamp
            } else {
                RedstoneLamp
            };
        }
        IronTrapdoor => {
            return Block::iron_hatch(
                (dir + 2) % 4,
                half == "top",
                flag("open"),
                flag("powered"),
                wet,
            );
        }
        Comparator => {
            return Block::comparator(support, prop("mode") == "subtract", flag("powered"));
        }
        Target => return Block::target(number("power")),
        SeaPickle => return Block::sea_pickle(number("pickles").clamp(1, 4), wet),
        _ => {}
    }
    match base {
        Bell => {
            let mount = match prop("attachment") {
                "ceiling" => crate::BellMount::Ceiling,
                "single_wall" => crate::BellMount::SingleWall,
                "double_wall" => crate::BellMount::DoubleWall,
                _ => crate::BellMount::Floor,
            };
            return Block::bell(dir as u8, mount, flag("powered"));
        }
        Loom => return base.facing(support.map(|d| d as f32)),
        Composter => return Block::composter(number("level").min(8)),
        Lectern => return Block::lectern(dir as u8, flag("has_book"), flag("powered")),
        Grindstone | DamagedAnvil => {
            let mount = match prop("face") {
                "ceiling" => 2,
                "wall" => 1,
                _ => 0,
            };
            return base.with_workshop_pose(mount, dir as u8);
        }
        _ => {}
    }
    if base == MushroomStem || preview && matches!(base, RedMushroomBlock | BrownMushroomBlock) {
        // A false face touches another mushroom block and exposes its pores.
        let mut pores = 0u8;
        for (i, key) in ["north", "east", "south", "west"].iter().enumerate() {
            if prop(key) == "false" {
                pores |= 1 << [4, 1, 5, 0][(i + turn) % 4];
            }
        }
        if prop("down") == "false" {
            pores |= 4;
        }
        if prop("up") == "false" {
            pores |= 8;
        }
        return base.with_mushroom_pores(pores);
    }
    if let Some(mut statue) = base.copper_statue() {
        statue.pose = match prop("copper_golem_pose") {
            "sitting" => 1,
            "running" => 2,
            "star" => 3,
            _ => 0,
        };
        statue.turn = dir as u8;
        statue.wet = wet;
        return statue.block().unwrap();
    }
    if base == Vault {
        let phase = match prop("vault_state") {
            "active" => 1,
            "unlocking" => 2,
            "ejecting" => 3,
            _ => 0,
        };
        return Block::vault(dir as u8, flag("ominous"), phase);
    }
    if base.is_head() {
        let wall = name.ends_with("_wall_head") || name.ends_with("_wall_skull");
        let rotation = if wall {
            ((dir + 2) % 4 * 4) as u8
        } else {
            (number("rotation") % 16 + 4 * turn as u8) % 16
        };
        return base
            .head_pose(rotation, wall, flag("powered"))
            .unwrap_or(base);
    }
    if base == DecoratedPot {
        return Block::decorated_pot(dir as u8, wet, flag("cracked"));
    }
    if base == SculkSensor {
        return base.with_waterlogged(wet);
    }
    if base.flower_count().is_some() {
        return base.flower_patch(dir as u8, number("flower_amount").clamp(1, 4));
    }
    if half == "upper"
        && let Some((_, top)) = base.meadow_partner([0; 3])
    {
        return top;
    }
    if let Some(mut fixture) = base.copper_fixture() {
        fixture.powered = flag("powered");
        fixture.open = flag("open");
        if fixture.hatch {
            fixture.turn = ((dir + 2) % 4) as u8;
            fixture.upper = half == "top";
            fixture.wet = wet;
        } else {
            fixture.turn = dir as u8;
            fixture.upper = half == "upper";
            fixture.right = prop("hinge") == "right";
        }
        return fixture.block().unwrap();
    }

    let block = match name {
        _ if name.ends_with("_door") => base
            .facing(forward)
            .with_hinge((preview || base != IronDoor) && prop("hinge") == "left")
            .door_state(half == "upper", flag("open")),
        _ if name.ends_with("_fence_gate") => base.facing(forward).door_state(false, flag("open")),
        // An open hatch occupies the side opposite its outward facing.
        _ if name.ends_with("_trapdoor") => base
            .mounted_hatch((dir + 2) % 4, half == "top")
            .door_state(false, flag("open")),
        _ if name.ends_with("_bed") => {
            let foot = base.facing(forward);
            if prop("part") == "head" {
                foot.bed_partner([0; 3]).unwrap().1
            } else {
                foot
            }
        }
        _ if name.ends_with("_glazed_terracotta") => base.facing(support.map(|d| d as f32)),
        "ladder" | "wall_torch" | "end_rod" => base.attached(support).unwrap(),
        "pointed_dripstone" | "sulfur_spike" => base
            .attached(if prop("vertical_direction") == "down" {
                [0, 1, 0]
            } else {
                [0, -1, 0]
            })
            .unwrap(),
        "stonecutter" | "grindstone" | "damaged_anvil" => base.facing(support.map(|d| d as f32)),
        "furnace" | "blast_furnace" | "smoker" => base
            .facing(support.map(|d| d as f32))
            .furnace_state(flag("lit")),
        "hopper" => Block::hopper(face, flag("enabled")),
        "sticky_piston" | "dispenser" => base.facing(forward),
        "piston_head" => Block::piston_head(face),
        "tripwire" if base == Tripwire => {
            base.with_tripwire_state(flag("attached"), flag("powered"))
        }
        "tripwire_hook" if base == TripwireHook => base
            .attached(support)
            .unwrap()
            .with_tripwire_state(flag("attached"), flag("powered")),
        "oak_button" | "jungle_button" | "tripwire_hook" | "stone_button" | "lever"
            if preview || !matches!(name, "stone_button" | "lever") =>
        {
            let mount = match prop("face") {
                "floor" => [0, -1, 0],
                "ceiling" => [0, 1, 0],
                _ => support,
            };
            base.facing(forward)
                .attached(mount)
                .unwrap()
                .button_power(flag("powered"))
        }
        "stone_button" if flag("powered") => DownButton,
        "stone_pressure_plate" if flag("powered") => DownStonePlate,
        _ if name.ends_with("_pressure_plate") => base.plate_power(u8::from(flag("powered"))),
        "lever" if flag("powered") => OnLever,
        "repeater" | "comparator" if flag("powered") => PoweredRepeater,
        "redstone_torch" | "redstone_wall_torch" if !flag("lit") => UnlitRedstoneTorch,
        "redstone_wire" if preview => Block::wire_state(
            ["north", "south", "east", "west"]
                .iter()
                .all(|side| prop(side) == "none"),
            number("power") > 0,
        ),
        "redstone_wire" if number("power") > 0 => LitWire,
        "redstone_lamp" if !flag("lit") => BrownStainedGlass,
        "waxed_copper_bulb" if !flag("lit") => WaxedChiseledCopper,
        "campfire" if flag("lit") => JackOLantern,
        "candle" | "white_candle" | "red_candle" if !flag("lit") => DeadBush,
        "water" => Block::water(number("level").min(8)),
        "lava" if materials == Materials::Historical && number("level") != 0 => FlowingLava,
        "lava" if number("level") != 0 => Block::lava(number("level").min(8)),
        "snow" if number("layers") == 8 => Snow,
        "water_cauldron" => Block::cauldron(number("level")),
        "brewing_stand" => Block::brewing_stand(
            u8::from(flag("has_bottle_0"))
                | u8::from(flag("has_bottle_1")) << 1
                | u8::from(flag("has_bottle_2")) << 2,
        )
        .unwrap(),
        "wheat" => Block::wheat(number("age")),
        "carrots" | "potatoes" => Block::carrots(number("age")),
        "leaf_litter" => Block::litter(dir as u8, number("segment_amount")),
        _ => base,
    };
    // A sculk sensor substitutes a legacy detector. Its waterlogged flag
    // must not assign a rail shape to that substitute in generated cities.
    if wet && name != "sculk_sensor" {
        block.with_waterlogged(true)
    } else {
        block
    }
}

// This is also the exception list for the substitution audit. Resolve the
// material before applying shared rotation, waterlogging and half rules.
fn extended_material(name: &str) -> Option<Block> {
    Some(match name {
        "campfire" => Campfire,
        "candle" => Candle,
        "infested_chiseled_stone_bricks" => InfestedChiseledStoneBricks,
        "infested_cobblestone" => InfestedCobblestone,
        "infested_mossy_stone_bricks" => InfestedMossyStoneBricks,
        "infested_stone_bricks" => InfestedStoneBricks,
        "magma_block" => MagmaBlock,
        "red_candle" => RedCandle,
        "reinforced_deepslate" => ReinforcedDeepslate,
        "resin_block" => ResinBlock,
        "soul_fire" => SoulFire,
        "white_candle" => WhiteCandle,
        "barrel" => Barrel,
        "sulfur_spike" => SulfurSpike,
        "pointed_dripstone" => PointedDripstone,
        "potent_sulfur" => PotentSulfur,
        "oxidized_copper_lantern" => OxidizedCopperLantern,
        "brown_wall_banner" => BrownBanner,
        "sweet_berry_bush" => SweetBerryBush,
        "white_wall_banner" => WhiteBanner,
        "cocoa" => Cocoa,
        "magenta_wall_banner" => MagentaBanner,
        "potatoes" => Potatoes,
        "carved_pumpkin" => CarvedPumpkin,
        "light_gray_wall_banner" => LightGrayBanner,
        "black_wall_banner" => BlackBanner,
        "gray_wall_banner" => GrayBanner,
        "redstone_lamp" => RedstoneLamp,
        "seagrass" => Seagrass,
        "comparator" => Comparator,
        "redstone_block" => RedstoneBlock,
        "target" => Target,
        "sea_pickle" => SeaPickle,
        "iron_trapdoor" => IronTrapdoor,
        "bell" => Bell,
        "loom" => Loom,
        "composter" => Composter,
        "grindstone" => Grindstone,
        "lectern" => Lectern,
        "blast_furnace" => BlastFurnace,
        "smoker" => Smoker,
        "smithing_table" => SmithingTable,
        "cartography_table" => CartographyTable,
        "fletching_table" => FletchingTable,
        "damaged_anvil" => DamagedAnvil,
        "mushroom_stem" => MushroomStem,
        "closed_eyeblossom" => ClosedEyeblossom,
        "creaking_heart" => CreakingHeart,
        "oxidized_copper_golem_statue" => OxidizedCopperGolemStatue,
        "trial_spawner" => TrialSpawner,
        "vault" => Vault,
        "skeleton_skull" => SkeletonSkull,
        "dragon_wall_head" => DragonHead,
        "decorated_pot" => DecoratedPot,
        "sculk_sensor" => SculkSensor,
        "suspicious_sand" => DesertWellSand,
        "blue_ice" => BlueIce,
        "cactus_flower" => CactusFlower,
        "cinnabar" => Cinnabar,
        "end_rod" => EndRod,
        "firefly_bush" => FireflyBush,
        "lantern" => Lantern,
        "large_fern" => LargeFern,
        "lilac" => Lilac,
        "packed_ice" => PackedIce,
        "peony" => Peony,
        "pink_petals" => PinkPetals,
        "powder_snow" => PowderSnow,
        "purpur_block" => PurpurBlock,
        "purpur_pillar" => PurpurPillar,
        "purpur_slab" => PurpurSlab,
        "purpur_stairs" => PurpurStairs,
        "rose_bush" => RoseBush,
        "short_dry_grass" => ShortDryGrass,
        "soul_lantern" => SoulLantern,
        "straw_bed" => StrawBedFootNorth,
        "sulfur" => Sulfur,
        "tall_dry_grass" => TallDryGrass,
        "waxed_copper_bulb" => WaxedCopperBulb,
        "wildflowers" => Wildflowers,
        "tall_grass" => DoubleTallGrass,
        "packed_mud" => PackedMud,
        "mud_bricks" => MudBricks,
        "mud_brick_slab" => MudBrickSlab,
        "mud_brick_stairs" => MudBrickStairs,
        "mud_brick_wall" => MudBrickWall,
        "bone_block" => BoneBlock,
        "coal_block" => CoalBlock,
        "dried_kelp_block" => DriedKelpBlock,
        "hay_block" => HayBlock,
        "netherite_block" => NetheriteBlock,
        "raw_gold_block" => RawGoldBlock,
        "raw_iron_block" => RawIronBlock,
        "prismarine" => Prismarine,
        "prismarine_bricks" => PrismarineBricks,
        "dark_prismarine" => DarkPrismarine,
        "sea_lantern" => SeaLantern,
        "prismarine_slab" => PrismarineSlab,
        "prismarine_brick_slab" => PrismarineBrickSlab,
        "dark_prismarine_slab" => DarkPrismarineSlab,
        "prismarine_stairs" => PrismarineStairs,
        "prismarine_brick_stairs" => PrismarineBrickStairs,
        "dark_prismarine_stairs" => DarkPrismarineStairs,
        "prismarine_wall" => PrismarineWall,
        "tripwire" => Tripwire,
        "tripwire_hook" => TripwireHook,
        "allium" => Allium,
        "azure_bluet" => AzureBluet,
        "blue_orchid" => BlueOrchid,
        "cornflower" => Cornflower,
        "golden_dandelion" => GoldenDandelion,
        "lily_of_the_valley" => LilyOfTheValley,
        "orange_tulip" => OrangeTulip,
        "oxeye_daisy" => OxeyeDaisy,
        "pink_tulip" => PinkTulip,
        "poppy" => Poppy,
        "red_tulip" => RedTulip,
        "white_tulip" => WhiteTulip,
        "wither_rose" => WitherRose,
        "flower_pot" => FlowerPot,
        "potted_dandelion" => PottedDandelion,
        "potted_birch_sapling" => PottedBirchSapling,
        "potted_cactus" => PottedCactus,
        "potted_dead_bush" => PottedDeadBush,
        "potted_spruce_sapling" => PottedSpruceSapling,
        "potted_allium" => PottedAllium,
        "potted_azure_bluet" => PottedAzureBluet,
        "potted_blue_orchid" => PottedBlueOrchid,
        "potted_oxeye_daisy" => PottedOxeyeDaisy,
        "potted_poppy" => PottedPoppy,
        "potted_red_tulip" => PottedRedTulip,
        "potted_white_tulip" => PottedWhiteTulip,
        _ => return None,
    })
}

fn material(materials: Materials, name: &str) -> Block {
    if materials == Materials::Extended
        && let Some(block) = extended_material(name)
    {
        return block;
    }
    match name {
        "acacia_fence" => AcaciaFence,
        "acacia_leaves" => AcaciaLeaves,
        "acacia_log" => AcaciaLog,
        "acacia_planks" => AcaciaPlanks,
        "acacia_pressure_plate" => AcaciaPressurePlate,
        "acacia_sapling" => AcaciaSapling,
        "acacia_slab" => AcaciaSlab,
        "acacia_stairs" => AcaciaStairs,
        "acacia_wood" => AcaciaWood,
        "air" => Air,
        "bamboo_fence" => BambooFence,
        "basalt" => Basalt,
        "birch_fence" => BirchFence,
        "birch_leaves" => BirchLeaves,
        "birch_log" => BirchLog,
        "birch_planks" => BirchPlanks,
        "birch_slab" => BirchSlab,
        "birch_stairs" => BirchStairs,
        "black_carpet" => BlackCarpet,
        "black_glazed_terracotta" => BlackGlazedTerracotta,
        "black_stained_glass" => BlackStainedGlass,
        "black_wool" => BlackWool,
        "blackstone" => Blackstone,
        "blackstone_slab" => BlackstoneSlab,
        "blackstone_stairs" => BlackstoneStairs,
        "blackstone_wall" => BlackstoneWall,
        "blue_carpet" => BlueCarpet,
        "blue_terracotta" => BlueTerracotta,
        "blue_wool" => BlueWool,
        "bookshelf" => Bookshelf,
        "brewing_stand" => BrewingStand,
        "brick_slab" => BrickSlab,
        "brick_stairs" => BrickStairs,
        "brick_wall" => BrickWall,
        "bricks" => Bricks,
        "brown_carpet" => BrownCarpet,
        "brown_mushroom" => BrownMushroom,
        "brown_mushroom_block" => BrownMushroomBlock,
        "brown_stained_glass" => BrownStainedGlass,
        "brown_terracotta" => BrownTerracotta,
        "brown_wool" => BrownWool,
        "bush" => Bush,
        "cactus" => Cactus,
        "carrots" => Carrots,
        "cauldron" => Cauldron,
        "cherry_fence" => CherryFence,
        "cherry_leaves" => CherryLeaves,
        "cherry_log" => CherryLog,
        "cherry_sapling" => CherrySapling,
        "chest" => Chest,
        "chiseled_deepslate" => ChiseledDeepslate,
        "chiseled_polished_blackstone" => ChiseledPolishedBlackstone,
        "chiseled_sandstone" => ChiseledSandstone,
        "chiseled_stone_bricks" => ChiseledStoneBricks,
        "chiseled_tuff" => ChiseledTuff,
        "chiseled_tuff_bricks" => ChiseledTuffBricks,
        "clay" => Clay,
        "coal_ore" => CoalOre,
        "coarse_dirt" => CoarseDirt,
        "cobbled_deepslate" => CobbledDeepslate,
        "cobbled_deepslate_slab" => CobbledDeepslateSlab,
        "cobbled_deepslate_stairs" => CobbledDeepslateStairs,
        "cobbled_deepslate_wall" => CobbledDeepslateWall,
        "cobblestone" => Cobblestone,
        "cobblestone_slab" => CobblestoneSlab,
        "cobblestone_wall" => CobblestoneWall,
        "cobweb" => Cobweb,
        "copper_block" => CopperBlock,
        "cracked_deepslate_bricks" => CrackedDeepslateBricks,
        "cracked_deepslate_tiles" => CrackedDeepslateTiles,
        "cracked_polished_blackstone_bricks" => CrackedPolishedBlackstoneBricks,
        "cracked_stone_bricks" => CrackedStoneBricks,
        "crafting_table" => CraftingTable,
        "cut_sandstone" => CutSandstone,
        "cyan_carpet" => CyanCarpet,
        "cyan_glazed_terracotta" => CyanGlazedTerracotta,
        "cyan_terracotta" => CyanTerracotta,
        "cyan_wool" => CyanWool,
        "dark_oak_fence" => DarkOakFence,
        "dark_oak_leaves" => DarkOakLeaves,
        "dark_oak_log" => DarkOakLog,
        "dark_oak_planks" => DarkOakPlanks,
        "dark_oak_sapling" => DarkOakSapling,
        "dark_oak_slab" => DarkOakSlab,
        "dark_oak_stairs" => DarkOakStairs,
        "dead_bush" => DeadBush,
        "deepslate" => Deepslate,
        "deepslate_brick_slab" => DeepslateBrickSlab,
        "deepslate_brick_stairs" => DeepslateBrickStairs,
        "deepslate_brick_wall" => DeepslateBrickWall,
        "deepslate_bricks" => DeepslateBricks,
        "deepslate_tile_slab" => DeepslateTileSlab,
        "deepslate_tile_stairs" => DeepslateTileStairs,
        "deepslate_tile_wall" => DeepslateTileWall,
        "deepslate_tiles" => DeepslateTiles,
        "diamond_block" => DiamondBlock,
        "diorite" => Diorite,
        "diorite_slab" => DioriteSlab,
        "diorite_stairs" => DioriteStairs,
        "diorite_wall" => DioriteWall,
        "dirt" => Dirt,
        "dirt_path" => DirtPath,
        "dispenser" => Dispenser,
        "end_stone_bricks" => EndStoneBricks,
        "ender_chest" => EnderChest,
        "farmland" => Farmland,
        "fern" => Fern,
        "fire" => Fire,
        "furnace" => Furnace,
        "gilded_blackstone" => GildedBlackstone,
        "glass" => Glass,
        "glass_pane" => GlassPane,
        "glowstone" => Glowstone,
        "gold_block" => GoldBlock,
        "gold_ore" => GoldOre,
        "granite" => Granite,
        "granite_stairs" => GraniteStairs,
        "granite_wall" => GraniteWall,
        "gravel" => Gravel,
        "gray_carpet" => GrayCarpet,
        "gray_terracotta" => GrayTerracotta,
        "gray_wool" => GrayWool,
        "green_carpet" => GreenCarpet,
        "green_wool" => GreenWool,
        "hopper" => Hopper,
        "ice" => Ice,
        "iron_bars" => IronBars,
        "iron_chain" => IronChain,
        "iron_door" => IronDoor,
        "iron_ore" => IronOre,
        "jungle_button" => JungleButton,
        "jungle_fence" => JungleFence,
        "jungle_leaves" => JungleLeaves,
        "jungle_log" => JungleLog,
        "jungle_planks" => JunglePlanks,
        "jungle_sapling" => JungleSapling,
        "jungle_slab" => JungleSlab,
        "jungle_stairs" => JungleStairs,
        "ladder" => Ladder,
        "lapis_block" => LapisBlock,
        "lava" => Lava,
        "leaf_litter" => LeafLitter,
        "lever" => Lever,
        "light_blue_carpet" => LightBlueCarpet,
        "light_blue_glazed_terracotta" => LightBlueGlazedTerracotta,
        "light_blue_terracotta" => LightBlueTerracotta,
        "light_blue_wool" => LightBlueWool,
        "light_gray_carpet" => LightGrayCarpet,
        "light_gray_glazed_terracotta" => LightGrayGlazedTerracotta,
        "light_gray_stained_glass" => LightGrayStainedGlass,
        "light_gray_terracotta" => LightGrayTerracotta,
        "light_gray_wool" => LightGrayWool,
        "lily_pad" => LilyPad,
        "lime_carpet" => LimeCarpet,
        "lime_glazed_terracotta" => LimeGlazedTerracotta,
        "lime_terracotta" => LimeTerracotta,
        "lime_wool" => LimeWool,
        "magenta_carpet" => MagentaCarpet,
        "magenta_stained_glass" => MagentaStainedGlass,
        "mangrove_leaves" => MangroveLeaves,
        "mangrove_log" => MangroveLog,
        "mangrove_roots" => MangroveRoots,
        "mangrove_wood" => MangroveWood,
        "melon" => Melon,
        "melon_stem" => MelonStem,
        "moss_block" => MossBlock,
        "moss_carpet" => MossCarpet,
        "mossy_cobblestone" => MossyCobblestone,
        "mossy_cobblestone_slab" => MossyCobblestoneSlab,
        "mossy_cobblestone_stairs" => MossyCobblestoneStairs,
        "mossy_cobblestone_wall" => MossyCobblestoneWall,
        "mossy_stone_bricks" => MossyStoneBricks,
        "mud" => Mud,
        "muddy_mangrove_roots" => MuddyMangroveRoots,
        "nether_wart" => NetherWart,
        "netherrack" => Netherrack,
        "note_block" => NoteBlock,
        "oak_button" => OakButton,
        "oak_slab" => OakSlab,
        "oak_stairs" => OakStairs,
        "obsidian" => Obsidian,
        "orange_carpet" => OrangeCarpet,
        "orange_glazed_terracotta" => OrangeGlazedTerracotta,
        "orange_poplar_leaves" => OrangePoplarLeaves,
        "orange_stained_glass_pane" => OrangeStainedGlassPane,
        "orange_terracotta" => OrangeTerracotta,
        "orange_wool" => OrangeWool,
        "oxidized_copper_chest" => OxidizedCopperChest,
        "oxidized_cut_copper" => OxidizedCutCopper,
        "pale_hanging_moss" => PaleHangingMoss,
        "pale_moss_block" => PaleMossBlock,
        "pale_moss_carpet" => PaleMossCarpet,
        "pale_oak_fence" => PaleOakFence,
        "pale_oak_leaves" => PaleOakLeaves,
        "pale_oak_log" => PaleOakLog,
        "pink_carpet" => PinkCarpet,
        "piston_head" => PistonHead,
        "podzol" => Podzol,
        "polished_andesite" => PolishedAndesite,
        "polished_basalt" => PolishedBasalt,
        "polished_blackstone_brick_stairs" => PolishedBlackstoneBrickStairs,
        "polished_blackstone_bricks" => PolishedBlackstoneBricks,
        "polished_deepslate" => PolishedDeepslate,
        "polished_deepslate_slab" => PolishedDeepslateSlab,
        "polished_deepslate_stairs" => PolishedDeepslateStairs,
        "polished_deepslate_wall" => PolishedDeepslateWall,
        "polished_diorite" => PolishedDiorite,
        "polished_granite" => PolishedGranite,
        "polished_tuff" => PolishedTuff,
        "polished_tuff_slab" => PolishedTuffSlab,
        "poplar_fence" => PoplarFence,
        "poplar_log" => PoplarLog,
        "poplar_sapling" => PoplarSapling,
        "pumpkin" => Pumpkin,
        "pumpkin_stem" => PumpkinStem,
        "purple_carpet" => PurpleCarpet,
        "purple_glazed_terracotta" => PurpleGlazedTerracotta,
        "quartz_block" => QuartzBlock,
        "rail" => Rail,
        "red_carpet" => RedCarpet,
        "red_concrete" => RedConcrete,
        "red_glazed_terracotta" => RedGlazedTerracotta,
        "red_mushroom" => RedMushroom,
        "red_mushroom_block" => RedMushroomBlock,
        "red_poplar_leaves" => RedPoplarLeaves,
        "red_sand" => RedSand,
        "red_sandstone" => RedSandstone,
        "red_terracotta" => RedTerracotta,
        "red_wool" => RedWool,
        "redstone_torch" => RedstoneTorch,
        "redstone_wire" => RedstoneWire,
        "repeater" => Repeater,
        "sand" => Sand,
        "sandstone" => Sandstone,
        "sandstone_slab" => SandstoneSlab,
        "sandstone_stairs" => SandstoneStairs,
        "sandstone_wall" => SandstoneWall,
        "smooth_basalt" => SmoothBasalt,
        "smooth_quartz" => SmoothQuartz,
        "smooth_quartz_slab" => SmoothQuartzSlab,
        "smooth_sandstone" => SmoothSandstone,
        "smooth_sandstone_slab" => SmoothSandstoneSlab,
        "smooth_sandstone_stairs" => SmoothSandstoneStairs,
        "smooth_stone" => SmoothStone,
        "smooth_stone_slab" => SmoothStoneSlab,
        "soul_sand" => SoulSand,
        "spawner" => Spawner,
        "spruce_fence" => SpruceFence,
        "spruce_leaves" => SpruceLeaves,
        "spruce_log" => SpruceLog,
        "spruce_planks" => SprucePlanks,
        "spruce_pressure_plate" => SprucePressurePlate,
        "spruce_slab" => SpruceSlab,
        "spruce_stairs" => SpruceStairs,
        "spruce_wood" => SpruceWood,
        "sticky_piston" => StickyPiston,
        "stone" => Stone,
        "stone_brick_slab" => StoneBrickSlab,
        "stone_brick_stairs" => StoneBrickStairs,
        "stone_brick_wall" => StoneBrickWall,
        "stone_bricks" => StoneBricks,
        "stone_button" => StoneButton,
        "stonecutter" => Stonecutter,
        "stripped_acacia_log" => StrippedAcaciaLog,
        "stripped_oak_log" => StrippedOakLog,
        "stripped_oak_wood" => StrippedOakWood,
        "stripped_spruce_log" => StrippedSpruceLog,
        "stripped_spruce_wood" => StrippedSpruceWood,
        "sugar_cane" => SugarCane,
        "tall_grass" => TallGrass,
        "terracotta" => Terracotta,
        "tnt" => Tnt,
        "torch" => Torch,
        "trapped_chest" => TrappedChest,
        "tuff" => Tuff,
        "tuff_bricks" => TuffBricks,
        "water" => Water,
        "waxed_chiseled_copper" => WaxedChiseledCopper,
        "waxed_copper_block" => WaxedCopperBlock,
        "waxed_copper_grate" => WaxedCopperGrate,
        "waxed_cut_copper" => WaxedCutCopper,
        "waxed_cut_copper_slab" => WaxedCutCopperSlab,
        "waxed_cut_copper_stairs" => WaxedCutCopperStairs,
        "waxed_oxidized_chiseled_copper" => WaxedOxidizedChiseledCopper,
        "waxed_oxidized_copper" => WaxedOxidizedCopper,
        "waxed_oxidized_copper_grate" => WaxedOxidizedCopperGrate,
        "waxed_oxidized_cut_copper" => WaxedOxidizedCutCopper,
        "waxed_oxidized_cut_copper_slab" => WaxedOxidizedCutCopperSlab,
        "waxed_oxidized_cut_copper_stairs" => WaxedOxidizedCutCopperStairs,
        "wheat" => Wheat,
        "white_carpet" => WhiteCarpet,
        "white_concrete" => WhiteConcrete,
        "white_glazed_terracotta" => WhiteGlazedTerracotta,
        "white_stained_glass" => WhiteStainedGlass,
        "white_stained_glass_pane" => WhiteStainedGlassPane,
        "white_terracotta" => WhiteTerracotta,
        "white_wool_stairs" => WhiteWoolStairs,
        "yellow_carpet" => YellowCarpet,
        "yellow_glazed_terracotta" => YellowGlazedTerracotta,
        "yellow_poplar_leaves" => YellowPoplarLeaves,
        "yellow_stained_glass_pane" => YellowStainedGlassPane,
        "yellow_terracotta" => YellowTerracotta,
        "yellow_wool" => YellowWool,

        // Alternate registry names and initial poses.
        "cave_air" => Air,
        "cobblestone_stairs" => CobbleStairs,
        "white_wool" => Wool,
        "grass_block" => Grass,
        "stone_slab" => Slab,
        "snow_block" => Snow,
        "snow" => SnowLayer,
        "vine" => Vines,
        "wall_torch" => Torch,
        "redstone_wall_torch" => RedstoneTorch,
        "water_cauldron" => Cauldron,
        "short_grass" => GrassTuft,
        "dandelion" => Flower,
        "poppy" => Rose,
        "oak_log" => Log,
        "oak_sapling" => Sapling,
        "oak_leaves" => Leaves,
        "oak_planks" => Planks,
        "oak_wall_sign" => WallSign,
        "spruce_wall_sign" => SpruceWallSign,
        "oak_fence" => Fence,
        "oak_door" => WoodDoor,
        "oak_pressure_plate" => WoodPlate,
        "stone_pressure_plate" => StonePlate,
        "oak_trapdoor" => Trapdoor,
        "oak_fence_gate" => FenceGate,
        "waxed_copper_door" => WaxedCopperDoor,
        "waxed_oxidized_copper_door" => WaxedOxidizedCopperDoor,
        "oxidized_copper_trapdoor" => OxidizedCopperTrapdoor,
        "waxed_oxidized_copper_trapdoor" => WaxedOxidizedCopperTrapdoor,
        "red_bed" => BedFootNorth,
        "attached_pumpkin_stem" => PumpkinStem,
        "attached_melon_stem" => MelonStem,
        "acacia_door" => AcaciaDoorNorth,
        "acacia_fence_gate" => AcaciaGateNorth,
        "black_bed" => BlackBedFootNorth,
        "blue_bed" => BlueBedFootNorth,
        "brown_bed" => BrownBedFootNorth,
        "cyan_bed" => CyanBedFootNorth,
        "dark_oak_door" => DarkOakDoorNorth,
        "dark_oak_fence_gate" => DarkOakGateNorth,
        "dark_oak_trapdoor" => DarkOakTrapdoorNorth,
        "gray_bed" => GrayBedFootNorth,
        "green_bed" => GreenBedFootNorth,
        "jungle_door" => JungleDoorNorth,
        "jungle_fence_gate" => JungleGateNorth,
        "jungle_trapdoor" => JungleTrapdoorNorth,
        "light_blue_bed" => LightBlueBedFootNorth,
        "light_gray_bed" => LightGrayBedFootNorth,
        "lime_bed" => LimeBedFootNorth,
        "magenta_bed" => MagentaBedFootNorth,
        "orange_bed" => OrangeBedFootNorth,
        "pink_bed" => PinkBedFootNorth,
        "purple_bed" => PurpleBedFootNorth,
        "spruce_door" => SpruceDoorNorth,
        "spruce_fence_gate" => SpruceGateNorth,
        "spruce_trapdoor" => SpruceTrapdoorNorth,
        "white_bed" => WhiteBedFootNorth,
        "yellow_bed" => YellowBedFootNorth,
        _ => substitute(name)
            .unwrap_or_else(|| panic!("unmapped embedded structure material: {name}")),
    }
}

/// Classify the unnamespaced name after resolving jigsaws and excluding markers.
/// Count a placement for each block record in each palette alternative. Aliases
/// and lost properties of a supported material do not count as substitutions.
/// Use map on the full state to report the actual pose and lit/unlit variants.
pub(super) fn is_substitute(materials: Materials, name: &str) -> bool {
    substitute(name).is_some()
        && (materials == Materials::Historical || extended_material(name).is_none())
}

fn substitute(name: &str) -> Option<Block> {
    Some(match name {
        // Keep the source silhouette where a material lacks a full set of shapes.
        "straw_bed" => YellowBedFootNorth,
        "iron_trapdoor" => OxidizedCopperTrapdoor,
        "packed_mud" => Mud,
        "mud_bricks" => Bricks,
        "mud_brick_slab" => BrickSlab,
        "mud_brick_stairs" => BrickStairs,
        "mud_brick_wall" => BrickWall,
        "purpur_block" => MagentaTerracotta,
        "purpur_pillar" | "bone_block" => QuartzPillar,
        "purpur_stairs" => MagentaConcreteStairs,
        "purpur_slab" => MagentaConcreteSlab,
        "end_rod" | "pointed_dripstone" | "sulfur_spike" => WaxedLightningRod,
        "carved_pumpkin" => Pumpkin,
        "hay_block" => YellowWool,
        "suspicious_sand" => Sand,
        "infested_stone_bricks" => StoneBricks,
        "infested_chiseled_stone_bricks" => ChiseledStoneBricks,
        "infested_mossy_stone_bricks" => MossyStoneBricks,
        "infested_cobblestone" => Cobblestone,
        "powder_snow" => Snow,
        "packed_ice" | "blue_ice" => Ice,
        "prismarine" => OxidizedCutCopper,
        "coal_block" => Blackstone,
        "reinforced_deepslate" => ChiseledDeepslate,
        "magma_block" => GlowingOre,
        "cinnabar" => RedTerracotta,
        "sulfur" | "potent_sulfur" => YellowTerracotta,
        "resin_block" => OrangeTerracotta,
        "creaking_heart" => PaleOakLog,

        // Compact furnishings, devices and light sources.
        "white_wall_banner"
        | "light_gray_wall_banner"
        | "black_wall_banner"
        | "gray_wall_banner"
        | "magenta_wall_banner"
        | "brown_wall_banner"
        | "dragon_wall_head" => WallSign,
        "grindstone" | "damaged_anvil" => Stonecutter,
        "barrel" | "vault" => Chest,
        "trial_spawner" => Spawner,
        "flower_pot" | "decorated_pot" | "composter" => Cauldron,
        "smoker" | "blast_furnace" => Furnace,
        "cartography_table" | "smithing_table" | "fletching_table" | "loom" => CraftingTable,
        "lectern" => Bookshelf,
        "bell" => IronChain,
        "soul_lantern" | "oxidized_copper_lantern" => CopperTorch,
        "lantern" | "candle" | "white_candle" | "red_candle" => Torch,
        "soul_fire" => Fire,
        "sea_lantern" | "redstone_lamp" | "waxed_copper_bulb" => Glowstone,
        "campfire" => SpruceSlab,
        "redstone_block" => RedConcrete,
        "target" => NoteBlock,
        "tripwire" => RedstoneWire,
        "tripwire_hook" => OakButton,
        "comparator" => Repeater,
        "sculk_sensor" => DetectorRail,
        "skeleton_skull" => WhiteConcreteSlab,
        "oxidized_copper_golem_statue" => OxidizedCopper,

        // Prefer a matching plant over a solid pot blocking the path.
        "potted_cactus" => Cactus,
        "potted_dead_bush" => DeadBush,
        "potted_birch_sapling" => BirchSapling,
        "potted_spruce_sapling" => SpruceSapling,
        "potted_oxeye_daisy" | "potted_dandelion" | "potted_azure_bluet" | "potted_blue_orchid"
        | "potted_white_tulip" | "lily_of_the_valley" | "oxeye_daisy" | "white_tulip"
        | "orange_tulip" | "azure_bluet" | "cornflower" | "blue_orchid" | "wildflowers"
        | "cactus_flower" | "closed_eyeblossom" => Flower,
        "potted_poppy" | "potted_red_tulip" | "potted_allium" | "rose_bush" | "peony" | "lilac"
        | "red_tulip" | "pink_tulip" | "allium" | "pink_petals" => Rose,
        "seagrass" | "short_dry_grass" => GrassTuft,
        "tall_dry_grass" => TallGrass,
        "firefly_bush" | "sweet_berry_bush" => Bush,
        "large_fern" => Fern,
        "mushroom_stem" => BrownMushroomBlock,
        "cocoa" => BrownMushroom,
        "potatoes" => Carrots,
        "sea_pickle" => SmallDripleaf,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(state: &str, turn: u64) -> Block {
        super::map(Materials::Historical, state, turn)
    }

    #[test]
    fn fire_age_rotates_in_previews_without_aging_generated_flames() {
        for age in 0..16 {
            let state = format!(
                "rustcraft:fire[age={age},east=true,north=false,south=false,up=true,west=false]"
            );
            for turn in 0..4 {
                assert_eq!(super::attachment(&state, turn), Block::fire(age));
                for materials in [Materials::Historical, Materials::Extended] {
                    assert_eq!(super::map(materials, &state, turn), Block::Fire);
                }
            }
        }
        assert_eq!(super::attachment("fire[age=16]", 0), Some(Block::Fire));
    }

    #[test]
    fn unstable_tnt_survives_template_rotation_and_debug_edits() {
        for turn in 0..4 {
            let tnt = map("rustcraft:tnt[unstable=true]", turn);
            assert_eq!(tnt, Block::UnstableTnt);
            assert_eq!(tnt.mining_state(), Block::Tnt);
            for stable in ["tnt", "tnt[unstable=false]", "tnt[unstable=bad]"] {
                assert_eq!(map(stable, turn), Block::Tnt);
            }
            for reverse in [false, true] {
                let edits = tnt.property_edits(reverse);
                assert_eq!(edits.len(), 1);
                assert_eq!(edits[0].key, "unstable");
                assert_eq!(edits[0].value, "true");
                assert_eq!(edits[0].next, Some(Block::Tnt));
                assert_eq!(Block::Tnt.property_edits(reverse)[0].next, Some(tnt));
            }
        }
    }

    #[test]
    fn material_aliases_and_substitutions_are_explicit() {
        assert!(!is_substitute(Materials::Historical, "oak_planks"));
        assert!(!is_substitute(
            Materials::Historical,
            "chiseled_tuff_bricks"
        ));
        assert!(!is_substitute(Materials::Historical, "water"));
        assert!(is_substitute(Materials::Historical, "mud_brick_slab"));
        assert!(is_substitute(Materials::Historical, "waxed_copper_bulb"));
        assert_eq!(map("rustcraft:cave_air", 0), Air);
        assert_eq!(map("rustcraft:oak_planks", 0), Planks);
        assert_eq!(map("rustcraft:chiseled_tuff_bricks", 0), ChiseledTuffBricks);
        assert_eq!(map("rustcraft:water[level=6]", 0), WaterFlow6);
        assert_eq!(map("rustcraft:wheat[age=4]", 0), Wheat4);
        assert_eq!(
            map("rustcraft:mud_brick_slab[type=double]", 0),
            BrickSlab.slab().unwrap().double
        );
        assert_eq!(
            map("rustcraft:purpur_stairs[facing=east,half=bottom]", 1),
            MagentaConcreteStairs
        );
        assert_eq!(map("rustcraft:campfire[lit=true]", 0), JackOLantern);
        assert_eq!(
            map("rustcraft:waxed_copper_bulb[lit=false]", 0),
            WaxedChiseledCopper
        );
    }

    #[test]
    fn furnished_hearths_keep_count_heat_and_signal_through_every_turn() {
        for turn in 0..4 {
            let extended = |s: &str| super::map(Materials::Extended, s, turn);
            let cold =
                extended("campfire[facing=east,lit=false,signal_fire=true,waterlogged=false]");
            assert_eq!(
                cold,
                Campfire.campfire_pose((turn as usize + 1) % 4, false, true, false)
            );
            assert!(!cold.campfire_lit());
            assert!(cold.campfire_signal());
            let group = extended("red_candle[candles=3,lit=true,waterlogged=false]");
            assert_eq!(group, RedCandle.with_candles(3, true, false).unwrap());
            assert_eq!(
                extended("white_candle[candles=4,lit=false,waterlogged=true]"),
                WhiteCandle.with_candles(4, false, true).unwrap()
            );
            assert_eq!(extended("rustcraft:soul_fire"), SoulFire);
            assert_ne!(map("rustcraft:soul_fire", turn), SoulFire);
            assert_eq!(
                extended("rustcraft:infested_cobblestone"),
                InfestedCobblestone
            );
        }
    }

    #[test]
    fn furnished_barrels_turn_on_walls_while_spikes_keep_their_axis() {
        for turn in 0..4 {
            let extended = |s: &str| super::map(Materials::Extended, s, turn);
            let side = "rustcraft:barrel[facing=west,open=false]";
            assert_eq!(
                extended(side),
                Barrel.barrel_pose(((turn + 3) % 4) as u8, false)
            );
            assert!(map(side, turn).is_chest());
            assert_eq!(
                extended("barrel[facing=down,open=true]"),
                Barrel.barrel_pose(5, true)
            );
            assert_eq!(
                extended("barrel[facing=up,open=false]"),
                Barrel.barrel_pose(4, false)
            );
            assert_eq!(
                extended(
                    "pointed_dripstone[thickness=frustum,vertical_direction=up,waterlogged=false]"
                ),
                Block::dripstone(false, 2, false)
            );
            assert_eq!(
                extended(
                    "pointed_dripstone[vertical_direction=down,thickness=tip_merge,waterlogged=true]"
                ),
                Block::dripstone(true, 1, true)
            );
            assert_eq!(
                extended("sulfur_spike[thickness=tip,vertical_direction=up,waterlogged=true]"),
                Block::spike(false, 0, true)
            );
            for (phase, expect) in [
                ("dry", PotentSulfur),
                ("wet", WetPotentSulfur),
                ("dormant", DormantPotentSulfur),
                ("erupting", EruptingPotentSulfur),
                ("continuous", ContinuousPotentSulfur),
            ] {
                let source = format!("potent_sulfur[potent_sulfur_state={phase}]");
                assert_eq!(extended(&source), expect);
            }
        }
    }

    #[test]
    fn furnished_fields_preserve_age_and_rotated_supports() {
        for turn in 0..4u8 {
            let at = |s: &str| super::map(Materials::Extended, s, turn.into());
            for age in 0..=7 {
                assert_eq!(at(&format!("potatoes[age={age}]")), Block::potatoes(age));
                if age <= 3 {
                    assert_eq!(
                        at(&format!("sweet_berry_bush[age={age}]")),
                        Block::sweet_berry_bush(age)
                    );
                }
                if age <= 2 {
                    assert_eq!(
                        at(&format!("cocoa[age={age},facing=west]")),
                        Block::cocoa((turn + 3) % 4, age)
                    );
                }
            }
            assert_eq!(
                at("carved_pumpkin[facing=east]"),
                Block::carved_pumpkin((turn + 1) % 4)
            );
            for (name, color) in [
                ("white", 0),
                ("magenta", 2),
                ("gray", 7),
                ("light_gray", 8),
                ("brown", 12),
                ("black", 15),
            ] {
                for (dir, side) in ["north", "east", "south", "west"].into_iter().enumerate() {
                    let flag = at(&format!("{name}_wall_banner[facing={side}]"))
                        .banner()
                        .unwrap();
                    assert!(flag.wall);
                    assert_eq!(flag.color, color);
                    assert_eq!(flag.rotation, 4 * ((dir as u8 + turn + 2) % 4));
                }
            }
        }
    }

    #[test]
    fn furnished_signals_rotate_inputs_and_hinges_and_preserve_source_levels() {
        for turn in 0..4 {
            let at = |s: &str| super::map(Materials::Extended, s, turn as u64);
            let output = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]][turn];
            for mode in ["subtract", "compare"] {
                for power in [false, true] {
                    assert_eq!(
                        at(&format!(
                            "comparator[facing=north,mode={mode},powered={power}]"
                        )),
                        Block::comparator(output, mode == "subtract", power)
                    );
                }
            }
            assert_eq!(
                at(
                    "iron_trapdoor[facing=north,half=top,open=false,powered=false,waterlogged=false]"
                ),
                Block::iron_hatch((turn + 2) % 4, true, false, false, false)
            );
            assert_eq!(
                at("iron_trapdoor[facing=east,open=true,powered=true,waterlogged=true]"),
                Block::iron_hatch((turn + 3) % 4, false, true, true, true)
            );
            assert_eq!(at("redstone_lamp[lit=true]"), Block::LitRedstoneLamp);
            assert_eq!(at("redstone_lamp[lit=false]"), Block::RedstoneLamp);
            assert_eq!(
                at("sea_pickle[pickles=2,waterlogged=false]"),
                Block::sea_pickle(2, false)
            );
            assert_eq!(
                at("sea_pickle[pickles=3,waterlogged=true]"),
                Block::sea_pickle(3, true)
            );
            assert_eq!(at("target[power=13]"), Block::target(13));
        }
    }

    #[test]
    fn furnished_workplaces_keep_the_mount_front_and_processing_state() {
        for turn in 0..4u8 {
            let at = |s: &str| super::map(Materials::Extended, s, turn.into());
            let east = (turn + 1) % 4;
            assert_eq!(
                at("bell[attachment=ceiling,facing=east,powered=false]").bell_state(),
                Some((east, crate::BellMount::Ceiling, false))
            );
            assert_eq!(
                at("bell[attachment=floor,facing=west,powered=true]").bell_state(),
                Some(((turn + 3) % 4, crate::BellMount::Floor, true))
            );
            assert_eq!(at("loom[facing=east]").loom_turn(), Some(east));
            for mount in ["floor", "wall", "ceiling"] {
                let face = match mount {
                    "ceiling" => 2,
                    "wall" => 1,
                    _ => 0,
                };
                assert_eq!(
                    at(&format!("grindstone[face={mount},facing=east]")).workshop_pose(),
                    Some((face, east))
                );
            }
            assert_eq!(
                at("damaged_anvil[facing=west]").workshop_pose(),
                Some((0, (turn + 3) % 4))
            );
            assert_eq!(
                at("lectern[facing=south,has_book=true,powered=false]").lectern_state(),
                Some(((turn + 2) % 4, true, false))
            );
            assert_eq!(at("composter[level=7]").compost_level(), Some(7));
            for name in ["smoker", "blast_furnace"] {
                let stove = at(&format!("{name}[facing=north,lit=true]"));
                assert_eq!(
                    stove.furnace_front(),
                    Some([[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][turn as usize])
                );
                assert!(stove.is_lit_furnace());
            }
        }
    }

    #[test]
    fn furnished_stems_and_hearts_keep_their_exposed_faces_and_activity() {
        for turn in 0..4 {
            let at = |s: &str| super::map(Materials::Extended, s, turn as u64);
            for (key, bits) in [
                ("north", [16, 2, 32, 1]),
                ("east", [2, 32, 1, 16]),
                ("south", [32, 1, 16, 2]),
                ("west", [1, 16, 2, 32]),
            ] {
                assert_eq!(
                    at(&format!("mushroom_stem[down=false,{key}=false,up=false]")).stem_pores(),
                    Some(12 | bits[turn])
                );
                for (name, cap) in [
                    ("brown_mushroom_block", BrownMushroomBlock),
                    ("red_mushroom_block", RedMushroomBlock),
                ] {
                    let state = format!("{name}[down=true,{key}=false,up=false]");
                    assert_eq!(at(&state), cap);
                    assert_eq!(
                        super::attachment(&state, turn as u64),
                        Some(cap.with_mushroom_pores(8 | bits[turn]))
                    );
                }
            }
            assert_eq!(
                at("mushroom_stem[down=true,east=true,north=true,south=true,up=false,west=true]")
                    .stem_pores(),
                Some(8)
            );
            assert_eq!(at("closed_eyeblossom"), ClosedEyeblossom);
            assert_eq!(
                at("creaking_heart[axis=y,creaking_heart_state=dormant,natural=false]").heart(),
                Some((1, 1, false))
            );
            assert_eq!(
                at("creaking_heart[axis=x,creaking_heart_state=awake,natural=true]").heart(),
                Some((turn % 2 * 2, 2, true))
            );
        }
    }

    #[test]
    fn furnished_camps_keep_the_oxidized_finish_and_statue_pose_after_turning() {
        for turn in 0..4 {
            for (i, pose) in ["standing", "sitting", "running", "star"]
                .iter()
                .enumerate()
            {
                for wet in [false, true] {
                    let state = format!(
                        "oxidized_copper_golem_statue[copper_golem_pose={pose},facing=west,waterlogged={wet}]"
                    );
                    let statue = super::map(Materials::Extended, &state, turn)
                        .copper_statue()
                        .unwrap();
                    assert_eq!(
                        (statue.finish, statue.pose, statue.turn, statue.wet),
                        (3, i as u8, (turn as u8 + 3) % 4, wet)
                    );
                }
            }
        }
    }

    #[test]
    fn furnished_vaults_keep_facing_and_restrictions() {
        for turn in 0..4 {
            for (phase, key) in ["inactive", "active", "unlocking", "ejecting"]
                .into_iter()
                .enumerate()
            {
                for ominous in [true, false] {
                    let b = super::map(
                        Materials::Extended,
                        &format!("vault[facing=west,ominous={ominous},vault_state={key}]"),
                        turn,
                    );
                    assert_eq!(
                        b.vault_state(),
                        Some((((turn + 3) % 4) as u8, ominous, phase as u8))
                    );
                }
            }
        }
    }

    #[test]
    fn furnished_heads_rotate_in_sixteenths_or_quarter_turns() {
        for turn in 0..4 {
            for angle in 0..16 {
                let head = super::map(
                    Materials::Extended,
                    &format!("skeleton_skull[powered=false,rotation={angle}]"),
                    turn,
                )
                .head()
                .unwrap();
                assert_eq!(
                    (head.base, head.rotation, head.wall, head.powered),
                    (
                        Block::SkeletonSkull,
                        (angle + 4 * turn as u8) % 16,
                        false,
                        false
                    )
                );
            }
            for (n, face) in ["south", "west", "north", "east"].iter().enumerate() {
                let head = super::map(
                    Materials::Extended,
                    &format!("dragon_wall_head[facing={face},powered=true]"),
                    turn,
                )
                .head()
                .unwrap();
                assert_eq!(
                    (head.base, head.rotation, head.wall, head.powered),
                    (
                        Block::DragonHead,
                        ((n as u8 + turn as u8) % 4) * 4,
                        true,
                        true
                    )
                );
            }
        }
    }

    #[test]
    fn trial_pots_keep_water_and_cracks_when_rotated() {
        for turn in 0..4 {
            for (face, side) in ["north", "east", "south", "west"].iter().enumerate() {
                for wet in [false, true] {
                    for cracked in [false, true] {
                        let key = format!(
                            "decorated_pot[cracked={cracked},facing={side},waterlogged={wet}]"
                        );
                        let pot = super::map(Materials::Extended, &key, turn);
                        assert_eq!(pot.launch_id(), Block::DecoratedPot.launch_id());
                        assert_eq!(pot.storage_turn(), ((turn as usize + face) % 4) as u8);
                        assert_eq!((pot.is_waterlogged(), pot.pot_cracked()), (wet, cracked));
                    }
                }
            }
        }
    }

    #[test]
    fn ancient_city_sensors_wait_for_a_vibration() {
        for turn in 0..4 {
            for wet in [false, true] {
                let key =
                    format!("sculk_sensor[power=0,sculk_sensor_phase=inactive,waterlogged={wet}]");
                let sensor = super::map(Materials::Extended, &key, turn);
                assert_eq!(sensor, Block::SculkSensor.with_waterlogged(wet));
                assert!(!sensor.sculk_active());
            }
        }
    }

    #[test]
    fn archaeology_preserves_generated_loot_provenance_in_all_turns() {
        for turn in 0..4 {
            let key = "rustcraft:suspicious_sand[dusted=0]";
            let sand = super::map(Materials::Extended, key, turn);
            assert_eq!(sand, Block::DesertWellSand);
            assert_eq!(sand.dusted(), Some(0));
            assert_ne!(sand, Block::SuspiciousSand);
            assert_eq!(super::map(Materials::Historical, key, turn), Block::Sand);
        }
    }

    #[test]
    fn extended_masonry_and_pillars_keep_rotated_poses() {
        let map = |state: &str, turn| super::map(Materials::Extended, state, turn);
        for (name, upright, x, z) in [
            ("bone_block", BoneBlock, BoneBlockX, BoneBlockZ),
            ("hay_block", HayBlock, HayBlockX, HayBlockZ),
        ] {
            for turn in 0..4 {
                let (east, south) = if turn % 2 == 0 { (x, z) } else { (z, x) };
                assert_eq!(map(&format!("{name}[axis=x]"), turn), east);
                assert_eq!(map(&format!("{name}[axis=z]"), turn), south);
                assert_eq!(map(&format!("{name}[axis=y]"), turn), upright);
            }
        }
        for (state, block) in [
            ("mud_brick_slab[type=double]", DoubleMudBrickSlab),
            (
                "mud_brick_slab[type=top,waterlogged=true]",
                WetUpperMudBrickSlab,
            ),
            (
                "mud_brick_stairs[facing=north,half=top,waterlogged=true]",
                WetUpperMudBrickStairsEast,
            ),
            ("mud_brick_wall[waterlogged=true]", WetMudBrickWall),
            (
                "prismarine_slab[type=bottom,waterlogged=true]",
                WetPrismarineSlab,
            ),
            (
                "prismarine_brick_slab[type=double]",
                DoublePrismarineBrickSlab,
            ),
            ("dark_prismarine_slab[type=top]", UpperDarkPrismarineSlab),
            (
                "prismarine_stairs[facing=east,half=top]",
                UpperPrismarineStairs,
            ),
            (
                "prismarine_brick_stairs[facing=south]",
                PrismarineBrickStairsWest,
            ),
            (
                "dark_prismarine_stairs[facing=west,waterlogged=true]",
                WetDarkPrismarineStairsNorth,
            ),
            ("prismarine_wall[waterlogged=true]", WetPrismarineWall),
            ("prismarine_bricks", PrismarineBricks),
            ("dark_prismarine", DarkPrismarine),
            ("dried_kelp_block", DriedKelpBlock),
            ("netherite_block", NetheriteBlock),
            ("raw_gold_block", RawGoldBlock),
            ("raw_iron_block", RawIronBlock),
            ("golden_dandelion", GoldenDandelion),
            ("wither_rose", WitherRose),
        ] {
            assert_eq!(map(state, 1), block, "{state}");
        }
    }

    #[test]
    fn extended_rooms_rotate_stems_beds_patches_and_fixtures_together() {
        let along = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
        for (turn, step) in along.into_iter().enumerate() {
            let at = |state: &str| super::map(Materials::Extended, state, turn as u64);
            let foot = at("straw_bed[facing=north,occupied=false,part=foot]");
            let head = at("straw_bed[facing=north,occupied=false,part=head]");
            assert!(foot.is_straw_bed());
            assert_eq!(foot.bed_partner([0; 3]), Some((step, head)));
            assert_eq!(head.bed_partner(step), Some(([0; 3], foot)));
            assert_eq!(at("end_rod[facing=north]").end_rod_facing(), Some(step));
            assert_eq!(at("end_rod[facing=up]"), EndRod);
            assert_eq!(
                at("purpur_pillar[axis=z]"),
                if step[2] == 0 {
                    PurpurPillarX
                } else {
                    PurpurPillarZ
                }
            );
            assert_eq!(
                at("purpur_stairs[facing=north,half=top,waterlogged=true]"),
                PurpurStairs.stair().unwrap().block(turn as u8, true, true)
            );
            for (name, expected) in [("wildflowers", Wildflowers), ("pink_petals", PinkPetals)] {
                for count in 1..=4 {
                    let state = format!("{name}[facing=north,flower_amount={count}]");
                    assert_eq!(at(&state), expected.flower_patch(turn as u8, count));
                }
            }
            for plant in ["large_fern", "lilac", "peony", "rose_bush", "tall_grass"] {
                let bottom = at(&format!("{plant}[half=lower]"));
                let top = at(&format!("{plant}[half=upper]"));
                assert_eq!(bottom.meadow_partner([0; 3]), Some(([0, 1, 0], top)));
                assert_eq!(top.meadow_partner([0, 1, 0]), Some(([0; 3], bottom)));
            }
        }
    }

    #[test]
    fn extended_lanterns_and_bulbs_keep_independent_properties() {
        for a in [false, true] {
            for b in [false, true] {
                for (name, id) in [
                    ("lantern", 4174),
                    ("soul_lantern", 4175),
                    ("oxidized_copper_lantern", 4182),
                ] {
                    let state = format!("{name}[hanging={a},waterlogged={b}]");
                    let lamp = super::map(Materials::Extended, &state, 3);
                    assert_eq!(lamp.lantern_hanging(), Some(a));
                    assert_eq!(lamp.is_waterlogged(), b);
                    assert_eq!(lamp.launch_id(), id);
                }
                let state = format!("waxed_copper_bulb[lit={a},powered={b}]");
                let bulb = super::map(Materials::Extended, &state, 2);
                let pose = bulb.copper_bulb().unwrap();
                assert_eq!(bulb.launch_id(), WaxedCopperBulb.launch_id());
                assert_eq!((pose.lit, pose.powered), (a, b));
            }
        }
    }

    #[test]
    fn extended_tripwire_keeps_contact_tension_and_rotated_support() {
        for attached in [false, true] {
            for powered in [false, true] {
                let flags = format!("attached={attached},powered={powered}");
                let wire = super::map(Materials::Extended, &format!("tripwire[{flags}]"), 0);
                assert_eq!(wire.tripwire_attached(), attached);
                assert_eq!(wire.tripwire_powered(), powered);
                if powered && !attached {
                    continue; // A powered hook is always attached.
                }
                let state = format!("tripwire_hook[facing=east,{flags}]");
                for (turn, support) in [[-1, 0, 0], [0, 0, -1], [1, 0, 0], [0, 0, 1]]
                    .into_iter()
                    .enumerate()
                {
                    let hook = super::map(Materials::Extended, &state, turn as u64);
                    assert_eq!(hook.support(), Some(support));
                    assert_eq!(hook.tripwire_attached(), attached);
                    assert_eq!(hook.tripwire_powered(), powered);
                }
            }
        }
    }

    #[test]
    fn rotated_axes_shapes_and_mounts_keep_their_material() {
        assert_eq!(map("rustcraft:spruce_log[axis=x]", 1), SpruceLogZ);
        assert_eq!(map("rustcraft:spruce_log[axis=x]", 2), SpruceLogX);
        assert_eq!(map("rustcraft:spruce_log[axis=y]", 3), SpruceLog);
        assert_eq!(
            map(
                "rustcraft:oak_stairs[facing=north,half=top,shape=straight,waterlogged=true]",
                1
            ),
            WetUpperOakStairsEast
        );
        let slab = map("rustcraft:cobblestone_slab[type=top,waterlogged=true]", 2);
        assert!(slab.is_upper_slab() && slab.is_waterlogged());
        let east = [1, 0, 0];
        assert_eq!(
            map("rustcraft:ladder[facing=north]", 1).support(),
            Some([-1, 0, 0])
        );
        assert_eq!(
            map("rustcraft:wall_torch[facing=west]", 2).support(),
            Some([-1, 0, 0])
        );
        assert_eq!(
            map("rustcraft:furnace[facing=south,lit=true]", 3).furnace_front(),
            Some(east)
        );
        assert_eq!(
            map("rustcraft:dispenser[facing=north]", 1).device_front(),
            Some(east)
        );
        assert_eq!(
            map("rustcraft:sticky_piston[facing=up]", 3).device_front(),
            Some([0, 1, 0])
        );
    }

    #[test]
    fn halves_still_pair_after_turning() {
        let foot = map("rustcraft:blue_bed[facing=north,part=foot]", 1);
        let head = map("rustcraft:blue_bed[facing=north,part=head]", 1);
        assert_eq!(foot, BlueBedFootEast);
        assert_eq!(foot.bed_partner([0; 3]), Some(([1, 0, 0], head)));
        let left = map("rustcraft:chest[facing=north,type=left]", 1);
        let right = map("rustcraft:chest[facing=north,type=right]", 1);
        assert_eq!(left.chest_front(), [1, 0, 0]);
        assert_eq!(left.chest_partner([0; 3]), Some(([0, 0, 1], right)));
        let lower = map(
            "rustcraft:spruce_door[facing=west,half=lower,hinge=left,open=true]",
            2,
        );
        let upper = map(
            "rustcraft:spruce_door[facing=west,half=upper,hinge=left,open=true]",
            2,
        );
        assert!(lower.is_open_door() && lower.left_hinge());
        assert_eq!(lower.fixture_side(), Some([1, 0, 0]));
        assert_eq!(lower.door_partner([0; 3]), Some(([0, 1, 0], upper)));
        let hatch = map(
            "rustcraft:waxed_oxidized_copper_trapdoor[facing=north,half=top,open=true,powered=true,waterlogged=true]",
            1,
        );
        let p = hatch.copper_fixture().unwrap();
        assert!(p.hatch && p.open && p.wet && p.upper && p.powered);
        assert_eq!(hatch.hatch_side(), Some([-1, 0, 0]));
    }
}
