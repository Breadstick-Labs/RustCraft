use rustcraft_survival::life::{Body, Life};
use rustcraft_voxel::{Block, Generator, World};

const NEAR: [f32; 3] = [15., 110., 1.];

fn restart(life: &mut Life, world: &mut World) {
    let mut bytes = vec![];
    world.snapshot().write_to(&mut bytes).unwrap();
    *world = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn waterfall_advances_one_cell_every_five_ticks_then_drains() {
    let mut world = World::new(12);
    let mut life = Life::default();
    for y in 98..=115 {
        for x in 14..=16 {
            for z in 0..=2 {
                world.set(
                    x,
                    y,
                    z,
                    if x == 15 && z == 1 {
                        Block::Air
                    } else {
                        Block::Stone
                    },
                );
            }
        }
    }
    life.change(&mut world, [15, 114, 1], Block::Water);
    for t in 1..=40 {
        if t == 13 {
            restart(&mut life, &mut world);
        }
        // Repeated notifications shouldn't reset or accelerate the deadline.
        life.wake([15, 114, 1]);
        life.tick(&mut world, &[NEAR]);
        for n in 1..=9 {
            assert_eq!(
                world.get(15, 114 - n, 1),
                if n * 5 <= t {
                    Block::FallingWater
                } else {
                    Block::Air
                },
                "t={t}, distance={n}"
            );
        }
    }
    life.change(&mut world, [15, 114, 1], Block::Air);
    for _ in 0..120 {
        life.tick(&mut world, &[NEAR]);
    }
    for y in 98..=114 {
        assert_eq!(world.get(15, y, 1), Block::Air);
    }
}

#[test]
fn an_open_source_falls_first_then_spreads_beside_the_source_and_at_the_floor() {
    let mut world = World::new(12);
    let mut life = Life::default();
    for x in 11..=19 {
        for z in -3..=5 {
            for y in 109..=114 {
                world.set(x, y, z, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
    }
    life.change(&mut world, [15, 113, 1], Block::Water);
    for tick in 1..=20 {
        life.tick(&mut world, &[NEAR]);
        assert_eq!(
            world.get(15, 112, 1),
            if tick >= 5 {
                Block::FallingWater
            } else {
                Block::Air
            }
        );
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            assert_eq!(
                world.get(15 + dx, 113, 1 + dz),
                if tick >= 10 {
                    Block::FlowingWater
                } else {
                    Block::Air
                },
                "tick {tick}"
            );
            assert_eq!(
                world.get(15 + dx, 110, 1 + dz),
                if tick >= 20 {
                    Block::FlowingWater
                } else {
                    Block::Air
                },
                "tick {tick}"
            );
        }
    }
}

#[test]
fn falling_pauses_outside_the_loaded_area_and_resumes_after_a_checkpoint() {
    let (mut world, mut life) = suspended_column();
    for _ in 0..7 {
        life.tick(&mut world, &[NEAR]);
    }
    let before = falling(&life);
    assert_eq!(before.len(), 3);
    for _ in 0..100 {
        life.tick(&mut world, &[[320., 110., 0.]]);
    }
    restart(&mut life, &mut world);
    assert_eq!(falling(&life), before);
    for _ in 0..60 {
        life.tick(&mut world, &[NEAR]);
    }
    assert!(falling(&life).is_empty());
    assert_eq!(world.get(15, 81, 1), Block::Sand);
    assert_eq!(world.get(15, 82, 1), Block::Gravel);
    assert_eq!(world.get(15, 83, 1), Block::Sand);
}

#[test]
fn floor_spread_obeys_range_speed_and_chunk_edges() {
    for (generator, source, flowing, delay, reach) in [
        (Generator::Launch, Block::Water, Block::FlowingWater, 5, 7),
        (Generator::Launch, Block::Lava, Block::FlowingLava, 30, 3),
        (Generator::Nether, Block::Lava, Block::FlowingLava, 10, 7),
    ] {
        let mut world = World::with_generator(12, generator);
        let mut life = Life::default();
        for x in 4..=26 {
            for z in 0..=2 {
                for y in 109..=111 {
                    world.set(
                        x,
                        y,
                        z,
                        if z == 1 && y == 110 && (5..26).contains(&x) {
                            Block::Air
                        } else {
                            Block::Stone
                        },
                    );
                }
            }
        }
        life.change(&mut world, [15, 110, 1], source);
        for t in 1..=delay * (reach + 2) {
            life.tick(&mut world, &[NEAR]);
            for sign in [-1, 1] {
                for n in 1..=reach + 1 {
                    let expected = if n <= reach && n * delay <= t {
                        if source == Block::Water {
                            Block::water(n as u8)
                        } else {
                            flowing
                        }
                    } else {
                        Block::Air
                    };
                    assert_eq!(
                        world.get(15 + sign * n, 110, 1),
                        expected,
                        "{source:?} at tick {t}, distance {n}"
                    );
                }
            }
        }
    }
}

fn suspended_column() -> (World, Life) {
    let mut world = World::new(64);
    let mut life = Life::default();
    for y in 80..=118 {
        world.set(15, y, 1, Block::Air);
    }
    for (y, b) in [
        (80, Block::Stone),
        (109, Block::Stone),
        (110, Block::Sand),
        (111, Block::Gravel),
        (112, Block::Sand),
    ] {
        world.set(15, y, 1, b);
    }
    life.change(&mut world, [15, 109, 1], Block::Air);
    (world, life)
}

fn falling(life: &Life) -> Vec<(u16, f32)> {
    life.visible(NEAR)
        .iter()
        .filter_map(|entity| match entity.body {
            Body::FallingBlock { id, descent } => {
                assert!((1..=2048).contains(&descent));
                Some((id, entity.at[1]))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn mixed_column_peels_off_accelerates_and_lands_in_order_after_reload() {
    let (mut world, mut life) = suspended_column();
    let mut previous = 110.5;
    let mut speed = 0.;
    for t in 1..=60 {
        if matches!(t, 3 | 14 | 31) {
            restart(&mut life, &mut world);
        }
        life.tick(&mut world, &[NEAR]);
        let blocks = falling(&life);
        if t <= 15 {
            assert_eq!(blocks.len(), (t / 2).min(3), "tick {t}");
            if let Some(&(id, y)) = blocks.first() {
                assert_eq!(id, 12);
                assert!(previous - y > speed && previous - y < 0.61);
                speed = previous - y;
                previous = y;
            }
            for pair in blocks.windows(2) {
                assert!(pair[1].1 - pair[0].1 > 1.);
            }
        }
        let placed = (81..=112)
            .filter(|&y| matches!(world.get(15, y, 1), Block::Sand | Block::Gravel))
            .count();
        assert_eq!(placed + blocks.len(), 3, "tick {t}");
    }
    for (y, b) in [(81, Block::Sand), (82, Block::Gravel), (83, Block::Sand)] {
        assert_eq!(world.get(15, y, 1), b);
    }
    assert!(falling(&life).is_empty());
}

#[test]
fn replacing_the_support_before_detachment_cancels_gravity() {
    let (mut world, mut life) = suspended_column();
    life.tick(&mut world, &[NEAR]);
    life.change(&mut world, [15, 109, 1], Block::Stone);
    for _ in 0..30 {
        life.tick(&mut world, &[NEAR]);
    }
    assert_eq!(world.get(15, 110, 1), Block::Sand);
    assert!(falling(&life).is_empty());
}

#[test]
fn torch_under_a_falling_column_yields_drops_instead_of_overwriting_it() {
    let (mut world, mut life) = suspended_column();
    world.set(15, 81, 1, Block::Torch);
    for _ in 0..60 {
        life.tick(&mut world, &[NEAR]);
    }
    assert_eq!(world.get(15, 81, 1), Block::Torch);
    let count: u32 = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if matches!(s.id, 12 | 13) => Some(u32::from(s.count)),
            _ => None,
        })
        .sum();
    assert_eq!(count, 3);
}
