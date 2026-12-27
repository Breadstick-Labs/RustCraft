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

pub(super) const MONUMENT: Group = group(Guardian, 1, 2, 4);
pub(super) const OUTPOST: Group = group(Pillager, 1, 1, 1);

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
fn animals(region: Habitat) -> [Group; 9] {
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
    let local = match region {
        Plains | SunflowerPlains => group(Donkey, 1, 1, 3),
        Meadow => group(Donkey, 1, 1, 2),
        Savanna | SavannaPlateau | WindsweptSavanna => group(Donkey, 1, 1, 1),
        Desert => group(Camel, 1, 1, 1),
        DappledForest | Grove => group(Fox, 4, 2, 4),
        Taiga | SnowyTaiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga => group(Fox, 8, 2, 4),
        FrozenPeaks | JaggedPeaks | SnowySlopes => group(Goat, 5, 1, 3),
        BambooJungle | Jungle => group(Parrot, 40, 1, 2),
        IceSpikes | SnowyPlains | FrozenOcean | DeepFrozenOcean => group(PolarBear, 1, 1, 2),
        NetherWastes | SoulSandValley | BasaltDeltas | CrimsonForest | WarpedForest => {
            group(Strider, 60, 1, 2)
        }
        _ => four(Donkey, 0),
    };
    let small = match region {
        Savanna | SavannaPlateau | WindsweptSavanna => group(Armadillo, 10, 2, 3),
        Badlands | WoodedBadlands | ErodedBadlands => group(Armadillo, 6, 1, 2),
        CherryGrove | Meadow => group(Rabbit, 2, 2, 6),
        DappledForest => group(Rabbit, 4, 2, 4),
        Desert => group(Rabbit, 12, 2, 3),
        FlowerForest | Taiga | SnowyTaiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga
        | SnowySlopes => group(Rabbit, 4, 2, 3),
        Grove => group(Rabbit, 8, 2, 3),
        IceSpikes | SnowyPlains => group(Rabbit, 10, 2, 3),
        _ => four(Rabbit, 0),
    };
    let herd = match region {
        SavannaPlateau => four(Llama, 8),
        WindsweptHills | WindsweptForest | WindsweptGravellyHills => group(Llama, 5, 4, 6),
        BambooJungle => group(Panda, 80, 1, 2),
        Jungle => group(Panda, 1, 1, 2),
        _ => four(Llama, 0),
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
        local,
        small,
        herd,
    ]
}

fn monsters(region: Habitat) -> [Group; 13] {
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
    let local = match region {
        Plains | SunflowerPlains | Savanna | SavannaPlateau | WindsweptSavanna | SnowyPlains => {
            group(ZombieHorse, 5, 1, 1)
        }
        Desert => four(Parched, 50),
        // Ocelots use the nocturnal candidate pool but count as animals once admitted.
        Jungle => group(Ocelot, 2, 1, 3),
        BambooJungle => group(Ocelot, 2, 1, 1),
        _ => four(Ocelot, 0),
    };
    let aquatic = match region {
        r if r.is_ocean() => group(Drowned, 5, 1, 1),
        River => group(Drowned, 100, 1, 1),
        FrozenRiver => group(Drowned, 1, 1, 1),
        DripstoneCaves => four(Drowned, 95),
        _ => four(Drowned, 0),
    };
    let frost = match region {
        IceCaves => 50,
        IceSpikes | FrozenPeaks | FrozenRiver | DeepFrozenOcean | FrozenOcean => 25,
        JaggedPeaks | SnowySlopes | SnowyPlains => 10,
        _ => 0,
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
        group(Witch, 5, 1, 1),
        local,
        aquatic,
        four(Frostbite, frost),
    ]
}

