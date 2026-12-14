//! GPU resource creation. Bindings and vertex locations mirror voxel.wgsl.
use super::{actors::MAX_ACTORS, camera::CameraUniform, debris::Chip, motion::Instance};
use crate::{
    contact::Contacts,
    terrain::{ColumnVertex, Vertex},
};
use eframe::egui_wgpu::RenderState;
use wgpu::util::DeviceExt;

pub(super) struct Bindings {
    pub group: wgpu::BindGroup,
    pub uniform: wgpu::Buffer,
    pub offsets: wgpu::Buffer,
    pub atlas: wgpu::Texture,
    skins: wgpu::Texture,
}

fn texture_binding(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

impl Bindings {
    pub fn new(state: &RenderState, pixels: &image::RgbaImage) -> (Self, wgpu::BindGroupLayout) {
        let device = &state.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let offsets = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Loose item and block motion"),
            size: std::mem::size_of::<[[f32; 4]; MAX_ACTORS]>() as u64,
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
                texture_binding(1, wgpu::TextureViewDimension::D2),
                texture_binding(2, wgpu::TextureViewDimension::D2Array),
                texture_binding(3, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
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
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&skins_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&items_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: offsets.as_entire_binding(),
                },
            ],
        });

        (
            Self {
                group,
                uniform,
                offsets,
                atlas,
                skins,
            },
            layout,
        )
    }

    // Layer 0 holds the local player, 1 is the fallback, and peers start at 2.
    // Empty payloads deliberately reuse the existing skin for that layer.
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
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn validated_voxel_shader() -> (wgpu::naga::Module, wgpu::naga::valid::ModuleInfo) {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    let shader = wgsl::parse_str(include_str!("../voxel.wgsl")).unwrap();
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&shader)
        .unwrap();
    (shader, info)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn voxel_shaders_validate_without_a_display() {
    validated_voxel_shader();
}

// The WGSL validator cannot see mistakes introduced by the SPIR-V writer.
// Check each pipeline separately, as the Vulkan backend does at startup.
#[cfg(all(test, any(target_os = "linux", target_os = "windows")))]
#[test]
#[ignore = "requires spirv-val from SPIRV-Tools"]
fn voxel_shaders_validate_as_vulkan_spirv() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use wgpu::naga::{
        back::spv,
        proc::{BoundsCheckPolicies, BoundsCheckPolicy},
    };

    let (shader, info) = validated_voxel_shader();
    let options = spv::Options {
        flags: spv::WriterFlags::LABEL_VARYINGS | spv::WriterFlags::FORCE_POINT_SIZE,
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            ..Default::default()
        },
        ..Default::default()
    };
    for entry in &shader.entry_points {
        let pipeline = spv::PipelineOptions {
            entry_point: entry.name.clone(),
            shader_stage: entry.stage,
        };
        let words = spv::write_vec(&shader, &info, &options, Some(&pipeline)).unwrap();
        let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut child = Command::new("spirv-val")
            .args(["--target-env", "vulkan1.0", "-"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("install SPIRV-Tools and put spirv-val on PATH");
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        assert!(
            child.wait().unwrap().success(),
            "invalid SPIR-V for {}",
            entry.name
        );
    }
}

pub(super) struct Pipelines {
    pub terrain: wgpu::RenderPipeline,
    pub actors: wgpu::RenderPipeline,
    pub chips: wgpu::RenderPipeline,
    pub hand: wgpu::RenderPipeline,
    pub creatures: wgpu::RenderPipeline,
    pub sky: wgpu::RenderPipeline,
    pub outline: wgpu::RenderPipeline,
}

impl Pipelines {
    pub fn new(state: &RenderState, layout: &wgpu::BindGroupLayout) -> (Self, Contacts) {
        let device = &state.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Voxel landscape"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../voxel.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Voxel layout"),
            bind_group_layouts: &[layout],
            push_constant_ranges: &[],
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32];
        let vertex_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs,
        }];
        let instance_attrs = wgpu::vertex_attr_array![
            3 => Float32x3, 4 => Uint32, 5 => Float32x3, 6 => Float32, 7 => Float32x2
        ];
        let creature_layout = [
            vertex_layout[0].clone(),
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &instance_attrs,
            },
        ];
        let chip_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Uint32, 4 => Float32, 5 => Uint32
        ];
        let chip_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Chip>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &chip_attrs,
        }];
        let column_attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Uint8x4, 2 => Uint16x2];
        let column_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ColumnVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &column_attrs,
        }];
        let build = |entry: &str, buffers: &[wgpu::VertexBufferLayout<'_>]| {
            let sky = entry == "sky_vertex";
            let outline = entry == "outline_vertex";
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
                    entry_point: Some(match entry {
                        "sky_vertex" => "sky",
                        "outline_vertex" => "outline_fragment",
                        "hand" => "hand_material",
                        _ => "material",
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: state.target_format,
                        blend: outline.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: if sky || outline {
                        None
                    } else {
                        Some(wgpu::Face::Back)
                    },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: !sky && !outline,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };

        let pipelines = Self {
            terrain: build("column", &column_layout),
            actors: build("actor", &vertex_layout),
            chips: build("chip", &chip_layout),
            hand: build("hand", &vertex_layout),
            creatures: build("creature", &creature_layout),
            sky: build("sky_vertex", &[]),
            outline: build("outline_vertex", &[]),
        };
        let contacts = Contacts::new(device, &shader, &pipeline_layout, state.target_format);
        (pipelines, contacts)
    }
}
