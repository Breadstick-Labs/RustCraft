use super::*;
use std::collections::BTreeMap;

type Cell = [i32; 3];

// The periodic weather draw stays on four known, empty columns well
// away from our missing edge. Outside the circular farm preload radius,
// the host still simulates liquids in a nine-column square.
fn arena(g: Generator) -> Basin {
    let mut world = World::with_generator(7, g);
    for x in 6..=7 {
        for z in 6..=7 {
            world.install(ChunkPos { x, z }, Column::empty_for(g));
        }
    }
    let mut b = Basin {
        world,
        life: Life::default(),
    };
    b.advance(1);
    b
}

impl Basin {
    fn advance(&mut self, n: u64) {
        for _ in 0..n {
            self.life.time += 1;
            self.life
                .environment
                .tick(&mut self.world, self.life.time, &[[115.5, 111., 115.5]]);
        }
    }
}

fn edge(
    g: Generator,
    d: [i32; 2],
    border: i32,
    source: Block,
    shaft: i32,
) -> (impl Fn(i32) -> Cell, Column, Column) {
    let at = move |n: i32| {
        let xy = border + if d[0] + d[1] > 0 { n - 1 } else { -n };
        if d[0] != 0 {
            [xy, 110, 7]
        } else {
            [7, 110, xy]
        }
    };
    let a = chunk(at(0));
    let b = chunk(at(1));
    assert_ne!(a, b);
    let mut builder = World::with_generator(7, g);
    for pos in [a, b] {
        builder.install(pos, Column::empty_for(g));
    }
    for n in -1..=9 {
        let [x, y, z] = at(n);
        builder.set(x, y - 1, z, Stone);
        for height in y..=y + shaft {
            for k in [-1, 1] {
                builder.set(x + k * d[1], height, z + k * d[0], Stone);
            }
            if n == -1 || n == 9 || n != 0 && height > y {
                builder.set(x, height, z, Stone);
            }
        }
    }
    let [x, y, z] = at(0);
    builder.set(x, y + shaft, z, source);
    (
        at,
        builder.loaded(a).unwrap().clone(),
        builder.loaded(b).unwrap().clone(),
    )
}

fn chunk([x, _, z]: Cell) -> ChunkPos {
    ChunkPos::at(x, z)
}

#[test]
fn installed_and_poured_sources_wait_for_the_other_side_in_every_direction() {
    for (g, liquid, delay, reach) in LIQUIDS {
        for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            for border in [0, 16] {
                for generated in [false, true] {
                    let (at, a, c) = edge(g, d, border, if generated { liquid } else { Air }, 0);
                    // Even when the receiver arrives first, use a previously
                    // settled bucket source with no outstanding notifications.
                    for receiver_first in [false, true] {
                        let mut b = arena(g);
                        b.world.install(chunk(at(0)), a.clone());
                        if !generated {
                            b.pour(at(0), liquid);
                        }
                        b.advance(delay * 2);
                        assert_eq!(
                            b.world.loaded_block(at(1)),
                            None,
                            "{g:?} {liquid:?} {d:?} generated={generated} forced receiver"
                        );
                        assert_eq!(b.world.loaded_count(), 5);
                        if receiver_first {
                            b.world.unload(chunk(at(0)));
                            b.world.install(chunk(at(1)), c.clone());
                            b.advance(delay * 2);
                            assert_eq!(b.world.loaded_block(at(1)), Some(Air));
                            assert_eq!(b.world.loaded_block(at(0)), None);
                            b.world.install(chunk(at(0)), a.clone());
                        } else {
                            b.world.install(chunk(at(1)), c.clone());
                        }
                        for n in 1..=reach + 1 {
                            b.advance(delay - 1);
                            assert_eq!(b.world.loaded_block(at(n)), Some(Air));
                            b.advance(1);
                            let cell = b.world.loaded_block(at(n)).unwrap();
                            assert_eq!(
                                cell.fluid().map(|f| f.level()),
                                (n <= reach).then_some(n as u8 * if reach == 3 { 2 } else { 1 }),
                                "{g:?} {liquid:?} {d:?} {border} generated={generated} reverse={receiver_first} n={n}"
                            );
                        }
                        assert_eq!(b.world.loaded_count(), 6);
                    }
                }
            }
        }
    }
}

