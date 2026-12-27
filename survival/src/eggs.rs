//! Egg metadata uses the saved entity IDs. It is independent of the
//! Creature discriminants, the order of the palette and voxel state IDs.
use crate::life::Creature;
use rustcraft_voxel::Block;

#[derive(Clone, Copy, Debug)]
pub struct Egg {
    pub meta: u16,
    pub kind: Creature,
    pub name: &'static str,
    pub spawner: Block,
}

impl Egg {
    /// Additional species share the base pig cage. Their saved egg number
    /// distinguishes them from a plain pig without adding voxel states.
    pub fn shared_cage(self) -> bool {
        self.spawner == Block::PigSpawner && self.kind != Creature::Pig
    }

    /// A tadpole has its own item and spawner identity until it grows into a frog.
    pub const fn tadpole(self) -> bool {
        self.meta == 172
    }

    pub const fn infected(self) -> bool {
        self.meta == 27
    }
}

const fn egg(meta: u16, kind: Creature, name: &'static str, spawner: Block) -> Egg {
    Egg {
        meta,
        kind,
        name,
        spawner,
    }
}

/// Use a named default even if the selection order changes.
pub const DEFAULT: Egg = egg(90, Creature::Pig, "Pig", Block::PigSpawner);

/// Entries available through the Creative inventory and pick action.
pub const EGGS: &[Egg] = &[
    DEFAULT,
    egg(91, Creature::Sheep, "Sheep", Block::SheepSpawner),
    egg(92, Creature::Cow, "Cow", Block::CowSpawner),
    egg(93, Creature::Chicken, "Chicken", Block::ChickenSpawner),
    egg(
        96,
        Creature::Mooshroom,
        "Mooshroom",
        Block::MooshroomSpawner,
    ),
    egg(95, Creature::Wolf, "Wolf", Block::WolfSpawner),
    egg(94, Creature::Squid, "Squid", Block::SquidSpawner),
    egg(
        97,
        Creature::SnowGolem,
        "Snow Golem",
        Block::SnowGolemSpawner,
    ),
    egg(120, Creature::Villager, "Villager", Block::VillagerSpawner),
    egg(54, Creature::Zombie, "Zombie", Block::ZombieSpawner),
    egg(51, Creature::Skeleton, "Skeleton", Block::SkeletonSpawner),
    egg(50, Creature::Creeper, "Creeper", Block::CreeperSpawner),
    egg(52, Creature::Spider, "Spider", Block::SpiderSpawner),
    egg(
        59,
        Creature::CaveSpider,
        "Cave Spider",
        Block::CaveSpiderSpawner,
    ),
    egg(
        60,
        Creature::Silverfish,
        "Silverfish",
        Block::SilverfishSpawner,
    ),
    egg(55, Creature::Slime, "Slime", Block::SlimeSpawner),
    egg(58, Creature::Enderman, "Enderman", Block::EndermanSpawner),
    egg(61, Creature::Blaze, "Blaze", Block::BlazeSpawner),
    egg(56, Creature::Ghast, "Ghast", Block::GhastSpawner),
    egg(
        57,
        Creature::Pigman,
        "Zombified Piglin",
        Block::PigmanSpawner,
    ),
    egg(
        62,
        Creature::MagmaCube,
        "Magma Cube",
        Block::MagmaCubeSpawner,
    ),
    egg(
        27,
        Creature::Zombie,
        "Zombie Villager",
        Block::ZombieSpawner,
    ),
    egg(100, Creature::Horse, "Horse", Block::CowSpawner),
    egg(
        121,
        Creature::TropicalFish,
        "Tropical Fish",
        Block::SquidSpawner,
    ),
    egg(122, Creature::Cod, "Cod", Block::SquidSpawner),
    egg(123, Creature::Salmon, "Salmon", Block::SquidSpawner),
    egg(124, Creature::Pufferfish, "Pufferfish", Block::SquidSpawner),
    egg(125, Creature::GlowSquid, "Glow Squid", Block::SquidSpawner),
    egg(127, Creature::Bee, "Bee", Block::BeeSpawner),
    egg(132, Creature::Armadillo, "Armadillo", Block::PigSpawner),
    egg(133, Creature::Ocelot, "Ocelot", Block::PigSpawner),
    egg(134, Creature::PolarBear, "Polar Bear", Block::PigSpawner),
    egg(135, Creature::Rabbit, "Rabbit", Block::PigSpawner),
    egg(136, Creature::Cat, "Cat", Block::PigSpawner),
    egg(137, Creature::Parrot, "Parrot", Block::PigSpawner),
    egg(138, Creature::Goat, "Goat", Block::PigSpawner),
    egg(139, Creature::Bat, "Bat", Block::PigSpawner),
    egg(140, Creature::Fox, "Fox", Block::PigSpawner),
    egg(141, Creature::Panda, "Panda", Block::PigSpawner),
    egg(142, Creature::Piglin, "Piglin", Block::PigSpawner),
    egg(
        143,
        Creature::PiglinBrute,
        "Piglin Brute",
        Block::PigSpawner,
    ),
    egg(144, Creature::Hoglin, "Hoglin", Block::PigSpawner),
    egg(145, Creature::Zoglin, "Zoglin", Block::PigSpawner),
    egg(
        146,
        Creature::WitherSkeleton,
        "Wither Skeleton",
        Block::PigSpawner,
    ),
    egg(147, Creature::Strider, "Strider", Block::PigSpawner),
    egg(148, Creature::Husk, "Husk", Block::PigSpawner),
    egg(149, Creature::Stray, "Stray", Block::PigSpawner),
    egg(150, Creature::Bogged, "Bogged", Block::PigSpawner),
    egg(151, Creature::Parched, "Parched", Block::PigSpawner),
    egg(152, Creature::Frostbite, "Frostbite", Block::PigSpawner),
    egg(153, Creature::Drowned, "Drowned", Block::PigSpawner),
    egg(154, Creature::Phantom, "Phantom", Block::PigSpawner),
    egg(155, Creature::Pillager, "Pillager", Block::PigSpawner),
    egg(156, Creature::Vindicator, "Vindicator", Block::PigSpawner),
    egg(157, Creature::Evoker, "Evoker", Block::PigSpawner),
    egg(158, Creature::Ravager, "Ravager", Block::PigSpawner),
    egg(159, Creature::Witch, "Witch", Block::PigSpawner),
    egg(160, Creature::Vex, "Vex", Block::PigSpawner),
    egg(161, Creature::Breeze, "Breeze", Block::PigSpawner),
    egg(
        162,
        Creature::CopperGolem,
        "Copper Golem",
        Block::PigSpawner,
    ),
    egg(163, Creature::IronGolem, "Iron Golem", Block::PigSpawner),
    egg(164, Creature::Creaking, "Creaking", Block::PigSpawner),
    egg(165, Creature::SulfurCube, "Sulfur Cube", Block::PigSpawner),
    egg(166, Creature::Allay, "Allay", Block::PigSpawner),
    egg(167, Creature::Sniffer, "Sniffer", Block::PigSpawner),
    egg(168, Creature::Warden, "Warden", Block::PigSpawner),
    egg(169, Creature::Endermite, "Endermite", Block::PigSpawner),
    egg(170, Creature::Shulker, "Shulker", Block::PigSpawner),
    egg(171, Creature::Frog, "Frog", Block::PigSpawner),
    egg(172, Creature::Frog, "Tadpole", Block::PigSpawner),
    egg(173, Creature::Turtle, "Turtle", Block::PigSpawner),
    egg(174, Creature::Axolotl, "Axolotl", Block::PigSpawner),
    egg(175, Creature::Dolphin, "Dolphin", Block::PigSpawner),
    egg(176, Creature::Nautilus, "Nautilus", Block::PigSpawner),
    egg(
        177,
        Creature::ZombieNautilus,
        "Zombie Nautilus",
        Block::PigSpawner,
    ),
    egg(178, Creature::Guardian, "Guardian", Block::PigSpawner),
    egg(
        179,
        Creature::ElderGuardian,
        "Elder Guardian",
        Block::PigSpawner,
    ),
    egg(180, Creature::Donkey, "Donkey", Block::PigSpawner),
    egg(181, Creature::Mule, "Mule", Block::PigSpawner),
    egg(182, Creature::Llama, "Llama", Block::PigSpawner),
    egg(
        183,
        Creature::TraderLlama,
        "Trader Llama",
        Block::PigSpawner,
    ),
    egg(
        184,
        Creature::WanderingTrader,
        "Wandering Trader",
        Block::PigSpawner,
    ),
    egg(185, Creature::Camel, "Camel", Block::PigSpawner),
    egg(186, Creature::CamelHusk, "Camel Husk", Block::PigSpawner),
    egg(
        187,
        Creature::SkeletonHorse,
        "Skeleton Horse",
        Block::PigSpawner,
    ),
    egg(
        188,
        Creature::ZombieHorse,
        "Zombie Horse",
        Block::PigSpawner,
    ),
    egg(189, Creature::HappyGhast, "Happy Ghast", Block::PigSpawner),
];

