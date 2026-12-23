//! Weighted choices for species with a live simulation. Keep the choice
//! fixed across a group, but recheck membership at each proposed position.
use super::*;
use Creature::*;
use rustcraft_voxel::climate::Habitat::{self, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub(super) kind: Creature,
    pub(super) min: u8,
    pub(super) max: u8,
    pub(super) infected: bool,
    weight: u16,
}

const fn group(kind: Creature, weight: u16, min: u8, max: u8) -> Group {
    Group {
        kind,
        weight,
        infected: false,
        min,
        max,
    }
}
const fn patient(weight: u16) -> Group {
    Group {
        infected: true,
        ..group(Zombie, weight, 1, 1)
    }
}
const fn four(kind: Creature, weight: u16) -> Group {
    group(kind, weight, 4, 4)
}

impl Group {
    pub(super) fn count(self, roll: u64) -> usize {
        usize::from(self.min) + (roll % u64::from(self.max - self.min + 1)) as usize
    }
}

pub(super) fn generation_chance(region: Habitat) -> u64 {
    match region {
        SnowyPlains | IceSpikes => 7,
        Badlands | ErodedBadlands => 3,
        WoodedBadlands => 4,
        _ => 10,
    }
}

// Zero weights omit a species without reallocating or retrying another.
fn animals(region: Habitat) -> [Group; 6] {
    let farm = matches!(
        region,
        Plains
            | SunflowerPlains
            | Forest
            | FlowerForest
            | BirchForest
            | OldGrowthBirchForest
            | DarkForest
            | DappledForest
            | Taiga
            | OldGrowthPineTaiga
            | OldGrowthSpruceTaiga
            | SnowyTaiga
            | Jungle
            | SparseJungle
            | BambooJungle
            | Savanna
            | SavannaPlateau
            | WindsweptSavanna
            | Badlands
            | WoodedBadlands
            | ErodedBadlands
            | WindsweptGravellyHills
            | WindsweptHills
            | WindsweptForest
            | Swamp
    );
    let stock = u16::from(farm);
    let extra = match region {
        Forest => four(Wolf, 5),
        Taiga | SnowyTaiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga => four(Wolf, 8),
        SparseJungle => group(Wolf, 8, 2, 4),
        Grove => group(Wolf, 1, 1, 1),
        SavannaPlateau => group(Wolf, 8, 4, 8),
        WoodedBadlands => group(Wolf, 2, 4, 8),
        Swamp | MangroveSwamp => group(Frog, 10, 2, 5),
        MushroomFields => group(Mooshroom, 8, 4, 8),
        Beach => group(Turtle, 5, 2, 5),
        _ => four(Wolf, 0),
    };
    let horse = match region {
        Plains | SunflowerPlains => 5,
        Savanna | SavannaPlateau | WindsweptSavanna => 1,
        _ => 0,
    };
    let chickens = if matches!(region, Jungle | SparseJungle | BambooJungle) {
        20
    } else {
        10 * stock
    };
    [
        if matches!(region, Meadow | CherryGrove) {
            group(Sheep, 2, 2, 4)
        } else {
            four(Sheep, 12 * stock)
        },
        if region == CherryGrove {
            group(Pig, 1, 1, 2)
        } else {
            four(Pig, 10 * stock)
        },
        four(Chicken, chickens),
        four(Cow, 8 * stock),
        extra,
        group(Horse, horse, 2, 6),
    ]
}

fn monsters(region: Habitat) -> [Group; 9] {
    let (zombies, patients) = match region {
        Desert => (19, 1),
        OldGrowthPineTaiga => (100, 25),
        Plains | SunflowerPlains | Savanna | SavannaPlateau | WindsweptSavanna | SnowyPlains => {
            (90, 5)
        }
        IceCaves => (50, 5),
        _ => (95, 5),
    };
    let skeletons = match region {
        Desert => 50,
        IceSpikes | SnowyPlains => 20,
        Swamp | MangroveSwamp => 70,
        IceCaves => 90,
        _ => 100,
    };
    let special = match region {
        Desert => four(Husk, 80),
        Swamp | MangroveSwamp => four(Bogged, 30),
        SnowyPlains | IceSpikes => four(Stray, 80),
        IceCaves => four(Stray, 10),
        SnowySlopes | JaggedPeaks | FrozenPeaks | FrozenRiver | FrozenOcean | DeepFrozenOcean => {
            four(Stray, 95)
        }
        _ => four(Stray, 0),
    };
    [
        four(Spider, 100),
        four(Zombie, zombies),
        patient(patients),
        group(
            Slime,
            u16::from(matches!(region, Swamp | MangroveSwamp)),
            1,
            1,
        ),
        four(Skeleton, skeletons),
        four(Creeper, 100),
        four(Slime, 100),
        group(Enderman, 10, 1, 4),
        special,
    ]
}

