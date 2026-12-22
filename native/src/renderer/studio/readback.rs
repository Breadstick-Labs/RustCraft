//! Read images from the desktop batch renderer or the browser's module worker.
use super::*;
use anyhow::{Context, Result};
use eframe::egui_wgpu::ScreenDescriptor;
use egui::{Rect, pos2, vec2};
use image::RgbaImage;

pub(super) struct Readback {
    pitch: u32,
    target: wgpu::Texture,
    buffer: wgpu::Buffer,
    screen: ScreenDescriptor,
}

impl Readback {
    pub(super) fn new(state: &RenderState, size: [u32; 2]) -> Self {
        let target = texture(
            &state.device,
            size,
            state.target_format,
            wgpu::TextureUsages::COPY_SRC,
        );
        let pitch = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Studio readback"),
            size: u64::from(pitch) * u64::from(size[1]),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            target,
            buffer,
            pitch,
            screen: ScreenDescriptor {
                size_in_pixels: size,
                pixels_per_point: 1.,
            },
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn paint(
        &self,
        ctx: &egui::Context,
        state: &RenderState,
        draw: impl FnMut(&egui::Context),
    ) -> Result<RgbaImage> {
        pollster::block_on(self.paint_async(ctx, state, draw))
    }

    pub(super) async fn paint_async(
        &self,
        ctx: &egui::Context,
        state: &RenderState,
        draw: impl FnMut(&egui::Context),
    ) -> Result<RgbaImage> {
        self.submit(ctx, state, draw);
        self.pixels(&state.device).await
    }

    fn submit(&self, ctx: &egui::Context, state: &RenderState, draw: impl FnMut(&egui::Context)) {
        let [w, h] = self.screen.size_in_pixels;
        let frame = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w as f32, h as f32))),
                time: Some(0.),
                ..Default::default()
            },
            draw,
        );
        let shapes = ctx.tessellate(frame.shapes, frame.pixels_per_point);
        let (device, queue) = (&state.device, &state.queue);
        let mut renderer = state.renderer.write();
        let mut encoder = device.create_command_encoder(&Default::default());
        for (id, delta) in &frame.textures_delta.set {
            renderer.update_texture(device, queue, *id, delta);
        }
        let cmds = renderer.update_buffers(device, queue, &mut encoder, &shapes, &self.screen);
        let view = self.target.create_view(&Default::default());
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            renderer.render(&mut pass.forget_lifetime(), &shapes, &self.screen);
        }
        self.copy(&mut encoder);
        queue.submit(cmds.into_iter().chain([encoder.finish()]));
        // An editor can replace an image in the same frame it stops showing it.
        // Match egui's window backend and submit its pending writes first.
        for id in &frame.textures_delta.free {
            renderer.free_texture(id);
        }
    }

    // Draw a clean 3D view directly into the same readback surface.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn scene(
        &self,
        state: &RenderState,
        draw: impl FnOnce(&Target),
    ) -> Result<RgbaImage> {
        pollster::block_on(self.scene_async(state, draw))
    }

    pub(super) async fn scene_async(
        &self,
        state: &RenderState,
        draw: impl FnOnce(&Target),
    ) -> Result<RgbaImage> {
        let [w, h] = self.screen.size_in_pixels;
        let depth = texture(
            &state.device,
            [w, h],
            wgpu::TextureFormat::Depth24Plus,
            wgpu::TextureUsages::empty(),
        );
        let image = Target {
            color: self.target.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            aspect: w as f32 / h as f32,
        };
        draw(&image);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        self.copy(&mut encoder);
        state.queue.submit([encoder.finish()]);
        self.pixels(&state.device).await
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.pitch),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
    }

    async fn pixels(&self, _device: &wgpu::Device) -> Result<RgbaImage> {
        let [w, h] = self.screen.size_in_pixels;
        let (tx, rx) = futures_channel::oneshot::channel();
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        #[cfg(not(target_arch = "wasm32"))]
        _device.poll(wgpu::Maintain::Wait);
        rx.await??;
        let mut bytes = Vec::with_capacity((w * h * 4) as usize);
        for row in slice.get_mapped_range().chunks_exact(self.pitch as usize) {
            bytes.extend_from_slice(&row[..(w * 4) as usize]);
        }
        self.buffer.unmap();
        RgbaImage::from_raw(w, h, bytes).context("Invalid WGPU readback dimensions")
    }
}
