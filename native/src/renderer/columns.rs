//! Resident terrain, column visibility and lighting sampled by nearby actors.

use crate::terrain::{ColumnLighting, ColumnMesh, Draws, Vertex};
use glam::{Mat4, Vec4};
use rustcraft_voxel::{ChunkPos, WIDTH};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

// Every instance uses the same winding and diagonal as the emitted face.
const CORNERS: [u16; 6] = [0, 1, 2, 0, 2, 3];

struct Column {
    buffer: wgpu::Buffer,
    draws: Draws,
    light: ColumnLighting,
}

pub(crate) struct Columns {
    quad_indices: wgpu::Buffer,
    order: Vec<ChunkPos>,
    meshes: HashMap<ChunkPos, Column>,
    pub(super) tall_overworld: bool,
}

impl Columns {
    pub fn new(device: &wgpu::Device) -> Self {
        let quad_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain quad indices"),
            contents: bytemuck::cast_slice(&CORNERS),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            quad_indices,
            order: Vec::new(),
            meshes: HashMap::new(),
            tall_overworld: false,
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
        mesh: &ColumnMesh,
        light: ColumnLighting,
    ) {
        self.tall_overworld = light.min_y < 0;
        if mesh.bytes.is_empty() {
            self.remove(pos);
            return;
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Chunk mesh"),
            contents: &mesh.bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.meshes.insert(
            pos,
            Column {
                buffer,
                draws: mesh.draws,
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

    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: Mat4,
        pipelines: &super::pipeline::Pipelines,
        water: bool,
    ) {
        pass.set_index_buffer(self.quad_indices.slice(..), wgpu::IndexFormat::Uint16);
        let frustum = ColumnFrustum::new(view);
        let mut compact = None;
        for i in 0..self.order.len() {
            // Blend distant columns first. The opaque depth buffer still
            // occludes water behind a wall, on both desktop and WebGPU.
            let pos = self.order[if water { self.order.len() - i - 1 } else { i }];
            let Some(column) = self.meshes.get(&pos) else {
                continue;
            };
            // Include foliage and other models extending beyond their cells.
            if !frustum.visible(pos, column.light.min_y - 1, column.light.top + 1) {
                continue;
            }
            let draws = column.draws;
            let mut draw = |offset, instances, rectangles| {
                if instances == 0 {
                    return;
                }
                if compact != Some(rectangles) {
                    pass.set_pipeline(if water {
                        &pipelines.water
                    } else if rectangles {
                        &pipelines.rectangles
                    } else {
                        &pipelines.terrain
                    });
                    compact = Some(rectangles);
                }
                pass.set_vertex_buffer(0, column.buffer.slice(offset..));
                if rectangles {
                    pass.set_vertex_buffer(1, column.buffer.slice(draws.origin_offset()..));
                }
                pass.draw_indexed(0..CORNERS.len() as u32, 0, 0..instances);
            };
            if water {
                draw(draws.water_offset(), draws.water, false);
            } else {
                draw(0, draws.leading, true);
                draw(draws.full_offset(), draws.full, false);
                draw(draws.rectangle_offset(), draws.rectangles, true);
            }
        }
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
    use glam::Vec3;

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
