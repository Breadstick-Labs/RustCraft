use super::*;
use rustcraft_voxel::water::corners;

#[test]
fn each_channel_step_has_its_own_tick_amount_and_slope() {
    for (g, source, delay, reach) in LIQUIDS {
        let mut b = Basin::new(g);
        b.channel(0, 10);
        b.pour([0, 110, 0], source);
        for t in 1..=delay * (reach + 2) as u64 {
            b.step(1);
            for x in 0..=reach + 1 {
                let flow = b.world.get(x, 110, 0).fluid();
                let expected = x <= reach && t >= x as u64 * delay;
                assert_eq!(flow.is_some(), expected, "{source:?} {g:?} x={x} t={t}");
                if let Some(f) = flow {
                    assert_eq!(f.kind, source.fluid().unwrap().kind);
                    assert_eq!(f.amount(), 8 - x as u8 * if reach == 3 { 2 } else { 1 });
                    assert!(!f.is_falling());
                    assert_eq!(f.is_source(), x == 0);
                }
            }
        }
        let mut edge = rustcraft_voxel::water::SOURCE_HEIGHT;
        for x in 1..=reach {
            let h = corners([x, 110, 0], |p| b.world.loaded_block(p).unwrap());
            assert_eq!([h[0], h[1]], [edge; 2]);
            assert_eq!(h[2], h[3]);
            assert!(h[2] < edge && h[2] > 0., "{g:?} x={x} {h:?}");
            edge = h[2];
        }
    }
}

#[test]
fn sealed_corners_stay_dry_until_one_face_opens() {
    for (g, source, delay, _) in LIQUIDS {
        let mut b = Basin::new(g);
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            b.world.set(x, 110, z, Stone);
        }
        b.pour([0, 110, 0], source);
        b.step(4 * delay);
        for x in [-1, 1] {
            for z in [-1, 1] {
                assert_eq!(b.world.get(x, 110, z), Air);
            }
        }
        b.edit([1, 110, 0], Air);
        b.step(delay);
        for x in -1..=1 {
            for z in [-1, 1] {
                assert_eq!(b.world.get(x, 110, z), if x == 0 { Stone } else { Air });
            }
        }
        assert!(b.world.get(1, 110, 0).is_fluid());
        assert_eq!(b.world.get(-1, 110, 0), Stone);
    }
}

#[test]
fn first_wave_under_a_ceiling_uses_only_the_shaft() {
    for (g, source, delay, _) in LIQUIDS {
        let mut b = Basin::new(g);
        b.world.set(0, 114, 0, Stone);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(if source == Water { 326 } else { 327 }));
        b.life.act(
            &mut b.world,
            &mut a,
            Aim {
                feet: [0.5, 110., 0.5],
                direction: [0., 1., 0.],
                slot: 0,
                hit: Some(([0, 114, 0], [0, 113, 0])),
                can_place: true,
            },
            false,
            Some(Command::Use),
        );
        assert_eq!(b.world.get(0, 113, 0), source);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        b.step(delay - 1);
        assert_eq!(b.world.get(0, 112, 0), Air);
        b.step(1);
        assert!(b.world.get(0, 112, 0).fluid().unwrap().is_falling());
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            assert_eq!(b.world.get(x, 113, z), Air);
        }
    }
}

#[test]
fn the_foot_of_a_three_block_drop_starts_with_full_supply() {
    for (g, source, delay, reach) in LIQUIDS {
        let mut b = Basin::new(g);
        b.channel(0, 12);
        for x in 1..=12 {
            b.world.set(x, 106, 0, Stone);
            for y in 107..110 {
                b.world.set(x, y, 0, if x == 1 { Stone } else { Air });
                for z in [-1, 1] {
                    b.world.set(x, y, z, Stone);
                }
            }
        }
        b.pour([0, 110, 0], source);
        b.step(5 * delay - 1);
        assert_eq!(b.world.get(2, 107, 0), Air);
        b.step(1);
        for y in 107..=109 {
            assert!(b.world.get(2, y, 0).fluid().unwrap().is_falling());
        }
        for x in 1..=reach {
            b.step(delay);
            let f = b.world.get(2 + x, 107, 0).fluid().unwrap();
            assert_eq!(f.level(), x as u8 * if reach == 3 { 2 } else { 1 });
        }
        b.step(delay * 4);
        assert_eq!(b.world.get(3 + reach, 107, 0), Air);
    }
}

