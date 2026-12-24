use super::*;
use rustcraft_voxel::climate::Habitat::*;

#[test]
fn clay_pool_accepts_a_wild_axolotl_without_a_second_layer_of_water() {
    let mut w = World::with_generator(3_905_553, Generator::Watersheds);
    let site @ [x, y, z] = [-102, 15, 826];
    let q = ChunkPos::at(x, z);
    for a in -4..=4 {
        for b in -4..=4 {
            w.column(ChunkPos {
                x: q.x + a,
                z: q.z + b,
            });
        }
    }
    assert_eq!(w.habitat(x, y, z), LushCaves);
    assert_eq!(
        [y - 1, y, y + 1].map(|j| w.get(x, j, z)),
        [Block::Clay, Block::Water, Block::Air]
    );
    assert!(open_water(&mut w, site, Axolotl));
    assert!(!open_water(&mut w, site, Drowned));
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    assert!(!life.try_group(&mut w, site, Axolotl, 1));
    life.rules.spawn_animals = true;
    assert!(life.try_group(&mut w, site, Axolotl, 1));
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Axolotl)) && e.fleece < 4)
    );
    w.set(x, y - 1, z, Block::Dirt);
    assert!(!open_water(&mut w, site, Axolotl));
    w.set(x, y - 1, z, Block::Clay);
    w.set(x, y + 1, z, Block::Stone);
    assert!(!open_water(&mut w, site, Axolotl));
}

#[test]
fn nautilus_needs_deep_water_while_a_drowned_can_surface() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    for y in 36..=60 {
        w.set(1, y, 1, Block::Water);
    }
    for y in [37, 38, 39, 57, 58, 59] {
        assert_eq!(
            open_water(&mut w, [1, y, 1], Nautilus),
            (38..=58).contains(&y)
        );
    }
    w.set(1, 59, 1, Block::Air);
    assert!(open_water(&mut w, [1, 58, 1], Drowned));
    assert!(!open_water(&mut w, [1, 58, 1], Nautilus));
    w.set(1, 57, 1, Block::Sand);
    assert!(!open_water(&mut w, [1, 58, 1], Drowned));
}

#[test]
fn substrates_and_altitude_are_specific_to_each_species() {
    for (kind, region, yes, no) in [
        (Mooshroom, MushroomFields, Block::Mycelium, Block::Grass),
        (Armadillo, Badlands, Block::Terracotta, Block::Sand),
        (Goat, JaggedPeaks, Block::Stone, Block::Sand),
        (Rabbit, Desert, Block::Sand, Block::Stone),
        (Wolf, Taiga, Block::Podzol, Block::Gravel),
        (PolarBear, FrozenOcean, Block::Ice, Block::Grass),
        (Frog, MangroveSwamp, Block::Mud, Block::Stone),
        (Parrot, Jungle, Block::Air, Block::Stone),
        (Camel, Desert, Block::Sand, Block::Grass),
    ] {
        assert!(soil(kind, yes, 64, region), "{kind:?}");
        assert!(!soil(kind, no, 64, region), "{kind:?}");
    }
    for y in 62..=67 {
        assert_eq!(soil(Ocelot, Block::Grass, y, Jungle), y >= 63);
        assert_eq!(soil(Turtle, Block::Sand, y, Beach), y <= 66);
    }
}

#[test]
fn voice_choices_are_independent_of_climate_and_breeding_only_variants_stay_rare() {
    for kind in [Cow, Pig, Chicken, Frog, Wolf, Goat, Axolotl, Rabbit, Parrot] {
        let mut life = Life::default();
        life.spawn_with_fleece([0.; 3], kind, 0);
        let e = &mut life.entities[0];
        let mut voices = std::collections::BTreeSet::new();
        for draw in 0..500 {
            regional::paint(e, kind, SnowyTaiga, draw);
            let cold = e.fleece;
            regional::paint(e, kind, Jungle, draw);
            assert_eq!(cold >> 5, e.fleece >> 5);
            voices.insert(kind.voice(e.fleece));
            let coat = e.fleece & 15;
            match kind {
                Cow | Pig | Chicken | Frog => assert_eq!((cold & 15, coat), (2, 1)),
                Wolf => assert_eq!((cold & 15, coat), (1, 4)),
                Rabbit => assert!(matches!(cold & 15, 1 | 3) && matches!(coat, 0 | 2 | 5)),
                Axolotl => assert!(coat < 4),
                Parrot => assert!(coat < 5),
                Goat => assert!(coat <= 2),
                _ => assert_eq!(coat, 0),
            }
        }
        assert_eq!(voices.len(), kind.voices().len().max(1), "{kind:?}");
    }
    assert_eq!(regional::regional_coat(Pig, DappledForest, 1), 2);
    assert_eq!(regional::regional_coat(Frog, DappledForest, 1), 0);
    assert_eq!(regional::regional_coat(Frog, IceCaves, 1), 2);
}

#[test]
fn natural_loadout_rolls_once_and_survives_a_checkpoint() {
    let w = World::with_generator(64, Generator::Watersheds);
    let mut life = Life::default();
    for seed in 0..128 {
        life.admit_natural(&w, [seed as f32 * 3., 52., 0.], Drowned, seed);
    }
    assert!(life.entities.iter().any(|e| e.weapon() == Weapon::Trident));
    assert!(
        life.entities
            .iter()
            .any(|e| e.weapon() == Weapon::FishingRod)
    );
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Young(Drowned)))
    );
    let restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for (a, b) in life.entities.iter().zip(&restored.entities) {
        assert_eq!((a.kit, a.weapon()), (b.kit, b.weapon()));
    }
}

