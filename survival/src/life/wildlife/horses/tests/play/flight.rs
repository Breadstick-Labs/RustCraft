use super::*;
use Creature::HappyGhast;
use std::f32::consts::{FRAC_PI_2, PI};

fn hall() -> (Life, World, u64, [Explorer; 5]) {
    let (mut l, mut w, _) = yard();
    l.entity(PLACE, Body::Creature(HappyGhast), 20);
    let mut visitors: [Explorer; 5] = std::array::from_fn(|i| Explorer {
        owner: 8 - i as u64,
        ..Default::default()
    });
    visitors[0].pack.items.belt[0] = Some(Stack::one(708));
    assert!(use_hand(&mut l, &mut w, &mut visitors[0]).is_none());
    assert!(visitors[0].pack.items.belt[0].is_none());
    let id = l.next_id;
    (l, w, id, visitors)
}

fn use_hand(l: &mut Life, w: &mut World, a: &mut Explorer) -> Option<Point> {
    l.act(w, a, aim(FEET, PLACE), false, Some(Command::Use))
        .teleport
}

fn close(a: Point, b: Point) {
    assert!(
        a.into_iter().zip(b).all(|(a, b)| (a - b).abs() < 0.0001),
        "{a:?} {b:?}"
    );
}

#[test]
fn four_seats_in_join_order_reload_promote_and_reject_the_fifth() {
    let (mut l, mut w, id, mut visitors) = hall();
    let seats = [
        [0.5, 113., -2.2],
        [2.2, 113., -0.5],
        [0.5, 113., 1.2],
        [-1.2, 113., -0.5],
    ];
    for (a, seat) in visitors.iter_mut().zip(seats) {
        close(use_hand(&mut l, &mut w, a).expect("seat"), seat);
        assert_eq!(a.mount, Some(Ride::Horse(id)));
    }
    assert!(use_hand(&mut l, &mut w, &mut visitors[4]).is_none());
    visitors[4].pack.items.belt[0] = Some(Stack::one(359));
    assert!(use_hand(&mut l, &mut w, &mut visitors[4]).is_none());
    assert_eq!(visitors[4].pack.items.belt[0], Some(Stack::one(359)));
    assert_eq!(l.horse_tack(id).unwrap().harness(), Some(0));
    (l, _) = checkpoint(&l, &visitors[0]);
    assert!(l.valid_horses());
    for (i, a) in visitors.iter().enumerate() {
        let visible = l.visible(FEET);
        let peers = visitors.iter().filter(|b| b.owner != a.owner);
        let view = l.horse_view(FEET, &visible, a, peers);
        assert!(view.valid(&visible, a, 4));
        assert_eq!(view.rear.len(), 3);
        let indices = (0..4)
            .map(|j| if i == j { 0 } else { j + usize::from(i > j) })
            .collect::<Vec<_>>();
        assert_eq!(view.animal(id).unwrap().rider, Some(indices[0] as u8));
        for ((mount, peer), expected) in view.rear.iter().zip(&indices[1..]) {
            assert_eq!((*mount, *peer), (id, *expected as u8));
        }
    }
    for i in [2, 0, 3, 1] {
        let out = l.act(
            &mut w,
            &mut visitors[i],
            aim(FEET, PLACE),
            false,
            Some(Command::Dismount),
        );
        close(out.teleport.expect("exit"), [0.5, 113., -0.5]);
        assert!(visitors[i].mount.is_none());
        for (a, seat) in visitors.iter().filter(|a| a.mount.is_some()).zip(seats) {
            close(l.follow_horse(id, a.owner).unwrap(), seat);
        }
        assert!(l.valid_horses());
    }
    use_hand(&mut l, &mut w, &mut visitors[4]);
    assert_eq!(drops(&l, Stack::one(708)), 1);
}

