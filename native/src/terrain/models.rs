//! Mesh inset shapes from the same sixteenth-block bounds used for picking.
//! Only remove faces whose entire footprint meets another solid surface.
use super::*;
use rustcraft_voxel::{
    lighting::ColumnLight,
    shape::{self, Bounds, Shape},
};

fn shape_at(p: [i32; 3], block: Block, read: &impl Fn([i32; 3]) -> Block) -> Shape {
    let [x, y, z] = p;
    let neighbors = if shape::connected(block) {
        [
            read([x - 1, y, z]),
            read([x + 1, y, z]),
            read([x, y, z - 1]),
            read([x, y, z + 1]),
        ]
    } else {
        [Block::Air; 4]
    };
    shape::at(block, neighbors, false)
}

// An opaque partial block can have zero light at its center even when
// the narrow strip of ground around its base is in direct sunlight.
// Sample the exposed rim in the plane of the face, channel by channel.
pub(super) fn surface_light(
    p: [i32; 3],
    axis: usize,
    field: &ColumnLight,
    read: &impl Fn([i32; 3]) -> Block,
) -> u8 {
    let mut light = field.sample(p);
    if light == 0 {
        let block = read(p);
        if !OCCLUDES[block as usize] || !partial_block(block) {
            return light;
        }
        for side in [(axis + 1) % 3, (axis + 2) % 3] {
            for offset in [-1, 1] {
                let mut q = p;
                q[side] += offset;
                let sample = field.sample(q);
                light = (light & 0xf0).max(sample & 0xf0) | (light & 15).max(sample & 15);
            }
        }
    }
    light
}

fn covered(bounds: &Bounds, other: &[Bounds], axis: usize, positive: bool, plane: u8) -> bool {
    other.iter().any(|part| {
        let contact = if positive { part.min } else { part.max };
        contact[axis] == plane
            && [(axis + 1) % 3, (axis + 2) % 3]
                .into_iter()
                .all(|i| part.min[i] <= bounds.min[i] && part.max[i] >= bounds.max[i])
    })
}

