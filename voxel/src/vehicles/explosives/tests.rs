use super::*;
use crate::machines::Machines;

const EAST: Point = [1., 0., 0.];
const WATCH: Point = [0., 115., 3.];

fn track(b: Block) -> (World, Fleet, u64) {
    let mut w = World::new(11);
    for x in -2..=6 {
        w.set(x, 114, 0, Block::Stone);
        w.set(x, 115, 0, b);
    }
    let mut f = Fleet::default();
    let id = f
        .launch(&mut w, VehicleKind::TntCart, [0, 115, 0], EAST)
        .unwrap();
    (w, f, id)
}

#[test]
fn activator_fuse_is_once_only_preserves_track_and_pauses_out_of_range() {
    let rail = Block::activator(true, None, true, false);
    let (mut w, mut f, id) = track(rail);
    w.set(0, 115, 1, Block::Dirt);
    assert_eq!(VehicleKind::from_item(407), Some(VehicleKind::TntCart));
    assert_eq!(VehicleKind::TntCart.seat_count(), 0);
    assert!(f.board_cart(&mut w, id, 0).is_none());
    assert!(!f.store(id, 1, 0, 64));
    assert!(!f.fuel(id, EAST));
    for t in 0..80 {
        assert!(f.tick_explosives(&w, &[WATCH], t).is_empty());
        assert_eq!(f.crafts[0].fuel, 80 - t as u16);
        assert_eq!(f.occupied_views().next().unwrap().1.seats.count(), 0);
        if t == 23 {
            assert!(f.tick_explosives(&w, &[], t).is_empty());
            assert_eq!(f.crafts[0].fuel, 57);
            assert!(f.hit_tnt(id, t));
        }
    }
    let mut bursts = f.tick_explosives(&w, &[WATCH], 80);
    assert_eq!(bursts.len(), 1);
    let mut m = Machines::default();
    let blast = m.detonate_cart(&mut w, bursts.pop().unwrap(), 80);
    assert_eq!(blast.power, 4.);
    assert!(blast.broken.contains_key(&[0, 115, 1]));
    for x in -2..=6 {
        assert_eq!(w.get(x, 115, 0), rail);
        assert_eq!(w.get(x, 114, 0), Block::Stone);
    }
    assert!(f.break_vehicle(id).is_empty());
    assert!(f.tick_explosives(&w, &[WATCH], 81).is_empty());
}
#[test]
fn train_power_is_not_an_igniter_and_cold_tnt_drops_once() {
    for b in [
        Block::Rail,
        Block::PoweredRail,
        Block::ActiveRail,
        Block::ActivatorRail,
        Block::DetectorRail,
    ] {
        let (w, mut f, id) = track(b);
        for t in 0..100 {
            assert!(f.tick_explosives(&w, &[WATCH], t).is_empty());
        }
        assert_eq!(
            f.occupied_views().next().unwrap().1,
            crate::vehicles::RideState::default()
        );
        assert!(!f.hit_tnt(id, 100));
        assert_eq!(f.break_vehicle(id), vec![(407, 0, 1)]);
        assert!(f.break_vehicle(id).is_empty());
    }
}

#[test]
fn wall_impacts_detonate_at_speed_and_break_the_unprimed_rail() {
    let (mut w, mut f, _) = track(Block::Rail);
    w.set(2, 115, 0, Block::Stone);
    let mut m = Machines::default();
    w.set(0, 115, 0, Block::ActiveRail);
    for t in 0..16 {
        f.tick(&mut w, &mut m, &[WATCH], t);
        if let Some(burst) = f.tick_explosives(&w, &[WATCH], t).pop() {
            assert!(!burst.primed);
            let blast = m.detonate_cart(&mut w, burst, t);
            assert!((4. ..=4.6).contains(&blast.power));
            assert!(blast.broken.contains_key(&[1, 115, 0]));
            assert!(f.crafts.is_empty());
            return;
        }
    }
    panic!("hard collision did not trigger the cart");
}

#[test]
fn landing_requires_three_blocks_and_a_non_rail_surface() {
    for (distance, rail, expected) in [(2, false, false), (3, false, true), (6, true, false)] {
        let (mut w, mut f, _) = track(Block::Rail);
        for x in -2..=6 {
            w.set(x, 115, 0, Block::Air);
            w.set(x, 114, 0, Block::Air);
            w.set(x, 114 - distance, 0, Block::Stone);
            if rail {
                w.set(x, 115 - distance, 0, Block::Rail);
            }
        }
        let mut m = Machines::default();
        let mut count = 0;
        for t in 0..48 {
            f.tick(&mut w, &mut m, &[WATCH], t);
            count += f.tick_explosives(&w, &[WATCH], t).len();
        }
        assert_eq!(
            count,
            usize::from(expected),
            "distance {distance}, rail {rail}"
        );
    }
}

#[test]
fn moving_damage_fire_lava_and_chain_ignition_use_a_short_nonrenewable_fuse() {
    for cause in 0..4 {
        let (mut w, mut f, id) = track(Block::Rail);
        let mut m = Machines::default();
        match cause {
            0 => {
                w.set(0, 115, 0, Block::ActiveRail);
                for t in 0..2 {
                    f.tick(&mut w, &mut m, &[WATCH], t);
                }
                assert!(f.cart_motion(id).unwrap().0 >= 0.1);
                assert!(f.hit_tnt(id, 1));
            }
            1 => {
                let blast = m.detonate(&mut w, [0, 115, 1], 4, 1);
                f.ignite_from_blast(&mut w, &blast, 1);
            }
            _ => {
                w.set(
                    0,
                    115,
                    0,
                    if cause == 2 { Block::Fire } else { Block::Lava },
                );
                assert!(f.tick_explosives(&w, &[WATCH], 0).is_empty());
            }
        }
        let fuse = f.crafts[0].fuel;
        assert!((1..=38).contains(&fuse));
        assert!(f.hit_tnt(id, 2));
        assert_eq!(f.crafts[0].fuel, fuse);
        assert_eq!(
            (1..=40)
                .map(|t| f.tick_explosives(&w, &[WATCH], t).len())
                .sum::<usize>(),
            1
        );
    }
}
