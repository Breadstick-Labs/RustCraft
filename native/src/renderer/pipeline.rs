//! GPU resource creation. Bindings and vertex locations mirror voxel.wgsl.
use super::{
    actors::{MAX_ACTORS, MAX_OFFSETS},
    camera,
    debris::Chip,
    motion::Instance,
};
use crate::{
    contact::Contacts,
    terrain::{ColumnQuad, Rectangle, Vertex},
};
use eframe::egui_wgpu::RenderState;
use wgpu::util::DeviceExt;

const PIVOTS: usize = MAX_OFFSETS + MAX_ACTORS.div_ceil(2);

pub(super) struct Bindings {
    pub group: wgpu::BindGroup,
    pub uniform: wgpu::Buffer,
    pub offsets: wgpu::Buffer,
    pub pivots: wgpu::Buffer,
    pub atlas: wgpu::Texture,
    skins: wgpu::Texture,
    coats: wgpu::Texture,
    // Repainting an eye must not rebuild terrain mips or every item icon.
    pub(super) terrain: image::RgbaImage,
    previous: std::sync::Weak<image::RgbaImage>,
}

// Retain only a weak handle to the previous page. If Studio is still
// previewing it, a small change can use one bounded row upload. A lost
// snapshot gets a complete page, including empty cells.
fn changed_rows(
    page: &image::RgbaImage,
    previous: Option<&image::RgbaImage>,
) -> std::ops::Range<u32> {
    let Some(before) = previous.filter(|old| old.dimensions() == page.dimensions()) else {
        return 0..page.height();
    };
    let stride = (page.width() * 4) as usize;
    let mut rows = page
        .as_raw()
        .chunks_exact(stride)
        .zip(before.as_raw().chunks_exact(stride))
        .enumerate();
    let Some((first, _)) = rows.find(|(_, (a, b))| a != b) else {
        return 0..0;
    };
    let last = rows.rfind(|(_, (a, b))| a != b).map_or(first, |(i, _)| i);
    first as u32..last as u32 + 1
}

#[test]
fn repaint_uploads_cover_single_rows_gaps_and_page_edges() {
    let base = image::RgbaImage::new(7, 13);
    let mut page = base.clone();
    assert_eq!(changed_rows(&page, None), 0..13);
    assert_eq!(changed_rows(&page, Some(&base)), 0..0);
    page[(6, 8)][3] = 2;
    assert_eq!(changed_rows(&page, Some(&base)), 8..9);
    page[(0, 12)][0] = 1;
    assert_eq!(changed_rows(&page, Some(&base)), 8..13);
    page[(0, 0)][0] = 1;
    assert_eq!(changed_rows(&page, Some(&base)), 0..13);
    let other = image::RgbaImage::new(7, 22);
    assert_eq!(changed_rows(&other, Some(&page)), 0..22);
}

