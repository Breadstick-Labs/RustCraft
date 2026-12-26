use super::*;
use Creature::*;

const SKY: [f32; 3] = [3.5, 109., 0.5];

fn rig(kind: VehicleKind) -> (Life, World, Explorer) {
    let (mut l, mut w, mut a) = paddock();
    for x in -3..=3 {
        for z in -6..=1 {
            for y in 109..=124 {
                w.set(x, y, z, Block::Air);
            }
            w.set(x, 108, z, Block::PackedIce);
        }
    }
    l.fleet
        .launch(&mut w, kind, [0, 108, -3], [0., 0., -1.])
        .unwrap();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    let mut p = Player::new(w.seed());
    p.relocate(FEET);
    p.sneaking = true;
    l.act_from(
        &mut w,
        &mut a,
        at(FEET, SKY),
        false,
        Some(Command::Use),
        Some(&p),
    );
    assert_eq!(ropes(&l, &a, FEET).len(), 4);
    l.entities[0].at = [COW[0], 118., COW[2]];
    (l, w, a)
}

fn advance(l: &mut Life, w: &mut World, ticks: usize) {
    // A passenger standing on the carrier's back holds the ghast steady.
    for _ in 0..ticks {
        l.tick(w, &[[COW[0], 122., COW[2]]]);
    }
}

#[test]
fn a_boat_ascends_with_its_freight_then_lands_after_the_ropes_are_cut() {
    for kind in [
        VehicleKind::Boat,
        VehicleKind::WoodBoat(632),
        VehicleKind::ChestBoat(621),
    ] {
        let (mut l, mut w, mut a) = rig(kind);
        let id = l.fleet.views().next().unwrap().id;
        if kind.has_storage() {
            *l.fleet.window_slot(id, 26).unwrap() = (263, 0, 7);
        }
        advance(&mut l, &mut w, 4);
        l = save(&l);
        advance(&mut l, &mut w, 12);
        let v = l.fleet.views().next().unwrap();
        assert_eq!(v.id, id);
        assert!((v.at[1] - 112.).abs() < 0.01, "{v:?}");
        assert_eq!(ropes(&l, &a, FEET).len(), 4);
        a.pack.items.belt[0] = Some(Stack::one(359));
        l.act(&mut w, &mut a, at(FEET, v.at), false, Some(Command::Use));
        assert!(ropes(&l, &a, FEET).is_empty());
        assert_eq!(drops(&l), 1);
        l = save(&l);
        advance(&mut l, &mut w, 2);
        let descending = l.fleet.views().next().unwrap().at[1];
        assert!(descending > 109. && descending < 112.);
        l = save(&l);
        advance(&mut l, &mut w, 16);
        let landed = l.fleet.views().next().unwrap();
        assert_eq!(landed.id, id);
        assert!((landed.at[1] - 109.).abs() < 0.001, "{landed:?}");
        if kind.has_storage() {
            assert_eq!(l.fleet.vehicle_chest_slots(id).unwrap()[26], (263, 0, 7));
        }
    }
}

#[test]
fn a_pilot_keeps_the_boat_on_the_surface() {
    let (mut l, mut w, _) = rig(VehicleKind::Boat);
    let id = l.fleet.views().next().unwrap().id;
    let (ticket, _) = l.fleet.board_boat(&mut w, id, l.time).unwrap();
    for _ in 0..4 {
        l = save(&l);
        advance(&mut l, &mut w, 1);
        assert!(l.fleet.rider_position(ticket).is_some());
        assert_eq!(l.fleet.views().next().unwrap().at[1], 109.);
    }
    l.fleet.dismount(ticket);
    advance(&mut l, &mut w, 3);
    assert!(l.fleet.views().next().unwrap().at[1] > 109.5);
}

#[test]
fn a_blocked_boat_stays_put_until_space_opens() {
    let (mut l, mut w, _) = rig(VehicleKind::Boat);
    w.set(0, 110, -3, Block::Stone);
    advance(&mut l, &mut w, 10);
    let blocked = l.fleet.views().next().unwrap();
    assert!((109.0..109.56).contains(&blocked.at[1]), "{blocked:?}");
    w.set(0, 110, -3, Block::Air);
    advance(&mut l, &mut w, 12);
    assert!(l.fleet.views().next().unwrap().at[1] > 110.9);
}

