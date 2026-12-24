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

pub const EGGS: &[Egg] = &[
    egg(90, Creature::Pig, "Pig", Block::PigSpawner),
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
];

pub fn from_meta(meta: u64) -> Option<Egg> {
    EGGS.iter().copied().find(|egg| u64::from(egg.meta) == meta)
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
