//! One GPU instance per terrain quad. The four corners share one material,
//! RGB tint and light sample. Keep X and Z at full world precision even for
//! curved tracks and other models whose coordinates do not lie on a grid.
#[cfg(test)]
use super::mesh_column;
use super::{ChunkPos, Column, ColumnVertex, WIDTH, mesh_groups};
use std::mem::size_of;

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
// Rectangles use 16 height bits, one turn bit and eight shade bits.
// Slopes use three ten-bit offsets. Both leave bit 31 free for the tag.
const SLOPE: u32 = 1 << 31;

impl ColumnQuad {
    #[cfg(test)]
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
        let [ay, by, cy, dy] = face.map(ColumnVertex::fixed_y);
        if (by == ay && dy == cy) || (by == cy && dy == ay) {
            quad.corners = u32::from(c.height)
                | (u32::from(by == cy) << 16)
                | (c.high_y << 17)
                | (u32::from((a.material & AO) >> 10) << 22)
                | (u32::from((b.material & AO) >> 10) << 24)
                | (u32::from((c.material & AO) >> 10) << 26)
                | (u32::from((d.material & AO) >> 10) << 28);
        } else {
            // Non-rectangular faces (fluid, plants, sloped rail parts) are
            // local to a block, with uniform shade and independent heights.
            // Three signed ten-bit offsets retain every 1/256-block step.
            debug_assert!(face.iter().all(|v| v.material == quad.material));
            let offset = |y: i32| {
                let biased = y - ay + 512;
                debug_assert!((0..1024).contains(&biased));
                biased as u32
            };
            quad.corners = SLOPE | offset(by) | (offset(cy) << 10) | (offset(dy) << 20);
        }
        // A's high bit is common to both layouts. C's uses rectangle bit 17.
        quad.corners |= a.high_y << 30;
        quad
    }
}

// Store opposite corners on the artwork's sixteenth-block grid. The
// diagonal stores eighths. Four low bits fit in corners 20..24 because
// the material already holds the first corner's ambient occlusion.
// Slopes need every corner bit for heights. For slopes on a quarter-block
// XZ grid the turn fits in the low bit of each diagonal byte instead.
// Anything off those grids (and all water) retains full coordinates.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Rectangle {
    diagonal: [[u8; 2]; 2],
    color_light: [u8; 4],
    material: u16,
    height: u16,
    corners: u32,
}

#[derive(Clone, Copy, Default, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Draws {
    pub leading: u32,
    pub full: u32,
    pub rectangles: u32,
    pub water: u32,
    /// Exclusive ends of -X, +X (including all models), -Y, +Y, -Z, +Z.
    pub ends: [u32; 6],
}

impl Draws {
    pub fn full_offset(self) -> u64 {
        u64::from(self.leading) * size_of::<Rectangle>() as u64
    }

    pub fn rectangle_offset(self) -> u64 {
        self.full_offset() + u64::from(self.full) * size_of::<ColumnQuad>() as u64
    }

    pub fn water_offset(self) -> u64 {
        self.rectangle_offset() + u64::from(self.rectangles) * size_of::<Rectangle>() as u64
    }

    pub fn origin_offset(self) -> u64 {
        self.water_offset() + u64::from(self.water) * size_of::<ColumnQuad>() as u64
    }
}

#[derive(Default, Hash)]
pub(crate) struct ColumnMesh {
    pub draws: Draws,
    pub bytes: Vec<u8>,
}

