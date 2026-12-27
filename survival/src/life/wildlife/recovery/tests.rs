use super::*;

mod cure_job;

#[test]
fn a_seeded_adult_job_uses_the_whole_roll_even_on_wasm() {
    let w = World::new(64);
    let mut l = Life::default();
    let mob = infected([0.5, 116., 0.5], w.seed());
    assert!(!mob.young);
    l.infected_arrival(&w, mob, w.seed());
    assert_eq!(
        l.entities[0].zombie_villager().unwrap().profession,
        Profession::Shepherd
    );
}

#[test]
fn infection_and_age_frequency_use_independent_draws() {
    let mut yes = 0;
    let mut babies = 0;
    let mut both = 0;
    let mut normal = 0;
    for n in 0..100_000u64 {
        let roll = n % 100 + 100; // Forest zombie window, including singleton patients.
        let infected = Life::patient_draw(roll).unwrap();
        let baby = self::infected([0.; 3], mix(n + 1)).young;
        yes += u32::from(infected);
        babies += u32::from(baby);
        both += u32::from(infected && baby);
        normal += u32::from(dangerous(Difficulty::Normal, n));
        assert!(!dangerous(Difficulty::Easy, n) && !dangerous(Difficulty::Peaceful, n));
        assert!(dangerous(Difficulty::Hard, n));
    }
    assert!((4700..5300).contains(&yes));
    assert!((4700..5300).contains(&babies));
    assert!((170..340).contains(&both));
    assert!((49000..51000).contains(&normal));
}

#[test]
fn only_dark_spawn_rooms_recruit_undead_residents() {
    let mut w = World::with_generator(9, Generator::Uplands);
    for y in 42..=54 {
        w.set(
            36,
            y,
            3,
            if (48..=50).contains(&y) {
                Block::Air
            } else {
                Block::Stone
            },
        );
    }
    let mut l = Life::default();
    let mut jobs = BTreeSet::new();
    let mut baby = false;
    for roll in 0..50_000 {
        if !l.try_patient(&mut w, [36, 48, 3], roll) {
            continue;
        }
        let e = l.entities.pop().unwrap();
        let look = e.zombie_villager().unwrap();
        assert_eq!(look.origin, Origin::at(&w, e.at));
        assert_eq!(e.health, 20);
        if matches!(e.body, Body::Young(_)) {
            baby = true;
        } else {
            jobs.insert(look.profession as u8);
        }
        if baby && jobs.len() == Profession::ALL.len() {
            break;
        }
    }
    assert!(baby);
    assert_eq!(jobs.len(), Profession::ALL.len());
    w.set(37, 48, 3, Block::Torch);
    for roll in 0..600 {
        assert!(!l.try_patient(&mut w, [36, 48, 3], roll));
    }
    assert!(l.entities.is_empty());
}

#[test]
fn accelerators_have_bounded_volume_chance_and_no_column_generation() {
    let mut w = World::new(11);
    let p = [15, 90, 15];
    w.set(15, 90, 15, Block::Air);
    let other = rustcraft_voxel::ChunkPos::at(16, 16);
    assert!(w.loaded(other).is_none());
    assert_eq!(progress(&w, p, 0), 1);
    assert!(w.loaded(other).is_none());
    for y in 86..=94 {
        for x in 11..=12 {
            w.set(x, y, 15, Block::IronBars);
        }
    }
    for n in 1..100 {
        assert_eq!(progress(&w, p, n), 1);
    }
    let mut count = 0;
    for i in 0..1000 {
        let extra = progress(&w, p, 100 * i) - 1;
        assert!(extra <= 14);
        count += extra;
    }
    assert!((3900..4500).contains(&count));
    for y in 86..=94 {
        for x in 11..=12 {
            w.set(x, y, 15, Block::Bed);
        }
    }
    let sum: u16 = (0..1000).map(|n| progress(&w, p, n * 100) - 1).sum();
    assert_eq!(sum, count);
}

#[test]
fn a_wolf_or_failed_roll_cannot_infect_a_villager() {
    let w = World::new(76);
    for (kind, difficulty) in [
        (Creature::Wolf, Difficulty::Hard),
        (Creature::Zombie, Difficulty::Easy),
    ] {
        let mut l = Life::default();
        l.rules.difficulty = difficulty;
        l.entity([0.; 3], Body::Creature(Creature::Villager), 1);
        let id = l.entities[0].id;
        l.creature_strike(&w, id, Mob::unowned(kind, [0.; 3], false));
        l.creature_strike(&w, id, Mob::unowned(Creature::Zombie, [0.; 3], false));
        assert_eq!(l.entities[0].health, 0);
        assert!(l.entities[0].villager().is_some());
    }
}

