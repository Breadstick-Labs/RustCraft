//! Resident terrain, column visibility and lighting sampled by nearby actors.

mod cache;

use crate::terrain::{ColumnLighting, ColumnMesh, Draws, Vertex};
use glam::{Mat4, Vec3, Vec4};
use rustcraft_voxel::{ChunkPos, WIDTH};
use std::collections::HashMap;
use std::ops::Range;
use wgpu::util::DeviceExt;

// Every instance uses the same winding and diagonal as the emitted face.
// The second copy fills just the slice between the eye and the near
// plane. Only the water pipeline and columns touching the eye use it.
const FACE: u32 = 6;
const CORNERS: [u16; 12] = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];

fn water_indices(pos: ChunkPos, eye: Vec3, perspective: bool) -> u32 {
    // Allow for a wide field of view at a corner shared by four columns.
    let touches = |v: f32, p: i32| ((v - p as f32 * WIDTH as f32) - 8.).abs() <= 8.5;
    if perspective && touches(eye.x, pos.x) && touches(eye.z, pos.z) {
        CORNERS.len() as u32
    } else {
        FACE
    }
}

struct Column {
    buffer: wgpu::Buffer,
    shadow: Option<Box<[u8]>>,
    draws: Draws,
    light: ColumnLighting,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct TerrainCounters {
    pub draws: usize,
    pub quads: usize,
    pub switches: usize,
    pub binds: usize,
    pub allocations: usize,
    pub writes: usize,
    pub bytes_written: usize,
    pub capacity: usize,
    pub spare: usize,
    pub shadows: usize,
}

pub(crate) struct Columns {
    counters: Option<std::sync::Mutex<TerrainCounters>>,
    quad_indices: wgpu::Buffer,
    queue: wgpu::Queue,
    cache: Option<cache::Cache>,
    order: Vec<ChunkPos>,
    pub(crate) enclosure: Option<[ChunkPos; 2]>,
    meshes: HashMap<ChunkPos, Column>,
    pub(super) tall_overworld: bool,
}

impl Columns {
    pub fn new(state: &super::RenderState) -> Self {
        let device = &state.device;
        let quad_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain quad indices"),
            contents: bytemuck::cast_slice(&CORNERS),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            counters: None,
            quad_indices,
            queue: state.queue.clone(),
            cache: None,
            order: Vec::new(),
            enclosure: None,
            meshes: HashMap::new(),
            tall_overworld: false,
        }
    }

    // Enable only while benchmarking. The previous draw and this update
    // share a counter until the benchmark consumes the sample.
    pub fn measure(&mut self) {
        self.counters.get_or_insert_with(Default::default);
    }

    pub fn take_counters(&mut self) -> TerrainCounters {
        let counters = self
            .counters
            .as_mut()
            .expect("measuring")
            .get_mut()
            .unwrap();
        let capacity = counters.capacity;
        if let Some(cache) = &self.cache {
            counters.shadows = cache.shadows;
            counters.spare = cache.free_bytes as usize;
        }
        std::mem::replace(
            counters,
            TerrainCounters {
                capacity,
                ..Default::default()
            },
        )
    }

    // Reuse the streamer's near-to-far order to reject occluded terrain early.
    pub fn set_order(&mut self, center: ChunkPos, order: &[ChunkPos]) {
        if self.order.first() != Some(&center) || self.order.len() != order.len() {
            self.order.clear();
            self.order.extend_from_slice(order);
        }
    }

    /// Gameplay prepares a single view before submitting it. Studio can
    /// retain other draws from this scene until a later submission.
    pub fn enable_reuse(&mut self) {
        self.cache.get_or_insert_with(cache::Cache::default);
    }