impl ColumnMesh {
    fn encode(pos: ChunkPos, vertices: &[ColumnVertex], ends: [u32; 6]) -> Self {
        let (faces, tail) = vertices.as_chunks::<4>();
        debug_assert!(tail.is_empty());
        let opaque = ends[5] as usize;
        let origin = [pos.x, pos.z].map(|n| n as f32 * WIDTH as f32);
        // Only the interval between the first and last off-grid faces needs
        // full precision. Keep face order and emit straight into the upload.
        let needs_full =
            |face: &[ColumnVertex; 4]| ColumnQuad::new(face).rectangle(origin).is_none();
        let end = faces[..opaque]
            .iter()
            .rposition(needs_full)
            .map_or(0, |i| i + 1);
        let start = faces[..end].iter().position(needs_full).unwrap_or(0);
        let draws = Draws {
            leading: start as u32,
            full: (end - start) as u32,
            rectangles: (opaque - end) as u32,
            water: (faces.len() - opaque) as u32,
            ends,
        };
        let origins = [origin; 4];
        let compact = draws.leading > 0 || draws.rectangles > 0;
        let extra = if compact { size_of_val(&origins) } else { 0 };
        let mut bytes = Vec::with_capacity(draws.origin_offset() as usize + extra);
        let mut write = |group: &[[ColumnVertex; 4]], packed: bool| {
            for face in group {
                let quad = ColumnQuad::new(face);
                if packed {
                    bytes.extend_from_slice(bytemuck::bytes_of(
                        &quad.rectangle(origin).expect("checked rectangle"),
                    ));
                } else {
                    bytes.extend_from_slice(bytemuck::bytes_of(&quad));
                }
            }
        };
        write(&faces[..start], true);
        write(&faces[start..end], false);
        write(&faces[end..opaque], true);
        write(&faces[opaque..], false);
        if compact {
            bytes.extend_from_slice(bytemuck::cast_slice(&origins));
        }
        Self { draws, bytes }
    }

    // Independent reference packing from expanded quads for byte-for-byte tests.
    #[cfg(test)]
    fn pack(pos: ChunkPos, quads: &[ColumnQuad]) -> Self {
        let origin = [pos.x, pos.z].map(|n| n as f32 * WIDTH as f32);
        let opaque = quads.partition_point(|q| !q.translucent());
        let end = quads[..opaque]
            .iter()
            .rposition(|q| q.rectangle(origin).is_none())
            .map_or(0, |i| i + 1);
        // Models are emitted during the +X pass. Keep their original
        // order without expanding the entire preceding -X pass to full
        // precision. An all-grid column still needs just one draw.
        let start = quads[..end]
            .iter()
            .position(|q| q.rectangle(origin).is_none())
            .unwrap_or(0);
        let draws = Draws {
            leading: start as u32,
            full: (end - start) as u32,
            rectangles: (opaque - end) as u32,
            water: (quads.len() - opaque) as u32,
            ..Default::default()
        };
        // The four shared vertex indices all read this column's same XZ.
        // Keep the origin in the one mesh upload, outside the instance data.
        let origins = [origin; 4];
        let compact = draws.leading > 0 || draws.rectangles > 0;
        let extra = if compact { size_of_val(&origins) } else { 0 };
        let mut bytes = Vec::with_capacity(draws.origin_offset() as usize + extra);
        let compact_faces = |out: &mut Vec<u8>, faces: &[ColumnQuad]| {
            for q in faces {
                out.extend_from_slice(bytemuck::bytes_of(&q.rectangle(origin).unwrap()));
            }
        };
        compact_faces(&mut bytes, &quads[..start]);
        bytes.extend_from_slice(bytemuck::cast_slice(&quads[start..end]));
        compact_faces(&mut bytes, &quads[end..opaque]);
        bytes.extend_from_slice(bytemuck::cast_slice(&quads[opaque..]));
        if compact {
            bytes.extend_from_slice(bytemuck::cast_slice(&origins));
        }
        Self { draws, bytes }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        (self.draws.leading + self.draws.full + self.draws.rectangles + self.draws.water) as usize
    }
}

impl ColumnQuad {
    // For each axis independently, the four coordinates are AACC or
    // ACCA. Use exact bits (including signed zero), never interpolation.
    fn rectangle(&self, origin: [f32; 2]) -> Option<Rectangle> {
        let [a, b, c, d] = self.xz.map(|p| p.map(f32::to_bits));
        let turn = |i: usize| {
            if a[i] == b[i] && c[i] == d[i] {
                Some(0u32)
            } else if a[i] == d[i] && b[i] == c[i] {
                Some(1)
            } else {
                None
            }
        };
        let mut diagonal = [[0; 2]; 2];
        let turns = [turn(0)?, turn(1)?];
        let slope = self.corners & SLOPE != 0;
        let mut corners = if slope {
            self.corners
        } else {
            (self.corners & !(3 << 22)) | (turns[0] << 18) | (turns[1] << 19)
        };
        for (k, p) in [self.xz[0], self.xz[2]].into_iter().enumerate() {
            for i in 0..2 {
                let n = ((p[i] - origin[i]) * 16.) as u16;
                if n > 511 || (origin[i] + f32::from(n) / 16.).to_bits() != p[i].to_bits() {
                    return None;
                }
                if slope {
                    if n & 3 != 0 {
                        return None;
                    }
                    diagonal[k][i] = (n >> 1) as u8 | turns[i] as u8;
                } else {
                    diagonal[k][i] = (n >> 1) as u8;
                    corners |= u32::from(n & 1) << (20 + 2 * k + i);
                }
            }
        }
        Some(Rectangle {
            diagonal,
            color_light: self.color_light,
            material: self.material,
            height: self.height,
            corners,
        })
    }
}