#[test]
fn only_the_foot_can_feed_a_late_opening() {
    for (g, liquid, delay, _) in LIQUIDS {
        let (at, a, c) = edge(g, [-1, 0], 0, liquid, 3);
        let mut b = arena(g);
        b.world.install(chunk(at(0)), a);
        b.advance(delay * 7);
        assert_eq!(b.world.loaded_count(), 5);
        assert!(
            b.world
                .loaded_block(at(0))
                .unwrap()
                .fluid()
                .unwrap()
                .is_falling()
        );
        b.world.install(chunk(at(1)), c);
        b.advance(delay - 1);
        assert_eq!(b.world.loaded_block(at(1)), Some(Air));
        b.advance(1);
        let [x, y, z] = at(1);
        assert!(b.world.loaded_block(at(1)).unwrap().is_fluid());
        for h in 1..=3 {
            assert_eq!(b.world.loaded_block([x, y + h, z]), Some(Stone));
        }
    }
}

#[test]
fn a_cut_on_the_resident_side_drains_the_saved_tail_after_it_returns() {
    for (g, liquid, delay, reach) in LIQUIDS {
        for generated in [false, true] {
            let (at, a, c) = edge(g, [0, 1], 0, if generated { liquid } else { Air }, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(0)), a);
            b.world.install(chunk(at(1)), c.clone());
            if !generated {
                b.pour(at(0), liquid);
            }
            b.advance(14 * delay);
            assert!(b.world.loaded_block(at(reach)).unwrap().is_fluid());
            b.world.unload(chunk(at(1)));
            b.scoop(at(0));
            b.advance(delay * 3);
            assert_eq!(b.world.loaded_block(at(0)), Some(Air));
            assert_eq!(
                b.world.loaded_block(at(1)),
                None,
                "the cut paged the other side back in"
            );
            b.world.install(chunk(at(1)), c);
            assert!(b.world.loaded_block(at(1)).unwrap().is_fluid());
            b.advance(delay * 20);
            for n in 0..=reach {
                assert_eq!(
                    b.world.loaded_block(at(n)),
                    Some(Air),
                    "{g:?} {liquid:?} generated={generated} n={n}"
                );
            }
        }
    }
}

#[test]
fn a_four_way_fall_converges_to_the_loaded_footprint_in_either_order() {
    for (g, source, delay, reach) in LIQUIDS {
        let mut area = Basin::new(g);
        for y in 111..=114 {
            for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                area.world.set(x, y, z, Stone);
            }
        }
        area.world.set(0, 114, 0, source);
        let shape = |mode| {
            let mut b = arena(g);
            let mut order = [[0, 0], [0, -1], [-1, 0], [-1, -1]];
            if mode == 2 {
                order.reverse();
            }
            for [x, z] in order {
                let pos = ChunkPos { x, z };
                b.world
                    .install(pos, area.world.loaded(pos).unwrap().clone());
                if mode != 0 {
                    b.advance(delay * 6);
                }
            }
            b.advance(delay * 18);
            assert_eq!(b.world.loaded_count(), 8);
            let mut out = BTreeMap::new();
            for x in -8..=8 {
                for z in -8..=8 {
                    for y in 110..=114 {
                        let p = [x, y, z];
                        let cell = b.world.loaded_block(p).unwrap();
                        if cell.is_fluid() {
                            out.insert(p, cell);
                        }
                    }
                }
            }
            out
        };
        let loaded = shape(0);
        assert_eq!(loaded.len(), (5 + 2 * reach * (reach + 1)) as usize);
        assert_eq!(loaded.values().filter(|&&b| b == source).count(), 1);
        assert_eq!(loaded, shape(1));
        assert_eq!(loaded, shape(2));
    }
}

