use super::*;
use rustcraft_voxel::{ChunkPos, Column};

#[test]
fn archers_check_overhead_connections_only_when_stepping_up() {
    for kind in [Skeleton, Bogged, Stray, Parched] {
        for margin in [0.39, 1.] {
            for step in [false, true] {
                let (mut l, mut w, id) = seeded_arena(kind, 11241);
                let count = w.loaded_positions().count();
                let origin = [4.31, 116., 16. - margin];
                let mut moved = false;
                for t in 1..=21 {
                    l.entities[0].at = origin;
                    if t == 20 {
                        w.set(3, 118, 15, Block::IronBars);
                        if step {
                            w.set(3, 116, 15, Block::Stone);
                        }
                    }
                    l.time += 1;
                    l.wildlife_step(&mut w, &[Observer::at([8.31, 116., origin[2]])]);
                    if t == 20 {
                        assert_eq!(l.brains[&id].plan.goal, Goal::Skirmish);
                        moved = l.entities[0].at != origin;
                    }
                }
                assert_eq!(w.loaded_positions().count(), count);
                assert!(l.brains[&id].release.is_some());
                assert_eq!(moved, !step, "{kind:?} {margin} step={step}");
            }
        }
    }
}

#[test]
fn a_rising_archer_checks_headroom_above_the_start_of_the_step() {
    for (step, bars) in [(true, true), (true, false), (false, true)] {
        let (mut l, mut w, id) = seeded_arena(Skeleton, 11241);
        let count = w.loaded_positions().count();
        let origin = [4.31, 116., 1.29];
        for t in 1..=20 {
            l.entities[0].at = origin;
            if t == 20 {
                if step {
                    w.set(3, 116, 1, Block::Stone);
                }
                if bars {
                    // Behind the proposed footprint, above the current one.
                    w.set(4, 118, 0, Block::IronBars);
                }
            }
            l.time += 1;
            l.wildlife_step(&mut w, &[Observer::at([8.31, 116., origin[2]])]);
        }
        assert_eq!(w.loaded_positions().count(), count);
        assert_eq!(l.brains[&id].plan.goal, Goal::Skirmish);
        assert_eq!(l.entities[0].at != origin, !(step && bars));
    }
}

fn strafe(block: Block, margin: f32, loaded: bool, stair: bool) -> (bool, bool) {
    let (mut l, mut w, id) = seeded_arena(Skeleton, 11241);
    let origin = [4.31, 116., 16. - margin];
    let player = [8.31, 116., origin[2]];
    if loaded {
        for x in -1..=1 {
            for z in -1..=1 {
                let pos = ChunkPos { x, z };
                if w.loaded(pos).is_none() {
                    w.install(pos, Column::empty_for(w.generator()));
                }
            }
        }
    }
    let count = w.loaded_positions().count();
    let mut moved = false;
    let mut detoured = false;
    for t in 1..=21 {
        l.entities[0].at = origin;
        if t == 20 {
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            let z = origin[2].floor() as i32;
            w.set(3, 116, z, block);
            if block == Block::Stone {
                w.set(3, 117, z, block);
                w.set(3, 118, z, block);
            }
            if stair {
                w.set(3, 116, z + 1, Block::CutCopperStairsNorth);
            }
        }
        l.time += 1;
        l.wildlife_step(&mut w, &[Observer::at(player)]);
        assert_eq!(
            w.loaded_positions().count(),
            count,
            "{block:?} {margin} t{t}"
        );
        if t >= 20 {
            let brain = &l.brains[&id];
            assert_eq!(brain.plan.goal, Goal::Skirmish);
            assert_eq!(brain.plan.focus, Some(Focus::Player(0)));
            assert_eq!(brain.release.is_some(), t == 21);
            if t == 20 {
                moved = l.entities[0].at != origin;
                let nav = serde_json::to_value(&brain.navigation).unwrap();
                detoured = !nav["route"].as_array().unwrap().is_empty();
            }
        }
    }
    (moved, detoured)
}

#[test]
fn a_blocked_archer_searches_for_a_detour_only_in_loaded_terrain() {
    for block in [Block::Stone, Block::Fire] {
        for margin in [0.39, 1., 3.] {
            for loaded in [true, false] {
                assert_eq!(strafe(block, margin, loaded, false), (false, true));
            }
        }
    }
}

#[test]
fn archers_check_connected_neighbors_before_a_sidestep() {
    for block in [Block::IronBars, Block::Fence] {
        for margin in [0.39, 1., 3.] {
            for loaded in [true, false] {
                assert_eq!(
                    strafe(block, margin, loaded, false),
                    (loaded || margin == 3., false)
                );
            }
        }
    }
    // A bar can inspect a stair's neighbors two cells from the body.
    for loaded in [true, false] {
        assert_eq!(strafe(Block::IronBars, 1.5, loaded, true), (loaded, false));
    }
}
