use super::*;
use Creature::{MagmaCube, Slime};

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

#[test]
fn shape_armor_and_age_are_independent_of_the_old_juvenile_flag() {
    let (base, mut w) = arena();
    for kind in [Slime, MagmaCube] {
        for (n, marker) in [(1, 1), (2, 2), (3, 6), (4, 3)] {
            let mut life = base.clone();
            add(&mut life, kind, 0, 0);
            let e = &mut life.entities[0];
            e.fleece = 0xa0;
            if n == 3 && kind == MagmaCube {
                assert!(!e.set_cube_size(n));
                assert_eq!((e.fleece, e.health), (0xa0, 20));
                continue;
            }
            assert!(e.set_cube_size(n));
            assert!(!e.set_cube_size(0) && !e.set_cube_size(5));
            assert_eq!(e.health, u16::from(n).pow(2));
            assert_eq!(e.fleece, 0xa0 | marker);
            let m = e.collision_body().unwrap();
            assert_eq!(m.radius(), 0.26 * f32::from(n));
            assert_eq!(m.height(), 0.52 * f32::from(n));
            assert_eq!(e.gaze_height(), 0.325 * f32::from(n));
            let hit = match (kind, n) {
                (MagmaCube, 4) => 7,
                (MagmaCube, _) => 9,
                _ => 10,
            };
            assert_eq!(e.physical_damage(10), hit);
            e.age = DAY as u32 - 1;
            let mut life = reload(&life);
            life.tick(&mut w, &[]);
            let e = &life.entities[0];
            assert_eq!(e.cube_size(), Some(n));
            assert_eq!(matches!(e.body, Body::Young(_)), n == 1);
        }
    }
    let mut life = base;
    add(&mut life, Creature::Pig, 0, 0);
    assert!(!life.entities[0].set_cube_size(2));
    assert_eq!(life.entities[0].cube_size(), None);
}

fn collect_sizes(l: &Life, sizes: &mut BTreeSet<u8>) {
    for e in &l.entities {
        let n = e.cube_size().unwrap();
        assert_ne!(e.fleece & 3, 0);
        assert_eq!(e.health, u16::from(n).pow(2));
        sizes.insert(n);
    }
}

#[test]
fn eggs_and_natural_arrivals_use_the_exact_size_checked_for_space() {
    let (mut life, mut w) = arena();
    life.rules.spawn_monsters = true;
    for block in [Block::SlimeSpawner, Block::MagmaCubeSpawner] {
        let egg = crate::eggs::configured(block).unwrap();
        let mut natural = BTreeSet::new();
        let mut eggs = BTreeSet::new();
        for roll in 0..64 {
            life.time = roll;
            life.entities.clear();
            let checked = life.wild_cube(egg.kind, point(0, 0), roll);
            life.admit_natural(&w, point(0, 0), egg.kind, roll);
            assert_eq!(life.entities[0].cube_size(), checked.cube_size());
            collect_sizes(&life, &mut natural);
            life.entities.clear();
            assert!(life.hatch_at(&mut w, egg, [0, Y, 0], [0, 1, 0]));
            collect_sizes(&life, &mut eggs);
        }
        assert_eq!(eggs, BTreeSet::from([1, 2, 4]));
        assert_eq!(natural, eggs);
        life.entities.clear();
        w.set(0, Y + 2, 0, Block::Stone);
        for n in [1, 2, 4] {
            let m = Mob::sized_cube(egg.kind, point(0, 0), n);
            assert_eq!(life.spawn_room(&mut w, m), n < 4);
            assert_eq!(
                terrain::spawn_point_for(&mut w, [0, Y, 0], m).is_some(),
                n < 4
            );
        }
        w.set(0, Y + 2, 0, Block::Air);
    }
}