#[test]
fn checkpoints_preserve_every_edits_tick_and_depth_during_a_fall_and_drain() {
    for (g, source, delay, _) in LIQUIDS {
        let run = |resume| {
            let mut b = Basin::new(g);
            for y in 111..=122 {
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    b.world.set(x, y, z, Stone);
                }
            }
            let at = [0, 122, 0];
            b.edit(at, source);
            let mut events = vec![];
            for t in 1..=65 * delay {
                if resume && [delay, 6 * delay + 1, 24 * delay, 37 * delay + 1].contains(&t) {
                    b.restart();
                }
                if t == 31 * delay + 1 {
                    b.scoop(at);
                }
                b.step(1);
                for p in b.life.take_changes() {
                    events.push((t, p, b.world.loaded_block(p).unwrap()));
                }
            }
            assert!(events.iter().any(|e| *e
                == (
                    12 * delay,
                    [0, 110, 0],
                    if source == Water {
                        FallingWater
                    } else {
                        FallingLava
                    }
                )));
            assert_eq!(b.world.loaded_block([0, 110, 0]), Some(Air));
            events
        };
        let uninterrupted = run(false);
        let reopened = run(true);
        for (expected, actual) in uninterrupted.iter().zip(&reopened) {
            assert_eq!(expected, actual, "{g:?} {source:?}");
        }
        assert_eq!(uninterrupted.len(), reopened.len());
    }
}

#[test]
fn removing_either_side_one_tick_before_a_wave_defers_the_outlet() {
    for (g, liquid, delay, _) in LIQUIDS {
        for missing in [0, 1] {
            let (at, a, c) = edge(g, [1, 0], 0, Air, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(0)), a.clone());
            b.world.install(chunk(at(1)), c.clone());
            b.pour(at(0), liquid);
            b.advance(delay - 1);
            b.world.unload(chunk(at(missing)));
            b.advance(delay * 2);
            assert_eq!(
                b.world.loaded_block(at(missing)),
                None,
                "{g:?} {liquid:?} missing={missing}"
            );
            assert_eq!(b.world.edited_block(at(1)), None);
            b.world
                .install(chunk(at(missing)), if missing == 0 { a } else { c });
            b.advance(delay);
            assert!(b.world.loaded_block(at(1)).unwrap().is_fluid());
        }
    }
}

#[test]
fn a_missing_upstream_face_cannot_erase_an_existing_stream() {
    for (g, liquid, delay, reach) in LIQUIDS {
        for front in 1..reach {
            let (at, a, c) = edge(g, [1, 0], 0, liquid, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(0)), a.clone());
            b.world.install(chunk(at(1)), c);
            b.advance(delay * front as u64);
            let first = b.world.loaded_block(at(1)).unwrap();
            assert!(first.is_fluid());
            b.world.unload(chunk(at(0)));
            b.advance(delay * 3);
            assert_eq!(b.world.loaded_block(at(0)), None);
            assert_eq!(b.world.loaded_block(at(1)), Some(first), "{g:?} {liquid:?}");
            b.world.install(chunk(at(0)), a);
            b.advance(delay * 10);
            assert!(b.world.loaded_block(at(reach)).unwrap().is_fluid());
        }
    }
}

#[test]
fn late_receivers_respect_the_open_faces_of_the_original_fitting() {
    let g = Generator::Trials;
    for (fitting, open) in [
        (WetSlab, true),
        (WetOakStairsNorth, true),
        (WetOakStairsEast, false),
        (WetMangroveRoots, false),
    ] {
        for generated in [false, true] {
            let dry = fitting.with_waterlogged(false);
            let (at, a, c) = edge(g, [1, 0], 0, if generated { fitting } else { dry }, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(0)), a);
            if !generated {
                b.edit(at(0), fitting);
            }
            b.advance(10);
            assert_eq!(
                b.world.loaded_block(at(1)),
                None,
                "{fitting:?} generated={generated}"
            );
            b.world.install(chunk(at(1)), c);
            b.advance(4);
            assert_eq!(b.world.loaded_block(at(1)), Some(Air));
            b.advance(1);
            assert_eq!(
                b.world.loaded_block(at(1)),
                Some(if open { FlowingWater } else { Air }),
                "{fitting:?} generated={generated}"
            );
            assert_eq!(b.world.loaded_block(at(0)), Some(fitting));
        }
    }
}

#[test]
fn the_last_arriving_face_resolves_heat_even_when_the_fitting_cannot_drain() {
    for wet in [Water, WetMangroveRoots] {
        for hot in [Lava, LavaFlow2] {
            let g = Generator::Trials;
            let (at, a, c) = edge(g, [1, 0], 0, wet, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(1)), c);
            b.edit(at(1), hot);
            b.advance(1);
            assert_eq!(b.world.loaded_block(at(1)), Some(hot));
            assert_eq!(b.world.loaded_block(at(0)), None);
            b.world.install(chunk(at(0)), a);
            b.advance(1);
            assert_eq!(b.world.loaded_block(at(0)), Some(wet));
            assert_eq!(
                b.world.loaded_block(at(1)),
                Some(if hot == Lava { Obsidian } else { Cobblestone })
            );
        }
    }
}

