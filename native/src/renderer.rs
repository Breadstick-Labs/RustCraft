use crate::terrain::{ColumnVertex, Vertex};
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

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    at: [f32; 3],
    lighting: u32,
    previous: [f32; 3],
    stride: f32,
    facing: [f32; 2],
}

#[derive(Clone, Copy)]
struct Motion {
    at: [f32; 3],
    health: u8,
    flash_until: u64,
    heading: glam::Vec2,
    phase: f32,
}
impl Motion {
    fn sample(
        previous: Option<Self>,
        at: [f32; 3],
        health: u8,
        time: u64,
        light: u32,
    ) -> (Self, Instance) {
        let last = previous.unwrap_or(Self {
            at,
            health,
            flash_until: 0,
            heading: glam::Vec2::Y,
            phase: 0.,
        });
        let delta = Vec3::from(at) - Vec3::from(last.at);
        let warp = delta.length_squared() > 4.;
        let travel = glam::Vec2::new(delta.x, -delta.z);
        let distance = travel.length();
        let mut heading = last.heading;
        let mut phase = last.phase;
        if !warp && distance > 0.0001 {
            let goal = travel / distance;
            let angle = heading.angle_to(goal).clamp(-0.45, 0.45);
            heading = glam::Vec2::from_angle(angle)
                .rotate(heading)
                .normalize_or_zero();
            phase = (phase + distance * 6.) % std::f32::consts::TAU;
        }
        let flash_until = if health < last.health {
            time.saturating_add(4)
        } else {
            last.flash_until
        };
        let hurt = health == 0 || time < flash_until;
        let motion = Self {
            at,
            health,
            flash_until,
            heading,
            phase,
        };
        let instance = Instance {
            at,
            lighting: light | ((hurt as u32) << 9),
            previous: if warp { at } else { last.at },
            stride: if warp {
                0.
            } else {
                phase.sin() * (distance * 20.).min(1.) * 0.45
            },
            facing: heading.to_array(),
        };
        (motion, instance)
    }
}
#[test]
fn motion_interpolates_walks_but_snaps_teleports_and_expires_damage() {
    let (a, _) = Motion::sample(None, [0.; 3], 8, 1, 0);
    let (b, walk) = Motion::sample(Some(a), [0.1, 0., 0.], 6, 2, 42);
    assert_eq!(walk.previous, a.at);
    assert!(walk.facing[0] > 0. && walk.stride > 0.);
    assert_eq!(walk.lighting, 512 | 42);
    let (_, warp) = Motion::sample(Some(b), [80., 0., 80.], 6, 6, 42);
    assert_eq!(warp.previous, warp.at);
    assert_eq!(warp.lighting, 42);
    assert_eq!(warp.stride, 0.);
}

struct Herd {
    model: wgpu::Buffer,
    count: u32,
    instances: Vec<Instance>,
}