pub(super) fn select(
    region: Habitat,
    category: Category,
    fortress: bool,
    roll: u64,
) -> Option<Group> {
    let list: &[Group] = match category {
        Category::Underground => match region {
            IceCaves => &[group(GlowSquid, 10, 2, 4)],
            DeepDark | SulfurCaves | TheVoid | TheEnd | EndBarrens | EndMidlands | EndHighlands
            | SmallEndIslands | NetherWastes | SoulSandValley | WarpedForest | CrimsonForest
            | BasaltDeltas => &[],
            _ => &[group(GlowSquid, 10, 4, 6)],
        },
        Category::Animal => &animals(region),
        Category::Monster if fortress => &[
            group(Blaze, 10, 2, 3),
            four(Pigman, 5),
            group(Skeleton, 2, 5, 5),
            four(MagmaCube, 3),
        ],
        Category::Monster => match region {
            DeepDark | MushroomFields | TheVoid => &[],
            TheEnd | EndHighlands | EndBarrens | EndMidlands | SmallEndIslands => {
                &[four(Enderman, 10)]
            }
            WarpedForest => &[four(Enderman, 1)],
            CrimsonForest => &[group(Pigman, 1, 2, 4)],
            BasaltDeltas => &[group(Ghast, 40, 1, 1), group(MagmaCube, 100, 2, 5)],
            SoulSandValley => &[
                group(Skeleton, 20, 5, 5),
                four(Ghast, 50),
                four(Enderman, 1),
            ],
            NetherWastes => &[
                four(Ghast, 50),
                four(Pigman, 100),
                four(MagmaCube, 2),
                four(Enderman, 1),
            ],
            SulfurCaves => &[
                group(Creeper, 50, 2, 2),
                group(Skeleton, 50, 2, 2),
                group(Slime, 25, 1, 1),
                group(CaveSpider, 20, 1, 1),
                group(Zombie, 50, 2, 2),
                patient(5),
                group(Enderman, 10, 1, 1),
            ],
            _ => &monsters(region),
        },
        Category::Squid => match region {
            WarmOcean => &[four(Squid, 10)],
            LukewarmOcean => &[group(Squid, 10, 1, 2)],
            River | FrozenRiver => &[group(Squid, 2, 1, 4)],
            ColdOcean | DeepColdOcean => &[group(Squid, 3, 1, 4)],
            DeepLukewarmOcean => &[group(Squid, 8, 1, 4)],
            Ocean | DeepOcean | FrozenOcean | DeepFrozenOcean => &[group(Squid, 1, 1, 4)],
            _ => &[],
        },
        Category::Fish => match region {
            River | FrozenRiver => &[group(Salmon, 5, 1, 5)],
            FrozenOcean | DeepFrozenOcean => &[group(Salmon, 15, 1, 5)],
            ColdOcean | DeepColdOcean => &[group(Cod, 15, 3, 6), group(Salmon, 15, 1, 5)],
            Ocean | DeepOcean => &[group(Cod, 10, 3, 6)],
            WarmOcean => &[group(Pufferfish, 15, 1, 3), group(TropicalFish, 25, 8, 8)],
            LukewarmOcean | DeepLukewarmOcean => &[
                group(Cod, if region == LukewarmOcean { 15 } else { 8 }, 3, 6),
                group(Pufferfish, 5, 1, 3),
                group(TropicalFish, 25, 8, 8),
            ],
            LushCaves | MangroveSwamp => &[group(TropicalFish, 25, 8, 8)],
            _ => &[],
        },
    };
    let total = list.iter().map(|g| u64::from(g.weight)).sum::<u64>();
    let mut draw = roll.checked_rem(total)?;
    list.iter().copied().find(|g| {
        let n = u64::from(g.weight);
        if draw < n {
            return true;
        }
        draw -= n;
        false
    })
}

pub(super) fn density(region: Habitat, kind: Creature) -> Option<(f32, f32)> {
    match (region, kind) {
        (WarpedForest, Enderman) => Some((1., 0.12)),
        (SoulSandValley, Skeleton | Ghast | Enderman) => Some((0.7, 0.15)),
        _ => None,
    }
}
