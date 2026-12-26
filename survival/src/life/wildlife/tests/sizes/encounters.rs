use super::*;

fn touch(kind: Creature, size: u8, difficulty: Difficulty, actor: &mut Explorer) {
    let (mut life, mut world) = arena();
    life.rules.difficulty = difficulty;
    life.cube_arrival(Mob::sized_cube(kind, point(0, 0), size));
    actor.vitals.food = 15;
    let feet = point(1, 0);
    life.tick(&mut world, &[feet]);
    if difficulty != Difficulty::Peaceful {
        life.entities[0].at = point(0, 0);
    }
    life.tick_actor(&mut world, actor, feet, false);
}

#[test]
fn contact_keeps_half_points_across_difficulty_and_size() {
    for (kind, size, hits) in [
        (Slime, 1, [0., 0., 0.]),
        (Slime, 2, [2., 2., 3.]),
        (Slime, 3, [2.5, 3., 4.5]),
        (Slime, 4, [3., 4., 6.]),
        (MagmaCube, 1, [2.5, 3., 4.5]),
        (MagmaCube, 2, [3., 4., 6.]),
        (MagmaCube, 4, [4., 6., 9.]),
    ] {
        for (difficulty, hit) in [
            (Difficulty::Peaceful, 0.),
            (Difficulty::Easy, hits[0]),
            (Difficulty::Normal, hits[1]),
            (Difficulty::Hard, hits[2]),
        ] {
            let mut actor = Explorer::default();
            touch(kind, size, difficulty, &mut actor);
            assert_eq!(
                actor.vitals.exact_health(),
                20. - hit,
                "{kind:?} size {size}, {difficulty:?}"
            );
        }
    }
}

#[test]
fn a_larger_hit_only_pays_the_difference_even_after_restart() {
    for (kind, size) in [(Slime, 3), (MagmaCube, 1)] {
        let mut actor = Explorer::default();
        actor.hurt(4, 0, true);
        touch(kind, size, Difficulty::Hard, &mut actor);
        assert_eq!(actor.vitals.exact_health(), 15.5);
        let saved = serde_json::to_string(&actor).unwrap();
        actor = serde_json::from_str(&saved).unwrap();
        actor.hurt(4, 0, true);
        assert_eq!(actor.vitals.exact_health(), 15.5);
        actor.hurt(5, 0, true);
        assert_eq!(actor.vitals.exact_health(), 15.);
        let legacy = serde_json::to_string(&actor).unwrap();
        assert!(!legacy.contains("half_hit"));
        actor = serde_json::from_str(&legacy).unwrap();
        actor.hurt(5, 0, true);
        assert_eq!(actor.vitals.exact_health(), 15.);
    }
}

#[test]
fn armor_absorption_and_rescue_settle_a_fractional_contact_once() {
    let mut actor = Explorer::default();
    actor.gear.armor[1] = Some(Stack::one(307));
    touch(Slime, 3, Difficulty::Hard, &mut actor);
    let expected = 4.5 * (1. - (6. - 4.5 / 2.) / 25.);
    assert!((actor.vitals.exact_health() - (20. - expected)).abs() < 0.0001);
    assert_eq!(actor.gear.armor[1].unwrap().damage(), 1);

    let mut saved = serde_json::to_value(Explorer::default()).unwrap();
    saved["gear"]["absorption"] = serde_json::json!({"points":4.,"ticks":0,"regular_ticks":80});
    let mut actor: Explorer = serde_json::from_value(saved).unwrap();
    touch(MagmaCube, 1, Difficulty::Hard, &mut actor);
    assert_eq!(
        (actor.vitals.exact_health(), actor.gear.absorption()),
        (19.5, 0)
    );

    let mut actor = Explorer::default();
    actor.vitals.health = 5;
    actor.gear.offhand = Some(Stack::one(705));
    touch(Slime, 3, Difficulty::Hard, &mut actor);
    assert_eq!(actor.vitals.exact_health(), 0.5);
    assert!(actor.gear.offhand.is_some());
    let mut actor: Explorer = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
    actor.hurt(5, 0, true);
    assert_eq!(actor.vitals.exact_health(), 1.);
    assert_eq!(actor.gear.offhand, None);
    assert_eq!(actor.gear.absorption(), 8);
}

#[test]
fn only_unnamed_wild_split_children_retire_at_distance_after_reload() {
    let (base, mut w) = arena();
    for kind in [Slime, MagmaCube] {
        for named in [false, true] {
            let mut l = base.clone();
            let draw = (0..100)
                .find(|&r| l.wild_cube(kind, point(0, 0), r).cube_size() == Some(4))
                .unwrap();
            l.admit_natural(&w, point(0, 0), kind, draw);
            let id = l.entities[0].id;
            assert!(l.wild_since.contains_key(&id));
            if named {
                l.names.insert(id, "Jelly".into());
            }
            l.entities[0].health = 0;
            l.tick(&mut w, &[]);
            let mut l = reload(&l);
            let children = |life: &Life| {
                life.entities
                    .iter()
                    .filter(|e| e.cube_size() == Some(2))
                    .count()
            };
            let n = children(&l);
            assert!((2..=4).contains(&n));
            l.retire_wildlife(&w, &[Observer::at(point(125, 0))]);
            assert_eq!(children(&l), n);
            l.retire_wildlife(&w, &[Observer::at(point(130, 0))]);
            assert_eq!(
                children(&l),
                if named { n } else { 0 },
                "{kind:?} named={named}"
            );
        }
    }
}