    fn recycle(&mut self, buffer: wgpu::Buffer) {
        let bytes = buffer.size() as usize;
        if let Some(cache) = &mut self.cache
            && cache.recycle(buffer)
        {
            return;
        }
        if let Some(counters) = &mut self.counters {
            counters.get_mut().unwrap().capacity -= bytes;
        }
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        pos: ChunkPos,
        mesh: &ColumnMesh,
        light: ColumnLighting,
    ) {
        self.tall_overworld = light.min_y < 0;
        if mesh.bytes.is_empty() {
            self.remove(pos);
            return;
        }
        let bytes = mesh.bytes.len() as u64;
        let previous = self.meshes.remove(&pos);
        let replaced = previous.is_some();
        let mut range = 0..mesh.bytes.len();
        let mut reused = None;
        if let Some(column) = previous {
            if let Some(cache) = &mut self.cache
                && let Some(old) = &column.shadow
            {
                cache.shadows -= old.len();
            }
            if self.cache.is_some() && cache::fits(column.buffer.size(), bytes) {
                if let Some(old) = &column.shadow {
                    range = cache::changed(old, &mesh.bytes);
                }
                reused = Some(column.buffer);
            } else {
                self.recycle(column.buffer);
            }
        }
        let reused = reused.or_else(|| self.cache.as_mut()?.take(bytes));
        let fresh = reused.is_none();
        let mapped = fresh && !cfg!(target_arch = "wasm32");
        let buffer = reused.unwrap_or_else(|| {
            let capacity = if self.cache.is_some() {
                cache::capacity(bytes)
            } else {
                bytes
            };
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Chunk mesh"),
                size: capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                // Rapid loads can exhaust Chromium's mapped-at-creation
                // allocations. Only map fresh buffers on native targets.
                mapped_at_creation: mapped,
            })
        });
        if mapped {
            buffer
                .slice(..bytes)
                .get_mapped_range_mut()
                .copy_from_slice(&mesh.bytes);
            buffer.unmap();
        } else if !range.is_empty() {
            self.queue
                .write_buffer(&buffer, range.start as u64, &mesh.bytes[range.clone()]);
        }
        if let Some(stats) = &mut self.counters {
            let stats = stats.get_mut().unwrap();
            if fresh {
                stats.allocations += 1;
                stats.capacity += buffer.size() as usize;
            }
            stats.writes += usize::from(!range.is_empty());
            stats.bytes_written += range.len();
        }
        let shadow = if replaced {
            self.cache
                .as_mut()
                .and_then(|cache| cache.remember(&mesh.bytes))
        } else {
            None
        };
        self.meshes.insert(
            pos,
            Column {
                buffer,
                shadow,
                draws: mesh.draws,
                light,
            },
        );
    }

    pub fn remove(&mut self, pos: ChunkPos) {
        if let Some(old) = self.meshes.remove(&pos) {
            if let Some(cache) = &mut self.cache
                && let Some(shadow) = old.shadow
            {
                cache.shadows -= shadow.len();
            }
            self.recycle(old.buffer);
        }
    }

    pub fn clear(&mut self) {
        self.meshes.clear();
        self.enclosure = None;
        self.cache = None;
        self.counters = None;
        self.order.clear();
        self.tall_overworld = false;
    }

    pub(super) fn light_at(&self, [x, y, z]: [f32; 3]) -> Option<u8> {
        // Actor origins lie at their feet. Sample above the floor.
        self.sample([x, y + 0.7, z])
    }

    pub(super) fn sample(&self, point: [f32; 3]) -> Option<u8> {
        let cell @ [x, _, z] = point.map(|n| n.floor() as i32);
        self.meshes.get(&ChunkPos::at(x, z))?.light.sample(cell)
    }

    pub(super) fn illuminate(&self, vertices: &mut [Vertex], [x, y, z]: [f32; 3]) {
        self.illuminate_at(vertices, [x, y + 0.7, z]);
    }

    pub(super) fn illuminate_at(&self, vertices: &mut [Vertex], point: [f32; 3]) {
        if let Some(light) = self.sample(point) {
            for v in vertices {
                v.light(light);
            }
        }
    }

    // Cull once for both passes. Keep the water list inline at the usual
    // view distance. Larger scenes can spill without a fixed visibility cap.
    pub(super) fn draw_opaque(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: Mat4,
        eye: Vec3,
        pipelines: &super::pipeline::Pipelines,
    ) -> Water<'_> {
        pass.set_index_buffer(self.quad_indices.slice(..), wgpu::IndexFormat::Uint16);
        let frustum = ColumnFrustum::new(view);
        // Orthographic Studio cameras have parallel rays, not a finite eye.
        let perspective = view.row(3).truncate() != Vec3::ZERO;
        let mut water = Water {
            indices: &self.quad_indices,
            columns: Default::default(),
        };
        let mut stats = self.counters.as_ref().map(|s| s.lock().unwrap());
        let mut compact = None;
        for &pos in &self.order {
            if perspective
                && let Some([a, b]) = self.enclosure
                && !(a.x <= pos.x && pos.x <= b.x && a.z <= pos.z && pos.z <= b.z)
            {
                continue;
            }
            let Some(column) = self.meshes.get(&pos) else {
                continue;
            };
            let light = &column.light;
            if !frustum.visible(pos, light.min_y - 1, light.top + 1) {
                continue;
            }
            let draws = column.draws;
            if draws.water != 0 {
                water
                    .columns
                    .push((column, water_indices(pos, eye, perspective)));
            }
            let end = draws.leading + draws.full;
            let mut draw = |range: Range<u32>, rectangles| {
                if range.is_empty() {
                    return;
                }
                if let Some(stats) = &mut stats {
                    stats.draws += 1;
                    stats.quads += range.len();
                    stats.binds += 1 + usize::from(rectangles);
                    stats.switches += usize::from(compact != Some(rectangles));
                }
                if compact != Some(rectangles) {
                    pass.set_pipeline(if rectangles {
                        &pipelines.rectangles
                    } else {
                        &pipelines.terrain
                    });
                    compact = Some(rectangles);
                }
                // Slice the binding to keep first_instance zero on WebGL.
                let offset = if range.start < draws.leading {
                    u64::from(range.start) * size_of::<crate::terrain::Rectangle>() as u64
                } else if rectangles {
                    draws.rectangle_offset()
                        + u64::from(range.start - end)
                            * size_of::<crate::terrain::Rectangle>() as u64
                } else {
                    draws.full_offset()
                        + u64::from(range.start - draws.leading)
                            * size_of::<crate::terrain::ColumnQuad>() as u64
                };
                pass.set_vertex_buffer(0, column.buffer.slice(offset..));
                if rectangles {
                    pass.set_vertex_buffer(1, column.buffer.slice(draws.origin_offset()..));
                }
                pass.draw_indexed(0..FACE, 0, 0..range.end - range.start);
            };
            let keep = if perspective {
                facing(pos, light.min_y, light.top, eye)
            } else {
                [true; 6]
            };
            visible_runs(draws.ends, keep, |range| {
                draw(range.start..range.end.min(draws.leading), true);
                draw(range.start.max(draws.leading)..range.end.min(end), false);
                draw(range.start.max(end)..range.end, true);
            });
        }
        if let Some(stats) = &mut stats {
            stats.switches += usize::from(!water.columns.is_empty());
            stats.draws += water.columns.len();
            stats.binds += water.columns.len();
            stats.quads += water
                .columns
                .iter()
                .map(|(col, _)| col.draws.water as usize)
                .sum::<usize>();
        }
        water
    }
}

