//! Optional lower-resolution world pass. UI and text always use the native
//! framebuffer. Full size renders directly, with no intermediate allocation.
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

struct Surface {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub struct WorldPass {
    format: wgpu::TextureFormat,
    blit: Option<wgpu::RenderPipeline>,
    surface: Option<Surface>,
}
impl WorldPass {
    pub fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            blit: None,
            surface: None,
        }
    }
    pub fn resize(&mut self, device: &wgpu::Device, display: [u32; 2], percent: u8) {
        if valid(percent) == 100 {
            self.surface = None;
            return;
        }
        let size = pixels(display, percent);
        if self.surface.as_ref().is_some_and(|s| s.size == size) {
            return;
        }
        let pipeline = self
            .blit
            .get_or_insert_with(|| blit_pipeline(device, self.format));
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
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("World image"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&color),
            }],
        });
        self.surface = Some(Surface {
            size,
            color,
            depth,
            group,
        });
    }

    pub fn begin<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> Option<wgpu::RenderPass<'a>> {
        let surface = self.surface.as_ref()?;
        Some(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Scaled world"),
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
        pass.set_pipeline(self.blit.as_ref().expect("scaled pass initialized"));
        pass.set_bind_group(0, &surface.group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

fn blit_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Nearest world upscale"),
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
            entry_point: Some("scale"),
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