/// Boss eggs have working item identities, but are absent from both
/// Creative tabs and pick. Only a command can introduce the first stack.
pub const WITHER: Egg = egg(190, Creature::Wither, "Wither", Block::PigSpawner);

pub fn all() -> impl Iterator<Item = &'static Egg> {
    EGGS.iter().chain([&WITHER])
}

/// Dragons are encounter entities, outside the ordinary Creature roster.
pub const DRAGON: u16 = 191;

pub fn valid(meta: u64) -> bool {
    meta == u64::from(DRAGON) || from_meta(meta).is_some()
}

pub fn command_only(meta: u64) -> bool {
    meta == u64::from(WITHER.meta) || meta == u64::from(DRAGON)
}

pub fn from_meta(meta: u64) -> Option<Egg> {
    all().copied().find(|egg| u64::from(egg.meta) == meta)
}

pub fn configured(block: Block) -> Option<Egg> {
    let block = block.trial_state().map_or(block, |(cage, _, _)| cage);
    // Trial profiles are generated block states, not additional inventory
    // items. Keep the exact state (including slow ranged) on the returned egg.
    Some(match block {
        Block::TrialZombieSpawner => egg(54, Creature::Zombie, "Zombie", block),
        Block::TrialHuskSpawner => egg(128, Creature::Husk, "Husk", block),
        Block::TrialSpiderSpawner => egg(52, Creature::Spider, "Spider", block),
        Block::TrialCaveSpiderSpawner => egg(59, Creature::CaveSpider, "Cave Spider", block),
        Block::TrialSilverfishSpawner => egg(60, Creature::Silverfish, "Silverfish", block),
        Block::TrialSlimeSpawner => egg(55, Creature::Slime, "Slime", block),
        Block::TrialBabyZombieSpawner => egg(54, Creature::Zombie, "Baby Zombie", block),
        Block::TrialSkeletonSpawner => egg(51, Creature::Skeleton, "Skeleton", block),
        Block::TrialStraySpawner => egg(129, Creature::Stray, "Stray", block),
        Block::TrialBoggedSpawner => egg(130, Creature::Bogged, "Bogged", block),
        Block::TrialSlowSkeletonSpawner => egg(51, Creature::Skeleton, "Skeleton", block),
        Block::TrialSlowStraySpawner => egg(129, Creature::Stray, "Stray", block),
        Block::TrialSlowBoggedSpawner => egg(130, Creature::Bogged, "Bogged", block),
        Block::TrialBreezeSpawner => egg(131, Creature::Breeze, "Breeze", block),
        _ => return EGGS.iter().copied().find(|egg| egg.spawner == block),
    })
}