#[test]
fn flight_responds_only_to_the_driver_and_preserves_inertia_across_restart() {
    let trace = |samples: usize, save: bool| {
        let (mut l, mut w, id, mut visitors) = hall();
        let mut players = [Player::new(25), Player::new(25)];
        for (p, a) in players.iter_mut().zip(&mut visitors) {
            p.relocate(use_hand(&mut l, &mut w, a).expect("seat"));
        }
        let mut trace = vec![];
        for t in 0..60 {
            for (i, (p, a)) in players.iter_mut().zip(&visitors).enumerate() {
                p.pitch = if i == 1 || t >= 45 { -FRAC_PI_2 } else { 0. };
                p.yaw = if i == 1 {
                    PI
                } else if t >= 34 {
                    FRAC_PI_2
                } else {
                    0.
                };
                let jump = i == 1 || (25..30).contains(&t);
                let walk = if i == 1 {
                    [1., -1.]
                } else if t < 2 {
                    [0., 0.]
                } else {
                    [0., 1.]
                };
                for _ in 0..samples {
                    l.control_horse(a, p, Some((walk, jump)));
                }
            }
            l.tick_players(&mut w, visitors.iter().zip(&players));
            for (p, a) in players.iter_mut().zip(&visitors) {
                p.relocate(l.follow_horse(id, a.owner).unwrap());
            }
            trace.push(entity(&l, id).at);
            assert_eq!(l.horses[&id].charged(), 0);
            if save && (t % 4 == 0) {
                (l, _) = checkpoint(&l, &visitors[0]);
                assert!(l.valid_horses());
            }
        }
        trace
    };
    let trace1 = trace(1, false);
    assert_eq!(trace1, trace(3, true));
    assert_eq!(trace1[1], PLACE);
    close(trace1[2], [0.5, 109., -0.51625]);
    assert!(trace1[28][1] > PLACE[1]);
    assert!(trace1[43][0] > PLACE[0]);
    assert!(trace1[59][1] < trace1[43][1]);
}

#[test]
fn flight_rejects_obstructed_boarding_and_clips_walls_without_loading() {
    let (mut l, mut w, id, mut visitors) = hall();
    // Keep unrelated 40-tick weather probes inside the existing columns.
    l.time = 280;
    w.set(0, 114, -3, Block::Stone);
    assert!(use_hand(&mut l, &mut w, &mut visitors[0]).is_none());
    w.set(0, 114, -3, Block::Air);
    let mut p = Player::new(25);
    p.relocate(use_hand(&mut l, &mut w, &mut visitors[0]).expect("clear"));
    p.yaw = 0.;
    w.set(0, 111, -5, Block::Stone);
    for t in 0..290 {
        if t == 60 {
            assert!(entity(&l, id).at[2] < -1.9);
            w.set(0, 111, -5, Block::Air);
        }
        l.control_horse(&visitors[0], &p, Some(([0., 1.], false)));
        l.tick_players(&mut w, [(&visitors[0], &p)]);
        p.relocate(l.follow_horse(id, visitors[0].owner).unwrap());
        assert!(entity(&l, id).at[2] >= if t < 60 { -2. } else { -30. });
    }
    assert!(entity(&l, id).at[2] < -29.5);
    assert!(w.loaded_block([0, 109, -33]).is_none());
    assert!(w.loaded_block([-1, 109, -33]).is_none());
    for x in [-1, 0] {
        w.install(
            rustcraft_voxel::ChunkPos { x, z: -3 },
            rustcraft_voxel::Column::empty_for(w.generator()),
        );
    }
    for _ in 0..12 {
        l.control_horse(&visitors[0], &p, Some(([0., 1.], false)));
        l.tick_players(&mut w, [(&visitors[0], &p)]);
        p.relocate(l.follow_horse(id, visitors[0].owner).unwrap());
    }
    assert!(entity(&l, id).at[2] < -30.5);
}

