use super::*;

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
        let roll = n * 5; // only rolls which the cave selector assigns to zombies
        let infected = natural(roll);
        let baby = self::infected([0.; 3], roll).young;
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
            4,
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
    for roll in (0..50000u64).step_by(5).filter(|&n| natural(n)) {
        l.spawn_local(&mut w, [4, 48, 3], roll, true);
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
    w.set(5, 48, 3, Block::Torch);
    l.spawn_local(
        &mut w,
        [4, 48, 3],
        (0..5000u64).step_by(5).find(|&n| natural(n)).unwrap(),
        true,
    );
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
        l.entities[0].fleece = code;
        assert_eq!(
            l.entities[0].zombie_villager().is_some(),
            (1..=7).contains(&code)
        );
    }
    l.entities[0].fleece = 3;
    l.entities[0].age = DAY as u32;
    l.tick(&mut w, &[point(2, 1)]);
    assert!(matches!(l.entities[0].body, Body::Young(Creature::Zombie)));
    l.entities[0].body = Body::Creature(Creature::Zombie);
    for code in 0..=255 {
        l.entities[0].fleece = code;
        assert_eq!(
            l.entities[0].zombie_villager().is_some(),
            (1..=105).contains(&code)
        );
    }
    l.entities[0].fleece = 1;
    l.entities[0].body = Body::Creature(Creature::Sheep);
    assert!(l.entities[0].zombie_villager().is_none());
}
