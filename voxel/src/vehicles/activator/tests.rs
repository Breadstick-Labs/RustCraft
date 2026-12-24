use super::*;
use crate::{Block, machines::Machines};

fn place(w: &mut World, m: &mut Machines, p: [i32; 3], b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}

#[test]
fn activator_reaches_exactly_eight_straight_neighbors_and_preserves_water() {
    let (mut w, mut m) = (World::new(79), Machines::default());
    for x in -10i32..=10 {
        w.set(x, 110, -16, Block::Stone);
        place(
            &mut w,
            &mut m,
            [x, 111, -16],
            Block::activator(true, None, false, x % 2 == 0),
        );
    }
    w.set(0, 110, -15, Block::Stone);
    let lever = [0, 111, -15];
    place(&mut w, &mut m, lever, Block::Lever);
    for (time, on) in [(1, true), (2, false), (3, true)] {
        assert!(m.interact(&mut w, lever, time));
        m.tick(&mut w, time);
        for x in -10i32..=10 {
            let expected = on && x.abs() <= 8;
            let track = w.get(x, 111, -16);
            assert_eq!(
                track,
                Block::activator(true, None, expected, x % 2 == 0),
                "x={x} tick={time}"
            );
            assert_eq!(m.signal([x, 111, -16]) > 0, expected);
        }
    }
    place(&mut w, &mut m, [3, 111, -16], Block::PoweredRail);
    m.tick(&mut w, 4);
    assert_eq!(w.get(3, 111, -16), Block::PoweredRail);
    assert!(!w.get(4, 111, -16).activator_powered());
    assert!(w.get(2, 111, -16).activator_powered());
}

#[test]
fn powered_touch_counts_partial_overlap_and_no_gap_under_a_bridge() {
    let mut w = World::new(79);
    w.set(-1, 111, 0, Block::ActiveActivatorRail);
    for (x, y, result) in [
        (0.49, 111.14, None),
        (0.48, 111.14, Some(true)),
        (-0.3, 112.14, None),
    ] {
        assert_eq!(contact(&w, [x, y, 0.5]), result);
    }
    w.set(-1, 111, 0, Block::WetActivatorRailUpEast);
    assert_eq!(contact(&w, [-0.5, 111.64, 0.5]), Some(false));
    assert_eq!(contact(&w, [0.1, 112.14, 0.5]), Some(false));
}

#[test]
fn minecart_rider_lands_right_then_left_and_ejects_only_once() {
    for (blocked, side) in [(false, 1), (true, -1)] {
        let (mut w, mut fleet) = (World::new(79), Fleet::default());
        for z in -1..=1 {
            w.set(0, 110, z, Block::Stone);
        }
        if blocked {
            for y in 111..=113 {
                w.set(0, y, 1, Block::Stone);
            }
        }
        w.set(0, 111, 0, Block::ActiveActivatorRailEastWest);
        let id = fleet
            .launch(&mut w, VehicleKind::Cart, [0, 111, 0], [1., 0., 0.])
            .unwrap();
        let ticket = fleet.board(id, 0).unwrap();
        fleet.activators(&w, &[[0.5, 111., 0.5]]);
        let feet = fleet.eject_cart(&mut w, ticket).unwrap();
        assert_eq!(cell(feet), [0, 111, side]);
        assert!(fleet.rider_kind(ticket).is_none());
        assert!(fleet.eject_cart(&mut w, ticket).is_none());
        assert!(fleet.board(id, 1).is_some());
    }
}

