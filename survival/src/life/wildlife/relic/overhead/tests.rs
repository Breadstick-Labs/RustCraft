use super::*;
use rustcraft_voxel::{ChunkPos, Column, Generator};

const CAGE: Cell = [8, 116, 8];
const FEET: Point = [8.5, 116., 10.5];

fn chamber() -> (Life, World, Observer) {
    let mut w = World::with_generator(94, Generator::CURRENT);
    w.install(
        ChunkPos { x: 0, z: 0 },
        Column::empty_for(Generator::CURRENT),
    );
    for x in 1..15 {
        for z in 1..15 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    let watcher = Observer {
        owner: 31,
        position_only: false,
        ..Observer::at(FEET)
    };
    (Life::default(), w, watcher)
}

#[test]
fn the_local_pair_is_seeded_once_and_charges_weight_one_to_three_units() {
    let mut seen = Vec::new();
    let mut weights = [false; 3];
    for seed in 0..512 {
        let pick = |roll| OminousLoad::choose([-1, -1, -1], seed, roll);
        let (bottle, shot) = (pick(0), pick(1));
        assert!(OminousLoad::BOTTLES.contains(&bottle));
        assert!(OminousLoad::SHOTS.contains(&shot));
        let step = (2..=4).find(|&i| pick(i) == bottle).unwrap();
        match shot {
            OminousLoad::WindCharge | OminousLoad::FireCharge => {
                weights[(step - 2) as usize] = true
            }
            _ => assert_eq!(step, 2),
        }
        for roll in 0..12 {
            let item = pick(roll);
            assert_eq!(item, OminousLoad::choose([-30, -20, -30], seed, roll));
            assert!(item == bottle || item == shot);
            if !seen.contains(&item) {
                seen.push(item);
            }
        }
    }
    assert_eq!(seen.len(), 12);
    assert_eq!(weights, [true; 3]);
}

#[test]
fn only_admitted_players_and_current_wave_members_can_receive_warnings() {
    let (mut life, mut w, watcher) = chamber();
    let players = BTreeSet::from([watcher.owner]);
    let animal = [10.5, 116., 10.5];
    life.entity(animal, Body::Creature(Creature::Cow), 10);
    let mut living = BTreeSet::from([life.next_id]);
    life.entity([6.5, 116., 10.5], Body::Creature(Creature::Cow), 10);
    living.insert(life.next_id);
    life.entity([9.5, 116., 10.5], Body::Creature(Creature::Cow), 10);
    assert!(!life.arm_trial_item(&mut w, CAGE, &[watcher], &BTreeSet::new(), &living));
    for other in [
        Observer {
            active: false,
            ..watcher
        },
        Observer {
            vulnerable: false,
            ..watcher
        },
        Observer {
            feet: [26., 116., 10.5],
            ..watcher
        },
    ] {
        assert!(!life.arm_trial_item(&mut w, CAGE, &[other], &players, &living));
    }
    w.set(8, 119, 10, Block::Stone);
    let mut places = BTreeSet::new();
    for time in 0..128 {
        life.time = time;
        assert!(life.arm_trial_item(&mut w, CAGE, &[watcher], &players, &living));
        let item = life.relics.suspended.pop().unwrap();
        life.entities.reverse();
        assert!(life.arm_trial_item(&mut w, CAGE, &[watcher], &players, &living));
        assert_eq!(life.relics.suspended.pop().unwrap().cell, item.cell);
        let [x, y, z] = item.cell;
        assert_eq!(z, 10);
        assert!((60..=120).contains(&item.delay));
        if x == 8 {
            assert_eq!(y, 118);
        } else {
            assert!((118..=121).contains(&y));
        }
        places.insert(x);
    }
    assert_eq!(places, BTreeSet::from([6, 8, 10]));
    w.set(8, 117, 10, Block::Stone);
    assert_eq!(overhead(&mut w, FEET, 1.8, 5), None);
}

#[test]
fn an_ominous_wave_arms_after_eight_seconds_and_one_trigger_survives_cage_loss() {
    for ominous in [false, true] {
        let (mut life, mut w, watcher) = chamber();
        let block = Block::TrialBreezeSpawner.trial_pose(ominous, 1);
        assert!(life.change(&mut w, CAGE, block));
        let tick = |life: &mut Life, w: &mut World| {
            life.time += 1;
            life.tick_spawners(w, &[watcher]);
        };
        for _ in 0..160 {
            tick(&mut life, &mut w);
        }
        assert!(life.relics.suspended.is_empty());
        for _ in 0..40 {
            tick(&mut life, &mut w);
            if !life.relics.suspended.is_empty() {
                break;
            }
        }
        if !ominous {
            assert!(life.relics.suspended.is_empty());
            continue;
        }
        assert_eq!(life.relics.item_count(), 1);
        let item = life.relics.suspended[0];
        assert_eq!(item.age, 0);
        let warning = life
            .visible(FEET)
            .into_iter()
            .find(|view| matches!(view.body, Body::OminousItem { .. }))
            .unwrap();
        assert!(warning.valid_for_play());
        assert_eq!(warning.at, middle(item.cell));
        assert!(life.change(&mut w, CAGE, Block::Air));
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let before = life.next_id;
        for _ in 0..150 {
            life.tick_trial_items(&mut w, &[]);
        }
        assert_eq!(life.relics.suspended[0].age, 0);
        for _ in 1..item.delay {
            tick(&mut life, &mut w);
        }
        assert_eq!(life.next_id, before);
        tick(&mut life, &mut w);
        assert_eq!(life.next_id, before + 1);
        assert_eq!(life.relics.item_count(), 0);
        tick(&mut life, &mut w);
        assert_eq!(life.next_id, before + 1);
    }
}

#[test]
fn every_payload_uses_its_real_projectile_and_no_inventory_stack() {
    for load in OminousLoad::BOTTLES.into_iter().chain(OminousLoad::SHOTS) {
        let mut life = Life::default();
        let at = [8.5, 119.5, 10.5];
        assert!(load.item().valid());
        load.release(&mut life, at);
        let life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(life.entities.len(), 1);
        let e = &life.entities[0];
        assert_eq!(e.at, at);
        assert!(!life.throwers.contains_key(&e.id));
        let vy = match (load, e.body) {
            (
                OminousLoad::FireCharge,
                Body::Shot {
                    kind: ShotKind::SmallFireball,
                    velocity,
                },
            ) => {
                assert!(life.arrow_flights[&e.id].mechanical_fire);
                velocity[1]
            }
            (
                OminousLoad::WindCharge,
                Body::Shot {
                    kind: ShotKind::WindCharge,
                    velocity,
                },
            ) => {
                assert!(life.arrow_flights[&e.id].wind.is_some());
                velocity[1]
            }
            (
                OminousLoad::Arrow,
                Body::Thrown {
                    item: 262,
                    velocity,
                },
            ) => {
                assert!(!life.alchemy.payloads.contains_key(&e.id));
                velocity[1]
            }
            (
                OminousLoad::Poison | OminousLoad::StrongSlowness,
                Body::Thrown {
                    item: 262,
                    velocity,
                },
            ) => {
                assert_eq!(life.alchemy.payloads[&e.id], load.item());
                velocity[1]
            }
            (
                _,
                Body::Thrown {
                    item: 373,
                    velocity,
                },
            ) => {
                assert_eq!(life.alchemy.payloads[&e.id], load.item());
                velocity[1]
            }
            _ => panic!("unexpected launch for {load:?}"),
        };
        assert!(vy < -0.8);
    }
}

#[test]
fn the_unowned_fire_charge_hits_real_creatures_after_reload() {
    let (mut life, mut w, observer) = chamber();
    let at = [10.5, 116., 10.5];
    life.entity(at, Body::Creature(Creature::Cow), 10);
    OminousLoad::FireCharge.release(&mut life, above(at, 3.));
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 0..4 {
        life.time += 1;
        life.step_spells(&mut w, &[observer]);
    }
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Cow)) && e.health < 10)
    );
}

#[test]
fn invalid_server_clocks_and_public_trap_states_are_rejected() {
    use serde_json::json;
    let load = OminousLoad::WindCharged;
    for (age, delay) in [(0, 0), (0, 59), (0, 121), (60, 60), (62, 61)] {
        let item = Suspended {
            cell: CAGE,
            load,
            age,
            delay,
        };
        let mut relics = Relics::default();
        relics.suspended.push(item);
        assert!(serde_json::from_value::<Relics>(json!(relics)).is_err());
        let mut view = ActorView::staged(
            3,
            FEET,
            Body::OminousItem { load, age, delay },
            Form::Natural,
        );
        view.health = 1;
        assert!(!view.valid_for_play());
    }
}
