//! Use the same item art in the journal and its brief notices. The palette
//! names are independent of displayed labels, stack variants and saved bits.
use super::{AchievementKind, Color32, GOALS, Goal, egui};
use crate::game_app::theme::stone;
use rustcraft_survival::{Stack, creative};
use std::sync::LazyLock;

fn item(goal: Goal) -> Stack {
    // Resolve the stable palette names once, outside the per-row paint loop.
    static ITEMS: LazyLock<[Stack; GOALS.len()]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let key = emblem(GOALS[i]);
            let (_, stack) =
                creative::selection(key).unwrap_or_else(|| panic!("unknown journal item {key}"));
            Stack { count: 1, ..stack }
        })
    });
    ITEMS[goal as usize]
}

pub(super) fn show(ui: &mut egui::Ui, goal: Goal, done: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(24.), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let p = ui.painter();
    let rim = match goal.kind() {
        AchievementKind::Task => stone::WELL,
        AchievementKind::Goal => Color32::from_rgb(245, 195, 93),
        AchievementKind::Challenge => Color32::from_rgb(216, 160, 255),
    };
    p.rect_filled(
        rect,
        0.,
        if done {
            Color32::from_rgb(54, 85, 42)
        } else {
            stone::INK
        },
    );
    stone::bevel(p, rect, 2., rim, rim.gamma_multiply(0.64));
    crate::item_art::icon(p, rect.shrink(4.), item(goal));
    response
}

fn emblem(goal: Goal) -> &'static str {
    use Goal::*;
    match goal {
        Pack => "bundle",
        Wood => "oak_log",
        Bench => "crafting_table",
        Pick => "wooden_pickaxe",
        Furnace => "furnace_unlit",
        Iron => "iron_ingot",
        Hoe => "wooden_hoe",
        Bread => "bread",
        Cake => "cake",
        BetterPick => "stone_pickaxe",
        Fish => "cooked_cod",
        Rail => "minecart",
        Sword => "wooden_sword",
        Enemy => "iron_sword",
        Leather => "leather",
        Pig => "saddle",
        Snipe => "arrow",
        Diamonds => "diamond",
        Nether => "flint_and_steel",
        ReturnFire => "fire_charge",
        Rod => "blaze_rod",
        Potion => "brewing_stand",
        End => "end_stone",
        Dragon => "end_portal_frame",
        Table => "enchantment_table",
        HeavyHit => "diamond_axe",
        Library => "bookshelf",
        LocalBrewery => "potion_healing",
        Eat => "hay_block",
        Sow => "seeds",
        Diet => "apple",
        Stone => "cobblestone",
        IronPick => "iron_pickaxe",
        IronArmor => "iron_chestplate",
        LavaBucket => "lava_bucket",
        Obsidian => "obsidian",
        DiamondArmor => "diamond_chestplate",
        DeflectArrow => "shield",
        Enchant => "enchanted_book",
        Trim => "dune_armor_trim_smithing_template",
        TrimSet => "silence_armor_trim_smithing_template",
        Adventure => "buried_treasure_map",
        Monsters => "diamond_sword",
        ShootArrow => "bow",
        ThrowTrident => "trident",
        ShootCrossbow | PillagerShot => "crossbow",
        Bullseye => "target",
        SpearMany => "iron_spear",
        Totem => "totem_of_undying",
        Blowback | WindJump => "wind_charge",
        IceReturn => "ice_ball",
        VoluntaryExile => "ominous_banner",
        Hero => "white_banner",
        SculkKill => "sculk_catalyst",
        BrushArmadillo => "armadillo_scute",
        Trade => "emerald",
        HighTrade => "emerald_block",
        CureVillager => "golden_apple",
        OverworldTour => "diamond_boots",
        Stronghold => "eye_of_ender",
        TrialChambers => "chiseled_tuff",
        HighFall => "water_bucket",
        HoneySlide => "honey_block",
        PowderWalk => "leather_boots",
        Sleep => "red_bed",
        Heart => "creaking_heart",
        TrialVault => "trial_key",
        OminousVault => "ominous_trial_key",
        MeadowMusic => "jukebox",
        SherdPot => "decorated_pot",
        SalvageSherd => "brush",
        SummonGolem => "carved_pumpkin",
        AvoidVibration => "sculk_sensor",
        SafeLightning => "lightning_rod",
        SpyParrot | SpyGhast | SpyDragon => "spyglass",
        NetheriteHoe => "netherite_hoe",
        Froglights => "verdant_froglight",
        SnifferEgg => "sniffer_egg",
        Tame | LeashFrogs => "lead",
        CatCatalogue => "raw_cod",
        WolfPack => "bone",
        Breed => "wheat",
        BreedAll => "golden_carrot",
        FishBucket => "pufferfish_bucket",
        AxolotlBucket => "axolotl_bucket",
        TadpoleBucket => "tadpole_bucket",
        CatchFish => "fishing_rod",
        AxolotlAssist => "tropical_fish_bucket",
        AllayDelivery => "cookie",
        AllayCake => "note_block",
        FeedSnifflet => "torchflower_seeds",
        ShearWolf => "shears",
        RepairWolf => "wolf_armor",
        GoatBoat => "boat",
        ExplosiveCube => "tnt",
        GlowSign => "glow_ink_sac",
        HoneyHarvest => "honey_bottle",
        SilkNest => "bee_nest",
        DriedGhast => "dried_ghast",
        AncientSeeds => "pitcher_pod",
        WaxOn => "honeycomb",
        WaxOff => "stone_axe",
        ScrapeBulb => "copper_bulb",
        BookshelfSignal => "chiseled_bookshelf",
        CrafterCraft => "crafter",
        Lodestone => "lodestone",
        WitherSkull => "wither_skeleton_skull",
        AncientDebris => "ancient_debris",
        CryingObsidian => "crying_obsidian",
        NetheriteArmor => "netherite_chestplate",
        UneasyAlliance => "ghast_tear",
        DistractPiglin => "gold_ingot",
        BoostStrider | StriderLava => "warped_fungus_on_a_stick",
        NetherTour => "netherite_boots",
        Fortress => "nether_bricks",
        Bastion => "polished_blackstone_bricks",
        FastTravel => "map",
        Beacon | FullBeacon => "beacon",
        AllPotions => "milk",
        AllEffects => "bucket",
        Anchor => "respawn_anchor",
        BastionLoot => "chest",
        SummonWither => "nether_star",
        DragonBreath => "dragon_breath",
        DragonEgg => "dragon_egg",
        DragonKill => "dragon_head",
        EndCity => "purpur_block",
        Gateway => "ender_pearl",
        Levitate => "shulker_shell",
        RespawnDragon => "end_crystal",
        Elytra => "elytra",
    }
}

#[test]
fn every_badge_uses_a_valid_catalog_variant() {
    for &goal in GOALS {
        let stack = item(goal);
        assert!(stack.valid(), "{goal:?} {stack:?}");
        assert_eq!(stack.count, 1);
    }
    assert_eq!(item(Goal::Diamonds), Stack::one(264));
    assert_eq!(item(Goal::VoluntaryExile), Stack::ominous_banner());
}