/// Store only the solved light rows. Their Y origin and the highest
/// occupied section also define the bounds for frustum culling.
#[derive(Default, Hash)]
pub(crate) struct ColumnLighting {
    pub(crate) min_y: i32,
    pub(crate) top: i32,
    max_y: i32,
    pub(crate) cells: Box<[u8]>,
}

impl ColumnLighting {
    pub(crate) fn new(column: &Column, cells: Box<[u8]>) -> Self {
        let min_y = column.min_y();
        let max_y = column.max_y();
        debug_assert!(cells.len() <= (max_y - min_y) as usize * WIDTH * WIDTH);
        Self {
            min_y,
            top: min_y + column.occupied_height() as i32,
            max_y,
            cells,
        }
    }

    pub(crate) fn sample(&self, [x, y, z]: [i32; 3]) -> Option<u8> {
        if !(self.min_y..self.max_y).contains(&y) {
            return None;
        }
        let index = ((y - self.min_y) as usize * WIDTH + z.rem_euclid(WIDTH as i32) as usize)
            * WIDTH
            + x.rem_euclid(WIDTH as i32) as usize;
        // ColumnLight::center_solved omits the uniformly sunlit tail.
        Some(self.cells.get(index).copied().unwrap_or(0xf0))
    }
}

/// Pack on the mesh worker, before the stream queues an upload. The
/// translucent suffix and both windings of thin panels stay in draw order.
pub(crate) fn column_quads(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
) -> (ColumnMesh, ColumnLighting) {
    let field = rustcraft_voxel::lighting::ColumnLight::build(column, neighbors);
    column_quads_lit(pos, column, neighbors, field)
}

/// A synchronous browser fallback yields between these two passes.
pub(crate) fn column_quads_lit(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
    field: rustcraft_voxel::lighting::ColumnLight,
) -> (ColumnMesh, ColumnLighting) {
    let mut ends = [0; 6];
    let (vertices, light) = mesh_groups(pos, column, neighbors, &mut ends, field);
    (
        ColumnMesh::encode(pos, &vertices, ends),
        ColumnLighting::new(column, light),
    )
}

