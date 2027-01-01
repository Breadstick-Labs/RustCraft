//! Egg metadata uses the saved entity IDs. It is independent of the
//! Creature discriminants, the order of the palette and voxel state IDs.
use crate::life::Creature;
use rustcraft_voxel::Block;

/// Egg identity belongs to a species definition. The Creative order is
/// independent of the wire ID and saved key. Two extra items denote forms.
#[derive(Clone, Copy, Debug)]
pub enum Access {
    None,
    Creative(u16, usize),
    Command(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Egg {
    pub meta: u16,
    pub kind: Creature,
    pub name: &'static str,
    /// Only a preset from terrain has a selector. Player eggs are portable.
    pub preset: Option<Block>,
}

impl Egg {
    pub const fn tadpole(self) -> bool {
        self.meta == TADPOLE.meta
    }
    pub const fn infected(self) -> bool {
        self.meta == ZOMBIE_VILLAGER.meta
    }
    pub fn chamber(self) -> bool {
        self.preset.is_some_and(Block::trial_spawner)
    }
}

impl Creature {
    pub const fn egg(self) -> Option<Egg> {
        let entry = self.species();
        let meta = match entry.egg {
            Access::None => return None,
            Access::Creative(meta, _) | Access::Command(meta) => meta,
        };
        Some(Egg {
            meta,
            kind: self,
            name: entry.name,
            preset: None,
        })
    }
}

pub const DEFAULT: Egg = Creature::Pig.egg().unwrap();
pub const WITHER: Egg = Creature::Wither.egg().unwrap();
/// Dragons are encounter entities, outside the ordinary Creature roster.
pub const DRAGON: u16 = 191;

pub(crate) const ZOMBIE_VILLAGER: Egg = Egg {
    meta: 27,
    kind: Creature::Zombie,
    name: "Zombie Villager",
    preset: None,
};
pub(crate) const TADPOLE: Egg = Egg {
    meta: 172,
    kind: Creature::Frog,
    name: "Tadpole",
    preset: None,
};

const FORMS: &[(usize, Egg)] = &[(21, ZOMBIE_VILLAGER), (69, TADPOLE)];

const fn count(command: bool) -> usize {
    let mut len = if command { 0 } else { FORMS.len() };
    let mut i = 0;
    while i < Creature::ALL.len() {
        match (command, Creature::ALL[i].species().egg) {
            (true, Access::Command(_)) | (false, Access::Creative(..)) => len += 1,
            _ => (),
        }
        i += 1;
    }
    len
}

const fn inventory<const N: usize>(command: bool) -> [Egg; N] {
    let mut result = [DEFAULT; N];
    let mut occupied = [false; N];
    let mut i = 0;
    if !command {
        while i < FORMS.len() {
            let (slot, form) = FORMS[i];
            assert!(!occupied[slot]);
            result[slot] = form;
            occupied[slot] = true;
            i += 1;
        }
    }
    i = 0;
    let mut next = 0;
    while i < Creature::ALL.len() {
        let kind = Creature::ALL[i];
        i += 1;
        let slot = match (command, kind.species().egg) {
            (false, Access::Creative(_, slot)) => slot,
            (true, Access::Command(_)) => {
                next += 1;
                next - 1
            }
            _ => continue,
        };
        assert!(!occupied[slot]);
        result[slot] = kind.egg().unwrap();
        occupied[slot] = true;
    }
    result
}

/// Entries available through the Creative inventory and pick action.
pub const EGGS: &[Egg] = &inventory::<{ count(false) }>(false);
const COMMAND: &[Egg] = &inventory::<{ count(true) }>(true);

pub fn all() -> impl Iterator<Item = &'static Egg> {
    EGGS.iter().chain(COMMAND)
}

pub fn valid(meta: u64) -> bool {
    meta == u64::from(DRAGON) || from_meta(meta).is_some()
}

pub fn command_only(meta: u64) -> bool {
    meta == u64::from(DRAGON) || COMMAND.iter().any(|e| u64::from(e.meta) == meta)
}

// The same inventory gives the command parser, hand, dispenser and cage
// one lookup. It never truncates a component before testing its range.
static BY_META: std::sync::LazyLock<Vec<Option<&'static Egg>>> = std::sync::LazyLock::new(|| {
    let last = all().map(|egg| egg.meta).max().unwrap_or(0);
    let mut index = vec![None; usize::from(last) + 1];
    for egg in all() {
        assert!(egg.meta != 0 && egg.meta != DRAGON);
        assert!(index[usize::from(egg.meta)].replace(egg).is_none());
    }
    index
});