const MAX_ACTORS: usize = 512;
struct Burst {
    cell: [i32; 3],
    color: [f32; 3],
    tick: u64,
}
impl Burst {
    fn append(&self, out: &mut Vec<Vertex>, tick: u64) {
        let t = tick.saturating_sub(self.tick) as f32 * 0.05;
        let center = Vec3::from(self.cell.map(|v| v as f32 + 0.5));
        for i in 0..12 {
            let angle = i as f32 * 2.4;
            let radius = 0.18 + t * (0.9 + 0.37 * (i % 3) as f32);
            let y = (i % 4) as f32 * 0.13 - 0.16 + 1.7 * t - 7.2 * t * t;
            let pos = center + Vec3::new(angle.cos() * radius, y, angle.sin() * radius);
            let half = (0.054 - t * 0.105).max(0.005);
            crate::avatars::cuboid(
                out,
                pos.to_array(),
                angle + t * 4.,
                [0.; 3],
                [half; 3],
                self.color,
            );
        }
    }
}
pub struct TerrainGpu {
    world_pass: crate::resolution::WorldPass,
    bursts: std::collections::VecDeque<Burst>,
    contacts: crate::contact::Contacts,
    creatures: wgpu::RenderPipeline,
    instance_buffer: wgpu::Buffer,
    staging: Vec<Instance>,
    quad_indices: wgpu::Buffer,
    terrain: wgpu::RenderPipeline,
    actors: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pub atlas: wgpu::Texture,
    skins: wgpu::Texture,
    gait: [Option<([f32; 3], f32)>; rustcraft_net::MAX_PEERS + 1],
    motion: HashMap<u64, Motion>,
    sampled: std::time::Instant,
    previous_motion: HashMap<u64, Motion>,
    actor_vertices: Vec<Vertex>,
    creature_models: HashMap<crate::avatars::CreatureModel, Herd>,
    light_fields: HashMap<ChunkPos, Box<[u8]>>,
    avatars: Option<(wgpu::Buffer, u32)>,
    order: Vec<ChunkPos>,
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
            size: 208,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = crate::textures::texture(device);
        crate::textures::upload(&state.queue, &atlas, pixels);
        let skins = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Explorer skins"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: rustcraft_net::MAX_PEERS as u32 + 2,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let items = device.create_texture_with_data(
            &state.queue,
            &wgpu::TextureDescriptor {
                label: Some("Item sprites"),
                size: wgpu::Extent3d {
                    width: 256,
                    height: 256,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            crate::item_art::sprite_sheet().as_raw(),
        );
        let items_view = items.create_view(&Default::default());
        let skins_view = skins.create_view(&Default::default());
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
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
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
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&skins_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&items_view),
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
        let instance_attrs =
            wgpu::vertex_attr_array![3=>Float32x3,4=>Uint32,5=>Float32x3,6=>Float32,7=>Float32x2];
        let creature_layout = [
            vertex_layout[0].clone(),
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &instance_attrs,
            },
        ];
        let column_attrs = wgpu::vertex_attr_array![0=>Float32x2,1=>Uint8x4,2=>Uint16x2];
        let column_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ColumnVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &column_attrs,
        }];
        let build = |entry: &str, buffers: &[wgpu::VertexBufferLayout<'_>]| {
            let sky = entry == "sky_vertex";
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entry),
                    buffers,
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
            world_pass: crate::resolution::WorldPass::new(state.target_format),
            bursts: Default::default(),
            quad_indices,
            terrain: build("column", &column_layout),
            actors: build("actor", &vertex_layout),
            contacts: crate::contact::Contacts::new(
                device,
                &shader,
                &pipeline_layout,
                state.target_format,
            ),
            creatures: build("creature", &creature_layout),
            staging: Vec::with_capacity(MAX_ACTORS),
            instance_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Creature transforms"),
                size: (MAX_ACTORS * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sky: build("sky_vertex", &[]),
            group,
            uniform,
            atlas,
            skins,
            gait: [None; rustcraft_net::MAX_PEERS + 1],
            motion: HashMap::new(),
            sampled: std::time::Instant::now(),
            previous_motion: HashMap::new(),
            actor_vertices: Vec::new(),
            creature_models: HashMap::new(),
            light_fields: Default::default(),
            avatars: None,
            order: Vec::new(),
            meshes: HashMap::new(),
        }
    }
    // Reuse the streamer's near-to-far order to reject occluded terrain early.
    pub fn order_columns(&mut self, center: ChunkPos, order: &[ChunkPos]) {
        if self.order.first() != Some(&center) || self.order.len() != order.len() {
            self.order.clear();
            self.order.extend_from_slice(order);
        }
    }
    pub fn break_block(&mut self, cell: [i32; 3], block: rustcraft_voxel::Block, tick: u64) {
        if self.bursts.len() == 6 {
            self.bursts.pop_front();
        }
        self.bursts.push_back(Burst {
            cell,
            tick,
            color: crate::terrain::color(block, 1, true),
        });
    }
    pub fn upload_skin(&self, queue: &wgpu::Queue, layer: u32, rgba: &[u8]) {
        if rgba.len() != rustcraft_net::SKIN_BYTES {
            return;
        }
        let mut dest = self.skins.as_image_copy();
        dest.origin.z = layer;
        queue.write_texture(
            dest,
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(64),
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
    }
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        pos: ChunkPos,
        vertices: &[ColumnVertex],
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
    fn light_at(&self, point: [f32; 3]) -> Option<u8> {
        let [x, _, z] = point.map(|n| n.floor() as i32);
        let y = (point[1] + 0.7).floor() as i32;
        if !(0..HEIGHT as i32).contains(&y) {
            return None;
        }
        let field = self.light_fields.get(&ChunkPos::at(x, z))?;
        let cell = (y as usize * WIDTH + z.rem_euclid(WIDTH as i32) as usize) * WIDTH
            + x.rem_euclid(WIDTH as i32) as usize;
        Some(field[cell])
    }
    fn illuminate(&self, vertices: &mut [Vertex], point: [f32; 3]) {
        if let Some(light) = self.light_at(point) {
            for v in vertices {
                v.light(light);
            }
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
        world: &rustcraft_voxel::World,
    ) {
        self.contacts.clear();
        let mut vertices = std::mem::take(&mut self.actor_vertices);
        vertices.clear();
        for (i, peer) in peers.iter().take(rustcraft_net::MAX_PEERS + 1).enumerate() {
            self.contacts.add(world, peer.feet, peer.feet, 0.44);
            let local = peer.name.is_empty();
            let layer = if local {
                0
            } else if let Some(data) = &peer.skin {
                if i >= rustcraft_net::MAX_PEERS {
                    continue;
                }
                self.upload_skin(queue, i as u32 + 2, data);
                i as u32 + 2
            } else {
                1
            };
            let gait = &mut self.gait[if local { rustcraft_net::MAX_PEERS } else { i }];
            let (last, phase) = gait.unwrap_or((peer.feet, 0.));
            let distance = (last[0] - peer.feet[0])
                .hypot(last[2] - peer.feet[2])
                .min(0.45);
            let phase = (phase + distance * 3.6) % std::f32::consts::TAU;
            *gait = Some((peer.feet, phase));
            let start = vertices.len();
            crate::avatars::append_peer(
                &mut vertices,
                peer,
                layer,
                phase.sin() * 0.58 * (distance * 7.).min(1.),
            );
            self.illuminate(&mut vertices[start..], peer.feet);
        }
        std::mem::swap(&mut self.previous_motion, &mut self.motion);
        self.motion.clear();
        for herd in self.creature_models.values_mut() {
            herd.instances.clear();
        }
        for entity in entities.iter().take(MAX_ACTORS) {
            let start = vertices.len();
            if let Some(key) = crate::avatars::CreatureModel::of(entity) {
                let light = self.light_at(entity.at).map_or(511, u32::from);
                let herd = self.creature_models.entry(key).or_insert_with(|| {
                    let mut local = entity.clone();
                    local.at = [0.; 3];
                    let mut mesh = Vec::new();
                    crate::avatars::append_entity(&mut mesh, &local);
                    Herd {
                        count: mesh.len() as u32,
                        model: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Creature model"),
                            contents: bytemuck::cast_slice(&mesh),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                        instances: Vec::new(),
                    }
                });
                let (motion, mut instance) = Motion::sample(
                    self.previous_motion.get(&entity.id).copied(),
                    entity.at,
                    entity.health,
                    scenery.2,
                    light,
                );
                if matches!(key, crate::avatars::CreatureModel::Young(..)) {
                    instance.lighting |= 1024;
                }
                use crate::avatars::CreatureModel;
                let radius = match key {
                    CreatureModel::Young(..) => 0.27,
                    CreatureModel::Adult(rustcraft_survival::life::Creature::Chicken, _) => 0.31,
                    _ => 0.48,
                };
                self.contacts
                    .add(world, entity.at, instance.previous, radius);
                self.motion.insert(entity.id, motion);
                herd.instances.push(instance);
            } else {
                if let rustcraft_survival::life::Body::Drop(stack) = entity.body {
                    self.contacts.add(world, entity.at, entity.at, 0.19);
                    let phase = (scenery.2 % 200) as f32 * std::f32::consts::TAU / 100.
                        + (entity.id % 31) as f32;
                    let mut pos = entity.at;
                    pos[1] += 0.22 + 0.055 * (phase * 2.).sin();
                    crate::avatars::miniature(&mut vertices, pos, phase, stack);
                } else {
                    crate::avatars::append_entity(&mut vertices, entity);
                }
                self.illuminate(&mut vertices[start..], entity.at);
            }
        }
        self.sampled = std::time::Instant::now();
        self.staging.clear();
        for herd in self.creature_models.values() {
            self.staging.extend_from_slice(&herd.instances);
        }
        if !self.staging.is_empty() {
            queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.staging),
            );
        }
        self.bursts.retain(|b| scenery.2.saturating_sub(b.tick) < 9);
        for burst in &self.bursts {
            let start = vertices.len();
            burst.append(&mut vertices, scenery.2);
            self.illuminate(&mut vertices[start..], burst.cell.map(|v| v as f32));
        }
        self.contacts.upload(device, queue);
        crate::ending::mesh(&mut vertices, scenery.0, world.seed());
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
        self.contacts.clear();
        self.creature_models.clear();
        self.bursts.clear();
        self.gait.fill(None);
        self.avatars = None;
        self.motion.clear();
        self.previous_motion.clear();
        self.actor_vertices = Vec::new();
        self.meshes.clear();
        self.light_fields.clear();
    }
}