#[test]
fn the_deck_must_stay_clear_during_stationary_and_moving_turns() {
    for walk in [[0., 0.], [0., 1.]] {
        let (mut l, mut w, id, mut visitors) = hall();
        let mut driver = Player::new(25);
        let start = use_hand(&mut l, &mut w, &mut visitors[0]).unwrap();
        driver.relocate(start);
        driver.yaw = FRAC_PI_2;
        w.set(3, 114, -1, Block::Stone);
        visitors[4].pack.items.belt[0] = Some(Stack::one(1));
        let place = Aim {
            feet: [1.2, 113., -0.5],
            direction: [1., 0., 0.],
            slot: 0,
            hit: Some(([3, 114, -1], [2, 114, -1])),
            can_place: true,
        };
        l.act(&mut w, &mut visitors[4], place, false, Some(Command::Use));
        assert_eq!(visitors[4].pack.items.belt[0], None);
        assert_eq!(w.loaded_block([2, 114, -1]), Some(Block::Stone));
        for t in 0..90 {
            if t == 45 {
                w.set(2, 114, -1, Block::Air);
            }
            l.control_horse(&visitors[0], &driver, Some((walk, false)));
            l.tick_players(&mut w, [(&visitors[0], &driver)]);
            driver.relocate(l.follow_horse(id, visitors[0].owner).unwrap());
            if t < 45 {
                close(driver.feet, start);
            }
            if t % 3 == 0 {
                (l, _) = checkpoint(&l, &visitors[0]);
            }
        }
        assert!(driver.feet[0] > 2.);
        assert_eq!(entity(&l, id).at != PLACE, walk[1] > 0.);
    }
}

#[test]
fn a_turn_stops_without_loading_an_absent_corner_of_the_deck() {
    let (mut l, mut w, id, mut visitors) = hall();
    let mut driver = Player::new(25);
    let start = use_hand(&mut l, &mut w, &mut visitors[0]).unwrap();
    driver.relocate(start);
    driver.yaw = -FRAC_PI_2;
    let corner = rustcraft_voxel::ChunkPos { x: -1, z: -1 };
    w.unload(corner);
    l.control_horse(&visitors[0], &driver, Some(([0., 0.], false)));
    // Isolate the movement sweep from world simulation around the player.
    let mut at = PLACE;
    let horse = l.horses.get_mut(&id).unwrap();
    assert_eq!(
        horse.drive_flight(
            &mut w,
            &mut at,
            l.time + 1,
            &[crate::life::wildlife::Observer::new(&visitors[0], &driver)],
        ),
        Some(false)
    );
    close(at, PLACE);
    close(l.follow_horse(id, visitors[0].owner).unwrap(), start);
    assert!(w.loaded(corner).is_none());
}

#[test]
fn a_block_placed_at_any_departing_seat_preserves_all_remaining_offsets() {
    for (i, direction) in [[0., 0., -1.], [1., 0., 0.], [0., 0., 1.]]
        .into_iter()
        .enumerate()
    {
        for immediate in [true, false] {
            let (mut l, mut w, id, mut visitors) = hall();
            let seats = [0, 1, 2, 3].map(|n| use_hand(&mut l, &mut w, &mut visitors[n]).unwrap());
            let [x, y, z] = seats[i].map(|x| x.floor() as i32);
            let point = [x, y + 1, z];
            let support = [x + direction[0] as i32, y + 1, z + direction[2] as i32];
            w.set(support[0], support[1], support[2], Block::Stone);
            visitors[4].pack.items.belt[0] = Some(Stack::one(1));
            let place = Aim {
                feet: [0.5, 113., -0.5],
                direction,
                slot: 0,
                hit: Some((support, point)),
                can_place: true,
            };
            l.act(&mut w, &mut visitors[4], place, false, Some(Command::Use));
            assert_eq!(w.loaded_block(point), Some(Block::Stone));
            assert_eq!(visitors[4].pack.items.belt[0], None);
            if immediate {
                l.depart_in(&mut w, &mut visitors[i], seats[i]);
            }
            for tick in 0..=7 {
                (l, _) = checkpoint(&l, &visitors[i + 1]);
                assert_eq!(
                    l.horses[&id].riders().iter().flatten().count(),
                    if immediate || tick >= 6 { 3 } else { 4 }
                );
                for n in (0..4).filter(|n| *n != i) {
                    close(l.follow_horse(id, visitors[n].owner).unwrap(), seats[n]);
                }
                l.tick(&mut w, &[FEET]);
            }
            w.set(x, y + 1, z, Block::Air);
            l.tick(&mut w, &[FEET]);
            close(l.follow_horse(id, visitors[i + 1].owner).unwrap(), seats[i]);
        }
    }
}

