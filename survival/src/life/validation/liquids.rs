//! Install terrain without any edit or notification in the receiving world.
//! Exercise the same delays and post-load clock as a real bucket.
use crate::life::Life;
use rustcraft_voxel::{Block::*, ChunkPos, Column, Generator, World};

const CENTER: ChunkPos = ChunkPos { x: 0, z: 0 };
const NEAR: [f32; 3] = [8.5, 111., 8.5];

fn fixture(g: Generator, build: impl FnOnce(&mut World)) -> Column {
    let mut builder = World::with_generator(7, g);
    builder.install(CENTER, Column::empty_for(g));
    build(&mut builder);
    builder.loaded(CENTER).unwrap().clone()
}

fn tick(l: &mut Life, w: &mut World, t: u64) {
    l.environment.tick(w, t, &[NEAR]);
}

#[test]
fn hanging_spring_in_an_unedited_trials_column() {
    let mut w = World::with_generator(164, Generator::Trials);
    let mut life = Life::default();
    assert_eq!(w.get(193, 53, -225), Water);
    let p = [193, 52, -225];
    assert_eq!(w.loaded_block(p), Some(Air));
    // At tick 7 the adjacent sand bank starts collapsing.
    for t in 1..=6 {
        life.environment.tick(&mut w, t, &[[193.5, 53., -224.5]]);
        assert_eq!(
            w.loaded_block(p),
            Some(if t < 5 { Air } else { FallingWater })
        );
        assert_eq!(w.loaded_count(), 1, "wave generated a neighbor at {t}");
    }
}

#[test]
fn falling_sources_match_a_bucket_even_across_reload() {
    for (g, liquid, bucket, delay) in [
        (Generator::Trials, Water, 326, 5),
        (Generator::Trials, Lava, 327, 30),
        (Generator::TallNether, Lava, 327, 10),
    ] {
        for generated in [true, false] {
            let terrain = fixture(g, |w| {
                for x in 4..=12 {
                    for z in 4..=12 {
                        w.set(x, 108, z, Stone);
                        if x == 4 || x == 12 || z == 4 || z == 12 {
                            w.set(x, 109, z, Stone);
                        }
                        if x != 8 || z != 8 {
                            w.set(x, 110, z, Stone);
                        }
                    }
                }
                if generated {
                    w.set(8, 110, 8, liquid);
                }
            });
            let mut w = World::with_generator(7, g);
            w.install(CENTER, terrain.clone());
            let mut l = Life::default();
            if !generated {
                assert_eq!(l.use_bucket(&mut w, [8, 110, 8], bucket), Some(325));
            }
            for t in 1..delay {
                tick(&mut l, &mut w, t);
                assert_eq!(w.get(8, 109, 8), Air);
            }
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            w.install(CENTER, terrain.clone());
            // Isolate the basin from periodic biome sampling outside
            // the fixture, including the long Overworld lava trial.
            for x in -1..=1 {
                for z in -1..=1 {
                    if x != 0 || z != 0 {
                        w.install(ChunkPos { x, z }, Column::empty_for(g));
                    }
                }
            }
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            let (fall, side) = if liquid == Water {
                (FallingWater, FlowingWater)
            } else {
                (
                    FallingLava,
                    if g.is_nether() {
                        FlowingLava
                    } else {
                        LavaFlow2
                    },
                )
            };
            for t in delay..=delay * 2 {
                tick(&mut l, &mut w, t);
                assert_eq!(w.get(8, 109, 8), fall, "{g:?} generated={generated} t={t}");
                assert_eq!(w.get(9, 109, 8), if t < delay * 2 { Air } else { side });
            }
            for t in delay * 2 + 1..=delay * 12 {
                tick(&mut l, &mut w, t);
            }
            l.take_changes();
            w.unload(CENTER);
            w.install(CENTER, terrain);
            for t in delay * 12 + 1..=delay * 14 {
                tick(&mut l, &mut w, t);
            }
            let changes = l.take_changes();
            assert!(
                changes.is_empty(),
                "{g:?} generated={generated} {changes:?}"
            );
        }
    }
}

