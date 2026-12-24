//! 20 Hz courses using public vehicle controls and in-world switch power.
use rustcraft_voxel::{
    Block, World,
    machines::Machines,
    vehicles::{Fleet, VehicleKind},
};

fn lever(w: &mut World, m: &mut Machines, [x, y, z]: [i32; 3], powered: bool) {
    w.set(x, y - 1, z, Block::Stone);
    w.set(x, y, z, Block::Lever);
    m.edit(w, [x, y, z], [1., 0., 0.], [0, -1, 0]);
    if powered {
        assert!(m.interact(w, [x, y, z], 0));
    }
}

#[test]
fn a_rider_climbs_and_turns_smoothly_before_the_powered_activator() {
    for (powered, sign) in [(false, 1), (true, -1)] {
        let (mut w, mut m, mut fleet) = (World::new(64), Machines::default(), Fleet::default());
        // Southbound grade into a T at a column boundary.
        for z in -6..0 {
            let y = if z < -2 { 114 } else { 115 };
            w.set(16, y - 1, z, Block::Stone);
            w.set(16, y, z, Block::Rail);
        }
        for x in 9..=23 {
            for z in -1..=1 {
                w.set(x, 114, z, Block::Stone);
            }
            w.set(x, 115, 0, Block::Rail);
        }
        lever(&mut w, &mut m, [16, 115, 1], powered);
        for x in [11, 21] {
            w.set(x, 115, 0, Block::ActivatorRailEastWest);
            m.edit(&mut w, [x, 115, 0], [1., 0., 0.], [0, -1, 0]);
            lever(&mut w, &mut m, [x, 115, 1], true);
        }
        m.tick(&mut w, 0);
        assert_eq!(m.adjacent(&mut w, [16, 115, 0]) > 0, powered);
        assert!(w.get(16 + sign * 5, 115, 0).activator_powered());

        let look = [0., 0., 1.];
        let id = fleet
            .launch(&mut w, VehicleKind::Cart, [16, 114, -5], look)
            .unwrap();
        let ticket = fleet.board_cart(&mut w, id, 0).unwrap();
        let mut at = fleet.rider_view(ticket).unwrap().at;
        let mut ejected = false;
        for tick in 1..=300 {
            let feet = fleet.steer(ticket, look, true, tick).unwrap();
            fleet.tick(&mut w, &mut m, &[feet], tick);
            let cart = fleet.rider_view(ticket).unwrap();
            let [x, y, z] = cart.at;
            assert_eq!(fleet.rider_position(ticket), cart.seat(0));
            let distance = (x - at[0]).hypot(z - at[2]);
            assert!(
                distance <= 0.0501,
                "tick {tick} from {at:?} to {:?}",
                cart.at
            );
            assert!((y - at[1]).abs() <= 0.0501, "tick {tick} height {y}");
            at = cart.at;
            if let Some(exit) = fleet.eject_cart(&mut w, ticket) {
                assert_eq!(y, 115.14);
                assert_eq!(x.floor() as i32, 16 + sign * 4);
                assert_eq!(exit, [x.floor() + 0.5, 115., 0.5 + sign as f32]);
                assert!(fleet.eject_cart(&mut w, ticket).is_none());
                assert!(fleet.rider_position(ticket).is_none());
                ejected = true;
                break;
            }
        }
        assert!(ejected, "power {powered}, cart at {at:?}");
    }
}

