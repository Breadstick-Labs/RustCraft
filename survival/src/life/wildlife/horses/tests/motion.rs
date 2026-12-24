use super::*;

const START: Point = [8.5, 110., 8.5];

fn yard() -> World {
    let mut w = World::new(7);
    for x in 3..15 {
        for z in -9..15 {
            w.set(x, 109, z, Block::Stone);
        }
    }
    w
}

fn mounted() -> Horse {
    let mut h = tame();
    assert!(h.equip(Stack::one(329), false));
    assert!(h.board(Creature::Horse, 2, 0, false, 9));
    h
}

#[test]
fn full_charge_jump_heights_and_replay_match_at_all_seven_strengths() {
    let mut w = yard();
    for (index, height) in [1.1531, 1.7088, 2.3675, 3.1242, 3.9708, 4.9037, 5.9196]
        .into_iter()
        .enumerate()
    {
        let mut h = mounted();
        h.traits.jump = 0.4 + index as f32 / 10.;
        let mut at = START;
        let mut peak = 0f32;
        for t in 0..50 {
            h.control(2, t, 0., Some(([0.; 2], t < 10)));
            let step = h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
            assert_eq!(
                step,
                RideStep::Moving {
                    jumped: t == 10,
                    fall: 0
                }
            );
            if t == 9 {
                assert_eq!(h.charged(), 10);
                assert_eq!(at, START);
            }
            if t == 13 {
                h = save(&h);
            }
            peak = peak.max(at[1] - START[1]);
        }
        assert!(
            (peak - height).abs() < 0.0002,
            "strength {}, height {peak}",
            h.traits.jump
        );
        assert_eq!(at, START);
    }
}

#[test]
fn physical_steps_match_for_host_and_solo_at_all_paces() {
    let mut w = yard();
    for (speed, travel) in [(0.1125, 4.856625), (0.225, 9.71325), (0.3375, 14.569875)] {
        for (direction, scale) in [([0., 1.], 1.), ([0., -1.], 0.25), ([1., 1.], 1.)] {
            let mut prior = None;
            for samples in [1, 3] {
                let mut h = mounted();
                let mut at = START;
                h.traits.speed = speed;
                for t in 0..20 {
                    for _ in 0..samples {
                        h.control(2, t, 0., Some((direction, false)));
                    }
                    h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
                }
                let distance = (at[0] - START[0]).hypot(at[2] - START[2]);
                assert!((distance - travel * scale).abs() < 0.0001, "{at:?}");
                if let Some(previous) = prior {
                    assert_eq!(at, previous);
                }
                prior = Some(at);
            }
        }
    }
}

#[test]
fn stale_input_does_not_trigger_release_or_steal_a_seat() {
    let mut w = yard();
    let mut h = mounted();
    let mut at = START;
    h.control(2, 0, 0., Some(([0.; 2], true)));
    h.drive(Creature::Horse, &mut w, &mut at, 0, 0, 1.);
    assert_eq!(h.charged(), 1);
    assert_eq!(save(&h).charged(), 0);
    h.control(2, 1, 0., None);
    h.control(2, 0, 0., Some(([1.; 2], true)));
    for t in 1..9 {
        h.control(3, t, 0., Some(([1.; 2], true)));
        h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
        assert_eq!(at, START);
        assert_eq!(h.charged(), 0);
    }
    assert!(h.rider().is_none());
    assert!(h.board(Creature::Horse, 3, 10, false, 4));
    h.control(3, 10, 0., Some(([0.; 2], true)));
    h.control(3, 10, 0., Some(([0.; 2], false)));
    assert_eq!(
        h.drive(Creature::Horse, &mut w, &mut at, 10, 10, 1.),
        RideStep::Moving {
            jumped: true,
            fall: 0
        }
    );
    assert!(h.dismount(3));
    for t in 11..50 {
        h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
    }
    assert_eq!(at, START);
}

#[test]
fn steps_partial_blocks_but_never_fences_walls_or_an_occupied_headspace() {
    let mut w = yard();
    for (b, top) in [(Block::Slab, 0.5), (Block::Stone, 1.), (Block::Fence, 0.)] {
        let mut at = START;
        w.set(8, 110, 6, b);
        let mut h = mounted();
        for t in 0..4 {
            h.control(2, t, 0., Some(([0., 1.], false)));
            h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
        }
        assert_eq!(at[1], START[1] + top, "{b:?} {at:?}");
        if b == Block::Fence {
            assert!(at[2] > 7.1);
        }
    }
    w.set(8, 110, 6, Block::Air);
    for y in 110..=112 {
        for x in [7, 9] {
            w.set(x, y, 6, Block::Stone);
        }
    }
    let mut at = START;
    let mut h = mounted();
    for t in 0..10 {
        h.control(2, t, 0., Some(([0., 1.], false)));
        h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.);
    }
    assert!((at[2] - 7. - radius(false)).abs() < 0.0001);
    assert!(room_for_rider(&mut w, START));
    w.set(8, 112, 8, Block::Stone);
    assert!(!room_for_rider(&mut w, START));
}

#[test]
fn dismount_prefers_riders_right_and_checks_obstruction_and_support() {
    let mut w = yard();
    assert_eq!(exit(&mut w, START, 0.), Some([9.55, 110., 8.5]));
    for y in 110..=112 {
        w.set(9, y, 8, Block::Stone);
    }
    assert_eq!(exit(&mut w, START, 0.), Some([7.45, 110., 8.5]));
    for (x, z) in [(7, 8), (8, 9), (8, 7)] {
        for y in 110..=112 {
            w.set(x, y, z, Block::Stone);
        }
    }
    assert!(exit(&mut w, START, 0.).is_none());
}