pub(super) struct Water<'a> {
    indices: &'a wgpu::Buffer,
    columns: smallvec::SmallVec<[(&'a Column, u32); 128]>,
}

impl Water<'_> {
    pub(super) fn draw(
        self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &super::pipeline::Pipelines,
    ) {
        if self.columns.is_empty() {
            return;
        }
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_pipeline(&pipelines.water);
        // Blend distant columns first against the finished opaque depth.
        for &(column, indices) in self.columns.iter().rev() {
            pass.set_vertex_buffer(0, column.buffer.slice(column.draws.water_offset()..));
            pass.draw_indexed(0..indices, 0, 0..column.draws.water);
        }
    }
}

fn facing(pos: ChunkPos, min_y: i32, top: i32, eye: Vec3) -> [bool; 6] {
    let x = pos.x as f32 * WIDTH as f32;
    let z = pos.z as f32 * WIDTH as f32;
    // +X also contains arbitrary models (including animated lids and cloth).
    [
        eye.x <= x + WIDTH as f32,
        true,
        eye.y <= top as f32,
        eye.y >= min_y as f32,
        eye.z <= z + WIDTH as f32,
        eye.z >= z,
    ]
}

// Never reorder visible quads, even when hiding one or more entire groups.
fn visible_runs(ends: [u32; 6], keep: [bool; 6], mut draw: impl FnMut(Range<u32>)) {
    let (mut start, mut previous) = (0, 0);
    for (end, visible) in ends.into_iter().zip(keep) {
        if !visible && end > previous {
            if start < previous {
                draw(start..previous);
            }
            start = end;
        }
        previous = end;
    }
    if start < previous {
        draw(start..previous);
    }
}

// Fold the X/Z support corner into each plane. Only Y varies between
// columns, so the frustum can reject empty sky above short terrain.
struct ColumnFrustum([Vec4; 6]);

