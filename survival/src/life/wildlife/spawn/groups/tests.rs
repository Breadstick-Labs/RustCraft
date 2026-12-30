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
            .any(|e| matches!(e.body, Body::Creature(Axolotl)) && e.form.coat() < 4)
    );
    for depth in [1, 2, 4, 5] {
        for h in 1..=5 {
            w.set(
                x,
                y - h,
                z,
                if h == depth {
                    Block::Clay
                } else {
                    Block::Water
                },
            );
        }
        assert_eq!(open_water(&mut w, site, Axolotl), depth == 1);
    }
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
fn nautilus_groups_are_solitary_adults_in_all_oceans() {
    for (region, draws, expected) in [
        (WarmOcean, 17, 5),
        (LukewarmOcean, 17, 5),
        (DeepLukewarmOcean, 15, 5),
        (Ocean, 7, 5),
        (DeepOcean, 7, 5),
        (ColdOcean, 5, 2),
        (DeepColdOcean, 5, 2),
        (FrozenOcean, 3, 2),
        (DeepFrozenOcean, 3, 2),
        (River, 2, 0),
        (FrozenRiver, 2, 0),
    ] {
        let mut hits = 0;
        for draw in 0..draws {
            let group = habitat::select(region, Category::Squid, false, draw).unwrap();
            if group.kind == Nautilus {
                assert_eq!((group.min, group.max), (1, 1));
                hits += 1;
            }
        }
        assert_eq!(hits, expected, "{region:?}");
    }

    for (seed, x, z, region) in [
        (64, 894, -3649, WarmOcean),
        (3_905_553, -11136, -12048, DeepFrozenOcean),
    ] {
        let mut w = World::with_generator(seed, Generator::Watersheds);
        for y in 36..=60 {
            w.set(x, y, z, Block::Water);
        }
        assert_eq!(w.habitat(x, 57, z), region);
        for y in [37, 38, 58, 59] {
            for draw in [0, 1, 9, 107] {
                let mut life = Life::default();
                let valid = (38..=58).contains(&y);
                assert_eq!(
                    life.try_group(&mut w, [x, y, z], Nautilus, draw),
                    valid,
                    "{region:?} y={y}"
                );
                let life: Life =
                    serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                assert_eq!(life.entities.len(), usize::from(valid));
                if let Some(e) = life.entities.first() {
                    assert!(matches!(e.body, Body::Creature(Nautilus)));
                    assert_eq!(e.health, 15);
                    assert!(life.wild_since.contains_key(&e.id));
                    assert!(!life.environment.owner.contains_key(&e.id));
                }
            }
        }
    }
}