#[test]
fn dry_fall_consumes_a_single_landing_and_deep_water_releases_the_rider() {
    let mut w = yard();
    for (height, extra) in [(7., 0), (8., 1), (11., 4)] {
        let mut h = mounted();
        let mut at = START;
        at[1] += height;
        let mut recorded = 0;
        for t in 0..45 {
            h.control(2, t, 0., Some(([0.; 2], false)));
            let RideStep::Moving { fall, .. } = h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.)
            else {
                panic!()
            };
            recorded += fall;
        }
        assert_eq!(recorded, extra);
        assert_eq!(at, START);
    }
    let mut at = START;
    let mut h = mounted();
    w.set(8, 110, 8, Block::Water);
    h.drive(Creature::Horse, &mut w, &mut at, 0, 0, 1.);
    assert!(at[1] > 110.);
    w.set(8, 111, 8, Block::Water);
    assert_eq!(
        h.drive(Creature::Horse, &mut w, &mut at, 1, 0, 1.),
        RideStep::Submerged
    );
    assert!(h.rider().is_none());
}

#[test]
fn diagonal_input_cannot_climb_two_blocks_in_a_single_tick() {
    let mut w = yard();
    let mut at = [8.25, 110., 8.75];
    let mut h = mounted();
    for (x, y, z) in [(9, 110, 8), (9, 110, 7), (9, 111, 7)] {
        w.set(x, y, z, Block::Stone);
    }
    h.control(2, 0, std::f32::consts::FRAC_PI_4, Some(([0., 1.], false)));
    h.drive(Creature::Horse, &mut w, &mut at, 0, 0, 1.);
    assert_eq!(at[1], 111.);
    assert!(at[2] >= 8. + radius(false));
}

#[test]
fn deep_water_also_ejects_an_unsaddled_rider() {
    let mut w = yard();
    let mut at = START;
    let mut h = tame();
    assert!(h.board(Creature::Horse, 2, 0, false, 7));
    w.set(8, 110, 8, Block::Water);
    w.set(8, 111, 8, Block::Water);
    assert_eq!(
        h.drive(Creature::Horse, &mut w, &mut at, 1, 1, 1.),
        RideStep::Submerged
    );
    assert_eq!(h.rider(), None);
}

#[test]
fn honey_cushions_a_mount_and_slows_its_next_stride() {
    let mut w = yard();
    for x in 6..11 {
        for z in 6..11 {
            w.set(x, 109, z, Block::HoneyBlock);
        }
    }
    let mut h = mounted();
    h.traits.speed = 0.225;
    let mut at = START;
    at[1] += 12.;
    let mut damage = 0;
    for t in 0..50 {
        h.control(2, t, 0., Some(([0.; 2], false)));
        let RideStep::Moving { fall, .. } = h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.)
        else {
            panic!("unexpected dismount")
        };
        damage += fall;
    }
    assert_eq!(at[1], 109.9375);
    assert_eq!(damage, 1);
    h.control(2, 50, 0., Some(([0., 1.], false)));
    h.drive(Creature::Horse, &mut w, &mut at, 50, 50, 1.);
    assert!(((at[2] - START[2]).abs() - 9.71325 * 0.4 / 20.).abs() < 0.0001);
}

#[test]
fn hay_bale_cushions_a_mount_without_slowing_its_next_stride() {
    let mut w = yard();
    w.set(8, 109, 8, Block::HayBlockZ);
    let mut h = mounted();
    let mut at = START;
    at[1] += 12.;
    let mut damage = 0;
    for t in 0..50 {
        h.control(2, t, 0., Some(([0.; 2], false)));
        let RideStep::Moving { fall, .. } = h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.)
        else {
            panic!("unexpected dismount")
        };
        damage += fall;
    }
    assert_eq!(at, START);
    assert_eq!(damage, 1);
    h.control(2, 50, 0., Some(([0., 1.], false)));
    h.drive(Creature::Horse, &mut w, &mut at, 50, 50, 1.);
    assert!(((at[2] - START[2]).abs() - 9.71325 / 20.).abs() < 0.0001);
}

#[test]
fn hay_bale_supports_the_whole_mount_at_a_ledge() {
    let mut w = World::new(7);
    // The horse reaches the ledge half a block beyond its center.
    // A player at the same position would miss the ledge entirely.
    for (ledge, center, expected) in [
        (Block::Stone, Block::Air, 5),
        (Block::HayBlockX, Block::Air, 1),
        (Block::HayBlockX, Block::Stone, 5),
        (Block::Stone, Block::HayBlock, 1),
    ] {
        w.set(8, 109, 8, ledge);
        w.set(9, 109, 8, center);
        let mut h = mounted();
        let mut at = [9.5, 122., 8.5];
        let mut damage = 0;
        for t in 0..50 {
            h.control(2, t, 0., Some(([0.; 2], false)));
            let RideStep::Moving { fall, .. } = h.drive(Creature::Horse, &mut w, &mut at, t, t, 1.)
            else {
                panic!("unexpected dismount")
            };
            damage += fall;
        }
        assert_eq!(at[1], 110.);
        assert_eq!(damage, expected, "{ledge:?} {center:?}");
    }
}