#[test]
fn a_snapped_boat_sets_down_on_the_waterline_once() {
    let (mut l, mut w, a) = rig(VehicleKind::ChestBoat(621));
    advance(&mut l, &mut w, 12);
    assert!(l.fleet.views().next().unwrap().at[1] > 110.9);
    w.set(0, 108, -3, Block::Water);
    l.entities[0].at[1] += 5.;
    advance(&mut l, &mut w, 24);
    assert!(ropes(&l, &a, FEET).is_empty());
    assert_eq!(drops(&l), 1);
    let landed = l.fleet.views().next().unwrap();
    assert!(
        (landed.at[1] - (w.water_surface([0.5, 108., -2.5]) - 0.04)).abs() < 0.001,
        "{landed:?}"
    );
}
#[test]
fn both_seats_follow_the_lift_and_the_rear_cannot_cross_a_low_beam() {
    for n in [1, 2] {
        let (mut l, mut w, _) = rig(VehicleKind::Boat);
        l.entities[0].at = SKY;
        for kind in [Pig, Cow].into_iter().take(n) {
            l.entity(COW, Body::Creature(kind), 10);
            l.tick(&mut w, &[[SKY[0], 113., SKY[2]]]);
        }
        l.entities[0].at = [COW[0], 118., COW[2]];
        // Only the back seat sweeps the next cell to the south.
        w.set(0, 112, -2, Block::Stone);
        l = save(&l);
        advance(&mut l, &mut w, 14);
        let v = l.fleet.views().next().unwrap();
        assert_eq!(v.at[1] > 111.9, n == 1, "{n} {v:?}");
        assert!(l.fleet.board(v.id, l.time).is_none());
        for i in 0..n {
            assert_eq!(l.entities[i + 1].at, v.seat(i).unwrap());
        }
        w.set(0, 112, -2, Block::Air);
        l = save(&l);
        l.entities[0].at[0] += 1.5;
        advance(&mut l, &mut w, 16);
        let moved = l.fleet.views().next().unwrap();
        assert_eq!(moved.at, [2., 112., COW[2]]);
        for i in 0..n {
            assert_eq!(l.entities[i + 1].at, moved.seat(i).unwrap());
        }
    }
}

#[test]
fn suspended_boats_wait_for_loaded_clearance_and_reject_bad_save_ids() {
    use rustcraft_voxel::{ChunkPos, machines::Machines, vehicles::Fleet};
    let (mut l, mut w, _) = rig(VehicleKind::Boat);
    let id = l.fleet.views().next().unwrap().id;
    assert!(
        serde_json::to_value(&l.fleet)
            .unwrap()
            .get("aloft")
            .is_none()
    );
    advance(&mut l, &mut w, 12);
    let mut value = serde_json::to_value(&l.fleet).unwrap();
    assert_eq!(value["aloft"], serde_json::json!([id]));
    for ids in [vec![0], vec![id, id], vec![id + 1]] {
        value["aloft"] = serde_json::json!(ids);
        assert!(serde_json::from_value::<Fleet>(value.clone()).is_err());
    }
    let next = ChunkPos { x: -1, z: -1 };
    w.unload(next);
    let mut m = Machines::default();
    for tick in 1..=6 {
        l.fleet
            .suspend(id, [-1., 118., COW[2]], |_| true, |_| false);
        l.fleet.tick(&mut w, &mut m, &[FEET], tick);
        assert!(w.loaded(next).is_none());
        assert_eq!(l.fleet.views().next().unwrap().at, [0.5, 112., COW[2]]);
    }
    w.get(-1, 112, -3);
    l.fleet
        .suspend(id, [-1., 118., COW[2]], |_| true, |_| false);
    l.fleet.tick(&mut w, &mut m, &[FEET], 7);
    assert!(l.fleet.views().next().unwrap().at[0] < 0.5);
    let start = l.fleet.views().next().unwrap().at;
    w.unload(next);
    for tick in 8..=10 {
        l = save(&l);
        l.fleet.tick(&mut w, &mut m, &[FEET], tick);
        assert_eq!(l.fleet.views().next().unwrap().at, start);
        assert!(w.loaded(next).is_none());
    }
    w.get(-1, 112, -3);
    l.fleet.tick(&mut w, &mut m, &[FEET], 11);
    assert!(l.fleet.views().next().unwrap().at[1] < 112.);
}

#[test]
fn a_lost_chest_boat_releases_its_slot_custody_in_the_void() {
    use rustcraft_survival::travel::Dimension;
    let (mut l, mut w, a) = rig(VehicleKind::ChestBoat(621));
    let id = l.fleet.views().next().unwrap().id;
    *l.fleet.window_slot(id, 0).unwrap() = (264, 0, 3);
    advance(&mut l, &mut w, 6);
    let mut save = serde_json::to_value(&l).unwrap();
    save["fleet"]["crafts"][0]["view"]["at"][1] = serde_json::json!(w.min_y() - 65);
    let mut l: Life = serde_json::from_value(save).unwrap();
    advance(&mut l, &mut w, 2);
    assert!(l.fleet.views().next().is_none());
    assert!(l.fleet.stored_stacks().next().is_none());
    assert!(
        !l.entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(Stack { id: 264 | 621, .. })))
    );
    Life::check_custody([(Dimension::Overworld, &l)].into_iter(), [&a].into_iter()).unwrap();
}

