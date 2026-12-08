use crate::terrain::Vertex;
use eframe::{
    egui,
    egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState},
};
use glam::{Mat4, Vec3, Vec4};
use rustcraft_voxel::{ChunkPos, HEIGHT, WIDTH};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

// Reuse one index pattern for every terrain column. Larger meshes bind their
// next vertex slice and start the pattern again.
const QUADS_PER_BATCH: u32 = 4096;

pub struct TerrainGpu {
    quad_indices: wgpu::Buffer,
    terrain: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pub atlas: wgpu::Texture,
    creature_health: HashMap<u64, (u8, u64)>,
    previous_health: HashMap<u64, (u8, u64)>,
    actor_vertices: Vec<Vertex>,
    creature_models: HashMap<crate::avatars::CreatureModel, Vec<Vertex>>,
    light_fields: HashMap<ChunkPos, Box<[u8]>>,
    avatars: Option<(wgpu::Buffer, u32)>,
    meshes: HashMap<ChunkPos, (wgpu::Buffer, u32)>,
}

impl TerrainGpu {
    pub fn new(state: &RenderState, pixels: &image::RgbaImage) -> Self {
        let device = &state.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Voxel landscape"),
            source: wgpu::ShaderSource::Wgsl(include_str!("voxel.wgsl").into()),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera"),
            size: 192,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = crate::textures::texture(device);
        crate::textures::upload(&state.queue, &atlas, pixels);
        let atlas_view = atlas.create_view(&Default::default());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Voxel layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32];
        let vertex_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs,
        }];
        let build = |sky: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if sky { "Sky" } else { "Terrain" }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if sky { "sky_vertex" } else { "terrain" }),
                    buffers: if sky { &[] } else { &vertex_layout },
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if sky { "sky" } else { "material" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: state.target_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: if sky { None } else { Some(wgpu::Face::Back) },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: !sky,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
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
            terrain: build(false),
            sky: build(true),
            group,
            uniform,
            atlas,
            creature_health: HashMap::new(),
            previous_health: HashMap::new(),
            actor_vertices: Vec::new(),
            creature_models: HashMap::new(),
            light_fields: Default::default(),
            avatars: None,
            meshes: HashMap::new(),
        }
    }
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        pos: ChunkPos,
        vertices: &[Vertex],
        light: Box<[u8]>,
    ) {
        self.light_fields.insert(pos, light);
        if vertices.is_empty() {
            self.remove(pos);
            return;
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Chunk mesh"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.meshes.insert(pos, (buffer, vertices.len() as u32));
    }
    pub fn remove(&mut self, pos: ChunkPos) {
        self.meshes.remove(&pos);
        self.light_fields.remove(&pos);
    }
    fn illuminate(&self, vertices: &mut [Vertex], point: [f32; 3]) {
        let [x, _, z] = point.map(|n| n.floor() as i32);
        let y = (point[1] + 0.7).floor() as i32;
        if !(0..HEIGHT as i32).contains(&y) {
            return;
        }
        let Some(field) = self.light_fields.get(&ChunkPos::at(x, z)) else {
            return;
        };
        let cell = (y as usize * WIDTH + z.rem_euclid(WIDTH as i32) as usize) * WIDTH
            + x.rem_euclid(WIDTH as i32) as usize;
        for v in vertices {
            v.light(field[cell]);
        }
    }
    pub fn update_peers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        peers: &[rustcraft_net::Peer],
        entities: &[rustcraft_survival::life::Entity],
        scenery: (
            &rustcraft_survival::encounter::View,
            &rustcraft_survival::furnishings::Furnishings,
            u64,
        ),
        seed: u64,
    ) {
        let mut vertices = std::mem::take(&mut self.actor_vertices);
        vertices.clear();
        for peer in peers.iter().take(32) {
            let start = vertices.len();
            crate::avatars::append_peer(&mut vertices, peer);
            self.illuminate(&mut vertices[start..], peer.feet);
        }
        std::mem::swap(&mut self.previous_health, &mut self.creature_health);
        self.creature_health.clear();
        for entity in entities.iter().take(256) {
            let start = vertices.len();
            if let Some(key) = crate::avatars::CreatureModel::of(entity) {
                let model = self.creature_models.entry(key).or_insert_with(|| {
                    let mut local = entity.clone();
                    local.at = [0.; 3];
                    let mut mesh = Vec::new();
                    crate::avatars::append_entity(&mut mesh, &local);
                    mesh
                });
                let at = Vec3::from(entity.at);
                vertices.extend(model.iter().map(|v| Vertex {
                    pos: (Vec3::from(v.pos) + at).to_array(),
                    ..*v
                }));
                self.illuminate(&mut vertices[start..], entity.at);
                let (health, until) = self
                    .previous_health
                    .get(&entity.id)
                    .copied()
                    .unwrap_or((entity.health, 0));
                let until = if entity.health < health {
                    scenery.2 + 4
                } else {
                    until
                };
                self.creature_health
                    .insert(entity.id, (entity.health, until));
                for v in &mut vertices[start..] {
                    v.tile = (v.tile & !511) | 510;
                    if entity.health == 0 || scenery.2 < until {
                        v.color = [0.93, v.color[1] * 0.33, v.color[2] * 0.33];
                    }
                }
            } else {
                crate::avatars::append_entity(&mut vertices, entity);
                self.illuminate(&mut vertices[start..], entity.at);
            }
        }
        crate::ending::mesh(&mut vertices, scenery.0, seed);
        crate::field_art::mesh(&mut vertices, scenery.1, scenery.2, |out, p| {
            self.illuminate(out, p)
        });
        self.actor_vertices = vertices;
        let vertices = &self.actor_vertices;
        if vertices.is_empty() {
            self.avatars = None;
            return;
        }
        let needed = (vertices.len() * std::mem::size_of::<Vertex>()) as u64;
        if self
            .avatars
            .as_ref()
            .is_some_and(|(b, _)| b.size() < needed)
        {
            self.avatars = None;
        }
        let (buffer, count) = self.avatars.get_or_insert_with(|| {
            (
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Other players"),
                    size: needed.next_power_of_two(),
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                0,
            )
        });
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(vertices));
        *count = vertices.len() as u32;
    }
    pub fn clear(&mut self) {
        self.avatars = None;
        self.creature_health.clear();
        self.previous_health.clear();
        self.actor_vertices = Vec::new();
        self.meshes.clear();
        self.light_fields.clear();
    }
}

