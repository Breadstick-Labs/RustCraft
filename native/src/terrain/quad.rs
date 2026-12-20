//! One GPU instance per terrain quad. The four corners share one material,
//! RGB tint and light sample. Keep X and Z at full world precision even for
//! curved tracks and other models whose coordinates do not lie on a grid.
use super::{ChunkPos, Column, ColumnVertex, mesh_column};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ColumnQuad {
    xz: [[f32; 2]; 4],
    color_light: [u8; 4],
    material: u16,
    height: u16,
    corners: u32,
}

const AO: u16 = 3 << 10;
const SLOPE: u16 = 1 << 14;

impl ColumnQuad {
    pub(crate) fn translucent(&self) -> bool {
        super::translucent(self.material)
    }

    fn new(face: &[ColumnVertex; 4]) -> Self {
        let [a, b, c, d] = *face;
        debug_assert!(
            face.iter()
                .all(|v| v.color_light == a.color_light && v.material & !AO == a.material & !AO)
        );
        let mut quad = Self {
            xz: face.map(|v| v.xz),
            color_light: a.color_light,
            material: a.material,
            height: a.height,
            corners: 0,
        };
        // Greedy rectangles can span the full column. Keep both absolute
        // heights and a two-bit ambient occlusion value at every corner.
        if (b.height == a.height && d.height == c.height)
            || (b.height == c.height && d.height == a.height)
        {
            quad.corners = u32::from(c.height)
                | (u32::from(b.height == c.height) << 16)
                | (u32::from((a.material & AO) >> 10) << 24)
                | (u32::from((b.material & AO) >> 10) << 26)
                | (u32::from((c.material & AO) >> 10) << 28)
                | (u32::from((d.material & AO) >> 10) << 30);
        } else {
            // Non-rectangular faces (fluid, plants, sloped rail parts) are
            // local to a block, with uniform shade and independent heights.
            // Three signed ten-bit offsets retain every 1/256-block step.
            debug_assert!(face.iter().all(|v| v.material == a.material));
            let offset = |v: ColumnVertex| {
                let biased = i32::from(v.height) - i32::from(a.height) + 512;
                debug_assert!((0..1024).contains(&biased));
                biased as u32
            };
            quad.material |= SLOPE;
            quad.corners = offset(b) | (offset(c) << 10) | (offset(d) << 20);
        }
        quad
    }
}

/// Pack on the mesh worker, before the stream queues an upload. The
/// translucent suffix and both windings of thin panels stay in draw order.
pub(crate) fn column_quads(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
) -> (Vec<ColumnQuad>, Box<[u8]>) {
    let (vertices, light) = mesh_column(pos, column, neighbors);
    let (faces, tail) = vertices.as_chunks::<4>();
    debug_assert!(tail.is_empty());
    (faces.iter().map(ColumnQuad::new).collect(), light)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{VARIANT_TINT, pack_tile};
    use rustcraft_voxel::{Block, Generator, World};

    // Reconstruct the four shader inputs independently, including the
    // material bits that affect the opaque and translucent draw ranges.
    fn decode(q: &ColumnQuad, vertex: usize) -> ColumnVertex {
        let mut height = q.height;
        let mut material = q.material & !SLOPE;
        if q.material & SLOPE != 0 {
            if vertex != 0 {
                let delta = (q.corners >> (10 * (vertex - 1))) & 1023;
                height = (u32::from(height) + delta - 512) as u16;
            }
        } else {
            let turn = (q.corners >> 16) & 1;
            if (vertex as u32 + turn) & 2 != 0 {
                height = q.corners as u16;
            }
            let shade = ((q.corners >> (24 + vertex * 2)) & 3) as u16;
            material = (material & !AO) | (shade << 10);
        }
        ColumnVertex {
            xz: q.xz[vertex],
            color_light: q.color_light,
            height,
            material,
        }
    }

    fn check(face: &[ColumnVertex; 4]) {
        let quad = ColumnQuad::new(face);
        for (i, vertex) in face.iter().enumerate() {
            let restored = decode(&quad, i);
            assert_eq!(bytemuck::bytes_of(&restored), bytemuck::bytes_of(vertex));
            assert_eq!(quad.translucent(), vertex.translucent());
        }
    }

    #[test]
    fn packed_faces_keep_both_height_orders_and_all_four_corner_shades() {
        assert_eq!(std::mem::size_of::<ColumnQuad>(), 44);
        for (index, tint) in [(24, 0), (60, VARIANT_TINT), (904, 0), (1346, VARIANT_TINT)] {
            for ao in 0u32..=255 {
                for heights in [[0, 0, 65535, 65535], [65535, 0, 0, 65535], [32; 4]] {
                    let face = std::array::from_fn(|i| ColumnVertex {
                        xz: [-25000.25 + i as f32 * 0.125, 17000.75],
                        color_light: [31, 115, 252, 0xea],
                        height: heights[i],
                        material: ColumnVertex::new(
                            [0.; 3],
                            [0.; 3],
                            pack_tile(index) | tint,
                            0,
                            ((ao >> (2 * i)) & 3) as u8,
                        )
                        .material,
                    });
                    check(&face);
                }
            }
        }
    }

    #[test]
    fn local_slopes_preserve_fractional_heights_at_the_offset_limits() {
        for heights in [
            [512, 0, 1023, 666],
            [65535, 65534, 65023, 65289],
            [0, 1, 3, 511],
        ] {
            let face = std::array::from_fn(|i| ColumnVertex {
                xz: [-(i as f32) * 0.07, 3.125],
                color_light: [0, 0, 0, 0x1f],
                height: heights[i],
                material: 24 | (2 << 10),
            });
            check(&face);
        }
    }

    #[test]
    fn every_state_preserves_draw_order_water_and_corner_bytes() {
        let mut world = World::with_generator(43, Generator::End);
        let pos = ChunkPos::at(-511, 516);
        let mut checked = 0;
        for batch in Block::ALL.chunks(64) {
            for (i, &block) in batch.iter().enumerate() {
                world.set(
                    -512 + (i % 8) as i32 * 2,
                    110,
                    512 + (i / 8) as i32 * 2,
                    block,
                );
            }
            let column = world.column(pos);
            let (vertices, light) = mesh_column(pos, column, [None; 8]);
            let (quads, packed_light) = column_quads(pos, column, [None; 8]);
            assert_eq!(light, packed_light);
            assert_eq!(vertices.len(), quads.len() * 4);
            let split = quads.partition_point(|q| !q.translucent());
            for (i, q) in quads.iter().enumerate() {
                assert_eq!(q.translucent(), i >= split);
                for corner in 0..4 {
                    let v = decode(q, corner);
                    assert_eq!(
                        bytemuck::bytes_of(&v),
                        bytemuck::bytes_of(&vertices[i * 4 + corner])
                    );
                }
            }
            checked += batch.len();
        }
        assert_eq!(checked, Block::ALL.len());
    }
}