#[test]
fn promotion_preserves_safe_offsets_until_an_obstructed_deck_reopens() {
    for how in ["dismount", "leave", "expiry", "forced"] {
        let (mut l, mut w, id, mut visitors) = hall();
        let seats = [0, 1, 2, 3].map(|i| use_hand(&mut l, &mut w, &mut visitors[i]).unwrap());
        // A piston fills the departing driver's head space. Nobody should
        // be shifted forward just because the controls change hands.
        w.set(0, 114, -3, Block::Stone);
        let a = &mut visitors[0];
        match how {
            "dismount" => {
                let out = l.act(&mut w, a, aim(FEET, PLACE), false, Some(Command::Dismount));
                close(out.teleport.unwrap(), [0.5, 113., -0.5]);
            }
            "leave" => l.depart_in(&mut w, a, seats[0]),
            "forced" => l.release_ride_in(&mut w, a.mount.take().unwrap(), a.owner),
            _ => {
                for _ in 0..6 {
                    for a in &visitors[1..4] {
                        l.follow_horse(id, a.owner).unwrap();
                    }
                    l.tick(&mut w, &[FEET]);
                }
            }
        }
        assert_eq!(l.horses[&id].rider(), Some(7));
        for invalid in [0, 3, 7, 15, 22] {
            let mut encoded = serde_json::to_value(&l.horses[&id]).unwrap();
            encoded["motion"]["flight"]["occupied"] = invalid.into();
            let bad: Horse = serde_json::from_value(encoded).unwrap();
            assert!(!bad.valid_seats());
        }
        for _ in 0..16 {
            for i in 1..4 {
                close(l.follow_horse(id, visitors[i].owner).unwrap(), seats[i]);
            }
            (l, _) = checkpoint(&l, &visitors[1]);
            l.tick(&mut w, &[FEET]);
        }
        assert!(use_hand(&mut l, &mut w, &mut visitors[4]).is_none());
        l.release_ride_in(&mut w, visitors[2].mount.take().unwrap(), visitors[2].owner);
        (l, _) = checkpoint(&l, &visitors[1]);
        for i in [1, 3] {
            close(l.follow_horse(id, visitors[i].owner).unwrap(), seats[i]);
        }
        w.set(0, 114, -3, Block::Air);
        l.tick(&mut w, &[FEET]);
        for (i, seat) in [1, 3].into_iter().zip(seats) {
            close(l.follow_horse(id, visitors[i].owner).unwrap(), seat);
        }
        close(
            use_hand(&mut l, &mut w, &mut visitors[4]).unwrap(),
            seats[2],
        );
    }
}

#[test]
fn missing_rider_expires_and_a_hole_duplicate_or_unharnessed_save_cannot_reopen() {
    let (mut l, mut w, id, mut visitors) = hall();
    for a in &mut visitors[..4] {
        assert!(use_hand(&mut l, &mut w, a).is_some());
    }
    for fault in 0..4 {
        let (mut bad, _) = checkpoint(&l, &visitors[0]);
        let h = bad.horses.get_mut(&id).unwrap();
        match fault {
            0 => h.rear = None,
            1 => h.extra[0] = h.seat,
            2 => h.extra[0] = None,
            _ => h.tack.armor = None,
        }
        assert!(!bad.valid_horses());
        assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    for _ in 0..6 {
        for a in &visitors[1..4] {
            l.follow_horse(id, a.owner).unwrap();
        }
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(l.horses[&id].riders(), [Some(7), Some(6), Some(5), None]);
    assert_eq!(l.follow_horse(id, 8), None);
    assert!(l.valid_horses());
}