#[test]
fn ordinary_cages_and_trial_cages_choose_distinct_size_pools() {
    let (mut base, mut w) = arena();
    base.rules.spawn_monsters = true;
    let player = Observer {
        owner: 1,
        ..Observer::at(point(6, 0))
    };
    for block in [
        Block::SlimeSpawner,
        Block::MagmaCubeSpawner,
        Block::TrialSlimeSpawner,
    ] {
        let mut sizes = BTreeSet::new();
        for roll in 0..24 {
            let mut l = base.clone();
            l.time = roll * 91;
            w.set(
                0,
                Y,
                0,
                block
                    .as_trial_spawner()
                    .filter(|_| block.trial_spawner())
                    .unwrap_or(block),
            );
            for _ in 0..21 {
                l.time += 1;
                l.tick_spawners(&mut w, &[player]);
            }
            collect_sizes(&l, &mut sizes);
        }
        let pool = if block.trial_spawner() {
            BTreeSet::from([2, 3])
        } else {
            BTreeSet::from([1, 2, 4])
        };
        assert_eq!(sizes, pool, "{block:?}");
    }
}

#[test]
fn two_generations_split_after_reload_and_only_the_smallest_stop() {
    let (base, mut w) = arena();
    for kind in [Slime, MagmaCube] {
        for n in [1, 2, 3, 4] {
            if n == 3 && kind != Slime {
                continue;
            }
            let mut l = base.clone();
            add(&mut l, kind, 0, 0);
            assert!(l.entities[0].set_cube_size(n));
            l.entities[0].health = 0;
            let mut l = reload(&l);
            let victim = &l.entities[0];
            l.recovery.reward(&mut l.encounter, victim, l.time);
            assert_eq!(
                l.encounter.consume_creature_reward(victim.id),
                Some(u32::from(n))
            );
            assert_eq!(l.encounter.consume_creature_reward(victim.id), None);
            l.tick(&mut w, &[]);
            let children = l
                .entities
                .iter()
                .filter(|e| e.cube_size().is_some())
                .collect::<Vec<_>>();
            if n == 1 {
                assert!(children.is_empty());
                if kind == MagmaCube {
                    assert!(
                        !l.entities
                            .iter()
                            .any(|e| matches!(e.body, Body::Drop(s) if s.id==378))
                    );
                }
                continue;
            }
            assert!((2..=4).contains(&children.len()));
            for e in children {
                assert_eq!(e.age, 0);
                assert_eq!(e.cube_size(), Some(n / 2));
                assert_eq!(e.health, u16::from(n / 2).pow(2));
            }
        }
    }
}

#[test]
fn regional_promotion_raises_at_most_one_size_and_never_overrides_trial_sizes() {
    let mut easy = Life::default();
    easy.rules.difficulty = Difficulty::Easy;
    let mut hard = Life::default();
    hard.rules.difficulty = Difficulty::Hard;
    hard.set_world_time(DAY * 80);
    let pos = point(0, 0);
    let egg = crate::eggs::configured(Block::TrialSlimeSpawner).unwrap();
    // Day 80, full moon, no inhabited time in this column. On Hard,
    // 3.75 effective difficulty promotes 43.75% of the eligible draws.
    assert_eq!(hard.local_difficulty(cell(pos)), 3.75);
    let mut counts = [(0, 0); 3];
    let mut size_three = 0;
    for draw in 0..30_000 {
        let base = easy.wild_cube(Slime, pos, draw).cube_size().unwrap();
        let promoted = hard.wild_cube(Slime, pos, draw).cube_size().unwrap();
        assert_eq!(base, 1 << (mix(draw) % 3));
        assert!(promoted == base || promoted == 2 * base && base < 4);
        let c = &mut counts[base.trailing_zeros() as usize];
        c.0 += 1;
        c.1 += usize::from(promoted != base);
        assert_eq!(
            hard.wild_cube(MagmaCube, pos, draw).cube_size(),
            Some(promoted)
        );
        let trial = hatch::hatchling(&hard, egg, pos, draw).cube_size();
        assert!(matches!(trial, Some(2 | 3)));
        size_three += usize::from(trial == Some(3));
        assert_eq!(trial, hatch::hatchling(&easy, egg, pos, draw).cube_size());
    }
    for (n, higher) in &counts[..2] {
        assert!(
            (*higher as f32 / *n as f32 - 0.4375).abs() < 0.02,
            "{counts:?}"
        );
    }
    assert_eq!(counts[2].1, 0);
    // Both trial modes share the 3:1 weighted selection.
    assert!((7200..=7800).contains(&size_three), "{size_three}");
}

mod encounters;