#[test]
fn only_a_capable_inlet_keeps_its_earlier_turn_across_a_seam() {
    for (g, source, delay, reach) in LIQUIDS {
        for start in [-1, -1 - reach] {
            let mut terrain = Basin::new(g);
            for x in start..=1 {
                for z in [6, 8] {
                    terrain.world.set(x, 110, z, Stone);
                }
            }
            for x in [start - 1, 2] {
                terrain.world.set(x, 110, 7, Stone);
            }
            let bank = [start, 110, 7];
            let gap = [0, 110, 7];
            let mut b = arena(g);
            let column = |p| terrain.world.loaded(chunk(p)).unwrap().clone();
            b.world.install(chunk(bank), column(bank));
            b.pour(bank, source);
            b.advance(15 * delay);
            assert!(b.world.loaded_block([-1, 110, 7]).unwrap().is_fluid());
            b.world.install(chunk(gap), column(gap));
            b.advance(delay - 1);
            assert_eq!(b.world.loaded_block(gap), Some(Air));
            b.pour([1, 110, 7], source);
            b.advance(1);
            assert_eq!(b.world.loaded_block(gap).unwrap().is_fluid(), start == -1);
            b.advance(delay - 2);
            assert_eq!(b.world.loaded_block(gap).unwrap().is_fluid(), start == -1);
            b.advance(1);
            assert!(b.world.loaded_block(gap).unwrap().is_fluid());
        }
    }
}

#[test]
fn a_dormant_pickup_cannot_renew_an_expired_turn() {
    for (g, source, delay, _) in LIQUIDS {
        for evict in [false, true] {
            let (at, a, c) = edge(g, [1, 0], 0, Air, 0);
            let mut b = arena(g);
            b.world.install(chunk(at(0)), a.clone());
            b.world.install(chunk(at(1)), c);
            b.pour(at(0), source);
            b.advance(delay - 1);
            b.scoop(at(0));
            if evict {
                b.world.unload(chunk(at(0)));
                b.advance(100);
                b.world.install(chunk(at(0)), a);
            } else {
                for _ in 0..delay {
                    b.life.time += 1;
                    b.life.environment.tick(&mut b.world, b.life.time, &[]);
                }
            }
            b.pour(at(0), source);
            b.advance(delay - 1);
            assert_eq!(b.world.loaded_block(at(1)), Some(Air));
            // This second turn is still live and must survive an immediate refill.
            b.scoop(at(0));
            b.pour(at(0), source);
            b.advance(1);
            assert!(b.world.loaded_block(at(1)).unwrap().is_fluid());
        }
    }
}

#[test]
fn a_sealed_wet_fitting_cannot_extend_a_vacated_bucket_turn() {
    for (at_side, cover) in [(WetMangroveRoots, Air), (Stone, WetSlab)] {
        let g = Generator::Trials;
        let (at, a, c) = edge(g, [1, 0], 0, Air, 0);
        let mut b = arena(g);
        b.world.install(chunk(at(0)), a.clone());
        b.world.install(chunk(at(1)), c);
        b.pour(at(0), Water);
        b.advance(4);
        b.scoop(at(0));
        let [x, y, z] = at(0);
        b.world.set(x - 1, y, z, at_side);
        b.world.set(x, y + 1, z, cover);
        b.world.unload(chunk(at(0)));
        b.advance(100);
        b.world.install(chunk(at(0)), a);
        // The fitting was present when the original turn expired.
        // Clear the bucket's vertical sightline before placing again.
        b.world.set(x, y + 1, z, Air);
        b.pour(at(0), Water);
        b.advance(4);
        assert_eq!(b.world.loaded_block(at(1)), Some(Air));
        b.advance(1);
        assert_eq!(b.world.loaded_block(at(1)), Some(FlowingWater));
    }
}