#[test]
fn cart_seats_fit_a_two_high_tunnel_but_skip_blocked_and_ejecting_pickups() {
    let mut w = World::new(61);
    let mut fleet = Fleet::default();
    w.set(0, 114, 0, Block::Stone);
    w.set(0, 115, 0, Block::Rail);
    w.set(0, 117, 0, Block::Stone);
    let id = fleet
        .launch(&mut w, VehicleKind::Cart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    let rider = fleet.board_cart(&mut w, id, 0).unwrap();
    fleet.dismount(rider);
    fleet.crafts[0].speed = 0.2;
    w.set(0, 116, 0, Block::Stone);
    assert!(fleet.board_cart(&mut w, id, 1).is_none());
    assert!(fleet.board_mob(&mut w, id, 1).is_none());
    w.set(0, 116, 0, Block::Air);
    let (mob, seat) = fleet.board_mob(&mut w, id, 1).unwrap();
    w.set(0, 115, 0, Block::ActiveActivatorRailEastWest);
    fleet.activators(&w, &[seat]);
    assert!(fleet.eject_cart(&mut w, mob).is_some());
    assert!(fleet.rider_position(mob).is_none());
    assert!(fleet.board_mob(&mut w, id, 2).is_none());
    w.set(0, 115, 0, Block::Rail);
    assert!(fleet.board_mob(&mut w, id, 3).is_some());
}

fn rollout(powered: i32, units: usize) -> i32 {
    let (mut w, mut m, mut fleet) = (World::new(79), Machines::default(), Fleet::default());
    for x in 0..=130 {
        w.set(x, 110, 0, Block::Stone);
        w.set(
            x,
            111,
            0,
            if x < powered {
                Block::ActiveRail
            } else {
                Block::Rail
            },
        );
    }
    let id = fleet
        .launch(
            &mut w,
            VehicleKind::from_item(408).unwrap(),
            [0, 111, 0],
            [1., 0., 0.],
        )
        .unwrap();
    for _ in 0..units {
        assert!(fleet.store(id, 4, 0, 64));
    }
    for tick in 1..=2200 {
        fleet.tick(&mut w, &mut m, &[[60., 111., 0.5]], tick);
    }
    let cart = &fleet.crafts[0];
    assert_eq!(cart.speed, 0.);
    cell(cart.view.at)[0]
}

#[test]
fn rolling_resistance_shortens_a_full_carts_run() {
    let empty = rollout(1, 0);
    let half = rollout(1, 160);
    let full = rollout(1, 320);
    // Four powered ticks cover 0.60 blocks before exiting the first cell.
    // Coasting from 0.24 blocks/tick loses 0.5% empty and 2% full.
    assert_eq!((empty, full), (48, 13));
    assert!(full < half && half < (empty + full) / 2);
    assert_eq!(rollout(2, 0), 81);
}

#[test]
fn activator_overhang_keeps_a_positive_sliver_but_excludes_touching_faces() {
    for x in [-65_536, -16, 0, 16, 65_536] {
        for sign in [-1, 1] {
            let mut w = World::new(79);
            w.set(
                x - i32::from(sign > 0),
                111,
                3,
                Block::ActiveActivatorRailEastWest,
            );
            let edge = x as f32 + sign as f32 * 0.49;
            for a in [edge.next_down(), edge, edge.next_up()] {
                let overlaps = (a - x as f32).abs() < 0.49;
                assert_eq!(
                    contact(&w, [a, 111.14, 3.5]),
                    overlaps.then_some(true),
                    "{a}"
                );
            }
        }
    }
}

#[test]
fn equal_initial_speed_distinguishes_occupied_carts_and_cargo_weight() {
    let mut w = World::new(11);
    for x in -4..=30 {
        w.set(x, 114, 0, Block::Stone);
        w.set(x, 115, 0, Block::Rail);
    }
    let hopper = VehicleKind::HopperCart { enabled: true };
    for (kind, slots, distance) in [
        (VehicleKind::Cart, 0, 4.916),
        (VehicleKind::Cart, -1, 12.976),
        (VehicleKind::TntCart, 0, 4.916),
        (VehicleKind::FurnaceCart, 0, 3.362),
        (VehicleKind::ChestCart, 0, 15.769),
        (VehicleKind::ChestCart, 13, 11.683),
        (VehicleKind::ChestCart, 27, 8.674),
        (hopper, 0, 15.769),
        (hopper, 5, 8.674),
    ] {
        let mut f = Fleet::default();
        let mut m = Machines::default();
        let id = f.launch(&mut w, kind, [0, 115, 0], [1., 0., 0.]).unwrap();
        for _ in 0..slots * 64 {
            assert!(f.store(id, 4, 0, 64));
        }
        f.crafts[0].speed = 0.2;
        let rider = (slots < 0).then(|| f.board_cart(&mut w, id, 0).unwrap());
        for t in 1..=100 {
            if let Some(ticket) = rider {
                f.steer(ticket, [1., 0., 0.], false, t);
            }
            f.tick(&mut w, &mut m, &[[12., 115., 4.]], t);
        }
        let actual = f.crafts[0].view.at[0] - 0.5;
        assert!(
            (actual - distance).abs() < 0.002,
            "{kind:?} {slots} {actual}"
        );
    }
}

#[test]
fn stack_limits_and_water_change_container_drag() {
    let mut w = World::new(11);
    w.set(0, 115, 0, Block::Rail);
    let mut f = Fleet::default();
    f.launch(&mut w, VehicleKind::ChestCart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    let cart = &mut f.crafts[0];
    cart.cargo.fill((1, 0, 1));
    for (limit, water, drag) in [
        (1, false, 0.98),
        (16, false, 0.994),
        (64, true, 0.994 * 0.95),
    ] {
        cart.speed = 0.2;
        cart.coast(water, |_| limit);
        assert!((cart.speed - 0.2 * drag).abs() < 0.000001);
    }
}

#[test]
fn furnace_visual_tracks_actual_burn_time_even_after_derailing() {
    let (mut w, mut m, mut f) = (World::new(11), Machines::default(), Fleet::default());
    w.set(0, 114, 0, Block::Stone);
    w.set(0, 115, 0, Block::Rail);
    let id = f
        .launch(&mut w, VehicleKind::FurnaceCart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    let flags = |f: &Fleet| f.occupied_views().next().unwrap().1;
    assert_eq!(flags(&f), 0);
    assert!(f.fuel(id, [1., 0., 0.]));
    assert_eq!(flags(&f), 4);
    f.crafts[0].fuel = 2;
    f.tick(&mut w, &mut m, &[], 1);
    assert_eq!(f.crafts[0].fuel, 2);
    f.tick(&mut w, &mut m, &[[0., 115., 3.]], 2);
    assert_eq!(flags(&f), 4);
    w.set(0, 115, 0, Block::Air);
    f.tick(&mut w, &mut m, &[[0., 115., 3.]], 3);
    assert_eq!(flags(&f), 0);
}

#[test]
fn rail_caps_limit_travel_without_discarding_momentum() {
    use VehicleKind::{Cart, FurnaceCart};
    let mut w = World::new(11);
    for (kind, wet, rider, lit, travel, drag) in [
        (Cart, false, false, false, 0.4, 0.96),
        (Cart, false, true, false, 0.3, 0.997),
        (Cart, true, true, false, 0.2, 0.997),
        (Cart, true, false, false, 0.2, 0.96),
        (FurnaceCart, false, false, false, 0.2, 0.96 * 0.98),
        (FurnaceCart, true, false, false, 0.15, 0.96 * 0.98),
        (FurnaceCart, false, false, true, 0.2, 1.),
        (FurnaceCart, true, false, true, 0.15, 1.),
    ] {
        for x in -1..=2 {
            w.set(x, 114, 0, Block::Stone);
            w.set(x, 115, 0, Block::RailEastWest.with_waterlogged(wet));
        }
        let mut fleet = Fleet::default();
        let east = [1., 0., 0.];
        let id = fleet.launch(&mut w, kind, [0, 115, 0], east).unwrap();
        if rider {
            fleet.board_cart(&mut w, id, 0).unwrap();
        }
        if lit {
            assert!(fleet.fuel(id, east));
        }
        fleet.crafts[0].speed = 0.4;
        fleet.tick(&mut w, &mut Machines::default(), &[[0., 115., 3.]], 1);
        let v = &fleet.crafts[0];
        assert!(
            (v.view.at[0] - 0.5 - travel).abs() < 0.00001,
            "{kind:?} wet={wet} rider={rider} lit={lit} {v:?}"
        );
        let expected = if lit {
            0.2
        } else {
            0.4 * drag * if wet { 0.95 } else { 1. }
        };
        assert!((v.speed - expected).abs() < 0.00001);
    }
}

#[test]
fn a_braking_rail_halves_before_travel_and_still_applies_drag() {
    let mut w = World::new(11);
    for x in -1..=2 {
        w.set(x, 114, 0, Block::Stone);
        w.set(x, 115, 0, Block::PoweredRail);
    }
    let mut f = Fleet::default();
    f.launch(&mut w, VehicleKind::Cart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    f.crafts[0].speed = 0.2;
    let mut m = Machines::default();
    for (i, travel) in [0.1, 0.048, 0.02304, 0.].into_iter().enumerate() {
        let start = f.crafts[0].view.at[0];
        f.tick(&mut w, &mut m, &[[0., 115., 3.]], i as u64 + 1);
        let v = &f.crafts[0];
        assert!((v.view.at[0] - start - travel).abs() < 0.00001);
        assert!((v.speed - 0.96 * travel).abs() < 0.00001);
    }
}

#[test]
fn a_cart_on_the_exit_side_is_only_a_last_resort() {
    for (occupied, boxed) in [(false, false), (true, false), (true, true)] {
        let (mut w, mut fleet) = (World::new(79), Fleet::default());
        for x in -1..=1 {
            for z in -1..=1 {
                w.set(x, 110, z, Block::Stone);
                for y in 111..=113 {
                    w.set(
                        x,
                        y,
                        z,
                        if boxed && (x != 0 || z < 0) {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
        }
        w.set(0, 111, 0, Block::ActiveActivatorRailEastWest);
        w.set(0, 111, 1, Block::RailEastWest);
        let east = [1., 0., 0.];
        let first = fleet
            .launch(&mut w, VehicleKind::Cart, [0, 111, 0], east)
            .unwrap();
        let next = fleet
            .launch(&mut w, VehicleKind::Cart, [0, 111, 1], east)
            .unwrap();
        let ticket = fleet.board_cart(&mut w, first, 0).unwrap();
        let neighbor = occupied.then(|| fleet.board_cart(&mut w, next, 0).unwrap());
        let expected = Some([0.5, 111., if boxed { 1.5 } else { -0.5 }]);
        assert_eq!(fleet.rider_exit(&mut w, ticket, east), expected);
        fleet.activators(&w, &[[0.5, 111., 0.5]]);
        assert_eq!(fleet.eject_cart(&mut w, ticket), expected);
        if let Some(other) = neighbor {
            assert_eq!(fleet.rider_view(other).unwrap().id, next);
        }
        assert!(fleet.board_cart(&mut w, first, 1).is_some());
    }
}
