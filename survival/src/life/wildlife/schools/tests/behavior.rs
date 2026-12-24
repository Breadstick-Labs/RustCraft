use super::*;

#[test]
fn survivors_swim_then_flop_then_suffocate_across_a_save() {
    let (mut life, mut world) = tank(true);
    for (i, fish) in [
        Fish::Cod,
        Fish::Salmon(Size::Large),
        Fish::Pufferfish(Puff::Calm),
        reef(),
    ]
    .into_iter()
    .enumerate()
    {
        life.fish_arrival([i as f32 - 1.5, 116., 0.5], fish, 3, true);
    }
    let start = life.entities.clone();
    for _ in 0..50 {
        life.tick(&mut world, &[[12.5, 116., 0.5]]);
    }
    assert_eq!(life.entities.len(), 4);
    for (e, original) in life.entities.iter().zip(start) {
        assert_ne!(e.at, original.at, "{:?}", e.body);
        assert_eq!(life.swimmers[&e.id].dry, 0);
        assert_eq!(e.health, 3);
    }
    let (mut life, mut world) = tank(false);
    life.fish_arrival(AT, Fish::Cod, 3, true);
    let id = life.entities[0].id;
    for t in 1..=220 {
        life.tick(&mut world, &[FEET]);
        if t == 1 {
            assert!(life.entities[0].at[1] > 116.);
        }
        if t == 199 {
            life = reload(&life);
            assert_eq!(life.swimmers[&id].dry, 199);
            assert_eq!(life.entities[0].health, 3);
        }
        if t == 200 || t == 219 {
            assert_eq!(life.entities[0].health, 1);
        }
    }
    assert!(life.swimmers.is_empty() && life.valid_fish());
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==349))
    );
}

#[test]
fn rewetting_restores_air_and_a_released_fish_ignores_distance_despawn() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Cod, 3, true);
    life.fish_arrival(FEET, reef(), 3, false);
    let id = life.entities[0].id;
    life.swimmers.get_mut(&id).unwrap().dry = 199;
    life.tick(&mut world, &[FEET]);
    assert_eq!(life.entities[0].health, 3);
    assert_eq!(life.swimmers[&id].dry, 0);
    let mut life = reload(&life);
    life.tick(&mut world, &[[160.5, 116., 0.5]]);
    assert_eq!(life.entities.len(), 1);
    assert_eq!(life.entities[0].id, id);
    assert!(life.valid_fish());
}

#[test]
fn pufferfish_expand_near_vulnerable_players_and_relax_in_two_stages() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Calm), 3, true);
    let mut visitor = Observer::at(AT);
    visitor.vulnerable = false;
    for t in 1..=5 {
        life.time = t;
        life.wildlife_step(&mut world, std::slice::from_ref(&visitor));
        assert_eq!(life.entities[0].fleece, 0);
    }
    for t in 1..=40 {
        let feet = life.entities[0].at;
        life.time += 1;
        life.wildlife_step(&mut world, &[Observer::at(feet)]);
        assert_eq!(life.entities[0].fleece, if t < 40 { 1 } else { 2 });
    }
    life = reload(&life);
    for t in 1..=100 {
        life.time += 1;
        life.wildlife_step(&mut world, &[Observer::at([12.5, 116., 0.5])]);
        assert_eq!(
            life.entities[0].fleece,
            match t {
                1..=60 => 2,
                61..=99 => 1,
                _ => 0,
            }
        );
    }
}

#[test]
fn spines_respect_difficulty_visibility_and_hit_recovery() {
    use Difficulty::*;
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Warning), 3, true);
    for (difficulty, damage) in [
        (Peaceful, [0, 0]),
        (Easy, [2, 3]),
        (Normal, [2, 3]),
        (Hard, [3, 5]),
    ] {
        for level in [1, 2] {
            let e = &mut life.entities[0];
            e.fleece = level;
            let mut a = Explorer::default();
            touch(&mut world, e, &mut a, FEET, difficulty);
            assert_eq!(a.vitals.health, 20);
            a.mode = Mode::Creative;
            touch(&mut world, e, &mut a, AT, difficulty);
            assert_eq!(a.vitals.health, 20);
            a.mode = Mode::Survival;
            for _ in 0..2 {
                touch(&mut world, e, &mut a, AT, difficulty);
            }
            let expected = damage[level as usize - 1];
            assert_eq!(a.vitals.health, 20 - expected);
            if expected == 0 {
                assert!(a.gear.effects.is_empty());
            } else {
                assert_eq!(a.gear.effects.len(), 1);
                let dose = a.gear.effects[0];
                assert_eq!(
                    (dose.effect, dose.ticks),
                    (Effect::Poison, u16::from(level) * 60)
                );
            }
        }
    }
}

