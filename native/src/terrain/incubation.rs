//! Tiny shells share the picking envelope of the entire clutch.
use super::{Block, ColumnVertex, color, face_tile, water};
use rustcraft_voxel::shape::Bounds;

const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
    Bounds { min, max }
}

// Three pairs of folded arms. Rotate the pose with the face.
const fn ghast() -> [Bounds; 7] {
    let mut parts = [piece([4, 1, 4], [12, 10, 12]); 7];
    let mut i = 0;
    while i < 3 {
        let z = 4 + i as u8 * 3;
        // The center pair are tucked under the cheeks. Extend the
        // outer pairs a texel farther without crossing the picking box.
        let inset = (i == 1) as u8;
        parts[i + 1] = piece([3 + inset, 0, z], [6, 1, z + 2]);
        parts[i + 4] = piece([10, 0, z], [13 - inset, 1, z + 2]);
        i += 1;
    }
    parts
}

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    const NORTH: [Bounds; 7] = ghast();
    const EAST: [Bounds; 7] = {
        let mut parts = ghast();
        let mut i = 0;
        while i < parts.len() {
            parts[i].min.swap(0, 2);
            parts[i].max.swap(0, 2);
            i += 1;
        }
        parts
    };
    if let Some((turn, _, _)) = block.dried_ghast_state() {
        return if turn % 2 == 0 { &NORTH } else { &EAST };
    }
    const SINGLE: [Bounds; 1] = [piece([6, 0, 6], [10, 7, 10])];
    const CLUTCH: [Bounds; 4] = [
        piece([2, 0, 3], [6, 7, 7]),
        piece([9, 0, 9], [13, 6, 13]),
        piece([10, 0, 2], [14, 7, 6]),
        piece([3, 0, 10], [7, 6, 14]),
    ];
    match block.turtle_eggs().unwrap().0 {
        1 => &SINGLE,
        count => &CLUTCH[..usize::from(count)],
    }
}

// The source lies below the grid line. Follow the same two triangles as
// the water mesh, including raised corners next to a waterfall. Studio
// can also display the isolated membrane without the supporting water.
pub(super) fn spawn(
    mesh: &mut Vec<ColumnVertex>,
    [x, y, z]: [i32; 3],
    [u, v, w]: [i32; 3],
    read: &impl Fn([i32; 3]) -> Block,
    light: u8,
) {
    let below = [u, v - 1, w];
    let heights = if read(below).water_material().is_water_source() {
        water::corners(below, read)
    } else {
        [1.; 4]
    };
    let tile = face_tile(Block::Frogspawn, 1);
    for upper in [true, false] {
        let rgb = color(Block::Frogspawn, 1, upper);
        let rim = if upper { 3. / 256. } else { 2. / 256. };
        for i in if upper { [0, 1, 2, 3] } else { [0, 3, 2, 1] } {
            let (dx, dz) = [(0, 0), (0, 1), (1, 1), (1, 0)][i];
            let pos = [
                (x + dx) as f32,
                (y - 1) as f32 + heights[i] + rim,
                (z + dz) as f32,
            ];
            mesh.push(ColumnVertex::new(pos, rgb, tile, light, 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, mesh_column, partial_block, tile_index};
    use crate::textures::incubation as art;
    use rustcraft_voxel::{ChunkPos, Generator, World, shape};

    #[test]
    fn every_stage_reaches_terrain_and_fits_inside_its_pick_box() {
        let mut world = World::with_generator(7, Generator::Tall);
        let chunk = ChunkPos { x: 0, z: 0 };
        let mut counts = [0; 4];
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4373..=4376))
        {
            counts[usize::from(b.launch_id() - 4373)] += 1;
            assert!(partial_block(b));
            let shape = shape::item(b);
            let bounds = shape.parts()[0];
            let parts = crate::terrain::visual_parts(b, &shape);
            for part in parts {
                for i in 0..3 {
                    assert!(
                        bounds.min[i] <= part.min[i] && bounds.max[i] >= part.max[i],
                        "{b:?}"
                    );
                }
            }
            if let Some((n, _)) = b.turtle_eggs() {
                assert_eq!(parts.len(), usize::from(n));
                assert!(parts.iter().all(|p| p.min[1] == 0));
            }
            if let Some((turn, _, _)) = b.dried_ghast_state() {
                let dirs = [(2, false), (0, true), (2, true), (0, false)];
                for (i, (axis, positive)) in dirs.into_iter().enumerate() {
                    assert_eq!(face_index(b, axis, positive) == 0, i == usize::from(turn));
                }
            }
            let expected = [0, 1, 2].map(|face| tile_index(face_tile(b, face)));
            assert!(expected.iter().all(|&tile| art::index(tile).is_some()));
            world.set(8, 110, 8, b);
            let (verts, _) = mesh_column(chunk, world.column(chunk), [None; 8]);
            let mut tiles = Vec::new();
            for v in &verts {
                let tile = u32::from((v.material & 511) | ((v.material >> 3) & 3584));
                if art::index(tile).is_some() {
                    assert!(expected.contains(&tile));
                    tiles.push(tile);
                }
            }
            assert!(expected.iter().all(|tile| tiles.contains(tile)), "{b:?}");
            assert_eq!(
                verts
                    .iter()
                    .any(|v| v.translucent() && v.position()[1] >= 110.),
                b.is_waterlogged()
            );
        }
        assert_eq!(counts, [32, 1, 3, 12]);
    }

    #[test]
    fn spawn_rides_the_same_corner_heights_as_source_water() {
        let mut mesh = vec![];
        let read = |p: [i32; 3]| match p {
            [0, 0, 0] | [1, 0..=1, 1] => Block::Water,
            _ => Block::Air,
        };
        spawn(&mut mesh, [0, 1, 0], [0, 1, 0], &read, 240);
        assert_eq!(mesh.len(), 8);
        for v in mesh {
            let [x, y, z] = v.position();
            let surface = if x == 1. && z == 1. {
                1.
            } else {
                water::SOURCE_HEIGHT
            };
            assert!((2. / 256. ..=3. / 256.).contains(&(y - surface)));
        }
    }
}