#[test]
fn outlets_cross_a_late_seam_in_either_install_order() {
    for (liquid, delay, expected) in [
        (Water, 5, FlowingWater),
        (BubbleColumn, 5, FlowingWater),
        (Lava, 30, LavaFlow2),
    ] {
        for reverse in [false, true] {
            let mut w = World::new(7);
            let mut l = Life::default();
            let west = fixture(w.generator(), |w| {
                w.set(
                    15,
                    109,
                    8,
                    if liquid == BubbleColumn {
                        SoulSand
                    } else {
                        Stone
                    },
                );
                for [x, z] in [[14, 8], [15, 7], [15, 9]] {
                    w.set(x, 110, z, Stone);
                }
                w.set(15, 110, 8, liquid);
            });
            let east = Column::empty_for(w.generator());
            let mut both = [(CENTER, west), (ChunkPos { x: 1, z: 0 }, east)];
            if reverse {
                both.reverse();
            }
            for (i, (pos, c)) in both.into_iter().enumerate() {
                w.install(pos, c);
                for t in 1..=delay {
                    tick(&mut l, &mut w, i as u64 * delay + t);
                    if i == 0 {
                        assert_eq!(w.loaded_count(), 1);
                    } else {
                        assert_eq!(w.get(16, 110, 8), if t < delay { Air } else { expected });
                    }
                }
            }
        }
    }
}

#[test]
fn downhill_search_obeys_lava_range_and_preserves_ties() {
    for (g, delay, reach) in [(Generator::Trials, 30, 3), (Generator::TallNether, 10, 5)] {
        for distance in [reach, reach + 1] {
            let mut w = World::with_generator(61, g);
            let mut life = Life::default();
            w.install(
                CENTER,
                fixture(g, |w| {
                    for x in 1..15 {
                        if x != 8 + distance {
                            w.set(x, 109, 8, Stone);
                        }
                        w.set(x, 110, 7, Stone);
                        w.set(x, 110, 9, Stone);
                    }
                }),
            );
            assert_eq!(life.use_bucket(&mut w, [8, 110, 8], 327), Some(325));
            for t in 1..=delay {
                tick(&mut life, &mut w, t);
            }
            let first = if g.is_nether() {
                FlowingLava
            } else {
                LavaFlow2
            };
            assert_eq!(w.get(9, 110, 8), first);
            assert_eq!(
                w.get(7, 110, 8),
                if distance <= reach { Air } else { first }
            );
        }
    }
}

#[test]
fn basin_converts_over_a_sealed_outlet_and_drains_with_one_inlet() {
    for (floor, sources, expected) in [
        (Stone, 2, Water),
        (StonePlate, 2, Water),
        (Air, 2, FlowingWater),
        (StonePlate, 1, FlowingWater),
    ] {
        let mut w = World::with_generator(61, Generator::Trials);
        let mut l = Life::default();
        w.install(
            CENTER,
            fixture(w.generator(), |w| {
                for x in 6..=10 {
                    w.set(x, 108, 8, Stone);
                    w.set(x, 109, 8, if x == 8 { floor } else { Stone });
                    w.set(x, 110, 7, Stone);
                    w.set(x, 110, 9, Stone);
                }
                w.set(6, 110, 8, Stone);
                w.set(10, 110, 8, Stone);
            }),
        );
        for &x in &[7, 9][..sources] {
            assert_eq!(l.use_bucket(&mut w, [x, 110, 8], 326), Some(325));
        }
        for t in 1..=5 {
            tick(&mut l, &mut w, t);
        }
        assert_eq!(w.get(8, 110, 8), expected, "{floor:?} sources={sources}");
        if sources == 1 {
            for t in 6..=20 {
                tick(&mut l, &mut w, t);
            }
            assert_eq!(w.get(9, 110, 8), WaterFlow2);
            l.time = 20;
            assert_eq!(l.use_bucket(&mut w, [7, 110, 8], 325), Some(326));
            for t in 21..=75 {
                tick(&mut l, &mut w, t);
            }
            for x in 7..=9 {
                assert_eq!(w.get(x, 110, 8), Air);
            }
        }
    }
}

#[test]
fn water_branches_around_a_pillar_then_drops_and_spreads_from_the_foot() {
    let mut w = World::new(61);
    let mut l = Life::default();
    w.install(
        CENTER,
        fixture(w.generator(), |w| {
            for x in 5..=12 {
                for z in 5..=11 {
                    w.set(x, 108, z, Stone);
                    if x < 10 {
                        w.set(x, 109, z, Stone);
                    }
                    if x == 5 || x == 12 || z == 5 || z == 11 {
                        w.set(x, 110, z, Stone);
                    }
                }
            }
            w.set(9, 110, 8, Stone);
        }),
    );
    assert_eq!(l.use_bucket(&mut w, [8, 110, 8], 326), Some(325));
    for t in 1..=25 {
        tick(&mut l, &mut w, t);
        if t == 5 {
            assert_eq!(w.get(7, 110, 8), Air);
            for z in [7, 9] {
                assert_eq!(w.get(8, 110, z), FlowingWater);
            }
        }
    }
    for z in [7, 9] {
        assert_eq!(w.get(10, 109, z), FallingWater);
        assert_eq!(w.get(11, 109, z), FlowingWater);
    }
}

