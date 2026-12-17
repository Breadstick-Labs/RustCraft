use super::*;
use rustcraft_voxel::{Block::*, World};

#[test]
fn packed_trail_mesh_meets_each_step_at_the_column_seam() {
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let mut world = World::new(19);
        let (x, z) = (if dx < 0 { 0 } else { 15 }, if dz < 0 { 0 } else { 15 });
        let y = 115;
        let pos = ChunkPos::at(x, z);
        world.set(x, y - 1, z, Stone);
        world.set(x + dx, y, z + dz, Stone);
        for block in [
            Rail,
            PoweredRail,
            ActiveRail,
            DetectorRail,
            ActiveDetectorRail,
            RedstoneWire,
            LitWire,
        ] {
            world.set(x, y, z, block);
            for joined in [true, false, true] {
                world.set(x + dx, y + 1, z + dz, if joined { block } else { Air });
                let (mesh, _) = mesh_column(
                    pos,
                    world.loaded(pos).unwrap(),
                    neighbors(pos).map(|p| world.loaded(p)),
                );
                let mut min = 2.0_f32;
                let mut max = -1.0_f32;
                for vertex in mesh.iter().filter(|v| v.material & 511 == 509) {
                    let [u, h, v] = vertex.position();
                    let height = h - y as f32;
                    min = min.min(height);
                    max = max.max(height);
                    if block.launch_id() != 55 {
                        let along = (u - x as f32 - 0.5) * dx as f32
                            + (v - z as f32 - 0.5) * dz as f32
                            + 0.5;
                        let grade = if joined { along } else { 0. };
                        assert!(
                            (-0.003..0.12).contains(&(height - grade)),
                            "{block:?} [{dx},{dz}] {height} vs {grade}"
                        );
                    }
                }
                // The first tie is inset. The steel reaches the low edge
                // 0.057 blocks above the floor and runs up one full block.
                if block.launch_id() != 55 && joined {
                    assert!((min - 0.057).abs() < 0.003, "{block:?} [{dx},{dz}] {min}");
                    assert!((max - 1.107).abs() < 0.003, "{block:?} [{dx},{dz}] {max}");
                } else {
                    assert!(min.abs() < 0.02, "{block:?} [{dx},{dz}] {min}");
                    assert_eq!(max >= 1., joined, "{block:?} [{dx},{dz}] {max}");
                }
            }
        }
    }
}
