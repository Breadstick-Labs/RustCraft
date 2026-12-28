use super::*;

const P: Cell = [4, 100, 2];

#[test]
fn all_presets_allow_late_joiners_and_resume_partly_paid_groups() {
    let mut presets = 0;
    for &cage in Block::ALL.iter().filter(|b| b.trial_spawner()) {
        presets += 1;
        for omen in [false, true] {
            let mut world = World::new(63);
            let mut life = Life::default();
            let [x, y, z] = P;
            let mut phase = |step, players, spawned, valid| {
                world.set(x, y, z, cage.trial_pose(omen, step));
                life.next_id = 1000;
                life.relics.waves.clear();
                if step >= 2 {
                    life.relics.waves.insert(
                        P,
                        Wave {
                            players: (1..=players).collect(),
                            spawned,
                            ..Wave::default()
                        },
                    );
                }
                assert_eq!(
                    life.prepare_cages(&world, false).is_ok(),
                    valid,
                    "{cage:?} omen {omen}, phase {step}, remaining {players}, spawned {spawned}"
                );
            };
            let one = limits(cage, omen, 0).1;
            let three = limits(cage, omen, 2).1;
            phase(1, 0, 0, true);
            phase(2, 1, 0, true);
            phase(2, 1, one + 1, false);
            phase(2, 3, one + 1, true);
            phase(3, 3, one, false);
            phase(3, 3, three, true);
            phase(4, 3, one, false);
            phase(4, 3, three, true);
            phase(4, 1, three, true);
            phase(5, 1, three, false);
            phase(5, 0, three, true);
            phase(5, 0, one - 1, false);
        }
    }
    assert_eq!(presets, 14);
}

#[test]
fn only_a_local_single_claim_can_retire_a_trial_member() {
    use Creature::*;
    let mut life = Life::default();
    let wave = Wave {
        players: [33].into(),
        spawned: 1,
        living: [1].into(),
        ..Wave::default()
    };
    let accepts = |l: &Life| {
        l.check_waves(|_| Ok(Block::TrialSkeletonSpawner.trial_pose(false, 2)))
            .is_ok()
    };
    life.relics.waves.insert(P, wave.clone());
    assert!(!accepts(&life));
    life.entity([5.; 3], Body::Creature(Pig), 10);
    assert!(!accepts(&life));
    life.entities[0].body = Body::Creature(Skeleton);
    assert!(accepts(&life));
    life.entities[0].body = Body::Creature(Stray);
    assert!(accepts(&life));
    life.entities[0].relocate(crate::travel::Dimension::Nether, 1);
    assert!(!accepts(&life));
    life.entities.clear();
    // A member can die or leave the layer while the cage lies unloaded.
    assert!(accepts(&life));
    for id in [0, 2] {
        life.relics.waves.get_mut(&P).unwrap().living = [id].into();
        assert!(!accepts(&life));
    }
    life.relics.waves.insert(P, wave.clone());
    life.next_id = 2;
    let other = [5, 100, 2];
    life.relics.waves.insert(other, wave);
    assert!(!accepts(&life));
    life.relics.waves.get_mut(&other).unwrap().living = [2].into();
    assert!(accepts(&life));
    life.relics.waves.get_mut(&other).unwrap().spawned += 1;
    assert!(!accepts(&life));
}

#[test]
fn every_spent_birth_needs_room_beside_the_residents_that_survived() {
    let mut life = Life::default();
    life.relics.waves.insert(
        P,
        Wave {
            players: [33].into(),
            spawned: 6,
            ..Wave::default()
        },
    );
    let accepts = |l: &Life| {
        l.check_waves(|_| Ok(Block::TrialSkeletonSpawner.trial_pose(false, 2)))
            .is_ok()
    };
    for _ in 0..6 {
        life.entity([5.; 3], Body::Creature(Creature::Pig), 10);
    }
    assert!(!accepts(&life));
    for e in &mut life.entities {
        e.body = Body::Creature(Creature::Skeleton);
    }
    assert!(!accepts(&life));
    life.relics.waves.get_mut(&P).unwrap().living = (1..=6).collect();
    assert!(accepts(&life));
    life.relics.waves.get_mut(&P).unwrap().living.clear();
    for e in &mut life.entities {
        e.health = 0;
    }
    assert!(accepts(&life));
    for e in &mut life.entities {
        e.body = Body::Creature(Creature::Pig);
    }
    assert!(!accepts(&life));
    life.entities[0].body = Body::Creature(Creature::Stray);
    assert!(!accepts(&life));
    life.next_id = 11;
    assert!(accepts(&life));
    // A Stray born in another layer cannot be this trial's Skeleton.
    life.entities[0].relocate(crate::travel::Dimension::Nether, 1);
    assert!(!accepts(&life));
    life.next_id = 6;
    life.entities.clear();
    assert!(accepts(&life));
    life.entity([5.; 3], Body::Creature(Creature::Pig), 10);
    assert!(accepts(&life));
}

#[test]
fn a_spent_birth_can_only_explain_one_compatible_body_across_all_cages() {
    use Creature::*;
    let mut l = Life::default();
    let other = [5, 100, 2];
    for p in [P, other] {
        l.relics.waves.insert(
            p,
            Wave {
                players: [33].into(),
                spawned: 1,
                ..Wave::default()
            },
        );
    }
    let fits = |l: &Life| {
        l.check_waves(|p| {
            let block = if p == P {
                Block::TrialSkeletonSpawner
            } else {
                Block::TrialStraySpawner
            };
            Ok(block.trial_pose(false, 2))
        })
        .is_ok()
    };
    for kind in [Stray, Skeleton] {
        l.entity([5.; 3], Body::Creature(kind), 1);
    }
    for e in &mut l.entities {
        e.health = 0;
    }
    assert!(fits(&l));
    l.entities.reverse();
    assert!(fits(&l));
    l.entities[1].body = Body::Creature(Skeleton);
    assert!(!fits(&l));
    l.entities[0].body = Body::Creature(Stray);
    l.entities[1].body = Body::Creature(Stray);
    assert!(fits(&l));
    // Reserving an absent enrolled handle spends that birth too.
    l.next_id = 3;
    l.relics.waves.get_mut(&P).unwrap().living.insert(3);
    assert!(fits(&l));
    l.entities[0].body = Body::Creature(Skeleton);
    l.entities[1].body = Body::Creature(Skeleton);
    assert!(!fits(&l));
}

#[test]
fn duplicate_entries_cannot_disappear_into_a_set() {
    for field in ["players", "living"] {
        let mut value = serde_json::json!(Wave::default());
        value[field] = serde_json::json!([1, 2, 1]);
        let error = serde_json::from_value::<Wave>(value).unwrap_err();
        assert!(error.to_string().contains("duplicate trial participant"));
    }
}