pub(super) fn append(
    mesh: &mut Vec<ColumnVertex>,
    pos: ChunkPos,
    p: [i32; 3],
    block: Block,
    read: &impl Fn([i32; 3]) -> Block,
    field: &ColumnLight,
) {
    let base = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ];
    let shape = shape_at(p, block, read);
    let parts = visual_parts(block, &shape);
    for part in parts {
        let material = match (block.launch_id(), part.min[1], part.max[1]) {
            (26, 9, _) => Block::Wool,
            (26, _, 3) => Block::Planks,
            _ => block,
        };
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for positive in [false, true] {
                // Flat, full-width tops go through the greedy terrain pass.
                if axis == 1 && positive && shape::layer_height(block).is_some() {
                    continue;
                }
                let mut outside = p;
                outside[axis] += if positive { 1 } else { -1 };
                let plane = if positive {
                    part.max[axis]
                } else {
                    part.min[axis]
                };
                if plane == if positive { 16 } else { 0 } {
                    let neighbor = read(outside);
                    // Cutout materials retain the surface behind their holes.
                    if visibility::solid(neighbor)
                        || partial_block(neighbor)
                            && (neighbor == block
                                || !matches!(
                                    neighbor.launch_id(),
                                    64 | 65 | 71 | 96 | 101 | 102 | 111
                                ))
                            && covered(
                                part,
                                visual_parts(neighbor, &shape_at(outside, neighbor, read)),
                                axis,
                                positive,
                                16 - plane,
                            )
                    {
                        continue;
                    }
                } else if covered(part, parts, axis, positive, plane) {
                    continue;
                }
                let light = if OCCLUDES[block as usize] {
                    surface_light(outside, axis, field, read)
                } else {
                    field.sample(p)
                };
                let face = part_face(material, part, axis, positive);
                let tile = face_tile(material, face);
                let rgb = color(material, axis, positive);
                let order = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                for i in order {
                    let mut point = part.min;
                    point[axis] = plane;
                    if i == 1 || i == 2 {
                        point[u] = part.max[u];
                    }
                    if i >= 2 {
                        point[v] = part.max[v];
                    }
                    let xyz = std::array::from_fn(|i| base[i] as f32 + f32::from(point[i]) / 16.);
                    mesh.push(ColumnVertex::new(xyz, rgb, tile, light, 0));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Generator, World};

    #[test]
    fn cactus_has_a_lit_sand_rim_and_no_buried_caps() {
        let mut w = World::with_generator(64, Generator::End);
        let pos = ChunkPos::at(-513, 512);
        w.set(-513, 121, 512, Block::Sand);
        for y in 122..=124 {
            w.set(-513, y, 512, Block::Cactus);
        }
        let (mesh, _) = mesh_column(pos, w.column(pos), [None; 8]);
        let faces: Vec<_> = mesh
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|q| (q[0].material & 511) / 3 == 81)
            .collect();
        assert_eq!(faces.len(), 13);
        for face in faces {
            assert!(face.iter().all(|v| v.color_light[3] >> 4 == 15));
            if face[0].material & 511 != 81 * 3 {
                assert!(face.iter().all(|v| v.position()[1] == 125.));
            }
        }
        let sand = mesh
            .as_chunks::<4>()
            .0
            .iter()
            .find(|q| q[0].material & 511 == 12 * 3 + 1)
            .unwrap();
        assert!(sand.iter().all(|v| v.color_light[3] >> 4 == 15));
        assert_eq!(
            sand.iter()
                .map(|v| v.position()[0])
                .fold(f32::INFINITY, f32::min),
            -513.
        );
    }

    #[test]
    fn full_width_layers_merge_at_their_pick_height_without_a_buried_floor() {
        for (block, top) in [
            (Block::SnowLayer, 1. / 16.),
            (Block::Slab, 0.5),
            (Block::Farmland, 15. / 16.),
        ] {
            let mut world = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(-516, 514);
            for x in -516..=-514 {
                for z in 514..=516 {
                    world.set(x, 121, z, Block::Grass);
                    world.set(x, 122, z, block);
                }
            }
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let planes = |y: f32| {
                mesh.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|quad| quad.iter().all(|v| v.position()[1] == y))
                    .count()
            };
            assert_eq!(planes(122.), 0, "{block:?} interior");
            assert_eq!(planes(122. + top), 1, "{block:?} top");
            world.set(-515, 122, 515, Block::Air);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let floor = mesh
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|q| q.iter().all(|v| v.position()[1] == 122.))
                .count();
            assert_eq!(floor, 1, "{block:?} exposes only the missing cell");
        }
    }

    #[test]
    fn shared_faces_disappear_across_a_chunk_edge_but_inset_sides_remain() {
        for (block, inset) in [
            (Block::Cactus, true),
            (Block::Glass, false),
            (Block::GlassPane, false),
            (Block::IronBars, false),
            (Block::Slab, false),
        ] {
            let mut w = World::with_generator(64, Generator::End);
            let pos = ChunkPos::at(-513, 512);
            for x in [-513, -512] {
                w.set(x, 123, 512, block);
            }
            let east = w.column(ChunkPos::at(-512, 512)).clone();
            let mut neighbors = [None; 8];
            neighbors[1] = Some(&east);
            let (mesh, _) = mesh_column(pos, w.column(pos), neighbors);
            assert!(!mesh.is_empty());
            let planes = |x: f32| {
                mesh.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|q| q.iter().all(|v| v.position()[0] == x))
                    .count()
            };
            assert_eq!(planes(-512.), 0, "{block:?} seam");
            assert_eq!(
                planes(-512. - 1. / 16.),
                usize::from(inset),
                "{block:?} inset"
            );
            if matches!(block, Block::GlassPane | Block::IronBars) {
                // No cap between a connected pane's central post and its arm.
                assert_eq!(planes(-513. + 9. / 16.), 0);
            }
        }
    }
}