#[cfg(test)]
fn column_faces(
    pos: ChunkPos,
    column: &Column,
    neighbors: [Option<&Column>; 8],
) -> (Vec<ColumnQuad>, ColumnLighting) {
    let (vertices, light) = mesh_column(pos, column, neighbors);
    let (faces, tail) = vertices.as_chunks::<4>();
    debug_assert!(tail.is_empty());
    (
        faces.iter().map(ColumnQuad::new).collect(),
        ColumnLighting::new(column, light),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{VARIANT_TINT, pack_tile};
    use rustcraft_voxel::{Block, Generator, World};

    // Reconstruct the four shader inputs independently, including the
    // material bits that affect the opaque and translucent draw ranges.
    fn decode(q: &ColumnQuad, vertex: usize) -> ColumnVertex {
        let mut height = u32::from(q.height) | ((q.corners >> 14) & 0x10000);
        let mut material = q.material;
        if q.corners & SLOPE != 0 {
            if vertex != 0 {
                let delta = (q.corners >> (10 * (vertex - 1))) & 1023;
                height = (height + delta).wrapping_sub(512) & 0x1ffff;
            }
        } else {
            let turn = (q.corners >> 16) & 1;
            if (vertex as u32 + turn) & 2 != 0 {
                height = (q.corners & 0xffff) | ((q.corners >> 1) & 0x10000);
            }
            let shade = ((q.corners >> (22 + vertex * 2)) & 3) as u16;
            material = (material & !AO) | (shade << 10);
        }
        ColumnVertex {
            xz: q.xz[vertex],
            color_light: q.color_light,
            height: height as u16,
            material,
            high_y: height >> 16,
        }
    }

    fn check_upload(pos: ChunkPos, quads: &[ColumnQuad]) {
        assert_eq!(size_of::<Rectangle>(), 16);
        let mesh = ColumnMesh::pack(pos, quads);
        let draws = mesh.draws;
        assert_eq!(mesh.len(), quads.len());
        let (data, tail) = mesh.bytes.split_at(draws.origin_offset() as usize);
        let origin = [pos.x, pos.z].map(|n| n as f32 * WIDTH as f32);
        if draws.leading > 0 || draws.rectangles > 0 {
            assert_eq!(tail, bytemuck::cast_slice::<_, u8>(&[origin; 4]));
        } else {
            assert!(tail.is_empty());
        }
        let start = draws.leading as usize;
        let end = start + draws.full as usize;
        let (before, rest) = data.split_at(draws.rectangle_offset() as usize);
        let (leading, full) = before.split_at(draws.full_offset() as usize);
        let (rectangles, water) = rest.split_at(draws.rectangles as usize * 16);
        assert_eq!(full, bytemuck::cast_slice::<_, u8>(&quads[start..end]));
        let split = quads.partition_point(|q| !q.translucent());
        assert_eq!(water, bytemuck::cast_slice::<_, u8>(&quads[split..]));
        for (raw, q) in leading
            .as_chunks::<16>()
            .0
            .iter()
            .chain(rectangles.as_chunks::<16>().0)
            .zip(quads[..start].iter().chain(&quads[end..split]))
        {
            let r = bytemuck::pod_read_unaligned::<Rectangle>(raw);
            let slope = r.corners & SLOPE != 0;
            let recovered = ColumnQuad {
                xz: std::array::from_fn(|v| {
                    std::array::from_fn(|i| {
                        let turn = if slope {
                            u32::from(r.diagonal[0][i] & 1)
                        } else {
                            (r.corners >> (18 + i)) & 1
                        };
                        let k = ((v + turn as usize) & 2) / 2;
                        let n = r.diagonal[k][i];
                        if slope {
                            origin[i] + f32::from(n >> 1) / 4.
                        } else {
                            let low = (r.corners >> (20 + 2 * k + i)) & 1;
                            origin[i] + f32::from(n) / 8. + low as f32 / 16.
                        }
                    })
                }),
                color_light: r.color_light,
                material: r.material,
                height: r.height,
                corners: if slope {
                    r.corners
                } else {
                    (r.corners & !(63 << 18)) | (u32::from(r.material & AO) << 12)
                },
            };
            assert_eq!(bytemuck::bytes_of(q), bytemuck::bytes_of(&recovered));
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
        for (index, tint) in [
            (24, 0),
            (60, VARIANT_TINT),
            (904, 0),
            (1346, VARIANT_TINT),
            (2048, 0),
            (4094, VARIANT_TINT),
        ] {
            for ao in 0u32..=255 {
                for heights in [[0, 0, 65535, 65535], [65535, 0, 0, 65535], [32; 4]] {
                    let face = std::array::from_fn(|i| ColumnVertex {
                        xz: [-25000.25 + i as f32 * 0.125, 17000.75],
                        color_light: [31, 115, 252, 0xea],
                        height: heights[i],
                        high_y: 0,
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
                high_y: 0,
                material: ColumnVertex::new([0.; 3], [0.; 3], pack_tile(4094) | VARIANT_TINT, 0, 2)
                    .material
                    | (1 << 15),
            });
            check(&face);
        }
    }

    #[test]
    fn signed_faces_and_slopes_round_trip_across_both_height_wraps() {
        assert_eq!(std::mem::size_of::<ColumnVertex>(), 20);
        for tile in [1346, 2048, 4094] {
            for heights in [
                [-64., -64., 320., 320.],
                [320., -64., -64., 320.],
                [0., 256., 256., 0.],
                [-64.125, -64., -63.75, -63.5],
                [-0.5, -1.25, -0.75, -1.],
                [254.75, 255.25, 254.5, 255.],
                [319.75, 320.25, 320.5, 320.],
            ] {
                let face = heights.map(|y| {
                    let mut v = ColumnVertex::new(
                        [0., y, 0.],
                        [1.; 3],
                        pack_tile(tile) | VARIANT_TINT,
                        0xab,
                        2,
                    );
                    v.material |= 1 << 15;
                    assert_eq!(v.position()[1], y);
                    v
                });
                check(&face);
                check_upload(ChunkPos::at(0, 0), &[ColumnQuad::new(&face)]);
            }
        }
    }

    #[test]
    fn compact_pixel_edges_keep_all_shades_and_flow_offsets() {
        let pos = ChunkPos::at(-25001, 17000);
        let [x, z] = [pos.x, pos.z].map(|n| (n * WIDTH as i32) as f32);
        let mut quads = Vec::new();
        for turns in 0..4 {
            let face = |mask: u8, shade: u8, heights: [f32; 4]| {
                let bit = |i| f32::from((mask >> i) & 1u8) / 16.;
                ColumnQuad::new(&std::array::from_fn(|i| {
                    let px = if (i + (turns & 1)) & 2 == 0 {
                        x + bit(0)
                    } else {
                        x + 16. - bit(2)
                    };
                    let pz = if (i + (turns >> 1)) & 2 == 0 {
                        z + 16. - bit(1)
                    } else {
                        z + bit(3)
                    };
                    ColumnVertex::new(
                        [px, heights[i], pz],
                        [0.5; 3],
                        pack_tile(2180),
                        0xac,
                        (shade >> (i * 2)) & 3,
                    )
                }))
            };
            for mask in 0..16 {
                for shade in 0..=255 {
                    quads.push(face(mask, shade, [-64., -64., 320., 320.]));
                }
            }
            let slope = [-32., -31.625, -31.3125, -31.96875];
            quads.push(face(0, 0xaa, slope));
            assert!(face(1, 0xaa, slope).rectangle([x, z]).is_none());
        }
        assert_eq!(ColumnMesh::pack(pos, &quads).draws.full, 0);
        check_upload(pos, &quads);
    }

    #[test]
    fn compact_upload_preserves_diagonals_hinges_and_water_order() {
        let pos = ChunkPos::at(-25001, 17000);
        let face = |turn: usize, tile, exact: bool| {
            let [ax, az] = [-25000.25_f32, 17000.75_f32];
            let [cx, cz] = if exact {
                [ax + 0.125, az - 0.125]
            } else {
                [ax.next_up(), az.next_down()]
            };
            ColumnQuad::new(&std::array::from_fn(|i| {
                let x = if (i + (turn & 1)) & 2 == 0 { ax } else { cx };
                let z = if (i + (turn >> 1)) & 2 == 0 { az } else { cz };
                let y = if i < 2 { -64. } else { 320. };
                let mut v = ColumnVertex::new([x, y, z], [1.; 3], tile, 0xef, i as u8);
                v.material |= 1 << 15;
                v
            }))
        };
        let mut model = face(0, pack_tile(0), true);
        model.xz[0][0] = model.xz[0][0].next_down();
        let mut quads = vec![model];
        // One-ULP differences must survive through the full format.
        for exact in [false, true] {
            quads.extend((0..4).map(|turn| face(turn, pack_tile(4094) | VARIANT_TINT, exact)));
        }
        quads.push(face(1, pack_tile(24), false));
        let draws = ColumnMesh::pack(pos, &quads).draws;
        assert_eq!((draws.full, draws.rectangles, draws.water), (5, 4, 1));
        check_upload(pos, &quads);

        quads.insert(0, face(2, pack_tile(0), true));
        let draws = ColumnMesh::pack(pos, &quads).draws;
        assert_eq!(
            (draws.leading, draws.full, draws.rectangles, draws.water),
            (1, 5, 4, 1)
        );
        check_upload(pos, &quads);
        // The origin is needed even when only the leading batch is compact.
        check_upload(pos, &quads[..2]);
    }

    #[test]
    fn actor_light_wraps_negative_xz_and_reconstructs_trimmed_sky() {
        for generator in [Generator::Natural, Generator::Tall, Generator::TallEnd] {
            let column = Column::empty_for(generator);
            let min = column.min_y();
            let max = column.max_y();
            let mut dense = vec![0xf0; 2 * WIDTH * WIDTH];
            dense[WIDTH - 1] = 0x45;
            dense[WIDTH * WIDTH] = 0x06;
            let light = ColumnLighting::new(&column, dense.into_boxed_slice());
            assert!(light.cells.len() < (max - min) as usize * WIDTH * WIDTH);
            assert_eq!(light.sample([-1, min, -16]), Some(0x45));
            assert_eq!(light.sample([16, min + 1, 16]), Some(0x06));
            assert_eq!(light.sample([0, min - 1, 0]), None);
            assert_eq!(light.sample([0, max - 1, 0]), Some(0xf0));
            assert_eq!(light.sample([0, max, 0]), None);
        }
    }

    #[test]
    fn empty_sections_separate_lit_extremes_and_cull_the_signed_border() {
        let mut world = World::with_generator(43, Generator::Tall);
        let pos = ChunkPos::at(-1, 0);
        let east = ChunkPos::at(0, 0);
        for p in [pos, east] {
            world.install(p, Column::empty_for(world.generator()));
        }
        for y in [-64, 319] {
            world.set(-1, y, 0, Block::Stone);
            world.set(0, y, 0, Block::Stone);
        }
        let mut neighbors = [None; 8];
        neighbors[1] = world.loaded(east);
        let (quads, light) = column_faces(pos, world.loaded(pos).unwrap(), neighbors);
        check_upload(pos, &quads);
        assert_eq!(ColumnMesh::pack(pos, &quads).draws.rectangles, 10);
        assert_eq!((light.min_y, light.top), (-64, 320));
        assert_eq!(quads.len(), 10);
        let mut levels = std::collections::BTreeSet::new();
        for quad in &quads {
            let face = [0, 1, 2, 3].map(|i| decode(quad, i).position());
            assert!(!face.iter().all(|v| v[0] == 0.));
            for v in face {
                levels.insert(v[1] as i32);
            }
        }
        assert_eq!(levels, [-64, -63, 319, 320].into_iter().collect());
    }

    #[test]
    fn signed_models_keep_their_shape_and_receive_light_below_zero_and_above_255() {
        let mut world = World::with_generator(9472, Generator::Tall);
        let pos = ChunkPos::at(0, 0);
        world.install(pos, Column::empty_for(world.generator()));
        for y in [-30, 300] {
            world.set(2, y, 3, Block::Slab);
            world.set(3, y, 3, Block::Glowstone);
        }
        let (quads, light) = column_faces(pos, world.column(pos), [None; 8]);
        for y in [-30, 300] {
            let top = y as f32 + 0.5;
            assert!(quads.iter().any(|q| {
                (0..4).all(|i| decode(q, i).position()[1] == top) && q.color_light[3] & 15 > 0
            }));
            assert_eq!(
                light.sample([3, y, 3]).unwrap() & 15,
                Block::Glowstone.emission()
            );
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
            let mut ends = [0; 6];
            let (vertices, light) = mesh_groups(
                pos,
                column,
                [None; 8],
                &mut ends,
                rustcraft_voxel::lighting::ColumnLight::build(column, [None; 8]),
            );
            let upload = ColumnMesh::encode(pos, &vertices, ends);
            let (quads, packed_light) = column_faces(pos, column, [None; 8]);
            check_upload(pos, &quads);
            let reference = ColumnMesh::pack(pos, &quads);
            assert_eq!(upload.draws.leading, reference.draws.leading);
            assert_eq!(upload.draws.full, reference.draws.full);
            assert_eq!(upload.draws.rectangles, reference.draws.rectangles);
            assert_eq!(upload.draws.water, reference.draws.water);
            assert_eq!(upload.bytes, reference.bytes);
            // An entire block-state sweep guards the renderer's winding
            // assumption, including new models and waterlogged variants.
            let mut start = 0;
            for (group, end) in ends.into_iter().enumerate() {
                let end = end as usize * 4;
                if group != 1 {
                    for face in vertices[start..end].as_chunks::<4>().0 {
                        let [a, b, c, _] = face.map(|v| glam::Vec3::from(v.position()));
                        let n = (b - a).cross(c - a);
                        let outward =
                            glam::Vec3::AXES[group / 2] * if group % 2 == 0 { -1. } else { 1. };
                        assert!(n.dot(outward) > 0. && n.cross(outward) == glam::Vec3::ZERO);
                    }
                }
                start = end;
            }
            assert_eq!(light, packed_light.cells);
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
