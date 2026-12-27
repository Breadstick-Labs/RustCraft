use super::*;

const SITE: Cell = [520, 116, 520];

fn pasture(region: Habitat) -> World {
    let [x, y, z] = SITE;
    let seed = match region {
        SavannaPlateau => 109,
        Taiga => 0,
        Plains => 11,
        Savanna => 27,
        MushroomFields => 50,
        _ => unreachable!(),
    };
    let mut w = World::with_generator(seed, Generator::Watersheds);
    let q = ChunkPos::at(x, z);
    // The second plateau herd needs its own loaded 3x3 neighborhood.
    let plateau = i32::from(region == SavannaPlateau);
    for a in -1..=1 + plateau {
        for b in -1..=1 {
            w.install(
                ChunkPos {
                    x: q.x + a,
                    z: q.z + b,
                },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    let soil = if region == MushroomFields {
        Block::Mycelium
    } else {
        Block::Grass
    };
    for a in -5..=5 + 13 * plateau {
        for b in -5..=5 {
            assert_eq!(w.habitat(x + a, y, z + b), region);
            w.set(x + a, y - 1, z + b, soil);
        }
    }
    w
}

#[test]
fn farm_animals_and_frogs_use_raw_sky_and_block_light_with_a_floor_of_nine() {
    let [x, y, z] = SITE;
    let mut w = pasture(Plains);
    let mut life = Life::default();
    life.set_world_time(18_000);
    assert!(w.light_at(SITE, (life.daylight() * 15.).round() as u8) < 9);
    let check = |w: &mut World, level| {
        for kind in [Chicken, Pig, Cow, Sheep, Mooshroom, Frog] {
            let soil = if kind == Mooshroom {
                Block::Mycelium
            } else {
                Block::Grass
            };
            w.set(x, y - 1, z, soil);
            assert_eq!(w.light_at(SITE, 15), level);
            assert_eq!(
                life.natural_position(kind, w, SITE, 0).is_some(),
                level >= 9,
                "{kind:?} at {level}"
            );
        }
    };
    check(&mut w, 15);
    for a in -15..=15 {
        for b in -15..=15 {
            w.set(x + a, y + 2, z + b, Block::Stone);
        }
    }
    check(&mut w, 0);
    w.set(x + 7, y, z, Block::Glowstone);
    check(&mut w, 8);
    w.set(x + 6, y, z, Block::Glowstone);
    check(&mut w, 9);
    w.set(x, y - 1, z, Block::Grass);
    life.rules.spawn_animals = false;
    assert!(life.natural_position(Chicken, &mut w, SITE, 0).is_none());
}

#[test]
fn only_later_herd_members_can_be_young_and_retain_their_coats_on_reload() {
    let players = [center([552, 116, 520])];
    for (kind, region, coat) in [
        (Chicken, Taiga, 2),
        (Cow, Savanna, 1),
        (Pig, Plains, 0),
        (Sheep, Taiga, 0),
        (Mooshroom, MushroomFields, 0),
    ] {
        let mut w = pasture(region);
        let area = Area::new(&w, &players);
        let mut life = Life::default();
        life.set_world_time(6_000);
        let mut followers = 0;
        let mut babies = 0;
        let mut herds = 0;
        for roll in 0..10_000 {
            let Some(pack) =
                Pack::choose(&w, SITE, Category::Animal, roll).filter(|p| p.group.kind == kind)
            else {
                continue;
            };
            life.entities.clear();
            assert!(pack.place(&mut life, &mut w, &area));
            assert!(matches!(life.entities[0].body, Body::Creature(k) if k == kind));
            followers += life.entities.len() - 1;
            for e in &life.entities {
                assert_eq!(e.health, kind.max_hp());
                if kind != Sheep {
                    assert_eq!(e.form.coat(), coat);
                }
                if matches!(e.body, Body::Young(k) if k == kind) {
                    babies += 1;
                    if babies == 1 {
                        let restored: Life =
                            serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                        let frame = restored.visible(players[0]);
                        let calf = frame.iter().find(|c| c.id == e.id).unwrap();
                        assert!(matches!(calf.body, Body::Young(k) if k == kind));
                        assert_eq!(calf.form, e.form);
                    }
                }
            }
            herds += 1;
            if herds == 500 {
                break;
            }
        }
        assert_eq!(herds, 500);
        assert_eq!(followers, 1500);
        assert!(
            (3 * followers..=7 * followers).contains(&(100 * babies)),
            "{kind:?}: {babies}/{followers}"
        );
    }
}

#[test]
fn donkey_herds_have_adult_leaders_and_one_in_five_young_followers() {
    pack_herds(Donkey, Plains, 14..=26);
}

#[test]
fn llama_herds_share_coats_but_roll_age_and_health_independently() {
    pack_herds(Llama, SavannaPlateau, 3..=7);
}

fn check_calf_after_reload(life: &Life, kind: Creature, e: &Entity, players: [Point; 2]) {
    let saved: Life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
    assert!(saved.valid_horses());
    let observers = [1, 2].map(|owner| crate::life::Explorer {
        owner,
        ..Default::default()
    });
    for i in 0..2 {
        let visible = saved.visible(players[i]);
        let calf = visible.iter().find(|c| c.id == e.id).unwrap();
        assert!(matches!(calf.body, Body::Young(k) if k == kind));
        assert_eq!(calf.form, e.form);
        let view = saved.horse_view(players[i], &visible, &observers[i], [&observers[1 - i]]);
        assert!(view.valid(&visible, &observers[i], 1));
        assert_eq!(view.animal(e.id).unwrap().max_health, e.health);
    }
}

fn pack_herds(kind: Creature, region: Habitat, percent: std::ops::RangeInclusive<usize>) {
    let [x, y, z] = SITE;
    let other = [x + 13, y, z];
    let players = [center([x, y, z + 32]), center([x + 13, y, z + 32])];
    let mut w = pasture(region);
    let columns = w.loaded_count();
    let area = Area::new(&w, &players);
    let mut life = Life::default();
    life.set_world_time(6_000);
    let (mut herds, mut followers, mut young) = (0, 0, 0);
    let mut coats = [false; 4];
    let mut new_coat = false;
    let mut differing_health = false;
    for roll in 0..60_000 {
        // Place two nearby llama groups in the same world, with separate leaders.
        let neighbor = kind == Llama && herds % 2 == 1;
        let site = if neighbor { other } else { SITE };
        let Some(pack) =
            Pack::choose(&w, site, Category::Animal, roll).filter(|p| p.group.kind == kind)
        else {
            continue;
        };
        if !neighbor {
            life.entities.clear();
            life.horses.clear();
        }
        let start = life.entities.len();
        assert!(pack.place(&mut life, &mut w, &area));
        let group = &life.entities[start..];
        let leader = &group[0];
        assert!(matches!(leader.body, Body::Creature(k) if k == kind));
        let coat = leader.form.coat();
        coats[usize::from(coat)] = true;
        new_coat |= neighbor && coat != life.entities[0].form.coat();
        followers += group.len() - 1;
        for e in group {
            assert_eq!(e.form.coat(), coat);
            differing_health |= e.health != leader.health;
            if matches!(e.body, Body::Young(k) if k == kind) {
                young += 1;
                if young == 1 {
                    check_calf_after_reload(&life, kind, e, players);
                }
            }
        }
        herds += 1;
        if herds == 500 {
            break;
        }
    }
    eprintln!("{kind:?}: {herds} herds {young}/{followers} juvenile followers");
    assert_eq!(herds, 500);
    assert!(
        (percent.start() * followers..=percent.end() * followers).contains(&(100 * young)),
        "{kind:?}: {young}/{followers}"
    );
    assert!(differing_health);
    if kind == Llama {
        assert_eq!(coats, [true; 4]);
        assert!(new_coat);
    }
    assert_eq!(w.loaded_count(), columns);
}

#[test]
fn sheep_colors_follow_regional_odds_including_the_rare_pink_branch() {
    for (region, common, uncommon, rare) in [
        (Plains, 0, 15, 12),
        (Savanna, 12, 0, 15),
        (Taiga, 15, 0, 12),
    ] {
        let mut colors = [0; 16];
        for draw in 0..50_000 {
            colors[usize::from(regional::wool(region, draw))] += 1;
        }
        assert_eq!(colors[common], 40_918);
        assert_eq!([colors[uncommon], colors[7], colors[8]], [2500; 3]);
        assert_eq!((colors[rare], colors[6]), (1500, 82));
    }
}

#[test]
fn a_sheep_cage_still_produces_adults_in_a_cold_pasture() {
    let mut w = pasture(Taiga);
    let [x, y, z] = SITE;
    w.set(x, y, z, Block::SheepSpawner);
    let observers = [Observer::at(center([x + 6, y, z]))];
    let mut life = Life::default();
    life.set_world_time(6_000);
    for _ in 0..60 {
        life.time += 1;
        life.tick_spawners(&mut w, &observers);
    }
    let [first, second] = life.entities.as_slice() else {
        panic!("expected two sheep")
    };
    assert!(matches!(first.body, Body::Creature(Sheep)));
    assert!(matches!(second.body, Body::Creature(Sheep)));
    assert_eq!((first.form.coat(), second.form.coat()), (15, 7));
}

#[test]
fn natural_sheep_and_spawn_eggs_use_the_arrival_climate() {
    let egg = crate::eggs::configured(Block::SheepSpawner).unwrap();
    for (region, common) in [(Plains, 0), (Savanna, 12), (Taiga, 15)] {
        let mut w = pasture(region);
        let mut life = Life::default();
        let mut counts = [0; 2];
        for draw in 0..1000 {
            life.admit_natural(&w, center(SITE), Sheep, draw);
            counts[0] += usize::from(life.entities.pop().unwrap().form.coat() == common);
            assert!(life.hatch_at(&mut w, egg, SITE, [0, 1, 0]));
            let hatched = life.entities.pop().unwrap();
            assert!(matches!(hatched.body, Body::Creature(Sheep)));
            counts[1] += usize::from(hatched.form.coat() == common);
        }
        assert!(counts.into_iter().all(|n| (750..900).contains(&n)));
    }
}

#[test]
fn historical_pastures_keep_existing_colors_and_skip_unloaded_neighbors() {
    for generator in [Generator::Launch, Generator::Uplands, Generator::Trials] {
        let w = World::with_generator(64, generator);
        let mut life = Life::default();
        life.entity([2., 80., 1.], Body::Creature(Sheep), Sheep.max_hp());
        life.entities[0].paint(13);
        for draw in 0..200 {
            life.admit_natural(&w, [0.5, 80., 0.5], Sheep, draw);
        }
        assert_eq!(w.loaded_count(), 0);
        assert_eq!(w.habitat(0, 80, 0), Plains);
        let restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(restored.entities[0].form.coat(), 13);
        assert!(
            restored
                .entities
                .iter()
                .filter(|e| e.form.coat() == 0)
                .count()
                > 140
        );
    }
}

#[test]
fn a_spawn_egg_on_the_ground_does_not_join_a_natural_herd_as_a_baby() {
    let mut w = pasture(Plains);
    let mut life = Life::default();
    for kind in [Chicken, Cow, Pig, Sheep, Mooshroom] {
        let egg = crate::eggs::EGGS
            .iter()
            .find(|egg| egg.kind == kind)
            .unwrap();
        for _ in 0..100 {
            assert!(life.hatch_at(&mut w, *egg, SITE, [0, 1, 0]));
            assert!(matches!(life.entities.pop().unwrap().body, Body::Creature(k) if k == kind));
        }
    }
}

#[test]
fn natural_zombie_packs_can_admit_young_riders_on_new_chickens() {
    let mut w = pasture(Plains);
    let observers = [center([552, 116, 520])];
    let area = Area::new(&w, &observers);
    let mut young = 0;
    for roll in 0..20_000 {
        let Some(pack) = Pack::choose(&w, SITE, Category::Monster, roll)
            .filter(|p| p.group.kind == Zombie && !p.group.infected)
        else {
            continue;
        };
        let mut life = Life::default();
        life.set_world_time(18_000);
        pack.place(&mut life, &mut w, &area);
        for e in &life.entities {
            if matches!(e.body, Body::Young(Zombie)) {
                young += 1;
                if life.entities.iter().any(|hen| {
                    matches!(hen.body, Body::Creature(Chicken)) && e.at == above(hen.at, 0.5125)
                }) {
                    return;
                }
            }
        }
    }
    panic!("no chicken jockey among {young} young zombies");
}

#[test]
fn pasture_voices_vary_in_each_climate_for_adults_and_young() {
    let players = [center([552, 116, 520])];
    for (habitat, coat) in [(Plains, 0), (Savanna, 1), (Taiga, 2)] {
        let mut w = pasture(habitat);
        let area = Area::new(&w, &players);
        for kind in [Cow, Chicken] {
            let mut life = Life::default();
            life.set_world_time(6_000);
            let mut observed = [[0; 2]; 2];
            for roll in 0..10_000 {
                let Some(pack) =
                    Pack::choose(&w, SITE, Category::Animal, roll).filter(|p| p.group.kind == kind)
                else {
                    continue;
                };
                life.entities.clear();
                assert!(pack.place(&mut life, &mut w, &area));
                for e in &life.entities {
                    let young = usize::from(matches!(e.body, Body::Young(_)));
                    assert_eq!(e.form.coat(), coat);
                    observed[young][usize::from(e.form.voice())] += 1;
                }
                if observed[0].iter().sum::<u32>() >= 800 {
                    break;
                }
            }
            let [normal, other] = observed[0];
            assert!(
                (320..=480).contains(&normal) && (320..=480).contains(&other),
                "{kind:?} {habitat:?} {observed:?}"
            );
            assert!(
                observed[1].iter().all(|&n| n > 0),
                "{kind:?} {habitat:?} {observed:?}"
            );
        }
    }
}

#[test]
fn pasture_voices_vary_in_a_cage_without_changing_its_climate() {
    for (block, kind) in [(Block::CowSpawner, Cow), (Block::ChickenSpawner, Chicken)] {
        let mut w = pasture(Taiga);
        let [x, y, z] = SITE;
        w.set(x, y, z, block);
        let observers = [Observer::at(center([x + 6, y, z]))];
        let mut life = Life::default();
        life.set_world_time(6000);
        let mut voices = [0; 2];
        for _ in 0..2400 {
            life.time += 1;
            life.tick_spawners(&mut w, &observers);
            for e in life.entities.drain(..) {
                assert!(matches!(e.body, Body::Creature(k) if k == kind));
                assert_eq!(e.form.coat(), 2);
                voices[usize::from(e.form.voice())] += 1;
            }
        }
        assert!(voices.iter().all(|&count| count > 0), "{kind:?} {voices:?}");
    }
}
