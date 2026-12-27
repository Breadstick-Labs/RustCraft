//! Optional lower-resolution world pass. UI and text always use the native
//! framebuffer. Full size renders directly, with no intermediate allocation.
pub(crate) mod auto;

pub const SCALES: [u8; 3] = [50, 75, 100];

pub fn valid(percent: u8) -> u8 {
    if SCALES.contains(&percent) {
        percent
    } else {
        100
    }
}

pub fn pixels(display: [u32; 2], percent: u8) -> [u32; 2] {
    display.map(|side| (side * u32::from(valid(percent))).div_ceil(100).max(1))
}

// Pausing never changes the stored resolution. Only the world texture is
// downsampled. The menu is composited afterward at full display resolution.
fn offscreen(display: [u32; 2], percent: u8, paused: bool) -> Option<[u32; 2]> {
    if paused {
        Some(display.map(|n| n.div_ceil(3).max(1)))
    } else if valid(percent) < 100 {
        Some(pixels(display, percent))
    } else {
        None
    }
}

#[test]
fn pause_uses_a_small_surface_then_restores_the_selected_scale() {
    let display = [1280, 721];
    for percent in SCALES {
        assert_eq!(offscreen(display, percent, true), Some([427, 241]));
        assert_eq!(
            offscreen(display, percent, false),
            (percent < 100).then(|| pixels(display, percent))
        );
    }
    assert_eq!(offscreen([0; 2], 100, true), Some([1; 2]));
}

struct Surface {
    paused: bool,
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub struct WorldPass {
    format: wgpu::TextureFormat,
    blit: Option<wgpu::RenderPipeline>,
    blur: Option<wgpu::RenderPipeline>,
    surface: Option<Surface>,
}
impl WorldPass {
    pub fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            blit: None,
            blur: None,
            surface: None,
        }
    }
    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        display: [u32; 2],
        percent: u8,
        paused: bool,
        timed: bool,
    ) {
        let Some(size) =
            offscreen(display, percent, paused).or_else(|| timed.then(|| pixels(display, percent)))
        else {
            self.surface = None;
            return;
        };
        if self
            .surface
            .as_ref()
            .is_some_and(|s| s.size == size && s.paused == paused)
        {
            return;
        }
        let blit = if paused {
            &mut self.blur
        } else {
            &mut self.blit
        };
        let pipeline = blit.get_or_insert_with(|| blit_pipeline(device, self.format, paused));
        let make = |label, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let color = make(
            "World color",
            self.format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = make(
            "World depth",
            wgpu::TextureFormat::Depth24Plus,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let sampler = paused.then(|| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Pause backdrop"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        });
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&color),
        }];
        if let Some(sampler) = &sampler {
            entries.push(wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("World image"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        self.surface = Some(Surface {
            paused,
            size,
            color,
            depth,
            group,
        });
    }

    pub fn begin<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> Option<wgpu::RenderPass<'a>> {
        let surface = self.surface.as_ref()?;
        Some(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Scaled world"),
            timestamp_writes,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &surface.color,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &surface.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }))
    }

    pub fn present(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(surface) = &self.surface else {
            return false;
        };
        let pipeline = if surface.paused {
            &self.blur
        } else {
            &self.blit
        };
        pass.set_pipeline(pipeline.as_ref().expect("scaled pass initialized"));
        pass.set_bind_group(0, &surface.group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

fn blit_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    paused: bool,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("World composite"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
            @group(0) @binding(0) var world: texture_2d<f32>;
            struct Corner {
                @builtin(position) pos: vec4<f32>,
                @location(0) uv: vec2<f32>,
            }
            @vertex fn full_screen(@builtin(vertex_index) index: u32) -> Corner {
                let uv = vec2(f32((index << 1u) & 2u), f32(index & 2u));
                return Corner(vec4(uv * vec2(2., -2.) + vec2(-1., 1.), 0., 1.), uv);
            }
            @group(0) @binding(1) var linear: sampler;
            // A separable five-tap binomial filter in nine bilinear reads.
            // At +/-1.2 texels a sample spans neighbors 1 and 2 with weights 4:1.
            @fragment fn pause(c: Corner) -> @location(0) vec4<f32> {
                let step = 1.2 / vec2<f32>(textureDimensions(world));
                var result = vec4<f32>(0.);
                for (var y = -1; y <= 1; y++) {
                    for (var x = -1; x <= 1; x++) {
                        let weight = select(5., 6., x == 0) * select(5., 6., y == 0);
                        let uv = c.uv + vec2<f32>(f32(x), f32(y)) * step;
                        result += textureSampleLevel(world, linear, uv, 0.) * weight;
                    }
                }
                return result / 256.;
            }
            @fragment fn scale(c: Corner) -> @location(0) vec4<f32> {
                let at = vec2<i32>(c.uv * vec2<f32>(textureDimensions(world)));
                return textureLoad(world, at, 0);
            }
        "#
            .into(),
        ),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("World upscale"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("full_screen"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(if paused { "pause" } else { "scale" }),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        primitive: Default::default(),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

#[test]
fn world_resolution_preserves_native_defaults_and_handles_odd_sizes() {
    assert_eq!(pixels([1920, 1080], 100), [1920, 1080]);
    assert_eq!(pixels([1920, 1080], 75), [1440, 810]);
    assert_eq!(pixels([1920, 1080], 50), [960, 540]);
    assert_eq!(pixels([801, 601], 50), [401, 301]);
    assert_eq!(pixels([0, 0], 75), [1, 1]);
    assert_eq!(pixels([480, 340], 7), [480, 340]);
}