#[test]
fn a_lower_boat_only_blocks_a_fall_while_it_is_there() {
    let (mut l, mut w, mut a) = rig(VehicleKind::Boat);
    advance(&mut l, &mut w, 14);
    let upper = l.fleet.views().next().unwrap();
    let lower = l
        .fleet
        .launch(&mut w, VehicleKind::Boat, [0, 108, -3], [0., 0., -1.])
        .unwrap();
    a.pack.items.belt[0] = Some(Stack::one(359));
    l.act(
        &mut w,
        &mut a,
        at(FEET, upper.at),
        false,
        Some(Command::Use),
    );
    advance(&mut l, &mut w, 10);
    assert!((l.fleet.views().next().unwrap().at[1] - 110.).abs() < 0.001);
    l = save(&l);
    l.fleet.break_vehicle(lower);
    advance(&mut l, &mut w, 10);
    assert_eq!(l.fleet.views().next().unwrap().at, COW);
}

#[test]
fn a_temporary_block_cannot_cancel_a_saved_descent() {
    for kind in [VehicleKind::Boat, VehicleKind::ChestBoat(621)] {
        // At y112 the block is inside the hull. At y111 the boat
        // rests on a platform until it disappears after reload.
        for (obstruction, block) in [
            (None, Block::Air),
            (Some(112), Block::Stone),
            (Some(111), Block::Stone),
            (Some(111), Block::Ice),
            (Some(111), Block::PackedIce),
            (Some(111), Block::BlueIce),
            (Some(111), Block::FrostedIce),
        ] {
            let (mut l, mut w, mut a) = rig(kind);
            let id = l.fleet.views().next().unwrap().id;
            if kind.has_storage() {
                *l.fleet.window_slot(id, 5).unwrap() = (263, 0, 7);
            }
            advance(&mut l, &mut w, 14);
            let v = l.fleet.views().next().unwrap();
            assert_eq!(v.at[1], 112.);
            a.pack.items.belt[0] = Some(Stack::one(359));
            l.act(&mut w, &mut a, at(FEET, v.at), false, Some(Command::Use));
            if let Some(y) = obstruction {
                w.set(0, y, -3, block);
            }
            advance(&mut l, &mut w, 1);
            if let Some(y) = obstruction {
                l = save(&l);
                assert_eq!(l.fleet.views().next().unwrap().at[1], 112.);
                if block.ice_friction().is_some() {
                    // The hull on intact ice has really landed.
                    let (ticket, _) = l.fleet.board_boat(&mut w, id, l.time).unwrap();
                    l.fleet.dismount(ticket);
                }
                w.set(0, y, -3, Block::Air);
            }
            l = save(&l);
            advance(&mut l, &mut w, 14);
            let landed = l.fleet.views().next().unwrap();
            assert_eq!(landed.at, COW, "{kind:?} {obstruction:?} {block:?}");
            assert_eq!(landed.id, id);
            assert_eq!(drops(&l), 1);
            if kind.has_storage() {
                assert_eq!(l.fleet.vehicle_chest_slots(id).unwrap()[5], (263, 0, 7));
            }
            assert!(l.fleet.board_boat(&mut w, id, l.time).is_some());
        }
    }
}

#[test]
fn ice_tracks_still_support_launch_boarding_and_steering() {
    let (_, mut w, _) = paddock();
    for floor in [Block::Ice, Block::PackedIce, Block::BlueIce] {
        for z in -5..=0 {
            w.set(0, 108, z, floor);
            for y in 109..=113 {
                w.set(0, y, z, Block::Air);
            }
        }
        let mut l = Life::default();
        let launched = l
            .fleet
            .launch(&mut w, VehicleKind::Boat, [0, 108, -3], [0., 0., -1.]);
        if floor == Block::Ice {
            assert!(launched.is_none());
            continue;
        }
        let id = launched.unwrap();
        let (ticket, _) = l.fleet.board_boat(&mut w, id, l.time).unwrap();
        l = save(&l);
        for _ in 0..4 {
            l.fleet.control_boat(ticket, [0., 1.], l.time);
            advance(&mut l, &mut w, 1);
        }
        let view = l.fleet.views().next().unwrap();
        assert_eq!(view.at[1], 109.);
        assert!(view.at[2] < COW[2] - 0.25);
        assert!(l.fleet.rider_position(ticket).is_some());
    }
}
