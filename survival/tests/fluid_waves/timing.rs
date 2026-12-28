use super::*;

impl Basin {
    pub(super) fn pour(&mut self, [x, y, z]: [i32; 3], source: Block) {
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(if source == Water { 326 } else { 327 }));
        self.life.act(
            &mut self.world,
            &mut a,
            Aim {
                feet: [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5],
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some(([x, y - 1, z], [x, y, z])),
                can_place: true,
            },
            false,
            Some(Command::Use),
        );
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert_eq!(self.world.loaded_block([x, y, z]), Some(source));
    }
}

#[test]
fn pickup_one_tick_before_the_wave_cannot_leave_a_ghost() {
    for (g, source, period, _) in LIQUIDS {
        let mut b = Basin::new(g);
        b.channel(0, 10);
        let p = [0, 110, 0];
        b.pour(p, source);
        b.step(period - 1);
        assert_eq!(
            b.scoop(p).pack.items.belt[0],
            Some(Stack::one(if source == Water { 326 } else { 327 }))
        );
        b.restart();
        for _ in 0..=period * 2 {
            b.step(1);
            for x in 0..=10 {
                assert_eq!(
                    b.world.get(x, 110, 0),
                    Air,
                    "{source:?} {g:?} tick {}",
                    b.life.time
                );
            }
        }
    }
}

