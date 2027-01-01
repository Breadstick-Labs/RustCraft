use rustcraft_survival::{Stack, life::Life, placement};
use rustcraft_voxel::{Block::*, Generator, World, player::Player};

#[test]
fn empty_bucket_targets_seed_64_source_through_its_mouth() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    assert_eq!(w.get(1504, -29, -1311), Lava);
    assert_eq!(w.get(1503, -29, -1311).launch_id(), 10);
    let mut player = Player::in_world(&w);
    player.relocate([1503.25, -30.12, -1310.5]);
    player.yaw = std::f32::consts::FRAC_PI_2;
    player.pitch = 0.;
    let hit = |w: &mut World, id| {
        placement::target(w, &player, Some(Stack::one(id)))
            .unwrap()
            .hit
            .0
    };
    assert_eq!(hit(&mut w, 325), [1504, -29, -1311]);
    assert_eq!(hit(&mut w, 374), [1503, -29, -1311]);
    let mut life = Life::default();
    let mut actor = rustcraft_survival::life::Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(325));
    let target = placement::target(&mut w, &player, actor.pack.items.belt[0]).unwrap();
    let aim = rustcraft_survival::life::Aim {
        feet: player.feet,
        direction: player.forward().into(),
        slot: 0,
        hit: Some(target.hit),
        can_place: target.clear_of(&player),
    };
    life.act_from(
        &mut w,
        &mut actor,
        aim,
        false,
        Some(rustcraft_survival::life::Command::Use),
        Some(&player),
    );
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(327)));
    assert_eq!(w.get(1504, -29, -1311), Air);
    assert_eq!(w.get(1503, -29, -1311), LavaFlow2);
    w.set(1504, -29, -1311, Stone);
    w.set(1505, -29, -1311, Lava);
    assert_eq!(hit(&mut w, 325), [1504, -29, -1311]);
}

fn trench() -> (Life, World) {
    let mut w = World::with_generator(7, Generator::End);
    for x in 5..=11 {
        for y in 108..=110 {
            for z in 7..=9 {
                w.set(
                    x,
                    y,
                    z,
                    if (6..=10).contains(&x) && y == 110 && z == 8 {
                        Air
                    } else {
                        Stone
                    },
                );
            }
        }
    }
    (Life::default(), w)
}
const NEAR: [f32; 3] = [8.5, 112., 8.5];

#[test]
fn supported_two_source_renewal_precedes_a_waterfall() {
    let (mut life, mut w) = trench();
    for x in [7, 9] {
        life.change(&mut w, [x, 110, 8], Water);
    }
    life.change(&mut w, [8, 111, 8], Water);
    for _ in 0..5 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(8, 110, 8), Water);
}

#[test]
fn a_draining_water_arm_cannot_starve_a_cobblestone_generator() {
    let (mut life, mut w) = trench();
    w.set(7, 109, 8, Air);
    life.change(&mut w, [6, 110, 8], Water);
    for _ in 0..20 {
        life.tick(&mut w, &[NEAR]);
    }
    life.change(&mut w, [10, 110, 8], Lava);
    for cycle in 0..3 {
        for _ in 0..95 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(w.get(8, 110, 8), Cobblestone, "cycle {cycle}");
        assert_eq!(w.get(6, 110, 8), Water);
        assert_eq!(w.get(10, 110, 8), Lava);
        life.change(&mut w, [8, 110, 8], Air);
    }
}

#[test]
fn placed_source_wakes_a_dry_column_only_when_it_arrives() {
    use rustcraft_voxel::{ChunkPos, Column};
    for (source, delay, expected) in [(Water, 5, FlowingWater), (Lava, 30, LavaFlow2)] {
        let mut w = World::with_generator(7, Generator::End);
        let mut life = Life::default();
        w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
        for [x, y, z] in [[15, 109, 8], [15, 110, 7], [15, 110, 9], [14, 110, 8]] {
            w.set(x, y, z, Stone);
        }
        life.change(&mut w, [15, 110, 8], source);
        for t in 1..=delay {
            life.environment.tick(&mut w, t, &[NEAR]);
        }
        assert_eq!(w.loaded_count(), 1);
        w.install(ChunkPos { x: 1, z: 0 }, Column::empty_for(w.generator()));
        for t in 1..=delay {
            life.environment.tick(&mut w, delay + t, &[NEAR]);
            assert_eq!(
                w.loaded_block([16, 110, 8]),
                Some(if t == delay { expected } else { Air })
            );
        }

        // Remove the supply while the downstream edit is off the server.
        let east = ChunkPos { x: 1, z: 0 };
        w.unload(east);
        life.change(&mut w, [15, 110, 8], Air);
        assert_eq!(w.loaded_count(), 1);
        w.install(east, Column::empty_for(w.generator()));
        assert_eq!(w.loaded_block([16, 110, 8]), Some(expected));
        for t in 1..=delay {
            life.environment.tick(&mut w, 2 * delay + t, &[NEAR]);
        }
        assert_eq!(w.loaded_block([16, 110, 8]), Some(Air));
        assert_eq!(w.loaded_block([15, 110, 8]), Some(Air));
    }
}