#[test]
fn downhill_search_respects_nearest_outlet_ties_turns_and_the_cutoff() {
    for (g, source, delay, reach) in LIQUIDS {
        let limit = if reach == 3 { 3 } else { 5 };
        for rotate in [false, true] {
            for (left, right, expected) in [
                (2, 3, [true, false]),
                (3, 2, [false, true]),
                (2, 2, [true, true]),
                (limit, 0, [true, false]),
                (limit + 1, 0, [true, true]),
            ] {
                let mut b = Basin::new(g);
                let at = |d, y, s| if rotate { [s, y, d] } else { [d, y, s] };
                for d in -8..=8 {
                    for s in [-1, 1] {
                        let [x, y, z] = at(d, 110, s);
                        b.world.set(x, y, z, Stone);
                    }
                }
                for d in [-left, right] {
                    if d != 0 {
                        let [x, y, z] = at(d, 109, 0);
                        b.world.set(x, y, z, Air);
                    }
                }
                b.pour([0, 110, 0], source);
                b.step(delay);
                assert_eq!(
                    [-1, 1].map(|d| b.world.loaded_block(at(d, 110, 0)).unwrap().is_fluid()),
                    expected,
                    "{g:?} {source:?} rotate={rotate} left={left} right={right}"
                );
            }
        }
    }
}

#[test]
fn mirrored_arms_rejoin_behind_a_pillar_without_creating_a_source() {
    for dx in [-1, 1] {
        let mut b = Basin::new(Generator::Trials);
        b.world.set(dx * 2, 110, 0, Stone);
        b.pour([0, 110, 0], Water);
        for t in 1..=50 {
            b.step(1);
            assert_eq!(b.world.get(dx * 2, 110, 0), Stone);
            for x in 0..=7 {
                for z in 1..=7 {
                    assert_eq!(b.world.get(x * dx, 110, z), b.world.get(x * dx, 110, -z));
                }
            }
            // Two steps around the stone add two levels to the straight distance.
            assert_eq!(
                b.world.get(dx * 3, 110, 0),
                if t < 25 { Air } else { Block::water(5) }
            );
        }
        assert_eq!(
            b.scoop([dx * 3, 110, 0]).pack.items.belt[0],
            Some(Stack::one(325))
        );
    }
}

#[test]
fn a_single_feed_cannot_fill_the_far_corner_or_renew_itself() {
    let mut b = Basin::new(Generator::Trials);
    for x in -1..=12 {
        for z in -1..=12 {
            if !(0..12).contains(&x) || !(0..12).contains(&z) {
                b.world.set(x, 110, z, Stone);
            }
        }
    }
    b.pour([0, 110, 0], Water);
    b.step(1200);
    for x in 0..12 {
        for z in 0..12 {
            let d = x + z;
            assert_eq!(
                b.world.get(x, 110, z),
                if d < 8 { Block::water(d as u8) } else { Air }
            );
        }
    }
}

fn with_lower_floor(g: Generator) -> Basin {
    let mut b = Basin::new(g);
    for x in -9..=16 {
        for z in -9..=9 {
            b.world.set(x, 105, z, Stone);
        }
    }
    b
}