pub struct Landscape {
    pub resolution: u8,
    pub benchmark_drawn: Option<std::sync::Arc<std::sync::atomic::AtomicUsize>>,
    pub dimension: rustcraft_survival::travel::Dimension,
    pub daylight: f32,
    pub radius: i32,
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
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let gpu = resources.get_mut::<TerrainGpu>().expect("GPU initialized");
        let mut data = [0.; 52];
        data[49] = (gpu.sampled.elapsed().as_secs_f32() * 20.).min(1.);
        data[48] = self.radius as f32 * WIDTH as f32;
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
        gpu.world_pass
            .resize(device, screen.size_in_pixels, self.resolution);
        if let Some(mut world) = gpu.world_pass.begin(encoder) {
            self.draw(gpu, &mut world);
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let gpu = resources.get::<TerrainGpu>().expect("GPU initialized");
        if !gpu.world_pass.present(pass) {
            self.draw(gpu, pass);
        }
    }
}
impl Landscape {
    fn draw(&self, gpu: &TerrainGpu, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &gpu.group, &[]);
        pass.set_pipeline(&gpu.creatures);
        pass.set_vertex_buffer(1, gpu.instance_buffer.slice(..));
        // Same immutable map order as the packed upload above.
        let mut first = 0;
        for herd in gpu.creature_models.values() {
            let end = first + herd.instances.len() as u32;
            if end > first {
                pass.set_vertex_buffer(0, herd.model.slice(..));
                pass.draw(0..herd.count, first..end);
            }
            first = end;
        }
        if let Some((buf, count)) = &gpu.avatars {
            pass.set_pipeline(&gpu.actors);
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..*count, 0..1);
        }
        pass.set_pipeline(&gpu.terrain);
        pass.set_index_buffer(gpu.quad_indices.slice(..), wgpu::IndexFormat::Uint16);
        let frustum = ColumnFrustum::new(self.view);
        for &pos in &gpu.order {
            if !frustum.visible(pos) {
                continue;
            }
            let Some((buffer, count)) = gpu.meshes.get(&pos) else {
                continue;
            };
            let quads = count / 4;
            for start in (0..quads).step_by(QUADS_PER_BATCH as usize) {
                let offset = u64::from(start) * 4 * std::mem::size_of::<ColumnVertex>() as u64;
                pass.set_vertex_buffer(0, buffer.slice(offset..));
                let batch = (quads - start).min(QUADS_PER_BATCH);
                pass.draw_indexed(0..batch * 6, 0, 0..1);
            }
        }
        // Shade sky only where opaque geometry left the far plane untouched.
        pass.set_pipeline(&gpu.sky);
        pass.draw(0..3, 0..1);
        gpu.contacts.draw(pass);
        if let Some(drawn) = &self.benchmark_drawn {
            drawn.store(first as usize + 1, std::sync::atomic::Ordering::Relaxed);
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