#[test]
fn marked_children_fill_the_parent_quadrants_but_do_not_clip_into_a_wall() {
    let (base, mut w) = arena();
    for (kind, size) in [
        (Slime, 2),
        (Slime, 3),
        (Slime, 4),
        (MagmaCube, 2),
        (MagmaCube, 4),
    ] {
        for wall in [false, true] {
            let mut l = base.clone();
            let at = [7.8, Y as f32, 1.5];
            for z in 0..=2 {
                for y in Y..=Y + 1 {
                    w.set(8, y, z, if wall { Block::Stone } else { Block::Air });
                }
            }
            l.cube_arrival(Mob::sized_cube(kind, at, size));
            l.entities[0].health = 0;
            l.tick(&mut w, &[]);
            let children: Vec<_> = l
                .entities
                .iter()
                .filter_map(|e| e.collision_body())
                .collect();
            assert!(
                (2..=4).contains(&children.len()),
                "{kind:?} size {size} wall={wall}"
            );
            let step = f32::from(size) * 0.13;
            for (i, child) in children.iter().enumerate() {
                assert_eq!(child.cube_size(), Some(size / 2));
                assert!(terrain::fits(&mut w, *child, child.at));
                assert!(!children[..i].iter().any(|other| child.overlaps(*other)));
                assert_eq!(child.at[1], at[1] + 0.5);
                if wall {
                    assert!(child.at[0] + child.radius() <= 8.);
                } else {
                    for axis in [0, 2] {
                        assert!(
                            ((child.at[axis] - at[axis]).abs() - step).abs() < 0.00001,
                            "{:?}",
                            child.at
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn slime_trials_cap_live_sizes_in_both_modes_across_reload() {
    for (ominous, cap) in [(false, 3), (true, 4)] {
        let (mut l, mut w) = arena();
        let observer = Observer {
            owner: 1,
            ..Observer::at(point(5, 0))
        };
        let cage = Block::TrialSlimeSpawner;
        w.set(0, Y, 0, cage.trial_pose(ominous, 1));
        l.rules.spawn_monsters = true;
        for t in 1..=121 {
            l.time += 1;
            l.tick_spawners(&mut w, &[observer]);
            if t == 40 {
                l = reload(&l);
            }
            assert_eq!(
                l.entities.len(),
                ((t - 1) / 20).min(cap),
                "{ominous} tick {t}"
            );
            for e in &l.entities {
                assert!(l.relics.trial_member(e.id));
                assert!(matches!(e.cube_size(), Some(2 | 3)));
                assert_eq!(e.health, u16::from(e.cube_size().unwrap()).pow(2));
            }
        }
    }
}

#[test]
fn untouched_bastions_and_trial_chambers_admit_the_configured_cubes() {
    use rustcraft_voxel::Generator;
    for (generator, [x, y, z], block, kind) in [
        (
            Generator::CagesNether,
            [-679, 44, 193],
            Block::MagmaCubeSpawner,
            MagmaCube,
        ),
        (
            Generator::RegionalNether,
            [-679, 44, 193],
            Block::MagmaCubeSpawner,
            MagmaCube,
        ),
        (
            Generator::Fields,
            [-542, -33, 776],
            Block::TrialSlimeSpawner.trial_pose(false, 1),
            Slime,
        ),
    ] {
        let mut w = World::with_generator(3905553, generator);
        assert_eq!(w.get(x, y, z), block);
        assert_eq!(w.edited_block([x, y, z]), None);
        let observer = Observer {
            owner: 1,
            ..Observer::at([x as f32 + 2.5, y as f32, z as f32 + 0.5])
        };
        let mut l = Life::default();
        for t in 1..=60 {
            l.rules.spawn_monsters = t > 20;
            l.time += 1;
            l.tick_spawners(&mut w, &[observer]);
            if t == 39 {
                assert!(l.entities.is_empty());
                l = reload(&l);
            }
        }
        let l = reload(&l);
        let mut sizes = BTreeSet::new();
        for e in l
            .entities
            .iter()
            .filter(|e| e.collision_body().is_some_and(|m| m.kind == kind))
        {
            let n = e.cube_size().unwrap();
            assert_eq!(e.health, u16::from(n).pow(2));
            assert_eq!(l.relics.trial_member(e.id), kind == Slime);
            assert!(if kind == Slime {
                matches!(n, 2 | 3)
            } else {
                matches!(n, 1 | 2 | 4)
            });
            sizes.insert(n);
        }
        assert!(!sizes.is_empty(), "{generator:?}");
        eprintln!("{generator:?} {kind:?} {sizes:?}");
    }
}

#[test]
fn both_nether_generators_spawn_all_magma_sizes_without_a_cage() {
    use rustcraft_voxel::{ChunkPos, Generator};
    for g in [Generator::CagesNether, Generator::RegionalNether] {
        let mut w = World::with_generator(1, g);
        for x in -3..=2 {
            for z in -3..=2 {
                let q = ChunkPos { x, z };
                w.install(q, g.column(1, q));
            }
        }
        // Two independent natural population turns in Basalt Deltas before
        // any legacy cage scan. No ticking cages or placed spawn blocks.
        let mut sizes = BTreeSet::new();
        for time in [20, 40] {
            let mut l = Life {
                time,
                ..Default::default()
            };
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = true;
            l.spawn_near(&mut w, &[[0.5, 60., 0.5]]);
            for e in reload(&l).entities {
                if matches!(e.body, Body::Creature(MagmaCube) | Body::Young(MagmaCube)) {
                    assert!(l.wild_since.contains_key(&e.id));
                    assert!(!l.relics.trial_member(e.id));
                    let n = e.cube_size().unwrap();
                    assert_eq!(e.health, u16::from(n).pow(2));
                    sizes.insert(n);
                }
            }
        }
        assert_eq!(sizes, BTreeSet::from([1, 2, 4]), "{g:?}");
    }
}