#[test]
fn only_the_same_liquid_at_the_same_cell_can_reuse_an_unexpired_turn() {
    for (g, original, first, _) in LIQUIDS {
        for replacement in [Water, Lava] {
            if g.is_nether() && replacement == Water {
                continue;
            }
            let period = if replacement == Water {
                5
            } else if g.is_nether() {
                10
            } else {
                30
            };
            for gap in [0, 2] {
                for restart in [false, true] {
                    let mut b = Basin::new(g);
                    for z in [0, 4] {
                        for x in -1..=3 {
                            for dz in [-1, 1] {
                                b.world.set(x, 110, z + dz, Stone);
                            }
                        }
                        for x in [-1, 3] {
                            b.world.set(x, 110, z, Stone);
                        }
                    }
                    b.pour([0, 110, 0], original);
                    b.step(first - 1);
                    b.scoop([0, 110, 0]);
                    assert_eq!(b.world.get(0, 110, 0), Air);
                    if restart {
                        b.restart();
                    }
                    b.step(gap);
                    b.pour([0, 110, 0], replacement);
                    b.pour([0, 110, 4], replacement);
                    if restart {
                        b.restart();
                    }
                    let early = original == replacement && gap == 0;
                    for t in 1..=period {
                        b.step(1);
                        for z in [0, 4] {
                            let wet = t == period || z == 0 && early;
                            let cell = b.world.get(1, 110, z);
                            assert_eq!(
                                cell.fluid().map(|f| f.kind),
                                wet.then(|| replacement.fluid().unwrap().kind),
                                "{g:?} {original:?}->{replacement:?} gap={gap} restart={restart} t={t} z={z}"
                            );
                            assert_ne!(cell, replacement);
                            assert_eq!(
                                b.world.get(2, 110, z),
                                Air,
                                "{original:?}->{replacement:?} gap={gap} restart={restart} z={z} t={t}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_next_wave_obeys_the_new_wall_and_a_restored_supply() {
    for (g, source, period, reach) in LIQUIDS {
        let mut b = Basin::new(g);
        b.channel(0, 10);
        b.world.set(2, 110, 0, Stone);
        b.pour([0, 110, 0], source);
        b.step(period * 10);
        assert!(b.world.get(1, 110, 0).is_fluid());
        assert_eq!(b.world.get(3, 110, 0), Air);
        // Close immediately after the first cell beyond the wall fills.
        b.edit([2, 110, 0], Air);
        b.step(period - 1);
        assert_eq!(b.world.get(2, 110, 0), Air);
        b.step(period);
        assert!(b.world.get(2, 110, 0).is_fluid());
        assert_eq!(b.world.get(3, 110, 0), Air);
        b.step(1);
        assert!(b.world.get(3, 110, 0).is_fluid());
        b.edit([2, 110, 0], Stone);
        b.step(period);
        assert!((3..=10).all(|x| b.world.get(x, 110, 0) == Air));
        // Repeat after settling. The entire downstream arm must drain.
        for wall in [2, 1] {
            b.edit([2, 110, 0], Air);
            b.step(period * 9);
            for x in 0..=10 {
                let actual = b.world.get(x, 110, 0);
                assert_eq!(
                    actual.fluid().map(|f| f.amount()),
                    (x <= reach).then(|| (8 - x * if reach == 3 { 2 } else { 1 }) as u8)
                );
            }
            b.edit([wall, 110, 0], Stone);
            b.step(period * (reach - wall) as u64 - 1);
            assert!((wall + 1..=reach).any(|x| b.world.get(x, 110, 0).is_fluid()));
            b.step(1);
            assert!((wall + 1..=10).all(|x| b.world.get(x, 110, 0) == Air));
            b.step(period * 16);
            assert_eq!(b.world.get(0, 110, 0), source);
            for x in wall + 1..=10 {
                assert_eq!(b.world.get(x, 110, 0), Air, "{g:?} {source:?} x={x}");
            }
        }
        b.edit([1, 110, 0], Air);
        b.step(period * 10);
        assert!(b.world.get(reach, 110, 0).is_fluid());
    }
}

#[test]
fn losing_one_end_settles_to_a_fresh_single_feed() {
    let run = |both| {
        let mut b = Basin::new(Generator::Trials);
        b.channel(0, 10);
        b.pour([10, 110, 0], Water);
        if both {
            b.pour([0, 110, 0], Water);
            b.step(70);
            assert_eq!(b.world.get(5, 110, 0), Block::water(5));
            b.scoop([0, 110, 0]);
        }
        b.step(160);
        (0..=10).map(|x| b.world.get(x, 110, 0)).collect::<Vec<_>>()
    };
    let shape = run(true);
    assert_eq!(shape, run(false));
    assert_eq!(shape.iter().filter(|&&b| b == Water).count(), 1);
    assert_eq!(shape[10], Water);
}

#[test]
fn moving_the_bucket_one_or_two_blocks_starts_a_fresh_clock_in_both_directions() {
    for (g, source, delay, _) in LIQUIDS {
        for moved in [1, 2, 3] {
            let mut b = Basin::new(g);
            b.channel(-2, 7);
            b.pour([0, 110, 0], source);
            b.step(delay - 1);
            b.scoop([0, 110, 0]);
            b.pour([moved, 110, 0], source);
            b.restart();
            for step in 1..=delay * 2 {
                b.step(1);
                for dx in [-2i32, -1, 1, 2] {
                    let cell = b.world.get(moved + dx, 110, 0);
                    assert_eq!(
                        cell.is_fluid(),
                        step >= delay * dx.unsigned_abs() as u64,
                        "{g:?} {source:?} moved={moved} step={step} dx={dx}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_receding_arm_cannot_donate_its_turn_to_the_other_bank() {
    for (g, source, period, _) in LIQUIDS {
        for cut in [false, true] {
            let mut b = Basin::new(g);
            b.channel(-2, 1);
            b.pour([-2, 110, 0], source);
            b.step(2 * period - 1);
            assert!(b.world.get(-1, 110, 0).is_fluid());
            if cut {
                b.scoop([-2, 110, 0]);
            }
            b.pour([1, 110, 0], source);
            let delay = if cut { period } else { 1 };
            b.step(delay - 1);
            assert_eq!(b.world.get(0, 110, 0), Air);
            b.step(1);
            assert!(b.world.get(0, 110, 0).is_fluid());
        }
    }
}