#[test]
fn crossing_a_biome_edge_rechecks_membership_without_changing_the_pack() {
    let category = Category::Monster;
    let choice = habitat::select(NetherWastes, category, false, 10).unwrap();
    assert_eq!(choice.kind, Ghast);
    assert_eq!(
        habitat::select(SoulSandValley, category, false, 10)
            .unwrap()
            .kind,
        Skeleton
    );
    assert!(habitat::allows(SoulSandValley, category, false, choice));
    assert!(!habitat::allows(WarpedForest, category, false, choice));
    assert!(!habitat::allows(NetherWastes, category, true, choice));
    assert!(!habitat::allows(BasaltDeltas, category, false, choice));
}

#[test]
fn ghast_tries_the_rest_of_the_pack_but_never_admits_two_in_one_cluster() {
    let mut w = World::with_generator(136, Generator::Nether);
    let players = [[80.5, 63., 121.5]];
    for x in 3..=8 {
        for z in 5..=10 {
            w.column(ChunkPos { x, z });
        }
    }
    let area = Area::new(&w, &players);
    let site = [94, 42, 129];
    // A failed roll, then two consecutive passing rolls five blocks apart.
    let pack = Pack::choose(&w, site, Category::Monster, 2479).unwrap();
    assert_eq!(pack.group.kind, Ghast);
    let mut life = Life::default();
    for x in 91..=101 {
        for z in 118..=132 {
            w.set(x, 41, z, Block::Netherrack);
            for y in 42..=46 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    assert!(!life.monster_site(&mut w, Ghast, site, mix(2480)));
    life.rules.difficulty = crate::Difficulty::Peaceful;
    assert!(!pack.place(&mut life, &mut w, &area));
    assert!(life.entities.is_empty());
    life.rules.difficulty = crate::Difficulty::Normal;
    assert!(pack.place(&mut life, &mut w, &area));
    assert_eq!(life.entities.len(), 1);
    assert_eq!(cell(life.entities[0].at), [96, 42, 126]);

    // Block headroom at that site only. The third roll must actually
    // be viable for the one-member limit above to have been exercised.
    w.set(96, 45, 126, Block::Netherrack);
    let mut alternate = Life::default();
    assert!(pack.place(&mut alternate, &mut w, &area));
    assert_eq!(alternate.entities.len(), 1);
    assert_eq!(cell(alternate.entities[0].at), [97, 42, 121]);
}

#[test]
fn polar_bears_reach_open_sea_ice_only_in_daylight_and_a_second_member_is_a_cub() {
    let mut w = World::with_generator(3_905_553, Generator::Watersheds);
    let site @ [x, y, z] = [1352, 63, -1528];
    let q = ChunkPos::at(x, z);
    for i in -1..=1 {
        for j in -1..=1 {
            w.column(ChunkPos {
                x: q.x + i,
                z: q.z + j,
            });
        }
    }
    assert_eq!(w.habitat(x, y, z), FrozenOcean);
    assert_eq!(w.get(x, y - 1, z), Block::Ice);
    let players = [center([x + 32, y, z])];
    let mut pair = false;
    for roll in 0..32 {
        let Some(pack) = Pack::choose(&w, site, Category::Animal, roll) else {
            continue;
        };
        let mut life = Life::default();
        life.set_world_time(6000);
        let area = Area::new(&w, &players);
        if !pack.place(&mut life, &mut w, &area) {
            continue;
        }
        assert!(matches!(life.entities[0].body, Body::Creature(PolarBear)));
        if life.entities.len() == 1 {
            continue;
        }
        assert_eq!(life.entities.len(), 2);
        assert!(matches!(life.entities[1].body, Body::Young(PolarBear)));
        pair = true;
        break;
    }
    assert!(pair);
    let mut life = Life::default();
    life.set_world_time(6000);
    assert!(life.natural_position(PolarBear, &mut w, site, 0).is_some());
    w.set(x, y, z, Block::SnowLayer);
    let feet = life.natural_position(PolarBear, &mut w, site, 0).unwrap();
    assert_eq!(feet[1], y as f32 + 0.0625);
    assert!(life.natural_position(Pig, &mut w, site, 0).is_none());
    w.set(x, y + 1, z, Block::Ice);
    assert!(life.natural_position(PolarBear, &mut w, site, 0).is_none());
    w.set(x, y + 1, z, Block::Air);
    w.set(x, y, z, Block::Air);
    w.set(x, y - 1, z, Block::PackedIce);
    assert!(life.natural_position(PolarBear, &mut w, site, 0).is_none());
    w.set(x, y - 1, z, Block::Ice);
    life.set_world_time(18000);
    assert!(life.natural_position(PolarBear, &mut w, site, 0).is_none());
    for region in [SnowyPlains, IceSpikes] {
        assert!(!soil(PolarBear, Block::Ice, 63, region));
        assert!(soil(PolarBear, Block::Grass, 63, region));
    }
}
