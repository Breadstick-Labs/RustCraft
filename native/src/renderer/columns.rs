//! Resident terrain, column visibility and lighting sampled by nearby actors.

use crate::terrain::{ColumnVertex, Vertex};
use glam::{Mat4, Vec3, Vec4};
use rustcraft_voxel::{ChunkPos, HEIGHT, WIDTH};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

// Reuse one index pattern for every terrain column. Larger meshes bind their
// next vertex slice and start the pattern again.
const QUADS_PER_BATCH: u32 = 4096;

struct Column {
    buffer: wgpu::Buffer,
    opaque: u32,
    quads: u32,
    light: Box<[u8]>,
}

pub(crate) struct Columns {
    quad_indices: wgpu::Buffer,
    order: Vec<ChunkPos>,
    meshes: HashMap<ChunkPos, Column>,
}

impl Columns {
    pub fn new(device: &wgpu::Device) -> Self {
        let indices: Vec<u16> = (0..QUADS_PER_BATCH)
            .flat_map(|quad| {
                let first = (quad * 4) as u16;
                [0, 1, 2, 0, 2, 3].map(|i| first + i)
            })
            .collect();
        let quad_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain quad indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            quad_indices,
            order: Vec::new(),
            meshes: HashMap::new(),
        }
    }

    // Reuse the streamer's near-to-far order to reject occluded terrain early.
    pub fn set_order(&mut self, center: ChunkPos, order: &[ChunkPos]) {
        if self.order.first() != Some(&center) || self.order.len() != order.len() {
            self.order.clear();
            self.order.extend_from_slice(order);
        }
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        pos: ChunkPos,
        vertices: &[ColumnVertex],
        light: Box<[u8]>,
    ) {
        if vertices.is_empty() {
            self.remove(pos);
            return;
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Chunk mesh"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.meshes.insert(
            pos,
            Column {
                buffer,
                opaque: vertices.partition_point(|v| !v.translucent()) as u32 / 4,
                quads: vertices.len() as u32 / 4,
                light,
            },
        );
    }

    pub fn remove(&mut self, pos: ChunkPos) {
        self.meshes.remove(&pos);
    }

    pub fn clear(&mut self) {
        self.meshes.clear();
        self.order.clear();
    }

    pub(super) fn light_at(&self, [x, y, z]: [f32; 3]) -> Option<u8> {
        // Actor origins lie at their feet. Sample above the floor.
        self.sample([x, y + 0.7, z])
    }

    pub(super) fn sample(&self, point: [f32; 3]) -> Option<u8> {
        let (pos, cell) = light_cell(point)?;
        Some(self.meshes.get(&pos)?.light[cell])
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

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, view: Mat4, water: bool) {
        pass.set_index_buffer(self.quad_indices.slice(..), wgpu::IndexFormat::Uint16);
        let frustum = ColumnFrustum::new(view);
        for i in 0..self.order.len() {
            // Blend distant columns first. The opaque depth buffer still
            // occludes water behind a wall, on both desktop and WebGPU.
            let pos = self.order[if water { self.order.len() - i - 1 } else { i }];
            if !frustum.visible(pos) {
                continue;
            }

            let Some(column) = self.meshes.get(&pos) else {
                continue;
            };
            let range = if water {
                column.opaque..column.quads
            } else {
                0..column.opaque
            };
            let end = range.end;
            for start in range.step_by(QUADS_PER_BATCH as usize) {
                let offset = u64::from(start) * 4 * std::mem::size_of::<ColumnVertex>() as u64;
                pass.set_vertex_buffer(0, column.buffer.slice(offset..));
                let batch = (end - start).min(QUADS_PER_BATCH);
                pass.draw_indexed(0..batch * 6, 0, 0..1);
            }
        }
    }
}

// Sample just above the actor's feet, using column-local X/Z on either side
// of the origin. The byte order matches the streamer's light field.
fn light_cell(point: [f32; 3]) -> Option<(ChunkPos, usize)> {
    let [x, y, z] = point.map(|n| n.floor() as i32);
    if !(0..HEIGHT as i32).contains(&y) {
        return None;
    }
    let cell = (y as usize * WIDTH + z.rem_euclid(WIDTH as i32) as usize) * WIDTH
        + x.rem_euclid(WIDTH as i32) as usize;

    Some((ChunkPos::at(x, z), cell))
}

// For a fixed-size column, the positive support corner's contribution relative
// to its origin is constant for every column in the frame.
struct ColumnFrustum([Vec3; 6]);

impl ColumnFrustum {
    fn new(view: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view.row(i));
        Self([w + x, w - x, w + y, w - y, z, w - z].map(|p: Vec4| {
            let offset = p.truncate().max(Vec3::ZERO).dot(Vec3::new(
                WIDTH as f32,
                HEIGHT as f32,
                WIDTH as f32,
            ));
            Vec3::new(p.x, p.z, p.w + offset)
        }))
    }

    fn visible(&self, pos: ChunkPos) -> bool {
        let origin = Vec3::new(pos.x as f32 * WIDTH as f32, pos.z as f32 * WIDTH as f32, 1.);
        self.0.iter().all(|plane| plane.dot(origin) >= 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighting_wraps_negative_cells_and_rejects_out_of_world_heights() {
        assert_eq!(
            light_cell([-0.25, 0., -16.]),
            Some((ChunkPos { x: -1, z: -1 }, WIDTH - 1))
        );
        assert_eq!(
            light_cell([16., 1., 16.]),
            Some((ChunkPos { x: 1, z: 1 }, WIDTH * WIDTH))
        );
        assert_eq!(light_cell([0., -1., 0.]), None);
        assert_eq!(light_cell([0., HEIGHT as f32, 0.]), None);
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
                        assert_eq!(planes.visible(pos), visible(view, pos), "{pos:?}");
                    }
                }
            }
        }
    }
    // A column is invisible when all eight corners lie outside the same clip plane.
    fn visible(view: Mat4, pos: ChunkPos) -> bool {
        let mut outside = 0b111111;
        for x in [0, WIDTH] {
            for y in [0, HEIGHT] {
                for z in [0, WIDTH] {
                    let v = view
                        * Vec3::new(
                            pos.x as f32 * WIDTH as f32 + x as f32,
                            y as f32,
                            pos.z as f32 * WIDTH as f32 + z as f32,
                        )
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
