//! Keep the display and event matchers on the same saved checklist order.
use super::{DIET, Goal, Progress};
use crate::life::Creature;
use rustcraft_voxel::climate::Habitat;

pub(crate) const TRIMS: &[u16] = {
    use crate::trim::*;
    &[RIB, SILENCE, SNOUT, SPIRE, TIDE, VEX, WARD, WAYFINDER]
};

// Append-only criterion order. The dragon is an encounter, and an infected
// villager shares a body with a zombie. Neither can be identified by kind alone.
pub(crate) const DRAGON: u8 = 0;
pub(crate) const INFECTED: u8 = 1;
pub(crate) const SPECIES: &[Creature] = {
    use Creature::*;
    &[
        Blaze,
        Bogged,
        Breeze,
        CamelHusk,
        CaveSpider,
        Creaking,
        Creeper,
        Drowned,
        ElderGuardian,
        Enderman,
        Endermite,
        Evoker,
        Frostbite,
        Ghast,
        Guardian,
        Hoglin,
        Husk,
        MagmaCube,
        Parched,
        Phantom,
        Piglin,
        PiglinBrute,
        Pigman,
        Pillager,
        Ravager,
        Shulker,
        Silverfish,
        Skeleton,
        Slime,
        Spider,
        Stray,
        Vex,
        Vindicator,
        Witch,
        Wither,
        WitherSkeleton,
        Zoglin,
        Zombie,
        ZombieHorse,
        ZombieNautilus,
    ]
};
const _: () = assert!(SPECIES.len() + 2 == Goal::Monsters.required() as usize);

// Saved checklist positions. Do not use spawn IDs or the order of the
// creative menu. Both can change without invalidating a player save.
pub(crate) const ANIMALS: &[Creature] = {
    use Creature::*;
    &[
        Armadillo, Axolotl, Bee, Camel, Cat, Chicken, Cow, Donkey, Fox, Frog, Goat, Hoglin, Horse,
        Llama, Mooshroom, Mule, Nautilus, Ocelot, Panda, Pig, Rabbit, Sheep, Sniffer, Strider,
        Turtle, Wolf,
    ]
};
const _: () = assert!(ANIMALS.len() == Goal::BreedAll.required() as usize);

// Checklist positions are part of saves. Habitat discriminants are not.
pub(crate) const SURFACE: &[Habitat] = {
    use Habitat::*;
    &[
        Plains,
        SunflowerPlains,
        Meadow,
        CherryGrove,
        Forest,
        FlowerForest,
        BirchForest,
        OldGrowthBirchForest,
        DarkForest,
        DappledForest,
        PaleGarden,
        Taiga,
        OldGrowthPineTaiga,
        OldGrowthSpruceTaiga,
        Jungle,
        SparseJungle,
        BambooJungle,
        Savanna,
        SavannaPlateau,
        WindsweptSavanna,
        Desert,
        Badlands,
        WoodedBadlands,
        ErodedBadlands,
        WindsweptHills,
        WindsweptGravellyHills,
        WindsweptForest,
        SnowyTaiga,
        SnowyPlains,
        IceSpikes,
        SnowySlopes,
        Grove,
        JaggedPeaks,
        StonyPeaks,
        FrozenPeaks,
        Swamp,
        MangroveSwamp,
        MushroomFields,
        River,
        FrozenRiver,
        Beach,
        SnowyBeach,
        StonyShore,
        WarmOcean,
        LukewarmOcean,
        Ocean,
        ColdOcean,
        FrozenOcean,
        DeepLukewarmOcean,
        DeepOcean,
        DeepColdOcean,
        DeepFrozenOcean,
        LushCaves,
        DripstoneCaves,
        SulfurCaves,
        IceCaves,
        DeepDark,
    ]
};
pub(crate) const NETHER: &[Habitat] = {
    use Habitat::*;
    &[
        NetherWastes,
        CrimsonForest,
        WarpedForest,
        BasaltDeltas,
        SoulSandValley,
    ]
};
const _: () = assert!(SURFACE.len() == Goal::OverworldTour.required() as usize);
const _: () = assert!(NETHER.len() == Goal::NetherTour.required() as usize);

fn habitat_name(h: Habitat) -> String {
    let mut name = String::new();
    for part in h.key().split('_') {
        if !name.is_empty() {
            name.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            name.push(first.to_ascii_uppercase());
            name.push_str(chars.as_str());
        }
    }
    name
}

impl Progress {
    /// Names of the unfulfilled parts of a persistent multi-step goal.
    /// Compute these only when somebody opens the list.
    pub fn remaining(&self, goal: Goal) -> impl Iterator<Item = String> {
        let mask = self.remaining_mask(goal);
        (0..goal.required()).filter_map(move |bit| {
            if mask & (1 << bit) == 0 {
                return None;
            }
            let i = usize::from(bit);
            let name = match goal {
                Goal::Diet => crate::item(DIET[i])?.name,
                Goal::TrimSet => crate::trim::pattern(TRIMS[i])?,
                Goal::SalvageSherd => {
                    ["Reveal buried loot with a brush", "Collect a pottery sherd"][i]
                }
                Goal::Monsters => match bit {
                    DRAGON => "Ender Dragon",
                    INFECTED => "Zombie Villager",
                    _ => SPECIES[i - 2].species().name,
                },
                Goal::BreedAll => ANIMALS[i].species().name,
                Goal::CatCatalogue => Creature::Cat.coats()[i],
                Goal::WolfPack => Creature::Wolf.coats()[i],
                Goal::LeashFrogs => Creature::Frog.coats()[i],
                Goal::OverworldTour => return Some(habitat_name(SURFACE[i])),
                Goal::NetherTour => return Some(habitat_name(NETHER[i])),
                _ => return None,
            };
            Some(
                if name == "BritishShorthair" {
                    "British Shorthair"
                } else {
                    name
                }
                .to_owned(),
            )
        })
    }
}

#[test]
fn each_criterion_removes_only_its_own_name_even_after_reload() {
    for &goal in super::GOALS.iter().filter(|g| g.required() > 1) {
        let mut p = Progress::default();
        let mut missing: Vec<_> = p.remaining(goal).collect();
        assert_eq!(missing.len(), usize::from(goal.required()), "{goal:?}");
        let unique: std::collections::BTreeSet<_> = missing.iter().collect();
        assert_eq!(missing.len(), unique.len(), "{goal:?}");
        for bit in (0..goal.required()).rev() {
            assert_eq!(p.criterion(goal, bit), bit == 0);
            assert!(!p.criterion(goal, bit));
            p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
            missing.pop();
            assert_eq!(p.remaining(goal).collect::<Vec<_>>(), missing);
            assert_eq!(
                p.count(goal) + missing.len() as u32,
                u32::from(goal.required())
            );
        }
    }
}