pub fn from_meta(meta: u64) -> Option<Egg> {
    BY_META.get(usize::try_from(meta).ok()?)?.copied()
}

#[test]
fn every_creative_and_command_egg_has_a_unique_code_and_no_wide_alias() {
    for meta in 0..=u16::MAX {
        let egg = all().find(|e| e.meta == meta).copied();
        assert_eq!(from_meta(u64::from(meta)), egg);
        assert_eq!(valid(u64::from(meta)), egg.is_some() || meta == DRAGON);
    }
    for egg in all() {
        for high in [1 << 16, 1 << 32, 1 << 63] {
            let wide = high | u64::from(egg.meta);
            assert!(from_meta(wide).is_none() && !valid(wide));
        }
    }
}

/// Only historical and generated selectors need a table. In particular
/// 128–131 used to name profiles but are not usable inventory entries.
pub fn configured(block: Block) -> Option<Egg> {
    let block = block.trial_state().map_or(block, |(cage, _, _)| cage);
    let kind = match block {
        Block::PigSpawner => Creature::Pig,
        Block::SheepSpawner => Creature::Sheep,
        Block::CowSpawner => Creature::Cow,
        Block::ChickenSpawner => Creature::Chicken,
        Block::MooshroomSpawner => Creature::Mooshroom,
        Block::WolfSpawner => Creature::Wolf,
        Block::SquidSpawner => Creature::Squid,
        Block::SnowGolemSpawner => Creature::SnowGolem,
        Block::VillagerSpawner => Creature::Villager,
        Block::ZombieSpawner => Creature::Zombie,
        Block::SkeletonSpawner => Creature::Skeleton,
        Block::CreeperSpawner => Creature::Creeper,
        Block::SpiderSpawner => Creature::Spider,
        Block::CaveSpiderSpawner => Creature::CaveSpider,
        Block::SilverfishSpawner => Creature::Silverfish,
        Block::SlimeSpawner => Creature::Slime,
        Block::EndermanSpawner => Creature::Enderman,
        Block::BlazeSpawner => Creature::Blaze,
        Block::GhastSpawner => Creature::Ghast,
        Block::PigmanSpawner => Creature::Pigman,
        Block::MagmaCubeSpawner => Creature::MagmaCube,
        Block::BeeSpawner => Creature::Bee,
        Block::TrialZombieSpawner => Creature::Zombie,
        Block::TrialHuskSpawner => Creature::Husk,
        Block::TrialSpiderSpawner => Creature::Spider,
        Block::TrialCaveSpiderSpawner => Creature::CaveSpider,
        Block::TrialSilverfishSpawner => Creature::Silverfish,
        Block::TrialSlimeSpawner => Creature::Slime,
        Block::TrialBabyZombieSpawner => Creature::Zombie,
        Block::TrialSkeletonSpawner => Creature::Skeleton,
        Block::TrialStraySpawner => Creature::Stray,
        Block::TrialBoggedSpawner => Creature::Bogged,
        Block::TrialSlowSkeletonSpawner => Creature::Skeleton,
        Block::TrialSlowStraySpawner => Creature::Stray,
        Block::TrialSlowBoggedSpawner => Creature::Bogged,
        Block::TrialBreezeSpawner => Creature::Breeze,
        _ => return None,
    };
    Some(Egg {
        preset: Some(block),
        ..kind.egg()?
    })
}