#[test]
fn a_dry_side_arriving_last_unblocks_a_cut_at_a_generated_mouth() {
    for (g, source, delay, reach) in LIQUIDS {
        let mut terrain = Basin::new(g);
        let mouth = [0, 110, 0];
        let upstream = [0, 110, 1];
        let wall = chunk([-1, 110, 0]);
        let stream = match source {
            Water => FlowingWater,
            _ if reach == 3 => LavaFlow2,
            _ => LavaFlow1,
        };
        for x in -1..=1 {
            for z in -1..=2 {
                terrain.world.set(
                    x,
                    110,
                    z,
                    match (x, z) {
                        (0, 0) => stream,
                        (0, 1) => source,
                        _ => Stone,
                    },
                );
            }
        }
        let mut b = arena(g);
        let column = |pos| terrain.world.loaded(pos).unwrap().clone();
        for pos in [chunk(mouth), chunk([0, 110, -1])] {
            b.world.install(pos, column(pos));
        }
        b.advance(4 * delay);
        b.scoop(upstream);
        b.advance(4 * delay);
        assert_eq!(b.world.loaded_block(upstream), Some(Air));
        assert_eq!(b.world.edited_block(mouth), None);
        assert_eq!(b.world.loaded_block(mouth), Some(stream));
        assert!(b.world.loaded(wall).is_none());
        b.world.install(wall, column(wall));
        b.advance(delay);
        assert_eq!(b.world.loaded_block(mouth), Some(Air));
    }
}

#[test]
fn a_second_lateral_source_on_a_late_seam_can_renew_a_fall() {
    let g = Generator::Trials;
    let (at, a, c) = edge(g, [1, 0], 0, Water, 1);
    let mut b = arena(g);
    b.world.install(chunk(at(1)), c.clone());
    b.world.set(0, 110, 7, Water);
    b.world.unload(chunk(at(1)));
    b.world.install(chunk(at(0)), a);
    b.world.set(-3, 110, 7, Stone);
    b.edit(at(-1), Water);
    b.advance(20);
    assert_eq!(b.world.loaded_block(at(0)), Some(FallingWater));
    b.world.install(chunk(at(1)), c);
    b.advance(4);
    assert_eq!(b.world.loaded_block(at(0)), Some(FallingWater));
    b.advance(1);
    assert_eq!(b.world.loaded_block(at(0)), Some(Water));
}

#[test]
fn reloading_nearby_columns_does_not_change_a_pending_contact_at_the_edge() {
    let g = Generator::Trials;
    let p = [0, 110, 7];
    let intake = [0, 110, 8];
    let west = chunk([-1, 110, 7]);
    let mut terrain = Basin::new(g);
    for x in -1..=1 {
        for y in 110..=111 {
            for z in 6..=9 {
                terrain.world.set(x, y, z, Stone);
            }
        }
    }
    terrain.world.set(0, 110, 7, FlowingWater);
    terrain.world.set(0, 110, 8, Water);
    terrain.world.set(0, 111, 7, Air);
    let install = |w: &mut World| {
        w.install(chunk(p), terrain.world.loaded(chunk(p)).unwrap().clone());
        for x in 6..=8 {
            for z in 6..=8 {
                w.install(ChunkPos { x, z }, Column::empty_for(g));
            }
        }
    };
    // Water beside an unknown bank waits for its return. Its next turn
    // ties the falling lava at t30 only if the bank returns by t25.
    for reopen in [false, true] {
        for wait in [25, 26] {
            let mut b = Basin {
                world: World::with_generator(7, g),
                life: Life::default(),
            };
            install(&mut b.world);
            b.edit([0, 111, 7], Lava);
            b.advance(18);
            b.scoop(intake);
            b.advance(wait - 18);
            assert_eq!(b.world.loaded_block(p), Some(FlowingWater));
            assert!(b.world.loaded(west).is_none());
            if reopen {
                let mut bytes = Vec::new();
                b.world.snapshot().write_to(&mut bytes).unwrap();
                b.world = World::from_bytes(&bytes).unwrap();
                b.life = serde_json::from_slice(&serde_json::to_vec(&b.life).unwrap()).unwrap();
                install(&mut b.world);
            }
            b.world
                .install(west, terrain.world.loaded(west).unwrap().clone());
            b.advance(30 - wait);
            let first = if wait == 25 { Air } else { Stone };
            assert_eq!(b.world.loaded_block(p), Some(first), "{wait} {reopen}");
            b.advance(30);
            let final_block = if wait == 25 { FallingLava } else { Stone };
            assert_eq!(
                b.world.loaded_block(p),
                Some(final_block),
                "{wait} {reopen}"
            );
        }
    }
}