#[test]
fn removing_lava_and_pouring_again_restarts_the_clock() {
    let (mut life, mut w) = trench();
    life.change(&mut w, [8, 110, 8], Lava);
    for _ in 0..29 {
        life.tick(&mut w, &[NEAR]);
    }
    life.change(&mut w, [8, 110, 8], Air);
    life.change(&mut w, [8, 110, 8], Lava);
    for t in 1..=30 {
        life.tick(&mut w, &[NEAR]);
        assert_eq!(w.get(9, 110, 8), if t == 30 { LavaFlow2 } else { Air });
    }
}

#[test]
fn server_source_rules_are_independent_and_survive_a_checkpoint() {
    for (source, delay, stream) in [(Water, 5, FlowingWater), (Lava, 30, LavaFlow2)] {
        for enabled in [false, true] {
            let (mut life, mut w) = trench();
            life.rules.water_source_conversion = if source == Water { enabled } else { !enabled };
            life.rules.lava_source_conversion = !life.rules.water_source_conversion;
            for x in [7, 9] {
                life.change(&mut w, [x, 110, 8], source);
            }
            for _ in 1..delay {
                life.tick(&mut w, &[NEAR]);
            }
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.tick(&mut w, &[NEAR]);
            assert_eq!(w.get(8, 110, 8), if enabled { source } else { stream });
        }
    }
}

#[test]
fn cooling_resolves_on_contact_in_both_placement_orders() {
    for (hot, product) in [
        (Lava, Obsidian),
        (LavaFlow6, Cobblestone),
        (FallingLava, Cobblestone),
    ] {
        for reverse in [true, false] {
            let (mut life, mut w) = trench();
            let mut pours = [([8, 110, 8], hot), ([7, 110, 8], Water)];
            if reverse {
                pours.reverse();
            }
            for (cell, b) in pours {
                life.change(&mut w, cell, b);
            }
            assert_eq!(w.get(8, 110, 8), product);
            assert_eq!(w.get(7, 110, 8), Water);
        }
    }
}

#[test]
fn open_floors_settle_into_the_expected_diamonds() {
    use rustcraft_voxel::{Block, ChunkPos, Column};
    for (g, source, delay, radius, total) in [
        (Generator::Trials, Water, 5, 7, 113),
        (Generator::Trials, Lava, 30, 3, 25),
        (Generator::TallNether, Lava, 10, 7, 113),
    ] {
        let mut w = World::with_generator(7, g);
        for x in -1..=1 {
            for z in -1..=1 {
                w.install(ChunkPos { x, z }, Column::empty_for(g));
            }
        }
        for x in -16..=16 {
            for z in -16..=16 {
                w.set(x, 109, z, Stone);
            }
        }
        let mut life = Life::default();
        life.change(&mut w, [0, 110, 0], source);
        for t in 1..=delay * 12 {
            life.environment.tick(&mut w, t, &[NEAR]);
            if t == delay - 1 {
                assert_eq!(w.get(1, 110, 0), Air);
            }
            if t == delay {
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    assert!(w.get(x, 110, z).is_fluid());
                }
                assert_eq!(w.get(1, 110, 1), Air);
            }
        }
        let mut wet = 0;
        for x in -9_i32..=9 {
            for z in -9_i32..=9 {
                let distance = x.abs() + z.abs();
                let expected = if distance > radius {
                    Air
                } else if source == Water {
                    Block::water(distance as u8)
                } else {
                    Block::lava(distance as u8 * if g.is_nether() { 1 } else { 2 })
                };
                let cell = w.get(x, 110, z);
                assert_eq!(cell, expected, "{g:?} {source:?} at {x},{z}");
                wet += i32::from(cell.is_fluid());
            }
        }
        assert_eq!(wet, total);
    }
}

#[test]
fn three_adjacent_sources_open_a_side_exit_during_the_first_drop() {
    for feeds in [2, 3] {
        let (mut life, mut w) = trench();
        w.set(8, 109, 8, Air);
        for (x, z) in [(7, 8), (8, 7), (8, 9)].into_iter().take(feeds) {
            life.change(&mut w, [x, 110, z], Water);
        }
        life.change(&mut w, [8, 110, 8], Water);
        for _ in 0..5 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(w.get(8, 109, 8), FallingWater);
        assert_eq!(
            w.get(9, 110, 8),
            if feeds == 3 { FlowingWater } else { Air }
        );
    }
}