#[test]
fn plugging_a_hole_restores_the_entire_puddle_and_drains_the_lower_floor() {
    for (g, source, period, reach) in LIQUIDS {
        for hole in [1, 0, reach] {
            let mut b = with_lower_floor(g);
            b.pour([0, 110, 0], source);
            b.step(period * 12);
            let original: Vec<_> = (-9..=9)
                .flat_map(|x| (-9..=9).map(move |z| [x, 110, z]))
                .map(|p| (p, b.world.loaded_block(p).unwrap()))
                .collect();
            b.edit([hole, 109, 0], Air);
            for t in 1..=period * 39 {
                if t == period * 14 + 1 {
                    assert!(b.world.get(hole, 106, 0).fluid().unwrap().is_falling());
                    assert!(b.world.get(hole + 1, 106, 0).is_fluid());
                    b.edit([hole, 109, 0], Stone);
                }
                b.step(1);
                // Lower floor four cells down, measured at wave boundaries.
                // The last isolated tips survive one wave past the foot.
                if t.is_multiple_of(period) && t >= period * 14 {
                    let trace: &[(u8, usize)] = if reach == 3 {
                        &[(8, 25), (8, 25), (8, 25), (4, 25), (4, 25), (0, 16), (0, 0)]
                    } else {
                        &[
                            (8, 113),
                            (8, 113),
                            (8, 113),
                            (6, 113),
                            (6, 113),
                            (4, 113),
                            (4, 113),
                            (2, 113),
                            (2, 113),
                            (0, 64),
                            (0, 0),
                        ]
                    };
                    if let Some(&expected) = trace.get((t / period - 14) as usize) {
                        let foot = b.world.get(hole, 106, 0).fluid().map_or(0, |f| f.amount());
                        let wet = (-8..=8)
                            .flat_map(|x| (-8..=8).map(move |z| [x + hole, 106, z]))
                            .filter(|&p| b.world.loaded_block(p).is_some_and(Block::is_fluid))
                            .count();
                        assert_eq!((foot, wet), expected, "{g:?} {source:?} hole={hole} t={t}");
                    }
                }
                for &(p, block) in &original {
                    assert_eq!(
                        b.world.loaded_block(p),
                        Some(block),
                        "{g:?} {source:?} hole={hole} t={t} at {p:?}"
                    );
                }
            }
            for x in -9..=reach + 9 {
                for z in -9..=9 {
                    for y in 106..=108 {
                        assert_eq!(b.world.get(x, y, z), Air, "{g:?} {source:?} {x} {y} {z}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_fall_preserves_an_existing_stream_but_cannot_start_one_across_a_gap() {
    for (g, source, period, reach) in LIQUIDS {
        for hole in [1, 2, 0] {
            for settled in [true, false] {
                let mut b = with_lower_floor(g);
                b.channel(0, 10);
                let shaft = [hole, 109, 0];
                if settled {
                    b.pour([0, 110, 0], source);
                    b.step(period * 10);
                    b.edit(shaft, Air);
                } else {
                    b.world.set(hole, 109, 0, Air);
                    b.pour([0, 110, 0], source);
                }
                if !settled && hole == 0 {
                    // A source starts spreading sideways on the second
                    // wave even if the shaft underneath is still open.
                    b.step(2 * period - 1);
                    assert_eq!(b.world.get(1, 110, 0), Air);
                    b.step(1);
                    assert!(b.world.get(1, 110, 0).is_fluid());
                    b.step(period * 12);
                } else {
                    b.step(period * 14);
                }
                assert!(b.world.get(hole, 106, 0).fluid().unwrap().is_falling());
                let end = if settled || hole == 0 { reach } else { hole };
                for x in 1..=reach + 1 {
                    let expected =
                        (x <= end).then_some(8 - (x as u8 * if reach == 3 { 2 } else { 1 }));
                    assert_eq!(
                        b.world.get(x, 110, 0).fluid().map(|f| f.amount()),
                        expected,
                        "{g:?} {source:?} settled={settled} hole={hole} x={x}"
                    );
                }
                if settled && hole == 1 {
                    b.edit([2, 110, 0], Stone);
                    b.step(period * 10);
                    b.edit([2, 110, 0], Air);
                    b.step(period * 10);
                    assert_eq!(b.world.get(2, 110, 0), Air);
                }
                b.edit(shaft, Stone);
                b.step(period * 12);
                assert!(b.world.get(reach, 110, 0).is_fluid());
            }
        }
    }
}

#[test]
fn restoring_a_stream_over_a_hole_preserves_the_drain_clock() {
    for (g, source, period, _) in LIQUIDS {
        let run = |resume| {
            let mut b = with_lower_floor(g);
            b.pour([0, 110, 0], source);
            b.step(period * 12);
            b.edit([1, 109, 0], Air);
            b.step(period * 13);
            if resume {
                b.restart();
            }
            b.step(period);
            b.edit([1, 109, 0], Stone);
            b.life.take_changes();
            let mut changes = Vec::new();
            for t in 1..=period * 12 {
                if resume && t == 5 * period {
                    b.restart();
                }
                b.step(1);
                for p in b.life.take_changes() {
                    changes.push((t, p, b.world.loaded_block(p)));
                }
            }
            changes
        };
        let uninterrupted = run(false);
        let resumed = run(true);
        assert_eq!(uninterrupted.len(), resumed.len());
        for (expected, actual) in uninterrupted.iter().zip(resumed) {
            assert_eq!(*expected, actual, "{g:?} {source:?}");
        }
    }
}