pub struct Landscape {
    pub benchmark_drawn: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub dimension: rustcraft_survival::travel::Dimension,
    pub daylight: f32,
    pub clock: u64,
    pub light: Option<[i32; 3]>,
    pub view: Mat4,
    pub eye: Vec3,
    pub damage: f32,
    pub target: Option<[i32; 3]>,
}

impl CallbackTrait for Landscape {
    fn prepare(
        &self,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let gpu = resources.get::<TerrainGpu>().expect("GPU initialized");
        let mut data = [0.; 48];
        data[47] = self.damage;
        data[44] = self.dimension as u8 as f32;
        data[45] = (self.clock % 24_000) as f32 / 24_000.;
        data[46] = ((self.clock / 24_000) % 8) as f32;
        data[35] = self.daylight;
        if let Some(p) = self.light {
            data[40..43].copy_from_slice(&p.map(|n| n as f32 + 0.5));
            data[43] = 1.;
        }
        data[..16].copy_from_slice(&self.view.to_cols_array());
        data[16..32].copy_from_slice(&self.view.inverse().to_cols_array());
        data[32..35].copy_from_slice(&self.eye.to_array());
        if let Some(t) = self.target {
            data[36..39].copy_from_slice(&t.map(|v| v as f32));
            data[39] = 1.;
        }
        queue.write_buffer(&gpu.uniform, 0, bytemuck::cast_slice(&data));
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let gpu = resources.get::<TerrainGpu>().expect("GPU initialized");
        pass.set_bind_group(0, &gpu.group, &[]);
        pass.set_pipeline(&gpu.terrain);
        if let Some((buf, count)) = &gpu.avatars {
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..*count, 0..1);
        }
        pass.set_index_buffer(gpu.quad_indices.slice(..), wgpu::IndexFormat::Uint16);
        let frustum = ColumnFrustum::new(self.view);
        for (&pos, (buffer, count)) in &gpu.meshes {
            if !frustum.visible(pos) {
                continue;
            }
            let quads = count / 4;
            for start in (0..quads).step_by(QUADS_PER_BATCH as usize) {
                let offset = u64::from(start) * 4 * std::mem::size_of::<Vertex>() as u64;
                pass.set_vertex_buffer(0, buffer.slice(offset..));
                let batch = (quads - start).min(QUADS_PER_BATCH);
                pass.draw_indexed(0..batch * 6, 0, 0..1);
            }
        }
        // Shade sky only where opaque geometry left the far plane untouched.
        pass.set_pipeline(&gpu.sky);
        pass.draw(0..3, 0..1);
        if let Some(drawn) = &self.benchmark_drawn {
            drawn.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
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