fn with_groups<T>(
    region: Habitat,
    category: Category,
    fortress: bool,
    inspect: impl FnOnce(&[Group]) -> T,
) -> T {
    let list: &[Group] = match category {
        Category::Ambient => match region {
            DeepDark | TheVoid | TheEnd | EndBarrens | EndMidlands | EndHighlands
            | SmallEndIslands | NetherWastes | SoulSandValley | WarpedForest | CrimsonForest
            | BasaltDeltas => &[],
            _ => &[group(Bat, 10, 8, 8)],
        },
        Category::Axolotl if region == LushCaves => &[group(Axolotl, 10, 4, 6)],
        Category::Axolotl => &[],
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
            group(WitherSkeleton, 8, 5, 5),
            group(Skeleton, 2, 5, 5),
            four(MagmaCube, 3),
        ],
        Category::Monster => match region {
            DeepDark | MushroomFields | TheVoid => &[],
            TheEnd | EndHighlands | EndBarrens | EndMidlands | SmallEndIslands => {
                &[four(Enderman, 10)]
            }
            WarpedForest => &[four(Enderman, 1)],
            CrimsonForest => &[
                group(Pigman, 1, 2, 4),
                group(Hoglin, 9, 3, 4),
                group(Piglin, 5, 3, 4),
            ],
            BasaltDeltas => &[group(Ghast, 40, 1, 1), group(MagmaCube, 100, 2, 5)],
            SoulSandValley => &[
                group(Skeleton, 20, 5, 5),
                four(Ghast, 50),
                four(Enderman, 1),
            ],
            NetherWastes => &[
                four(Ghast, 50),
                four(Pigman, 100),
                four(Piglin, 15),
                four(MagmaCube, 2),
                four(Enderman, 1),
            ],
            SulfurCaves => &[
                group(Creeper, 50, 2, 2),
                group(Skeleton, 50, 2, 2),
                group(Slime, 25, 1, 1),
                group(CaveSpider, 20, 1, 1),
                group(SulfurCube, 100, 2, 4),
                group(Witch, 1, 1, 1),
                group(Zombie, 50, 2, 2),
                patient(5),
                group(Enderman, 10, 1, 1),
            ],
            _ => &monsters(region),
        },
        Category::Squid => match region {
            WarmOcean => &[
                four(Squid, 10),
                group(Dolphin, 2, 1, 2),
                group(Nautilus, 5, 1, 1),
            ],
            LukewarmOcean => &[
                group(Squid, 10, 1, 2),
                group(Dolphin, 2, 1, 2),
                group(Nautilus, 5, 1, 1),
            ],
            River | FrozenRiver => &[group(Squid, 2, 1, 4)],
            ColdOcean | DeepColdOcean => &[group(Squid, 3, 1, 4), group(Nautilus, 2, 1, 1)],
            DeepLukewarmOcean => &[
                group(Squid, 8, 1, 4),
                group(Dolphin, 2, 1, 2),
                group(Nautilus, 5, 1, 1),
            ],
            Ocean | DeepOcean => &[
                group(Squid, 1, 1, 4),
                group(Dolphin, 1, 1, 2),
                group(Nautilus, 5, 1, 1),
            ],
            FrozenOcean | DeepFrozenOcean => &[group(Squid, 1, 1, 4), group(Nautilus, 2, 1, 1)],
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
    inspect(list)
}

// The weight chooses a group once. A step across a biome boundary only
// needs a matching entry (same form and count), regardless of its weight
// or position in the new table.
pub(super) fn allows(region: Habitat, category: Category, fortress: bool, group: Group) -> bool {
    with_groups(region, category, fortress, |list| {
        list.iter().any(|other| {
            other.weight > 0
                && *other
                    == Group {
                        weight: other.weight,
                        ..group
                    }
        })
    })
}

pub(super) fn select(
    region: Habitat,
    category: Category,
    fortress: bool,
    roll: u64,
) -> Option<Group> {
    with_groups(region, category, fortress, |list| {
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
    })
}

pub(super) fn density(region: Habitat, kind: Creature) -> Option<(f32, f32)> {
    match (region, kind) {
        (WarpedForest, Enderman) => Some((1., 0.12)),
        (SoulSandValley, Skeleton | Ghast | Enderman | Strider) => Some((0.7, 0.15)),
        _ => None,
    }
}

#[test]
fn ambient_bats_are_an_independent_pool_in_all_eligible_habitats() {
    let mut eligible = 0;
    for &h in Habitat::ALL {
        let absent = matches!(
            h,
            DeepDark
                | TheVoid
                | TheEnd
                | EndBarrens
                | EndMidlands
                | EndHighlands
                | SmallEndIslands
                | NetherWastes
                | SoulSandValley
                | WarpedForest
                | CrimsonForest
                | BasaltDeltas
        );
        with_groups(h, Category::Ambient, false, |list| {
            if absent {
                assert!(list.is_empty(), "{h:?}");
            } else {
                assert_eq!(list, &[group(Bat, 10, 8, 8)], "{h:?}");
                eligible += 1;
            }
        });
        for category in [Category::Animal, Category::Monster] {
            assert!(with_groups(h, category, false, |list| list
                .iter()
                .all(|g| g.kind != Bat)));
        }
    }
    assert_eq!(eligible, 56);
}

#[test]
fn armadillos_mix_in_only_at_the_six_dry_grassland_and_mesa_sites() {
    for &h in Habitat::ALL {
        let expected = match h {
            Savanna | SavannaPlateau | WindsweptSavanna => Some(group(Armadillo, 10, 2, 3)),
            Badlands | WoodedBadlands | ErodedBadlands => Some(group(Armadillo, 6, 1, 2)),
            _ => None,
        };
        with_groups(h, Category::Animal, false, |pool| {
            let mut candidates = pool.iter().copied().filter(|g| g.kind == Armadillo);
            assert_eq!(candidates.next(), expected, "{h:?}");
            assert_eq!(candidates.next(), None);
        });
    }
}

#[test]
fn endermites_are_absent_from_all_natural_monster_pools() {
    for &region in Habitat::ALL {
        for fortress in [true, false] {
            with_groups(region, Category::Monster, fortress, |pool| {
                assert!(!pool.iter().any(|g| g.kind == Endermite), "{region:?}");
            });
        }
    }
}

#[test]
fn special_actors_are_excluded_from_every_population_table() {
    let mut seen = std::collections::HashSet::new();
    for &region in Habitat::ALL {
        for fortress in [false, true] {
            for category in [
                Category::Monster,
                Category::Animal,
                Category::Ambient,
                Category::Axolotl,
                Category::Underground,
                Category::Squid,
                Category::Fish,
            ] {
                with_groups(region, category, fortress, |pool| {
                    for group in pool {
                        assert!(!matches!(group.kind, Giant | Illusioner), "{region:?}");
                        seen.insert(group.kind as usize);
                    }
                });
            }
        }
    }
    for kind in [Spider, Ghast, Enderman, Blaze, Zombie] {
        assert!(seen.contains(&(kind as usize)), "{kind:?}");
    }
}
