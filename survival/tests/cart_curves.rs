//! Rail changes and trains at tight turns use the same saved geometry as gameplay.
use rustcraft_survival::life::{Body, Creature, Life};
use rustcraft_voxel::{Block::*, World, vehicles::VehicleKind::*};

#[test]
fn a_train_can_clear_both_ends_of_a_two_lane_loop() {
    for (vertical, kind) in [(false, Cart), (true, Cart), (false, FurnaceCart)] {
        let (mut w, mut life) = (World::new(79), Life::default());
        let point = |x, z| if vertical { [z, 115, x] } else { [x, 115, z] };
        let look = if vertical { [0., 0., 1.] } else { [1., 0., 0.] };
        for x in 10..=21 {
            for z in 15..=16 {
                let [i, y, j] = point(x, z);
                let rail = match (x, z, vertical) {
                    (10, 15, _) => RailSouthEast,
                    (21, 16, _) => RailNorthWest,
                    (21, _, false) | (10, _, true) => RailSouthWest,
                    (10, _, false) | (21, _, true) => RailNorthEast,
                    (_, _, true) => RailNorthSouth,
                    _ => RailEastWest,
                };
                w.set(i, y - 1, j, Stone);
                w.set(i, y, j, rail);
            }
        }
        let mut ids = Vec::new();
        for (x, kind) in [(12, FurnaceCart), (13, kind), (14, kind)] {
            ids.push(life.fleet.launch(&mut w, kind, point(x, 15), look).unwrap());
        }
        assert!(life.fleet.fuel(ids[0], look));
        let front = life.fleet.views().find(|v| v.id == ids[2]).unwrap();
        if kind == Cart {
            life.entity(front.at, Body::Creature(Creature::Creeper), 12);
        }
        let mut visited = std::collections::BTreeSet::new();
        // Run the higher-drag empty furnaces long enough for the lead
        // vehicle to lose its initial momentum on the approach.
        let warmup = if kind == Cart { 0 } else { 300 };
        for tick in 1..=warmup + 350 {
            let players = &[[15.5, 115., 13.5]];
            if kind == Cart {
                life.tick(&mut w, players);
            } else {
                life.fleet.tick(&mut w, &mut life.machines, players, tick);
            }
            let carts: Vec<_> = life.fleet.views().collect();
            for (i, a) in carts.iter().enumerate() {
                for b in carts.iter().skip(i + 1) {
                    let gap = (a.at[0] - b.at[0]).abs().max((a.at[2] - b.at[2]).abs());
                    assert!(gap >= 0.979, "{tick} {:?} {:?}", a.at, b.at);
                }
            }
            if kind == Cart {
                assert_eq!(Some(life.entities[0].at), carts[2].seat(0));
            }
            if tick <= warmup {
                continue;
            }
            visited.insert((carts[0].at[0].floor() as i32, carts[0].at[2].floor() as i32));
        }
        assert_eq!(visited.len(), 24, "{visited:?}");
    }
}

#[test]
fn mining_the_high_rail_does_not_make_its_support_a_wall() {
    for wall in [false, true] {
        let (mut w, mut life) = (World::new(79), Life::default());
        for x in 10..=15 {
            w.set(x, 114, 15, Stone);
            w.set(x, 115, 15, if x == 15 { RailUpEast } else { RailEastWest });
        }
        w.set(16, 115, 15, Stone);
        w.set(16, 116, 15, RailEastWest);
        assert!(life.change(&mut w, [16, 116, 15], Air));
        if wall {
            assert!(life.change(&mut w, [16, 116, 15], Stone));
        }
        assert_eq!(w.get(15, 115, 15), RailUpEast);
        let east = [1., 0., 0.];
        let id = life
            .fleet
            .launch(&mut w, FurnaceCart, [12, 115, 15], east)
            .unwrap();
        assert!(life.fleet.fuel(id, east));
        let mut hit = false;
        for t in 1..=40 {
            life.fleet
                .tick(&mut w, &mut life.machines, &[[15., 115., 15.]], t);
            hit |= life.fleet.cart_motion(id).unwrap().1 >= 0.1;
        }
        assert_eq!(hit, wall);
    }
}

#[test]
fn a_primed_blast_only_flattens_a_grade_when_it_removes_the_riser() {
    for upper in [true, false] {
        let (mut w, mut life) = (World::new(79), Life::default());
        for x in 14..=16 {
            w.set(x, 114, 15, Stone);
        }
        w.set(14, 115, 15, RailEastWest);
        w.set(15, 115, 15, Dirt);
        w.set(15, 116, 15, RailEastWest);
        w.set(16, 115, 15, RailUpWest);
        if !upper {
            assert!(life.change(&mut w, [15, 116, 15], Air));
            assert_eq!(w.get(16, 115, 15), RailUpWest);
        }
        let id = life
            .fleet
            .launch(&mut w, TntCart, [14, 115, 15], [1., 0., 0.])
            .unwrap();
        life.fleet.ignite_cart(id, &w, 0, None);
        life.take_changes();
        for _ in 0..40 {
            life.tick(&mut w, &[[8., 115., 8.]]);
            if !life.blasts().is_empty() {
                break;
            }
        }
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(w.get(15, 115, 15), if upper { Dirt } else { Air });
        assert_eq!(w.get(16, 114, 15), Stone);
        assert_eq!(
            w.get(16, 115, 15),
            if upper { RailUpWest } else { RailEastWest }
        );
        assert_eq!(life.take_changes().contains(&[16, 115, 15]), !upper);
    }
}

#[test]
fn a_sticky_piston_can_refill_a_riser_then_pull_it_away_across_reload() {
    let (mut w, mut life) = (World::new(79), Life::default());
    let lever = [13, 115, 15];
    w.set(13, 114, 15, Stone);
    for (p, block) in [([14, 115, 15], StickyPiston), (lever, Lever)] {
        w.set(p[0], p[1], p[2], block);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    w.set(15, 115, 15, Stone);
    w.set(16, 115, 15, Dirt);
    w.set(16, 114, 14, Stone);
    w.set(16, 115, 14, RailUpSouth);
    assert!(life.machines.interact(&mut w, lever, 0));
    life.tick(&mut w, &[]);
    assert_eq!(w.get(16, 115, 15), Stone);
    assert_eq!(w.get(16, 115, 14), RailUpSouth);
    assert!(!life.take_changes().contains(&[16, 115, 14]));

    // Let the pushed riser settle before retracting.
    for _ in 0..2 {
        life.tick(&mut w, &[]);
    }
    // Save between the machine stroke and its pending support checks.
    assert!(life.machines.interact(&mut w, lever, life.time));
    life.machines.tick(&mut w, life.time + 1);
    assert_eq!(w.get(16, 115, 15), Air);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.tick(&mut w, &[]);
    assert_eq!(w.get(16, 115, 14), RailNorthSouth);
    assert!(life.take_changes().contains(&[16, 115, 14]));
}