#[test]
fn nautilus_group_rechecks_fluid_and_clearance_at_each_layer() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    let site @ [x, y, z] = [894, 57, -3649];
    for (offset, block, allowed) in [
        (1, Block::WaterFlow7, true),
        (1, Block::WetSlab, false),
        (1, Block::BubbleColumn, false),
        (0, Block::BubbleColumn, true),
        (0, Block::WetSlab, false),
        (0, Block::Air, false),
        (-1, Block::WetSlab, true),
        (-1, Block::BubbleColumn, true),
        (-1, Block::Stone, false),
    ] {
        for h in y - 1..=y + 1 {
            w.set(x, h, z, Block::Water);
        }
        w.set(x, y + offset, z, block);
        assert_eq!(
            Life::default().try_group(&mut w, site, Nautilus, 12),
            allowed,
            "{offset} {block:?}"
        );
    }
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
        life.spawn_regional([0.; 3], kind, 0, Plains);
        let e = &mut life.entities[0];
        let mut voices = std::collections::BTreeSet::new();
        for draw in 0..500 {
            regional::paint(e, kind, SnowyTaiga, draw);
            let cold = e.form;
            regional::paint(e, kind, Jungle, draw);
            assert_eq!(cold.voice(), e.form.voice());
            voices.insert(e.form.voice());
            let coat = e.form.coat();
            match kind {
                Cow | Pig | Chicken | Frog => assert_eq!((cold.coat(), coat), (2, 1)),
                Wolf => assert_eq!((cold.coat(), coat), (1, 4)),
                Rabbit => assert!(matches!(cold.coat(), 1 | 3) && matches!(coat, 0 | 2 | 5)),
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
    assert!(life.entities.iter().any(|e| e.carries_shell()));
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
    assert_eq!(feet[1], y as f32);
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

mod farm;

fn cave_pool() -> (World, Cell) {
    let mut w = World::with_generator(3_905_553, Generator::Watersheds);
    let site @ [x, y, z] = [-102, 15, 826];
    let q = ChunkPos::at(x, z);
    for a in -2..=2 {
        for b in -2..=2 {
            w.install(
                ChunkPos {
                    x: q.x + a,
                    z: q.z + b,
                },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    for i in x - 5..=x + 5 {
        for j in z - 5..=z + 5 {
            w.set(i, y - 1, j, Block::Clay);
            w.set(i, y, j, Block::Water);
        }
    }
    (w, site)
}

#[test]
fn tropical_packs_share_one_named_variant_while_random_colors_arrive_alone() {
    let (mut w, site @ [x, y, z]) = cave_pool();
    for i in x - 5..=x + 5 {
        for j in z - 5..=z + 5 {
            w.set(i, y - 1, j, Block::Water);
            w.set(i, y + 1, j, Block::Water);
        }
    }
    let eye = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    let loaded = w.loaded_count();
    for roll in 0..80 {
        let mut life = Life::default();
        assert!(life.try_group(&mut w, site, TropicalFish, roll));
        let life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(life.valid_fish());
        let visible = life.visible(eye);
        let view = life.fish_view(eye, &visible);
        assert!(view.valid(&visible));
        let variant = if roll % 10 == 0 {
            assert_eq!(visible.len(), 1, "random roll {roll}");
            let draw = mix(roll + 1);
            draw - draw % 10
        } else {
            assert!(
                visible.len() > 1 && visible.len() <= 8,
                "school roll {roll}"
            );
            roll
        };
        let expected = Fish::draw(TropicalFish, variant).unwrap();
        assert!(visible.iter().all(|e| view.animal(e) == Some(expected)));
    }
    assert_eq!(w.loaded_count(), loaded);
}

#[test]
fn a_wild_axolotl_pack_shares_two_common_coat_draws_and_grows_the_later_members() {
    let (mut w, site) = cave_pool();
    let mut coats = [false; 4];
    let mut young = 0;
    let loaded = w.loaded_count();
    for roll in 0..64 {
        let mut l = Life::default();
        assert!(l.try_group(&mut w, site, Axolotl, roll));
        let l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let mut palette = std::collections::BTreeSet::new();
        for (i, e) in l.entities.iter().enumerate() {
            assert_eq!(e.health, Axolotl.max_hp());
            assert_eq!(e.age, 0);
            assert_eq!(matches!(e.body, Body::Young(Axolotl)), i >= 2, "slot {i}");
            young += usize::from(i >= 2);
            assert!(e.form.coat() < 4);
            palette.insert(e.form.coat());
            coats[e.form.coat() as usize] = true;
        }
        assert!(palette.len() <= 2);
    }
    assert!(young > 0);
    assert_eq!(coats, [true; 4]);
    assert_eq!(w.loaded_count(), loaded);
}

#[test]
fn natural_squid_have_an_adult_leader_and_can_rear_a_juvenile() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    let site @ [x, _, z] = [894, 57, -3649];
    let mut rivers = World::with_generator(3_905_553, Generator::Watersheds);
    for (world, x, z, region) in [(&mut w, x, z, WarmOcean), (&mut rivers, -320, -4096, River)] {
        assert_eq!(world.habitat(x, 57, z), region);
        for y in 48..=65 {
            world.set(x, y, z, Block::Water);
        }
        for y in [49, 50, 63, 64] {
            let mut l = Life::default();
            assert_eq!(
                l.try_group(world, [x, y, z], Squid, 1),
                (50..=63).contains(&y),
                "{region:?} y={y}"
            );
        }
    }
    let mut found = None;
    for draw in 0..128 {
        let mut l = Life::default();
        assert!(l.try_group(&mut w, site, Squid, draw));
        assert!(matches!(l.entities[0].body, Body::Creature(Squid)));
        if let Some(i) = l
            .entities
            .iter()
            .position(|e| matches!(e.body, Body::Young(Squid)))
        {
            found = Some((l, i, draw));
            break;
        }
    }
    let (mut l, i, draw) = found.expect("a juvenile following an adult");
    let e = &mut l.entities[i];
    let id = e.id;
    let pos = e.at;
    assert_eq!(e.health, 10);
    assert_eq!(e.collision_body().unwrap().height(), 0.5);
    assert!(l.wild_since.contains_key(&id));
    e.age = 23999;
    // An occupied upper half leaves only juvenile clearance. The spawn
    // check happens before the new member takes on its age.
    let mut occupied = Life::default();
    occupied.entity([pos[0], pos[1] + 0.65, pos[2]], Body::Creature(Squid), 10);
    assert!(occupied.spawn_room(&mut w, Mob::unowned(Squid, pos, true)));
    assert!(!occupied.spawn_room(&mut w, Mob::unowned(Squid, pos, false)));
    assert!(occupied.try_group(&mut w, site, Squid, draw));
    assert!(occupied.entities.iter().all(|e| e.at != pos));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut locked = l.clone();
    locked.flowers.restore_lock(id);
    for (life, young, size) in [(&mut l, false, 0.8), (&mut locked, true, 0.5)] {
        life.alarm(id, 0, [pos[0] + 2., pos[1], pos[2]]);
        life.tick(&mut w, &[pos]);
        let e = life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(matches!(e.body, Body::Young(Squid)), young);
        assert_eq!(e.health, 10);
        let mut drops = Life::default();
        drops.creature_loot(e, 3);
        assert_eq!(
            drops
                .entities
                .iter()
                .any(|drop| matches!(drop.body, Body::Drop(s) if s.id == 601)),
            !young
        );
        for eye in [pos, [pos[0] + 3., pos[1], pos[2]]] {
            let visible = life.visible(eye);
            let view = visible.iter().find(|v| v.id == id).unwrap();
            assert_eq!(view.collision_body().unwrap().height(), size);
            assert_eq!(view.ink_age(), Some(1));
        }
    }
}

#[test]
fn conversion_candidates_include_both_ages_in_their_natural_habitats() {
    for (seed, habitat, kind, rolls) in [
        (6, Desert, Husk, [381, 401]),
        (14, SnowyPlains, Frostbite, [517, 4192]),
        (20, River, Drowned, [517, 1753]),
    ] {
        let mut w = World::with_generator(seed, Generator::Watersheds);
        let site @ [x, y, z] = [520, 116, 520];
        let q = ChunkPos::at(x, z);
        for i in -1..=1 {
            for j in -1..=1 {
                w.install(
                    ChunkPos {
                        x: q.x + i,
                        z: q.z + j,
                    },
                    rustcraft_voxel::Column::empty_for(w.generator()),
                );
            }
        }
        assert_eq!(w.habitat(x, y, z), habitat);
        if kind == Drowned {
            for h in y - 1..=y + 1 {
                w.set(x, h, z, Block::Water);
            }
        } else {
            w.set(x, y - 1, z, Block::Stone);
        }
        let players = [center([x + 32, y, z])];
        let area = Area::new(&w, &players);
        for (roll, young) in rolls.into_iter().zip([false, true]) {
            let pack = Pack::choose(&w, site, Category::Monster, roll).unwrap();
            assert_eq!(pack.group.kind, kind);
            let mut l = Life::default();
            l.set_world_time(18000);
            assert!(pack.place(&mut l, &mut w, &area));
            let saved: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            let e = &saved.entities[0];
            assert!(matches!(e.body,Body::Creature(k)|Body::Young(k) if k == kind));
            assert_eq!(matches!(e.body, Body::Young(_)), young, "{kind:?}");
            assert!(e.zombie_villager().is_none());
            assert_eq!(e.kit, l.entities[0].kit);
            assert_eq!(saved.wild_since.get(&e.id), Some(&l.time));
            // Only this one cell was suitable, even if the pack walks.
            w.set(x, y, z, Block::Stone);
            let mut blocked = Life::default();
            blocked.set_world_time(18000);
            assert!(!pack.place(&mut blocked, &mut w, &area));
            assert!(blocked.entities.is_empty());
            w.set(
                x,
                y,
                z,
                if kind == Drowned {
                    Block::Water
                } else {
                    Block::Air
                },
            );
        }
    }
}

#[test]
fn fortress_table_accepts_repaired_pieces_and_only_bricks_between_them() {
    for generator in [
        Generator::Nether,
        Generator::NetherOresWilderness,
        Generator::RegionalNether,
    ] {
        let mut w = World::with_generator(136, generator);
        let [x, y, z] = generator.spawn(w.seed());
        let admitted = |w: &World, p| {
            Pack::choose(w, p, Category::Monster, 15)
                .is_some_and(|p| p.group.kind == WitherSkeleton)
        };
        for (dx, dz) in [(0, 0), (8, 8), (-3, -43), (43, -3), (44, 5)] {
            w.set(x + dx, y - 1, z + dz, Block::Stone);
            assert!(
                admitted(&w, [x + dx, y, z + dz]),
                "{generator:?} ({dx},{dz})"
            );
        }
        for (dx, dz) in [(9, 9), (-43, 43), (44, -43)] {
            w.set(x + dx, y - 1, z + dz, Block::Stone);
            assert!(!admitted(&w, [x + dx, y, z + dz]));
            w.set(x + dx, y - 1, z + dz, Block::NetherBricks);
            assert!(admitted(&w, [x + dx, y, z + dz]));
        }
        let draws = (0..28)
            .filter_map(|r| Pack::choose(&w, [x, y, z], Category::Monster, r))
            .filter(|p| p.group.kind == WitherSkeleton)
            .collect::<Vec<_>>();
        assert_eq!(draws.len(), 8);
        assert!(draws.iter().all(|p| p.group.count(p.roll) == 5));
    }
}

#[test]
fn fortress_table_excludes_fake_floors_beyond_the_perimeter_above_and_underneath() {
    let [x, y, z] = Generator::Nether.spawn(136);
    for (generator, sites) in [
        (
            Generator::RegionalNether,
            vec![
                [x - 44, y, z],
                [x + 45, y, z],
                [x, y, z - 44],
                [x, y, z + 44],
                [x, 60, z],
                [x, 69, z],
            ],
        ),
        (Generator::RegionalNetherWilderness, vec![[x, y, z]]),
        (Generator::Watersheds, vec![[x, y, z]]),
    ] {
        let mut w = World::with_generator(136, generator);
        for p @ [a, b, c] in sites {
            for (dx, dz) in [(0, 0), (-1, 0), (0, -1), (0, 1), (1, 0)] {
                w.set(a + dx, b - 1, c + dz, Block::NetherBricks);
            }
            let before = w.loaded_count();
            assert!(!fortress(&w, p), "{generator:?} {p:?}");
            assert_eq!(before, w.loaded_count());
        }
    }
}

#[test]
fn fortress_admission_requires_darkness_and_a_tall_body_clearance() {
    let terrain = Generator::RegionalNether;
    let mut w = World::with_generator(136, terrain);
    let [x, y, z] = terrain.spawn(w.seed());
    let site = [x, y, z + 21];
    assert_eq!(w.get(x, y - 1, z + 21), Block::NetherBricks);
    assert_eq!(w.get(x + 39, y, z), Block::BlazeSpawner);
    assert_eq!(cluster_limit(WitherSkeleton), 4);
    for (distance, ceiling, expected) in [(8, 3, true), (7, 3, false), (8, 2, false)] {
        let mut l = Life::default();
        for d in [7, 8] {
            w.set(
                x,
                y,
                z + 21 + d,
                if distance == d {
                    Block::Glowstone
                } else {
                    Block::Air
                },
            );
        }
        w.set(
            x,
            y + 2,
            z + 21,
            if ceiling == 2 {
                Block::Stone
            } else {
                Block::Air
            },
        );
        w.set(x, y + 3, z + 21, Block::Stone);
        assert_eq!(w.light_at(site, 0), (15 - distance) as u8);
        l.try_member(&mut w, site, WitherSkeleton, 15);
        assert_eq!(l.entities.len(), usize::from(expected));
    }
}

#[test]
fn peaceful_packs_keep_local_piglins_and_sulfur_cubes_but_not_their_neighbors() {
    let nether = World::with_generator(77, Generator::RegionalNether);
    let nx = (2..10000)
        .map(|n| n * 32)
        .find(|&x| nether.habitat(x, 65, 0) == CrimsonForest)
        .unwrap();
    for (mut w, site, allowed, hostile) in [
        (nether, [nx, 65, 0], Piglin, Hoglin),
        (World::new(38), [19, 30, 21], SulfurCube, CaveSpider),
    ] {
        let [x, y, z] = site;
        for dx in -2..=2 {
            for dz in -2..=2 {
                w.set(x + dx, y - 1, z + dz, Block::Stone);
                for dy in 0..=3 {
                    w.set(x + dx, y + dy, z + dz, Block::Air);
                }
            }
        }
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.difficulty = Difficulty::Peaceful;
        life.rules.spawn_monsters = false;
        assert!(!life.try_group(&mut w, site, allowed, 0));
        life.rules.spawn_monsters = true;
        assert!(!life.try_group(&mut w, site, hostile, 0));
        assert!(life.try_group(&mut w, site, allowed, 0), "{allowed:?}");
        assert!(!life.entities.is_empty());
        for resident in &life.entities {
            assert!(
                matches!(resident.body, Body::Creature(kind) | Body::Young(kind) if kind == allowed)
            );
            assert!(life.wild_since.contains_key(&resident.id));
        }
    }
}
