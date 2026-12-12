//! Frame submission for the terrain, actor and sky passes.
//! GPU resources live in the callback registry across frames. Landscape
//! holds only the camera and world values for a single draw.

mod actors;
mod camera;
mod columns;
mod motion;
mod pipeline;

use actors::Actors;
use camera::CameraUniform;
use columns::Columns;
use pipeline::{Bindings, Pipelines};

use crate::resolution::WorldPass;
use eframe::{
    egui,
    egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState},
};
use glam::{Mat4, Vec3};
use rustcraft_net::Peer;
use rustcraft_survival::{encounter::View, furnishings::Furnishings, life::Entity};
use rustcraft_voxel::{Block, World};

pub struct ActorFrame<'a> {
    pub peers: &'a [Peer],
    pub entities: &'a [Entity],
    pub encounter: &'a View,
    pub furnishings: &'a Furnishings,
    pub tick: u64,
    pub world: &'a World,
}

pub struct TerrainGpu {
    pub columns: Columns,
    actors: Actors,
    world_pass: WorldPass,
    bindings: Bindings,
    pipelines: Pipelines,
}

impl TerrainGpu {
    pub fn new(state: &RenderState, pixels: &image::RgbaImage) -> Self {
        let (bindings, layout) = Bindings::new(state, pixels);
        let (pipelines, contacts) = Pipelines::new(state, &layout);
        Self {
            columns: Columns::new(&state.device),
            actors: Actors::new(&state.device, contacts),
            world_pass: WorldPass::new(state.target_format),
            bindings,
            pipelines,
        }
    }

    pub fn update_actors(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: ActorFrame<'_>,
    ) {
        self.actors
            .update(device, queue, &self.bindings, &self.columns, frame);
    }

    pub fn break_block(&mut self, cell: [i32; 3], block: Block, tick: u64) {
        self.actors.break_block(cell, block, tick);
    }

    pub fn upload_atlas(&self, queue: &wgpu::Queue, pixels: &image::RgbaImage) {
        crate::textures::upload(queue, &self.bindings.atlas, pixels);
    }

    pub fn upload_skin(&self, queue: &wgpu::Queue, layer: u32, rgba: &[u8]) {
        self.bindings.upload_skin(queue, layer, rgba);
    }

    pub fn clear(&mut self) {
        self.columns.clear();
        self.actors.clear();
    }
}

pub struct Landscape {
    pub clouds: bool,
    pub medium: Block,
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

        let camera = CameraUniform::new(self, gpu.actors.interpolation());
        queue.write_buffer(&gpu.bindings.uniform, 0, bytemuck::bytes_of(&camera));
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
        pass.set_bind_group(0, &gpu.bindings.group, &[]);
        let instances = gpu.actors.draw(pass, &gpu.pipelines);
        pass.set_pipeline(&gpu.pipelines.terrain);
        gpu.columns.draw(pass, self.view);

        // Shade sky only where opaque geometry left the far plane untouched.
        pass.set_pipeline(&gpu.pipelines.sky);
        pass.draw(0..3, 0..1);
        gpu.actors.contacts.draw(pass);
        if let Some(drawn) = &self.benchmark_drawn {
            drawn.store(instances + 1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
