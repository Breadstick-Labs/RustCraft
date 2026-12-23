//! Short contact shadows. Project onto loaded block tops only, split along
//! block edges and issue one instanced draw for the whole scene.
use rustcraft_voxel::{Block, ChunkPos, WIDTH, World, shape};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Patch {
    disc: [f32; 4],
    previous_and_top: [f32; 4],
    clip: [f32; 4],
}

fn project(
    out: &mut Vec<Patch>,
    world: &World,
    [x, y, z]: [f32; 3],
    prev: [f32; 3],
    radius: f32,
    local: bool,
) {
    if !(world.min_y() as f32..world.max_y() as f32 + 2.).contains(&y) {
        return;
    }
    let [px, _, pz] = prev;
    // Look at the small swept area between ticks. A teleport or very fast
    // displacement must never turn the projection into a long terrain scan.
    let px = px.clamp(x - 0.55, x + 0.55);
    let pz = pz.clamp(z - 0.55, z + 0.55);
    // Flight covers 0.545 blocks per tick. On a distant connection the
    // viewer can be ahead by the entire bounded window of sent inputs.
    let reach = radius
        + if local {
            0.55 * crate::connection::MAX_PENDING as f32
        } else {
            0.
        };
    let xs = (x.min(px) - reach).floor() as i32..=(x.max(px) + reach).floor() as i32;
    let zs = (z.min(pz) - reach).floor() as i32..=(z.max(pz) + reach).floor() as i32;
    for i in xs {
        for k in zs.clone() {
            let Some(col) = world.loaded(ChunkPos::at(i, k)) else {
                continue;
            };
            let ceiling = (y.floor() as i32).min(col.max_y() - 1);
            for j in ((ceiling - 2).max(col.min_y())..=ceiling).rev() {
                let b = col.get_signed(
                    i.rem_euclid(WIDTH as i32) as usize,
                    j,
                    k.rem_euclid(WIDTH as i32) as usize,
                );
                if b == Block::Air {
                    continue;
                }
                if b.is_fluid() || b == Block::Glass {
                    break;
                }
                let bounds = shape::resolve(b, [i, j, k], true, |p| {
                    world.loaded_block(p).unwrap_or(Block::Air)
                });
                if bounds.parts().is_empty() {
                    continue;
                }
                for part in bounds.parts() {
                    let top = j as f32 + f32::from(part.max[1]) / 16.;
                    let gap = y - top;
                    if !(-0.025..1.65).contains(&gap) {
                        continue;
                    }
                    let [left, _, back] = part.min.map(|v| f32::from(v) / 16.);
                    let [right, _, front] = part.max.map(|v| f32::from(v) / 16.);
                    if right - left < 0.25 || front - back < 0.25 {
                        continue;
                    }
                    out.push(Patch {
                        disc: [x, z, radius, 0.41 * (1. - gap.max(0.) / 1.65)],
                        previous_and_top: [px, pz, top, f32::from(local)],
                        clip: [
                            i as f32 + left,
                            k as f32 + back,
                            i as f32 + right,
                            k as f32 + front,
                        ],
                    });
                }
                break;
            }
        }
    }
}

pub struct Contacts {
    pipeline: wgpu::RenderPipeline,
    patches: Vec<Patch>,
    buffer: Option<wgpu::Buffer>,
}
impl Contacts {
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let attrs = wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Ground contact"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("contact_vertex"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Patch>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("contact_fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -0.5,
                    clamp: 0.,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self {
            pipeline,
            patches: vec![],
            buffer: None,
        }
    }
    pub fn clear(&mut self) {
        self.patches.clear();
    }
    pub fn add(&mut self, world: &World, at: [f32; 3], prior: [f32; 3], radius: f32) {
        project(&mut self.patches, world, at, prior, radius, false);
    }
    pub fn add_viewer(&mut self, world: &World, at: [f32; 3]) {
        project(&mut self.patches, world, at, at, 0.44, true);
    }
    #[cfg(feature = "item-studio")]
    pub(crate) fn buffer_size(&self) -> u64 {
        match std::mem::size_of_val(self.patches.as_slice()) as u64 {
            0 => 0,
            bytes => bytes.next_power_of_two(),
        }
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.patches.is_empty() {
            return;
        }
        let data = bytemuck::cast_slice(&self.patches);
        let n = data.len() as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < n) {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Contact patches"),
                size: n.next_power_of_two(),
                mapped_at_creation: false,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
            }));
        }
        queue.write_buffer(self.buffer.as_ref().unwrap(), 0, data);
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.patches.is_empty()
            && let Some(buffer) = &self.buffer
        {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.patches.len() as u32);
        }
    }
}

#[test]
fn clips_to_slab_and_ground_without_generating_columns() {
    let mut world = World::new(3);
    let mut out = vec![];
    let at = [0.05, 117., 0.55];
    project(&mut out, &world, at, at, 0.4, false);
    assert_eq!(world.loaded_count(), 0);
    world.set(0, 116, 0, Block::Slab);
    world.set(-1, 116, 0, Block::Stone);
    project(&mut out, &world, at, at, 0.4, false);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].clip[2], out[1].clip[0]);
    assert_eq!(out[1].previous_and_top[2], 116.5);
    assert!(out[1].disc[3] < out[0].disc[3]);
    // Moving item shadows start from the previous horizontal location.
    out.clear();
    project(&mut out, &world, at, [-0.15, 117.2, 0.55], 0.19, false);
    assert_eq!(out[1].previous_and_top, [-0.15, 0.55, 116.5, 0.]);
    out.clear();
    project(&mut out, &world, [0.6, 117., 0.55], at, 0.44, true);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|p| p.previous_and_top[3] == 1.));
    out.clear();
    world.set(5, 116, 0, Block::Stone);
    project(&mut out, &world, [0.6, 117., 0.55], at, 0.44, true);
    assert!(out.iter().any(|p| p.clip[0] == 5.));
    out.clear();
    project(&mut out, &world, [0., 121., 0.], at, 0.4, false);
    assert!(out.is_empty());
}

#[test]
fn shadows_reach_the_lowest_and_highest_buildable_cells() {
    let mut world = World::with_generator(3, rustcraft_voxel::Generator::Tall);
    for y in [-64, 319] {
        world.set(-1, y, 0, Block::Stone);
        if y + 1 < world.max_y() {
            world.set(-1, y + 1, 0, Block::Air);
        }
        let mut patches = Vec::new();
        let at = [-0.5, y as f32 + 1., 0.5];
        project(&mut patches, &world, at, at, 0.4, false);
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].previous_and_top[2], at[1]);
    }
}

#[test]
fn relic_core_casts_contacts_on_the_raised_half_cube_even_when_wet() {
    let mut world = World::new(3);
    for wet in [false, true] {
        world.set(8, 116, 8, Block::HeavyCore.with_waterlogged(wet));
        let mut out = Vec::new();
        let at = [8.5, 116.5, 8.5];
        project(&mut out, &world, at, at, 0.35, false);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].clip, [8.25, 8.25, 8.75, 8.75]);
        assert_eq!(out[0].previous_and_top[2], 116.5);
    }
}