#[test]
fn natural_ocean_schools_obey_depth_local_cap_and_animal_rule() {
    use rustcraft_voxel::Generator;
    for g in [Generator::Trials, Generator::Watersheds] {
        let mut world = World::with_generator(78, g);
        let mut seen = BTreeSet::new();
        let mut sampled = 0;
        // Include all nine water regions even when the coast is several
        // thousand blocks from the starting pasture.
        let coast = [
            (-4040, -5000),
            (-3976, -5000),
            (-3528, -5000),
            (-3464, -5000),
            (-3400, -5000),
            (-3336, -5000),
            (-1416, -5000),
            (3192, -5000),
            (3000, -4872),
        ];
        let route = (0..96).map(|panel| ((panel % 12 - 6) * 96 + 48, (panel / 12 - 4) * 96 + 48));
        for (x, z) in coast.into_iter().chain(route) {
            if !world.habitat(x, 57, z).is_ocean() {
                continue;
            }
            let feet = [x as f32 + 0.5, 64., z as f32 + 0.5];
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            let q = rustcraft_voxel::ChunkPos::at(x, z);
            for dx in -3..=3 {
                for dz in -3..=3 {
                    world.column(rustcraft_voxel::ChunkPos {
                        x: q.x + dx,
                        z: q.z + dz,
                    });
                }
            }
            life.spawn_near(&mut world, &[feet]);
            assert!(life.entities.is_empty());
            life.rules.spawn_animals = true;
            for roll in 0..12u64 {
                life.time = 20 * roll;
                life.spawn_near(&mut world, &[feet]);
            }
            sampled += 1;
            assert!(life.valid_fish());
            assert!(life.swimmers.len() < 20 + 8);
            for e in &life.entities {
                let Some(fish) = life.fish_at(e) else {
                    continue;
                };
                assert!(dist(feet, e.at) > 24. * 24.);
                seen.insert(fish.kind() as u8);
                assert!((50.0..=63.0).contains(&e.at[1]));
                assert!(at(&mut world, cell(e.at)).is_water());
            }
            if seen.len() == 4 {
                break;
            }
        }
        assert_eq!(
            seen.len(),
            4,
            "{g:?} ocean samples={sampled}, kinds={seen:?}"
        );
    }
}

#[test]
fn defeated_pufferfish_sting_explorers_only_while_the_spines_are_visible() {
    for puff in Puff::ALL {
        let (mut life, mut world) = tank(true);
        life.rules.difficulty = Difficulty::Normal;
        life.fish_arrival(AT, Fish::Pufferfish(puff), 3, true);
        let mut e = life.entities.remove(0);
        e.health = 0;
        life.finish_creature(&mut world, e, 3);
        let mut actor = Explorer::default();
        life.tick_actor(&mut world, &mut actor, AT, false);
        assert_eq!(actor.vitals.health, [20, 18, 17][puff as usize]);
        assert_eq!(actor.gear.effects.is_empty(), puff == Puff::Calm);
        for _ in 0..5 {
            life.tick(&mut world, &[AT]);
        }
        let mut later = Explorer::default();
        life.tick_actor(&mut world, &mut later, AT, false);
        assert_eq!(later.vitals.health, 20);
        assert!(later.gear.effects.is_empty());
    }
}

#[test]
fn crowded_schools_form_a_second_group_and_promote_after_capture() {
    for (fish, limit) in [(Fish::Cod, 9), (Fish::Salmon(Size::Large), 7), (reef(), 7)] {
        let (mut life, mut world) = tank(true);
        for i in 0..limit + 2 {
            let mut p = AT;
            p[0] = if i < limit { -1.5 } else { 1.5 };
            p[1] += 0.5;
            life.fish_arrival(p, fish, 3, true);
        }
        let follower = life.entities.last().unwrap().id;
        let oldest = life.entities[0].id;
        life.tick(&mut world, &[FEET]);
        let plan = life.brains[&follower].plan;
        assert_eq!(plan.until, life.time + 8);
        assert!(plan.destination[0] > 1.5);
        life.entities.remove(0);
        life.swimmers.remove(&oldest);
        life.brains.clear();
        life.tick(&mut world, &[FEET]);
        // The former follower now leads the overflow group.
        assert_ne!(life.brains[&follower].plan.until, life.time + 8);
        assert!(life.valid_fish());
    }
}