fn texture_binding(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float {
                filterable: binding == 1,
            },
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

impl Bindings {
    pub fn new(
        state: &RenderState,
        art: &crate::textures::Art,
        sheets: crate::textures::TerrainSheets<'_>,
    ) -> (Self, wgpu::BindGroupLayout) {
        let device = &state.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera"),
            size: camera::VIEW_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        state.queue.write_buffer(
            &uniform,
            camera::MASK_START,
            bytemuck::cast_slice(&crate::textures::pennants::masks::MASKS),
        );
        let offsets = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Player, item and block motion"),
            size: std::mem::size_of::<[[f32; 4]; MAX_OFFSETS]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Two [yaw, pitch delta] pairs share each trailing uniform vec4.
        const { assert!(PIVOTS * 16 <= 16 * 1024) };
        let pivots = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Vehicle pivots and turn angles"),
            size: std::mem::size_of::<[[f32; 4]; PIVOTS]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = crate::textures::texture(device);
        sheets.upload(&state.queue, &atlas);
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
        let sheet = |label, pixels: &image::RgbaImage| {
            device
                .create_texture_with_data(
                    &state.queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width: pixels.width(),
                            height: pixels.height(),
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
                    pixels.as_raw(),
                )
                .create_view(&Default::default())
        };
        let items_view = sheet("Item sprites", crate::item_art::sprite_sheet());
        let coats = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mob skins"),
            size: wgpu::Extent3d {
                width: art.mobs.width(),
                height: crate::textures::mob::PAGE_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self::write_mobs(&state.queue, &coats, &art.mobs, None);
        let coats_view = coats.create_view(&Default::default());
        let skins_view = skins.create_view(&Default::default());
        // Keep pixel art sharp within each mip. Only blend adjacent levels.
        let terrain_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Block face mip blend"),
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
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
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_binding(1, wgpu::TextureViewDimension::D2),
                texture_binding(2, wgpu::TextureViewDimension::D2Array),
                texture_binding(3, wgpu::TextureViewDimension::D2),
                texture_binding(5, wgpu::TextureViewDimension::D2),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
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
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&terrain_sampler),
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
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&coats_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: offsets.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: pivots.as_entire_binding(),
                },
            ],
        });

        (
            Self {
                group,
                uniform,
                offsets,
                pivots,
                atlas,
                skins,
                coats,
                terrain: art.terrain.clone(),
                previous: std::sync::Arc::downgrade(&art.mobs),
            },
            layout,
        )
    }

    fn write_mobs(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        page: &image::RgbaImage,
        previous: Option<&image::RgbaImage>,
    ) {
        let rows = changed_rows(page, previous);
        if rows.is_empty() {
            return;
        }
        let mut target = texture.as_image_copy();
        target.origin.y = rows.start;
        let stride = page.width() * 4;
        let offsets = (rows.start * stride) as usize..(rows.end * stride) as usize;
        queue.write_texture(
            target,
            &page.as_raw()[offsets],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: page.width(),
                height: rows.len() as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn upload_art(
        &mut self,
        queue: &wgpu::Queue,
        art: &crate::textures::Art,
        prepared: Option<&crate::textures::TerrainUpdate>,
    ) -> bool {
        // Both writes are queued before the next draw. Pixel replacement
        // never discards motion, held-item poses or cached mesh buffers.
        let terrain_changed = self.terrain != art.terrain;
        if terrain_changed {
            if let Some(update) = prepared {
                update.upload(queue, &self.atlas);
            } else {
                crate::textures::TerrainSheets::new(&art.terrain).upload(queue, &self.atlas);
            }
            self.terrain.clone_from(&art.terrain);
        }
        let next = std::sync::Arc::downgrade(&art.mobs);
        if !self.previous.ptr_eq(&next) {
            Self::write_mobs(
                queue,
                &self.coats,
                &art.mobs,
                self.previous.upgrade().as_deref(),
            );
            self.previous = next;
        }
        terrain_changed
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
#[test]
fn voxel_shaders_validate_without_a_display() {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    let shader = wgsl::parse_str(include_str!("../voxel.wgsl")).unwrap();
    // Vertex and fragment entry points share a single bind group layout.
    // Per-entry validation alone can miss aliases across shader stages.
    let mut slots = std::collections::HashSet::new();
    for (_, var) in shader.global_variables.iter() {
        if let Some(slot) = &var.binding {
            assert!(
                slots.insert((slot.group, slot.binding)),
                "duplicate binding {slot:?}"
            );
        }
    }
    let view = shader
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("View"))
        .unwrap()
        .1;
    let wgpu::naga::TypeInner::Struct { span, .. } = &view.inner else {
        panic!()
    };
    assert_eq!(u64::from(*span), camera::VIEW_SIZE);
    assert!(*span <= 16 * 1024);
    let (_, pivots) = shader
        .global_variables
        .iter()
        .find(|(_, v)| v.name.as_deref() == Some("pivots"))
        .unwrap();
    let wgpu::naga::TypeInner::Array {
        size: wgpu::naga::ArraySize::Constant(n),
        stride,
        ..
    } = &shader.types[pivots.ty].inner
    else {
        panic!()
    };
    assert_eq!(n.get() as usize, PIVOTS);
    assert_eq!(*stride, 16);
    assert!(n.get() * stride <= 16 * 1024);
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&shader)
        .unwrap();
}

pub(super) struct Pipelines {
    pub terrain: wgpu::RenderPipeline,
    pub rectangles: wgpu::RenderPipeline,
    pub water: wgpu::RenderPipeline,
    pub actors: wgpu::RenderPipeline,
    pub beam: wgpu::RenderPipeline,
    pub chips: wgpu::RenderPipeline,
    pub hand: wgpu::RenderPipeline,
    creatures: wgpu::RenderPipeline,
    pub mob_cutouts: bool,
    cutouts: std::sync::OnceLock<wgpu::RenderPipeline>,
    translucent_creatures: std::sync::OnceLock<wgpu::RenderPipeline>,
    pub sky: wgpu::RenderPipeline,
    pub clouds: wgpu::RenderPipeline,
    pub particles: wgpu::RenderPipeline,
    pub outline: wgpu::RenderPipeline,
    program: Program,
    glow: std::sync::OnceLock<GlowPipelines>,
}

impl Pipelines {
    pub fn new(
        state: &RenderState,
        layout: &wgpu::BindGroupLayout,
        mob_cutouts: bool,
    ) -> (Self, Contacts) {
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
        let creature_layout = Program::models();
        let vertex_layout = &[Program::dynamic()];
        let chip_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Uint32, 4 => Float32, 5 => Uint32
        ];
        let chip_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Chip>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &chip_attrs,
        }];
        let particle_layout = [wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        }];
        let cloud_layout = [wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4],
        }];
        let column_attrs = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Uint8x4, 3 => Uint16x2, 4 => Uint32
        ];
        let column_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ColumnQuad>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &column_attrs,
        }];
        let rectangle_attrs = wgpu::vertex_attr_array![
            0 => Uint8x4, 2 => Uint8x4, 3 => Uint16x2, 4 => Uint32
        ];
        let origin_attrs = wgpu::vertex_attr_array![1 => Float32x2];
        let rectangle_layout = [
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Rectangle>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &rectangle_attrs,
            },
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<[f32; 2]>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &origin_attrs,
            },
        ];
        let program = Program {
            device: device.clone(),
            shader,
            layout: pipeline_layout,
            format: state.target_format,
        };
        let build =
            |entry: &str, buffers: &[wgpu::VertexBufferLayout<'_>]| program.build(entry, buffers);
        let contacts = Contacts::new(
            device,
            &program.shader,
            &program.layout,
            state.target_format,
        );
        let pipelines = Self {
            terrain: build("column", &column_layout),
            rectangles: build("rectangle", &rectangle_layout),
            water: build("water", &column_layout),
            actors: build("actor", vertex_layout),
            beam: build("beam", vertex_layout),
            chips: build("chip", &chip_layout),
            hand: build("hand", vertex_layout),
            creatures: build("creature", &creature_layout),
            mob_cutouts,
            cutouts: Default::default(),
            translucent_creatures: Default::default(),
            sky: build("sky_vertex", &[]),
            clouds: build("cloud_vertex", &cloud_layout),
            particles: build("particle_vertex", &particle_layout),
            outline: build("outline_vertex", &[]),
            program,
            glow: Default::default(),
        };
        (pipelines, contacts)
    }
}

