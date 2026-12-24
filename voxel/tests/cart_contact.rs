//! Cart targeting and physical contacts through the public fleet interface.
use rustcraft_voxel::{
    Block, World,
    vehicles::{Fleet, VehicleKind},
};

#[test]
fn aiming_down_an_adjacent_lane_does_not_pick_the_nearer_cart() {
    let (mut w, mut fleet) = (World::new(1), Fleet::default());
    w.set(1, 115, 0, Block::RailEastWest);
    w.set(2, 115, 1, Block::RailEastWest);
    let east = [1., 0., 0.];
    let near = fleet
        .launch(&mut w, VehicleKind::Cart, [1, 115, 0], east)
        .unwrap();
    let far = fleet
        .launch(&mut w, VehicleKind::ChestCart, [2, 115, 1], east)
        .unwrap();
    let length = 3.5_f32.hypot(1.16);
    let aim = [3.5 / length, -1.16 / length, 0.];
    let pick = |z| fleet.target([-1., 116.62, z], aim, 4.).map(|cart| cart.id);
    assert_eq!(pick(0.98), Some(near));
    assert_eq!(pick(1.), None);
    assert_eq!(pick(1.15), Some(far));
}

#[test]
fn first_cart_face_is_clipped_to_the_nearer_block_or_five_unit_reach() {
    let (mut w, mut fleet) = (World::new(11), Fleet::default());
    w.set(8, 116, 8, Block::RailNorthSouth);
    let look = [0., 0., -1.];
    let id = fleet
        .launch(&mut w, VehicleKind::ChestCart, [8, 116, 8], look)
        .unwrap();
    let pick = |z, reach| {
        fleet
            .target([8.5, 116.62, z], look, reach)
            .map(|cart| cart.id)
    };
    assert_eq!(pick(13.99, 5.), Some(id));
    assert_eq!(pick(14., 5.), None);
    for (z, blocked) in [(10, true), (7, false)] {
        w.set(8, 116, z, Block::Dispenser);
        let reach = rustcraft_voxel::player::surface_distance(
            &mut w,
            [8, 116, z],
            [8.5, 116.62, 11.5],
            look,
        )
        .unwrap();
        assert_eq!(pick(11.5, reach), (!blocked).then_some(id));
        w.set(8, 116, z, Block::Air);
    }
}

#[test]
fn a_falling_cart_cannot_occupy_a_parked_cart_or_hit_the_floor_under_it() {
    for reverse in [false, true] {
        let (mut w, mut fleet) = (World::new(1), Fleet::default());
        let mut m = rustcraft_voxel::machines::Machines::default();
        for x in 0..=8 {
            w.set(x, 114, 0, Block::Stone);
            w.set(x, 115, 0, Block::RailEastWest);
        }
        w.set(0, 119, 0, Block::Stone);
        w.set(0, 120, 0, Block::RailEastWest);
        let mut ids = [0; 2];
        for i in if reverse { [1, 0] } else { [0, 1] } {
            let kind = if i == 0 {
                VehicleKind::FurnaceCart
            } else {
                VehicleKind::ChestCart
            };
            ids[i] = fleet
                .launch(&mut w, kind, [0, 115 + i as i32 * 5, 0], [1., 0., 0.])
                .unwrap();
        }
        w.set(0, 119, 0, Block::Air);
        w.set(0, 120, 0, Block::Air);
        let pos = |f: &Fleet, id| f.views().find(|v| v.id == id).unwrap().at;
        let mut landings = 0;
        for t in 1..=28 {
            fleet.tick(&mut w, &mut m, &[[0., 115., 3.]], t);
            let [lo, hi] = ids.map(|id| pos(&fleet, id));
            assert!(hi[1] - lo[1] >= 0.6999, "{t} {lo:?} {hi:?}");
            let (_, _, _, fall) = fleet.cart_motion(ids[1]).unwrap();
            if fall > 0. {
                assert!((fall - 4.3).abs() < 0.001, "{t} {fall}");
                landings += 1;
            }
        }
        assert_eq!(landings, 1);
        assert!(fleet.fuel(ids[0], [1., 0., 0.]));
        for t in 29..=43 {
            fleet.tick(&mut w, &mut m, &[[0., 115., 3.]], t);
        }
        let [lo, hi] = ids.map(|id| pos(&fleet, id));
        assert!(lo[0] > 2.);
        assert_eq!(hi, [0.5, 115.14, 0.5]);
    }
}

#[test]
fn after_breaking_a_curves_exit_a_replacement_wall_stops_the_cart_at_its_face() {
    for (axis, sign, bend) in [
        (2, 1, Block::RailSouthWest),
        (2, -1, Block::RailNorthWest),
        (0, 1, Block::RailNorthEast),
        (0, -1, Block::RailNorthWest),
    ] {
        let (mut w, mut fleet) = (World::new(1), Fleet::default());
        let mut m = rustcraft_voxel::machines::Machines::default();
        let mut start = [0, 115, 0];
        start[2 - axis] = -2;
        let mut look = [0.; 3];
        look[2 - axis] = 1.;
        for offset in [-2, -1] {
            let mut p = start;
            p[2 - axis] = offset;
            w.set(
                p[0],
                115,
                p[2],
                if axis == 2 {
                    Block::RailEastWest
                } else {
                    Block::RailNorthSouth
                },
            );
        }
        w.set(0, 115, 0, bend);
        let mut wall = [0, 115, 0];
        wall[axis] = sign;
        w.set(wall[0], 115, wall[2], Block::Stone);
        let id = fleet
            .launch(&mut w, VehicleKind::FurnaceCart, start, look)
            .unwrap();
        assert!(fleet.fuel(id, look));
        let mut impact = false;
        for t in 1..=30 {
            fleet.tick(&mut w, &mut m, &[[0., 115., 3.]], t);
            let at = fleet.views().next().unwrap().at;
            let distance = (at[axis] - 0.5) * sign as f32;
            assert!(distance <= 0.01001, "{t} {at:?}");
            impact |= fleet.cart_motion(id).unwrap().1 >= 0.1;
        }
        assert!(impact);
        let at = fleet.views().next().unwrap().at;
        assert!(((at[axis] - 0.5) * sign as f32 - 0.01).abs() < 0.0001);
        w.set(
            wall[0],
            115,
            wall[2],
            if axis == 2 {
                Block::RailNorthSouth
            } else {
                Block::RailEastWest
            },
        );
        for t in 31..=38 {
            fleet.tick(&mut w, &mut m, &[[0., 115., 3.]], t);
        }
        let moved = fleet.views().next().unwrap().at;
        assert!((moved[axis] - 0.5) * sign as f32 > 0.49);
    }
}
