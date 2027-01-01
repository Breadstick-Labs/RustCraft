use super::*;
use rustcraft_voxel::ChunkPos;

fn reopened(w: &World) -> World {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    World::from_bytes(&bytes).unwrap()
}

#[test]
fn old_selectors_join_once_without_loading_the_terrain_or_resetting_a_clock() {
    use Block::*;
    use Countdown::*;
    use Creature::*;
    use SpawnSpec::*;
    let mut w = World::new(64);
    let mut life = Life::default();
    let cases = [
        (PigSpawner, Ordinary(7), Adult(Pig), 7),
        (
            PigSpawner,
            Assigned { egg: 168, ticks: 1 },
            Adult(Warden),
            1,
        ),
        (CowSpawner, Ordinary(0), Adult(Cow), 0),
        (
            CowSpawner,
            Countdown::Horse { horse: 2 },
            Adult(Creature::Horse),
            2,
        ),
        (SquidSpawner, Ordinary(19), Adult(Squid), 19),
        (
            SquidSpawner,
            Fish {
                fish: 122,
                ticks: 11,
            },
            Adult(Cod),
            11,
        ),
        (ZombieSpawner, Ordinary(17), Adult(Zombie), 17),
        (ZombieSpawner, Ordinary(3), ZombieVillager, 3),
        (PigSpawner, Assigned { egg: 172, ticks: 6 }, Young(Frog), 6),
        (PigSpawner, Assigned { egg: 191, ticks: 4 }, Dragon, 4),
        (TrialBabyZombieSpawner, Ordinary(9), Young(Zombie), 9),
        (TrialSlowStraySpawner, Ordinary(55), Adult(Stray), 55),
    ];
    for (i, &(block, old, target, _)) in cases.iter().enumerate() {
        let p = [i as i32, 116, 5];
        w.set(p[0], p[1], p[2], block);
        life.spawner_ticks.insert(p, old);
        if target == ZombieVillager {
            life.recovery.cages.insert(p);
        }
    }
    let trial = [6, 116, 3];
    w.set(6, 116, 3, EmptySpawner.trial_pose(true, 1));
    life.relics.eggs.insert(trial, 51);
    let w = reopened(&w);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.prepare_cages(&w, true).unwrap();
    let after = serde_json::to_vec(&life).unwrap();
    assert!(!String::from_utf8_lossy(&after).contains("spawner_ticks"));
    for _ in 0..2 {
        life = serde_json::from_slice(&after).unwrap();
        life.prepare_cages(&w, false).unwrap();
        let visible = life.cage_views(&w, [6.5, 116., 2.5]);
        assert_eq!(visible.len(), cases.len() + 1);
        assert_eq!(
            life.cages[&trial],
            Cage::Trial {
                occupant: Adult(Skeleton)
            }
        );
        for (i, &(block, _, occupant, ticks)) in cases.iter().enumerate() {
            let cell = [i as i32, 116, 5];
            assert_eq!(w.edited_block(cell), Some(block));
            assert_eq!(life.cages[&cell], Cage::Timed { occupant, ticks });
            assert!(visible.contains(&CageView { cell, occupant }));
        }
        assert_eq!(serde_json::to_vec(&life).unwrap(), after);
        assert!(w.loaded(ChunkPos::at(6, 3)).is_none());
    }
}

#[test]
fn old_custom_trials_must_use_issued_eggs() {
    let mut w = World::new(64);
    let cell = [0, 116, 0];
    w.set(0, 116, 0, Block::EmptySpawner.trial_pose(true, 1));
    let mut life = Life::default();
    life.relics.eggs.insert(cell, 192);
    assert!(life.prepare_cages(&w, true).is_err());
    let mut life = Life::default();
    life.cages.insert(
        cell,
        Cage::Trial {
            occupant: SpawnSpec::Adult(Creature::LanternMoth),
        },
    );
    life.prepare_cages(&w, false).unwrap();
}

#[test]
fn lost_and_crossed_targets_fail_before_the_first_tick() {
    let mut w = World::new(64);
    let cell = [0, 116, 0];
    let error = |mut life: Life, w: &World, old| {
        let err = life.prepare_cages(w, old).unwrap_err().to_string();
        assert!(err.contains("[0, 116, 0]"), "{err}");
    };
    w.set(0, 116, 0, Block::EmptySpawner.trial_pose(true, 1));
    error(Life::default(), &w, true);
    error(Life::default(), &w, false);
    let mut life = Life::default();
    life.relics.eggs.insert(cell, 51);
    life.spawner_ticks.insert(cell, Countdown::Ordinary(20));
    error(life.clone(), &w, true);
    error(life, &w, false);
    let mut life = Life::default();
    w.set(0, 116, 0, Block::PigSpawner);
    life.spawner_ticks
        .insert(cell, Countdown::Horse { horse: 5 });
    error(life, &w, true);
    let mut life = Life::default();
    life.cages.insert(
        cell,
        Cage::Timed {
            occupant: SpawnSpec::Adult(Creature::Horse),
            ticks: 5,
        },
    );
    error(life, &w, false);
}

#[test]
fn assigned_cages_validate_the_species_and_reject_ambiguous_saves() {
    for meta in [0, 90, 100, 121, 127, 128, 129, 130, 131, u16::MAX] {
        let value = serde_json::json!({"egg":meta,"ticks":1});
        assert!(
            serde_json::from_value::<Countdown>(value).is_err(),
            "{meta}"
        );
    }
    for value in [
        serde_json::json!({"egg":132,"ticks":1,"fish":121}),
        serde_json::json!({"egg":132,"ticks":-1}),
        serde_json::json!({"egg":132}),
    ] {
        assert!(serde_json::from_value::<Countdown>(value).is_err());
    }
    assert!(matches!(
        serde_json::from_str::<Countdown>("20").unwrap(),
        Countdown::Ordinary(20)
    ));
}

#[test]
fn chamber_presets_keep_their_pace_and_use_the_portable_species_egg() {
    use Block::*;
    use Creature::*;
    // The old preview codes were not grantable egg metadata. The terrain
    // selector still distinguishes slow and ordinary ranged profiles.
    for (selector, old, kind, meta) in [
        (TrialHuskSpawner, 128, Husk, 148),
        (TrialStraySpawner, 129, Stray, 149),
        (TrialSlowStraySpawner, 129, Stray, 149),
        (TrialBoggedSpawner, 130, Bogged, 150),
        (TrialSlowBoggedSpawner, 130, Bogged, 150),
        (TrialBreezeSpawner, 131, Breeze, 161),
    ] {
        assert!(crate::eggs::from_meta(old).is_none());
        let portable = crate::eggs::from_meta(meta).unwrap();
        assert_eq!(portable.kind, kind);
        assert_eq!(portable.preset, None);
        let expected = crate::eggs::Egg {
            preset: Some(selector),
            ..portable
        };
        assert_eq!(crate::eggs::configured(selector), Some(expected));
        for ominous in [false, true] {
            for phase in 1..=5 {
                let pose = selector.trial_pose(ominous, phase);
                assert_eq!(pose.trial_state(), Some((selector, ominous, phase)));
                assert_eq!(crate::eggs::configured(pose), Some(expected));
            }
        }
    }
}