impl ColumnFrustum {
    fn new(view: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view.row(i));
        Self([w + x, w - x, w + y, w - y, z, w - z].map(|mut p: Vec4| {
            p.w += (p.x.max(0.) + p.z.max(0.)) * WIDTH as f32;
            p
        }))
    }

    fn visible(&self, pos: ChunkPos, min_y: i32, top: i32) -> bool {
        let x = pos.x as f32 * WIDTH as f32;
        let z = pos.z as f32 * WIDTH as f32;
        self.0.iter().all(|p| {
            let y = if p.y < 0. { min_y } else { top };
            p.dot(Vec4::new(x, y as f32, z, 1.)) >= 0.
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waterline_straddles_negative_borders_without_repeating_distant_faces() {
        let eye = Vec3::new(-16.01, 79., 0.015);
        for x in -3..2 {
            for z in -2..2 {
                let p = ChunkPos { x, z };
                assert_eq!(water_indices(p, eye, false), 6);
                let near = (-2..=-1).contains(&x) && (-1..=0).contains(&z);
                assert_eq!(water_indices(p, eye, true), if near { 12 } else { 6 });
            }
        }
        for i in 0..6 {
            assert_eq!(CORNERS[i] + 4, CORNERS[i + 6]);
        }
    }

    #[test]
    fn direction_culling_is_conservative_and_keeps_models_and_order() {
        let pos = ChunkPos { x: -2, z: 4 };
        assert_eq!(facing(pos, -64, 112, Vec3::new(-24., 90., 70.)), [true; 6]);
        let keep = facing(pos, -64, 112, Vec3::new(5., 113., 50.));
        assert_eq!(keep, [false, true, false, true, true, false]);
        assert!(facing(pos, -64, 112, Vec3::splat(-500.))[1]);
        let mut ranges = Vec::new();
        visible_runs([3, 8, 13, 15, 21, 27], keep, |r| ranges.push(r));
        assert_eq!(ranges, [3..8, 13..21]);
        for bits in 0..64 {
            let keep = std::array::from_fn(|i| bits & (1 << i) != 0);
            let mut visible = Vec::new();
            visible_runs([1, 2, 2, 3, 3, 4], keep, |r| visible.extend(r));
            let expected: Vec<u32> = [0, 1, 3, 5]
                .into_iter()
                .enumerate()
                .filter_map(|(i, group)| keep[group].then_some(i as u32))
                .collect();
            assert_eq!(visible, expected);
        }
    }

    #[test]
    fn column_planes_match_clip_space_corners() {
        let projection = Mat4::perspective_rh(1.2, 16. / 9., 0.05, 260.);
        for eye in [Vec3::new(-16., 63., 32.), Vec3::new(0., 129., -0.01)] {
            for angle in [0.0_f32, 0.73, 1.57, std::f32::consts::PI, 4.2] {
                let view = projection
                    * Mat4::look_to_rh(eye, Vec3::new(angle.sin(), -0.2, angle.cos()), Vec3::Y);
                let planes = ColumnFrustum::new(view);
                for z in -20..=20 {
                    for x in -20..=20 {
                        let pos = ChunkPos { x, z };
                        for (min_y, top) in [(0, 128), (-64, -16), (-64, 320), (0, 256)] {
                            assert_eq!(
                                planes.visible(pos, min_y, top),
                                visible(view, pos, min_y, top),
                                "{pos:?} {min_y}..{top}"
                            );
                        }
                    }
                }
            }
        }
    }
    // A column is invisible when all eight corners lie outside the same clip plane.
    fn visible(view: Mat4, pos: ChunkPos, min_y: i32, top: i32) -> bool {
        // Compute the reference in f64. In f32, separately projected z and
        // w can round to the same value for a corner just past the far plane.
        let view = view.as_dmat4();
        let mut outside = 0b111111;
        for x in [0, WIDTH] {
            for y in [min_y, top] {
                for z in [0, WIDTH] {
                    let v = view
                        * Vec3::new(
                            pos.x as f32 * WIDTH as f32 + x as f32,
                            y as f32,
                            pos.z as f32 * WIDTH as f32 + z as f32,
                        )
                        .as_dvec3()
                        .extend(1.);
                    let bits = [
                        v.x < -v.w,
                        v.x > v.w,
                        v.y < -v.w,
                        v.y > v.w,
                        v.z < 0.,
                        v.z > v.w,
                    ];
                    outside &= bits
                        .into_iter()
                        .enumerate()
                        .fold(0, |n, (i, yes)| n | ((yes as u8) << i));
                    if outside == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }
}