struct Program {
    device: wgpu::Device,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
}

impl Program {
    fn dynamic() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }

    fn models() -> [wgpu::VertexBufferLayout<'static>; 2] {
        const ATTRS: [wgpu::VertexAttribute; 4] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Uint32, 10 => Uint16x2];
        const INSTANCES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
            3 => Float32x3, 4 => Uint32, 5 => Float32x3, 6 => Float32, 7 => Float32x2, 8 => Float32x4, 9 => Uint32, 11 => Uint32
        ];
        [
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<crate::avatars::rig::SkinVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &ATTRS,
            },
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &INSTANCES,
            },
        ]
    }

    fn build(&self, entry: &str, buffers: &[wgpu::VertexBufferLayout<'_>]) -> wgpu::RenderPipeline {
        let sky = entry == "sky_vertex";
        let outline = entry == "outline_vertex";
        let water = entry == "water";
        let weather = matches!(entry, "cloud_vertex" | "particle_vertex");
        let transparent = water || weather || matches!(entry, "beam" | "creature_translucent");
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some(
                        if matches!(entry, "creature_cutout" | "creature_translucent") {
                            "creature"
                        } else {
                            entry
                        },
                    ),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(match entry {
                        "sky_vertex" => "sky",
                        "cloud_vertex" => "cloud_material",
                        "particle_vertex" => "particle_material",
                        "outline_vertex" => "outline_fragment",
                        "hand" => "hand_material",
                        "beam" => "beam_material",
                        "creature" => "creature_material",
                        "creature_cutout" => "creature_cutout_material",
                        "creature_translucent" => "creature_translucent_material",
                        "glow_actor" => "glow_material",
                        "glow_creature" => "glow_creature_material",
                        _ => "material",
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: (outline
                            || transparent
                            || entry == "hand"
                            || entry.starts_with("glow_"))
                        .then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: if sky || outline || weather || water {
                        None
                    } else {
                        Some(wgpu::Face::Back)
                    },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24Plus,
                    depth_write_enabled: !sky && !outline && !transparent,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
    }
}

pub(super) struct GlowPipelines {
    pub actor: wgpu::RenderPipeline,
    pub creature: wgpu::RenderPipeline,
}

impl Pipelines {
    // A discard in the shader prevents early depth tests even on a fully
    // opaque page. Compile the second pipeline only when a painted panel
    // actually contains a cutout. Its vertex, light and color paths match.
    pub fn creatures(&self, cutouts: bool) -> &wgpu::RenderPipeline {
        if cutouts {
            self.cutouts
                .get_or_init(|| self.program.build("creature_cutout", &Program::models()))
        } else {
            &self.creatures
        }
    }

    pub fn translucent_creatures(&self) -> &wgpu::RenderPipeline {
        self.translucent_creatures.get_or_init(|| {
            self.program
                .build("creature_translucent", &Program::models())
        })
    }

    // Most sessions never hit anything with a spectral arrow.
    pub fn glow(&self) -> &GlowPipelines {
        self.glow.get_or_init(|| {
            let layouts = Program::models();
            GlowPipelines {
                actor: self.program.build("glow_actor", &[Program::dynamic()]),
                creature: self.program.build("glow_creature", &layouts),
            }
        })
    }
}

#[test]
fn creature_layout_fits_downlevel_vertex_limits_with_interpolated_look() {
    let layout = Program::models();
    let limits = wgpu::Limits::downlevel_webgl2_defaults();
    let inst = &layout[1];
    assert_eq!(Program::dynamic().array_stride, 28);
    assert_eq!(layout[0].array_stride, 24);
    assert_eq!(layout[0].attributes[3].offset, 20);
    assert_eq!(layout[0].attributes[3].format, wgpu::VertexFormat::Uint16x2);
    assert_eq!(inst.array_stride, 64);
    assert_eq!(inst.attributes[7].offset, 60);
    assert_eq!(inst.attributes[6].offset, 56);
    assert_eq!(inst.attributes[6].format, wgpu::VertexFormat::Uint32);
    assert_eq!(inst.attributes[5].offset, 40);
    assert_eq!(inst.attributes[5].format, wgpu::VertexFormat::Float32x4);
    assert!(inst.array_stride <= u64::from(limits.max_vertex_buffer_array_stride));
    let mut locations = layout
        .iter()
        .flat_map(|l| l.attributes)
        .map(|a| a.shader_location)
        .collect::<Vec<_>>();
    locations.sort_unstable();
    assert_eq!(locations, (0..12).collect::<Vec<_>>());
    assert!(limits.max_vertex_attributes >= 12);
    assert!(limits.max_vertex_buffers >= 2);
    assert!(limits.max_texture_dimension_2d >= 2048);
}