#[test]
fn a_falling_stream_waits_at_the_seam_then_restarts_from_its_foot() {
    let mut w = World::new(7);
    let mut l = Life::default();
    let g = w.generator();
    w.install(
        CENTER,
        fixture(g, |w| {
            w.set(15, 108, 8, Stone);
            for y in 109..=110 {
                for [x, z] in [[15, 7], [14, 8], [15, 9]] {
                    w.set(x, y, z, Stone);
                }
            }
            w.set(15, 110, 8, Water);
        }),
    );
    for t in 1..=35 {
        tick(&mut l, &mut w, t);
    }
    assert_eq!(w.loaded_count(), 1);
    assert_eq!(w.get(15, 109, 8), FallingWater);
    // Seal the source's side in the arriving neighbor. Only the
    // already-flowing lower cell can supply the newly exposed edge.
    w.install(
        ChunkPos { x: 1, z: 0 },
        fixture(g, |w| {
            w.set(0, 110, 8, Stone);
        }),
    );
    for t in 36..=40 {
        tick(&mut l, &mut w, t);
    }
    assert_eq!(w.get(16, 109, 8), FlowingWater);
}

#[test]
fn spring_mouth_loaded_before_its_source_rechecks_the_next_outlet() {
    for (liquid, mouth, delay, next) in [
        (Water, FlowingWater, 5, WaterFlow2),
        (Lava, LavaFlow2, 30, LavaFlow4),
    ] {
        let mut w = World::new(7);
        let mut l = Life::default();
        let g = w.generator();
        let east = fixture(g, |w| {
            for x in 0..=2 {
                w.set(x, 109, 8, Stone);
                w.set(x, 110, 7, Stone);
                w.set(x, 110, 9, Stone);
            }
            w.set(0, 110, 8, mouth);
        });
        w.install(ChunkPos { x: 1, z: 0 }, east);
        for t in 1..=delay {
            tick(&mut l, &mut w, t);
            assert_eq!(w.loaded_block([17, 110, 8]), Some(Air));
        }
        w.install(
            CENTER,
            fixture(g, |w| {
                w.set(15, 109, 8, Stone);
                w.set(15, 110, 8, liquid);
            }),
        );
        for t in 1..=delay {
            tick(&mut l, &mut w, delay + t);
            assert_eq!(w.get(17, 110, 8), if t < delay { Air } else { next });
        }
    }
}

#[test]
fn natural_springs_spread_from_the_foot_across_signed_column_seams() {
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        // Generated sources, mouths and shafts. No edited cells or placement events.
        for (seed, [x, y, z], [mx, floor, mz], [dx, dz], source, out, delay) in [
            (
                64,
                [-816, 45, 482],
                [-817, 7, 482],
                [0, 1],
                Water,
                FlowingWater,
                5,
            ),
            (
                3_905_553,
                [-817, 34, 339],
                [-816, 30, 339],
                [1, 0],
                Water,
                FlowingWater,
                5,
            ),
            (
                64,
                [1504, -29, -1311],
                [1503, -33, -1311],
                [0, -1],
                Lava,
                LavaFlow2,
                30,
            ),
            (
                64,
                [-859, 27, 399],
                [-859, 22, 400],
                [0, 1],
                Lava,
                LavaFlow2,
                30,
            ),
        ] {
            for mouth_first in [false, true] {
                let mut w = World::with_generator(seed, g);
                let mut life = Life::default();
                if mouth_first {
                    assert_eq!(w.get(mx, y, mz), out);
                }
                assert_eq!(w.get(x, y, z), source);
                assert_eq!(w.get(mx, y, mz), out);
                assert_eq!(
                    w.get(mx, floor, mz),
                    if source == Water {
                        FallingWater
                    } else {
                        FallingLava
                    }
                );
                let receiver = [mx + dx, floor, mz + dz];
                assert_eq!(w.loaded_block(receiver), Some(Air));
                for t in 1..=delay {
                    life.environment.tick(
                        &mut w,
                        t,
                        &[[mx as f32 + 0.5, floor as f32 + 0.5, mz as f32 + 0.5]],
                    );
                    assert_eq!(
                        w.loaded_block(receiver),
                        Some(if t < delay { Air } else { out }),
                        "{g:?} {x} {t}"
                    );
                }
            }
        }
    }
}
