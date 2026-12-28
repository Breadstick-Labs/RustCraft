//! Check the actual packed height, light and material at a signed seam.
use super::*;
use rustcraft_voxel::{Block::*, Generator, World};

fn mesh(w: &World, x: i32) -> Vec<ColumnVertex> {
    let pos = ChunkPos::at(x, 0);
    mesh_column(
        pos,
        w.loaded(pos).unwrap(),
        neighbors(pos).map(|p| w.loaded(p)),
    )
    .0
}

fn space() -> World {
    let mut w = World::with_generator(64, Generator::Trials);
    for x in -1..=0 {
        for z in -1..=0 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    w
}

#[test]
fn changing_only_lava_depth_rebuilds_both_sides_of_a_signed_seam() {
    let mut w = space();
    for x in -2..=2 {
        w.set(x, -30, 0, Stone);
        for z in [-1, 1] {
            w.set(x, -29, z, Stone);
        }
    }
    w.set(0, -29, 0, LavaFlow4);
    w.set(1, -29, 0, LavaFlow2);
    w.set(2, -29, 0, Lava);
    // Amount six drops to two after the left inlet disappears.
    for (source, flow, edge) in [(Lava, LavaFlow2, 142.), (Air, LavaFlow6, 85.)] {
        w.set(-2, -29, 0, source);
        w.set(-1, -29, 0, flow);
        for x in [-1, 0] {
            let vertices = mesh(&w, x);
            let mut found = false;
            for face in vertices.as_chunks::<4>().0 {
                let tile = face[0].material & 511;
                if !matches!(tile / 3, 10 | 11) {
                    continue;
                }
                assert!(
                    face.iter()
                        .all(|v| !v.translucent() && v.color_light[3] & 15 == 15)
                );
                let points = face.map(ColumnVertex::position);
                assert!(!points.iter().all(|p| p[0] == 0.), "internal lava wall");
                if tile % 3 != 1 || points[0][0] != x as f32 {
                    continue;
                }
                let heights = points.map(|p| p[1] + 29.);
                assert_eq!(
                    heights,
                    water::corners([x, -29, 0], |p| w.loaded_block(p).unwrap())
                );
                let shared = if x < 0 {
                    [heights[2], heights[3]]
                } else {
                    [heights[0], heights[1]]
                };
                assert_eq!(shared, [edge / 256.; 2]);
                assert!(!found, "duplicate top");
                found = true;
            }
            assert!(found);
        }
    }
    for x in -2..=2 {
        w.set(x, -29, 0, Air);
    }
    for x in [-1, 0] {
        assert!(
            mesh(&w, x)
                .iter()
                .all(|v| !matches!((v.material & 511) / 3, 10 | 11))
        );
    }
}

#[test]
fn a_lava_pool_keeps_the_submerged_wall_and_greedy_flat_top() {
    let mut w = space();
    for x in 2..=6 {
        for z in 1..=3 {
            w.set(x, -30, z, Stone);
            w.set(x, -29, z, Lava);
        }
    }
    w.set(1, -29, 2, Obsidian);
    let vertices = mesh(&w, 1);
    let mut tops = 0;
    let mut wall = false;
    for face in vertices.as_chunks::<4>().0 {
        let tile = face[0].material & 511;
        let p = face.map(ColumnVertex::position);
        if tile == 11 * 3 + 1 {
            tops += 1;
            assert!(p.iter().all(|v| v[1] == -29. + water::SOURCE_HEIGHT));
        }
        wall |= tile / 3 == Obsidian.launch_id() && p.iter().all(|v| v[0] == 2.);
    }
    assert_eq!(tops, 1);
    assert!(wall);
}

#[test]
fn a_fall_meets_the_outlet_and_never_interpolates_with_water() {
    let mut w = space();
    for y in -29..=-25 {
        w.set(-1, y, 0, FallingLava);
    }
    w.set(-1, -24, 0, Lava);
    w.set(0, -29, 0, LavaFlow2);
    w.set(1, -29, 0, Water);
    let surface = water::corners([0, -29, 0], |p| w.loaded_block(p).unwrap());
    assert_eq!([surface[0], surface[1]], [1.; 2]);
    assert!(surface[2] < 0.5 && surface[3] < 0.5);
    let vertices = mesh(&w, -1);
    let mut faces = 0;
    for quad in vertices.as_chunks::<4>().0 {
        if quad[0].material & 511 != 30 {
            continue;
        }
        let p = quad.map(ColumnVertex::position);
        assert!(!p.iter().all(|v| v[1] == p[0][1]));
        assert!(p.iter().all(|v| v[1].fract() == 0.));
        faces += 1;
    }
    assert_eq!(faces, 19);
}