#[test]
fn zombie_codes_are_scoped_and_a_young_patient_does_not_mature() {
    let mut l = Life::default();
    let mut w = World::new(711);
    let point = |x: i32, z: i32| [x as f32 + 0.5, 116., z as f32 + 0.5];
    w.set(0, 115, 0, Block::Stone);
    l.entity(point(0, 0), Body::Young(Creature::Zombie), 20);
    for code in 0..=255 {
        let mut raw = serde_json::to_value(&l.entities[0]).unwrap();
        raw.as_object_mut().unwrap().remove("form");
        raw["fleece"] = serde_json::json!(code);
        let old = serde_json::from_value::<Entity>(raw);
        assert_eq!(
            old.ok().and_then(|e| e.zombie_villager()).is_some(),
            (1..=7).contains(&code)
        );
    }
    l.entities[0].form = Form::Infected(crate::life::villagers::Outfit::from_code(3, false));
    l.entities[0].age = DAY as u32;
    l.tick(&mut w, &[point(2, 1)]);
    assert!(matches!(l.entities[0].body, Body::Young(Creature::Zombie)));
    l.entities[0].body = Body::Creature(Creature::Zombie);
    for code in 0..=255 {
        let mut raw = serde_json::to_value(&l.entities[0]).unwrap();
        raw.as_object_mut().unwrap().remove("form");
        raw["fleece"] = serde_json::json!(code);
        let old = serde_json::from_value::<Entity>(raw);
        assert_eq!(
            old.ok().and_then(|e| e.zombie_villager()).is_some(),
            (1..=105).contains(&code)
        );
    }
    l.entities[0].form = Form::Infected(crate::life::villagers::Outfit::from_code(1, false));
    l.entities[0].body = Body::Creature(Creature::Sheep);
    assert!(l.entities[0].zombie_villager().is_none());
}

#[test]
fn a_cured_jockey_stays_seated_through_growth_without_hunting() {
    use Creature::*;
    let mut w = World::new(25);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 108, z, Block::Stone);
        }
    }
    let at = [6.5, 109., 6.5];
    let viewer = [6.5, 109., 11.5];
    let seed = (0..)
        .find(|&s| infected(at, s).young && mix(s ^ 0x5ea7) % 400 < 20)
        .unwrap();
    for young in [true, false] {
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.set_world_time(18_000);
        l.entity(
            at,
            if young {
                Body::Young(Chicken)
            } else {
                Body::Creature(Chicken)
            },
            4,
        );
        l.infected_arrival(&w, infected(at, seed), seed);
        l.try_chicken_jockey(&mut w, seed);
        let j = l.jockeys[0];
        l.recovery.patients.get_mut(&j.rider).unwrap().cure = Some(Cure { owner: 42, left: 1 });
        for grown in [false, true] {
            if grown {
                l.entities.iter_mut().find(|e| e.id == j.rider).unwrap().age =
                    Villager.growth_ticks() - 1;
            }
            for _ in 0..3 {
                l.tick(&mut w, &[viewer]);
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                assert!(l.valid_horses());
                assert_eq!(l.jockeys, [j]);
                let rider = l.entities.iter().find(|e| e.id == j.rider).unwrap();
                let hen = l.entities.iter().find(|e| e.id == j.mount).unwrap();
                assert!(rider.villager().is_some() && l.recovery.grateful(j.rider, 42));
                assert_eq!(matches!(rider.body, Body::Creature(Villager)), grown);
                assert_eq!(rider.at, above(hen.at, if young { 0.375 } else { 0.7 }));
                assert!(
                    l.brains
                        .get(&j.rider)
                        .is_none_or(|b| b.plan.goal != Goal::Pursue)
                );
                let visible = l.visible(viewer);
                let player = Explorer::default();
                let view = l.horse_view(viewer, &visible, &player, []);
                assert_eq!(view.jockeys, [j]);
                assert!(view.valid(&visible, &player, 0));
            }
            // Give the adult a previously traded farmer career. Only the
            // curing player can sell nineteen wheat for one unit of currency.
            let i = l.entities.iter().position(|e| e.id == j.rider).unwrap();
            if grown {
                let mut look = l.entities[i].villager().unwrap();
                look.profession = Profession::Farmer;
                l.entities[i].form = Form::Villager {
                    outfit: look,
                    exhausted: false,
                };
                l.careers
                    .insert(j.rider, villagers::Career::legacy(&l.entities[i]));
            }
            for owner in [99, 42] {
                let mut customer = Explorer {
                    owner,
                    ..Default::default()
                };
                let aim = Aim {
                    feet: viewer,
                    direction: [0., -0.25, -1.],
                    hit: None,
                    slot: 0,
                    can_place: false,
                };
                let wheat = Profession::Farmer.offer().unwrap().quote(true).buys;
                customer.pack.items.belt[0] = Some(wheat);
                assert!(l.villager_use(&mut w, &mut customer, aim, i, None));
                assert_eq!(
                    customer.pack.items.belt[0] != Some(wheat),
                    grown && owner == 42
                );
                assert_eq!(l.jockeys, [j]);
            }
        }
        for (dead, survivor) in [(j.mount, j.rider), (j.rider, j.mount)] {
            let mut removed: Life =
                serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            removed
                .entities
                .iter_mut()
                .find(|e| e.id == dead)
                .unwrap()
                .health = 0;
            removed.tick(&mut w, &[viewer]);
            removed = serde_json::from_slice(&serde_json::to_vec(&removed).unwrap()).unwrap();
            assert!(removed.valid_horses() && removed.jockeys.is_empty());
            assert!(
                removed
                    .entities
                    .iter()
                    .any(|e| e.id == survivor && e.health > 0)
            );
            assert_eq!(removed.jockey_chicken(j.mount), survivor == j.mount);
            assert_eq!(removed.recovery.grateful(j.rider, 42), survivor == j.rider);
        }
        l.recovery.grateful.clear();
        assert!(!l.valid_horses());
    }
}