#[test]
fn a_stalled_cart_rolls_back_on_an_ordinary_grade_but_the_brake_holds() {
    for track in [Block::Rail, Block::PoweredRail] {
        let (mut w, mut m, mut fleet) = (World::new(61), Machines::default(), Fleet::default());
        for x in -3..=1 {
            let y = 115 + i32::from(x > 0);
            w.set(x, y - 1, 0, Block::Stone);
            w.set(x, y, 0, if x == 0 { track } else { Block::Rail });
        }
        let uphill = [1., 0., 0.];
        let id = fleet
            .launch(&mut w, VehicleKind::Cart, [0, 115, 0], uphill)
            .unwrap();
        let ticket = fleet.board_cart(&mut w, id, 0).unwrap();
        for tick in 1..=20 {
            let feet = fleet.steer(ticket, uphill, tick <= 2, tick).unwrap();
            fleet.tick(&mut w, &mut m, &[feet], tick);
            let [x, y, _] = fleet.rider_view(ticket).unwrap().at;
            if track == Block::PoweredRail {
                assert_eq!(x, 0.5);
            } else if tick == 2 {
                assert!(x > 0.5);
            } else if tick == 20 {
                assert!(x < 0. && y == 115.14, "cart stopped at {x}, {y}");
            }
        }
    }
}

#[test]
fn activator_prefers_a_level_exit_before_a_step_up_to_the_right() {
    let (mut w, mut fleet) = (World::new(79), Fleet::default());
    for z in -1..=1 {
        w.set(0, 114, z, Block::Stone);
    }
    w.set(0, 115, 1, Block::Stone);
    w.set(0, 115, 0, Block::ActiveActivatorRailEastWest);
    let id = fleet
        .launch(&mut w, VehicleKind::Cart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    let ticket = fleet.board_cart(&mut w, id, 0).unwrap();
    fleet.activators(&w, &[[0.5, 115., 0.5]]);
    assert_eq!(fleet.eject_cart(&mut w, ticket), Some([0.5, 115., -0.5]));
}

#[test]
fn either_crossbar_entry_keeps_its_route_when_the_lever_flips() {
    for across_x in [false, true] {
        for selected in [-1, 1] {
            for entry in [-1, 1] {
                let (mut w, mut m, mut fleet) =
                    (World::new(64), Machines::default(), Fleet::default());
                let cell = |a, b| if across_x { [a, 115, b] } else { [b, 115, a] };
                for [x, y, z] in (-3..=3)
                    .map(|i| cell(i, 0))
                    .chain((1..=3).map(|i| cell(0, i)))
                {
                    w.set(x, y - 1, z, Block::Stone);
                    w.set(x, y, z, Block::Rail);
                }
                let switch = cell(0, -1);
                lever(&mut w, &mut m, switch, selected < 0);
                m.tick(&mut w, 0);
                let [dx, _, dz] = cell(-entry, 0);
                let look = [dx as f32, 0., dz as f32];
                let id = fleet
                    .launch(&mut w, VehicleKind::Cart, cell(entry * 2, 0), look)
                    .unwrap();
                let ticket = fleet.board_cart(&mut w, id, 0).unwrap();
                let mut at = fleet.rider_view(ticket).unwrap().at;
                let axis = if across_x { 0 } else { 2 };
                let mut flipped = false;
                for tick in 1..=68 {
                    let feet = fleet.steer(ticket, look, true, tick).unwrap();
                    fleet.tick(&mut w, &mut m, &[feet], tick);
                    let next = fleet.rider_view(ticket).unwrap().at;
                    assert!(
                        (next[0] - at[0]).hypot(next[2] - at[2]) <= 0.0501,
                        "{selected}/{entry} tick {tick} from {at:?} to {next:?}"
                    );
                    at = next;
                    if !flipped && (at[axis] - 0.5).abs() < 0.3 {
                        assert!(m.interact(&mut w, switch, tick));
                        m.tick(&mut w, tick);
                        assert_eq!(m.adjacent(&mut w, [0, 115, 0]) > 0, selected > 0);
                        flipped = true;
                    }
                }
                assert!(flipped);
                if entry == selected {
                    assert!(at[2 - axis] > 1.5, "missed stem {at:?}");
                } else {
                    assert!(
                        (at[axis] - 0.5) * selected as f32 > 1.,
                        "missed straight {at:?}"
                    );
                }
            }
        }
    }
}
