//! Frame submission for the terrain, actor and sky passes.
//! GPU resources live in the callback registry across frames. Landscape
//! holds only the camera and world values for a single draw.

mod actors;
mod camera;
mod clouds;
pub(crate) mod columns;
mod debris;
pub(crate) mod indicators;
mod motion;
mod pipeline;
#[cfg(feature = "item-studio")]
pub(crate) mod studio;
#[cfg(not(target_arch = "wasm32"))]
mod timing;
pub(crate) mod weather;

use crate::textures::Art;
use actors::Actors;
/// Each viewer can hold one lid open. Pairs share a single transform.
pub(crate) type ChestLids = [[[f32; 4]; 2]; 32];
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
use rustcraft_survival::{encounter::View, furnishings::Furnishings, life::ActorView};
use rustcraft_voxel::{Block, World};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Explicit bindings for offline casts. A shot can place two vehicles at
/// the same coordinates, or send an unseated actor through a seat anchor.
#[cfg(feature = "item-studio")]
#[derive(Default, serde::Serialize)]
pub struct ShotSeats {
    pub players: std::collections::BTreeMap<usize, (u64, usize)>,
    pub mobs: std::collections::BTreeMap<u64, (u64, usize)>,
}

pub struct ActorFrame<'a> {
    /// Only attach the local avatar when its own mount confirms the seat.
    pub local_craft: bool,
    #[cfg(feature = "item-studio")]
    pub shot_seats: Option<&'a ShotSeats>,
    pub peers: &'a [Peer],
    pub entities: &'a [ActorView],
    pub campfires: &'a [([i32; 3], [Option<rustcraft_survival::Stack>; 4])],
    pub courting: &'a [u64],
    pub leads: &'a [rustcraft_survival::life::LeadView],
    pub elixirs: Option<&'a rustcraft_survival::life::ElixirView>,
    pub fish: Option<&'a rustcraft_survival::life::schools::FishView>,
    pub horses: Option<&'a rustcraft_survival::life::horses::HorseView>,
    pub cages: std::borrow::Cow<'a, [rustcraft_survival::life::CageView]>,
    pub village: Option<&'a rustcraft_survival::life::recovery::VillageView>,
    pub notes: &'a [rustcraft_voxel::machines::Note],
    pub devices: std::borrow::Cow<'a, [rustcraft_voxel::machines::DeviceEvent]>,
    pub listener: [f32; 3],
    pub view_yaw: f32,
    pub encounter: &'a View,
    pub furnishings: &'a Furnishings,
    pub tick: u64,
    pub daylight: f32,
    pub world: &'a World,
}

// Position and signed age. The sign selects the exposed swing axis.
// The newest strike at each cell wins, independent of speaker volume.
type BellSwings = [[f32; 4]; 16];

// XYZ and a presence flag. Only in-flight heads replace their fixed column mesh.
type PistonCells = [[i32; 4]; 16];

// The simulation intentionally shares the note wire format. A crystal
// tuned to the same pitch must never acquire a village bell's voice.
pub(crate) fn bell(
    world: &rustcraft_voxel::World,
    note: rustcraft_voxel::machines::Note,
) -> Option<rustcraft_voxel::Block> {
    if note.pitch != 12 || note.instrument != rustcraft_voxel::machines::Instrument::Chime {
        return None;
    }
    world
        .loaded_block(note.at)
        .filter(|b| b.bell_state().is_some())
}

fn bell_swings(frame: &ActorFrame<'_>) -> BellSwings {
    use rustcraft_voxel::{BellMount, machines::Note};
    let mut swings = BellSwings::default();
    let mut count = 0;
    for (note, _) in Note::audible(frame.notes, frame.tick, frame.listener) {
        let Some(block) = bell(frame.world, note) else {
            continue;
        };
        let [x, y, z] = note.at.map(|v| v as f32);
        if swings[..count].iter().any(|a| a[..3] == [x, y, z]) {
            continue;
        }
        let (turn, mount, _) = block.bell_state().unwrap();
        let wall = matches!(mount, BellMount::SingleWall | BellMount::DoubleWall);
        let along_z = (turn % 2 == 0) != wall;
        let age = 1. + frame.tick.wrapping_sub(note.tick) as f32;
        swings[count] = [x, y, z, if along_z { age } else { -age }];
        count += 1;
        if count == swings.len() {
            break;
        }
    }
    swings
}

pub struct TerrainGpu {
    pub columns: Columns,
    pub(crate) lids: ChestLids,
    bells: BellSwings,
    actors: Actors,
    clouds: clouds::Clouds,
    weather: weather::WeatherFx,
    hand: Option<(wgpu::Buffer, u32)>,
    hand_vertices: Vec<crate::terrain::Vertex>,
    indicators: Option<(wgpu::Buffer, u32)>,
    marks: Vec<crate::terrain::Vertex>,
    world_pass: WorldPass,
    bindings: Bindings,
    pipelines: Pipelines,
}

impl TerrainGpu {
    pub fn new(state: &RenderState, art: &Art, inventory: Option<&egui::Context>) -> Self {
        let sheets = crate::textures::TerrainSheets::new(&art.terrain);
        if let Some(ctx) = inventory {
            crate::item_art::PreparedIcons::new(&sheets).install(ctx);
        }
        let (bindings, layout) = Bindings::new(state, art, sheets);
        let (pipelines, contacts) = Pipelines::new(state, &layout, art.mob_cutouts);
        Self {
            clouds: Default::default(),
            weather: Default::default(),
            columns: Columns::new(state),
            hand: None,
            hand_vertices: Vec::new(),
            indicators: None,
            marks: Vec::new(),
            lids: Default::default(),
            bells: Default::default(),
            actors: Actors::new(&state.device, contacts),
            world_pass: WorldPass::new(state.target_format),
            bindings,
            pipelines,
        }
    }

    pub(crate) fn vehicle_lids(&mut self, lids: impl Iterator<Item = (u64, f32)>) {
        self.actors.vehicle_lids.clear();
        self.actors.vehicle_lids.extend(lids);
    }

    pub(crate) fn gateway_beams(&mut self, beams: crate::ending::GatewayBeams) {
        self.actors.gateway_beams = beams;
    }

    pub fn viewer_feet(&self) -> [f32; 3] {
        self.actors.viewer_feet()
    }

    pub fn craft_sample(
        &self,
        feet: [f32; 3],
        fixed: Option<f32>,
    ) -> (glam::Vec3, f32, Option<f32>) {
        self.actors.craft_sample(feet, fixed)
    }

    pub fn network_motion(&mut self, online: bool) {
        self.actors.network = online;
    }

    pub fn horse_sample(&self, id: u64, feet: [f32; 3]) -> (glam::Vec3, f32) {
        self.actors.horse_sample(id, feet)
    }

    pub fn update_actors(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: ActorFrame<'_>,
    ) {
        self.bells = bell_swings(&frame);
        self.actors
            .update(device, queue, &self.bindings, &self.columns, frame);
    }

    pub fn collect(&mut self, now: u64, event: rustcraft_survival::life::Collection) {
        self.actors.collect(now, event);
    }

    pub fn block_effect(
        &mut self,
        cell: [i32; 3],
        block: Block,
        tick: u64,
        impact: Option<[f32; 3]>,
        world: &rustcraft_voxel::World,
    ) {
        if block.is_air() || matches!(block.launch_id(), 4389..=4391) {
            return;
        }
        let effect = if block.stair().is_some() && impact.is_none() {
            let neighbors = rustcraft_voxel::shape::horizontal(cell, |q| {
                world.loaded_block(q).unwrap_or(Block::Air)
            });
            debris::Burst::with_neighbors(cell, block, tick, impact, &self.columns, neighbors)
        } else {
            debris::Burst::new(cell, block, tick, impact, &self.columns)
        };
        self.actors.block_effect(effect);
    }
    pub fn blast_effect(&mut self, cell: [i32; 3], tick: u64) {
        self.actors.block_effect(debris::Burst::dust(cell, tick));
    }

    pub fn terrain_snapshot(&self) -> image::RgbaImage {
        self.bindings.terrain.clone()
    }

    #[cfg(all(feature = "item-studio", any(test, target_arch = "wasm32")))]
    pub fn apply_art(&mut self, queue: &wgpu::Queue, art: &Art) -> bool {
        self.apply_edit(queue, art, None)
    }

    /// Returns true when the same edit must replace terrain-derived thumbnails.
    pub(crate) fn apply_edit(
        &mut self,
        queue: &wgpu::Queue,
        art: &Art,
        prepared: Option<&crate::textures::TerrainUpdate>,
    ) -> bool {
        self.upload_art(queue, art, prepared)
    }

    fn upload_art(
        &mut self,
        queue: &wgpu::Queue,
        art: &Art,
        prepared: Option<&crate::textures::TerrainUpdate>,
    ) -> bool {
        self.pipelines.mob_cutouts = art.mob_cutouts;
        self.bindings.upload_art(queue, art, prepared)
    }

    pub fn upload_skin(&self, queue: &wgpu::Queue, layer: u32, rgba: &[u8]) {
        self.bindings.upload_skin(queue, layer, rgba);
    }

    pub fn clear(&mut self) {
        self.weather = Default::default();
        self.columns.clear();
        self.actors.clear();
        self.indicators = None;
    }
}

fn upload_mesh<T: bytemuck::Pod>(
    mesh: &mut Option<(wgpu::Buffer, u32)>,
    vertices: &[T],
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) {
    let bytes = bytemuck::cast_slice(vertices);
    if bytes.is_empty() {
        *mesh = None;
        return;
    }
    let needed = bytes.len() as u64;
    if mesh.as_ref().is_none_or(|(b, _)| b.size() < needed) {
        *mesh = Some((
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Dynamic geometry"),
                size: needed.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            0,
        ));
    }
    let (buffer, count) = mesh.as_mut().unwrap();
    queue.write_buffer(buffer, 0, bytes);
    *count = vertices.len() as u32;
}

#[derive(Clone, Copy, Default)]
pub struct Vision {
    pub water: f32,
    pub night: bool,
    pub invisible: bool,
    pub darkness: u16,
    pub blindness: u16,
}

pub struct Draw {
    pub framebuffer: [u32; 2],
    pub instances: usize,
}

// The render callback runs between app updates. Publish its dimensions
// with the draw count before a resize can reach the next update.
#[derive(Default)]
pub struct DrawReceipt {
    width: AtomicU32,
    height: AtomicU32,
    count: AtomicUsize,
    pending_edit: std::sync::Mutex<Option<web_time::Instant>>,
    edit_us: AtomicU32,
    #[cfg(not(target_arch = "wasm32"))]
    gpu: Option<timing::Timer>,
    #[cfg(not(target_arch = "wasm32"))]
    timing: Option<std::sync::Mutex<Option<(std::time::Instant, std::time::Duration)>>>,
}

impl DrawReceipt {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn timed(gpu: Option<&RenderState>) -> Self {
        Self {
            gpu: gpu.and_then(timing::Timer::new),
            timing: Some(Default::default()),
            ..Default::default()
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn gpu_nanos(&self) -> Option<std::sync::Arc<std::sync::atomic::AtomicU64>> {
        self.gpu.as_ref()?.read()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_timing(&self) -> Option<(std::time::Instant, std::time::Duration)> {
        self.timing.as_ref()?.lock().unwrap().take()
    }

    pub fn edit(&self, start: web_time::Instant) {
        *self.pending_edit.lock().unwrap() = Some(start);
    }

    pub fn take_edit_ms(&self) -> Option<f32> {
        self.edit_us
            .swap(0, Ordering::Relaxed)
            .checked_sub(1)
            .map(|us| us as f32 / 1000.)
    }

    pub fn record(&self, [width, height]: [u32; 2], instances: usize) {
        if let Some(start) = self.pending_edit.lock().unwrap().take() {
            self.edit_us.store(
                (start.elapsed().as_micros() as u32).saturating_add(1),
                Ordering::Relaxed,
            );
        }
        self.width.store(width, Ordering::Relaxed);
        self.height.store(height, Ordering::Relaxed);
        // Zero distinguishes a missing draw from a draw without actors.
        self.count.store(instances + 1, Ordering::Release);
    }

    pub fn take(&self) -> Option<Draw> {
        let instances = self.count.swap(0, Ordering::Acquire).checked_sub(1)?;
        Some(Draw {
            framebuffer: [
                self.width.load(Ordering::Relaxed),
                self.height.load(Ordering::Relaxed),
            ],
            instances,
        })
    }
}

pub struct Landscape {
    pub vision: Vision,
    pub hand: Option<crate::held::Hand>,
    /// Draw the local standing avatar with this translation when clear of the lens.
    pub player_offset: Option<Vec3>,
    pub clouds: bool,
    pub medium: Block,
    pub resolution: u8,
    pub benchmark_drawn: Option<std::sync::Arc<DrawReceipt>>,
    pub dimension: rustcraft_survival::travel::Dimension,
    pub daylight: f32,
    pub radius: i32,
    pub clock: u64,
    pub light: Option<[i32; 3]>,
    pub view: Mat4,
    pub eye: Vec3,
    pub damage: f32,
    pub target: Option<Selection>,
}

#[derive(Clone, Copy)]
pub struct Selection {
    cell: [i32; 3],
    bounds: rustcraft_voxel::shape::Bounds,
    recess: u8,
    octants: u8,
    board: Option<rustcraft_voxel::signs::Board>,
}

impl Selection {
    pub fn single(cell: [i32; 3], bounds: rustcraft_voxel::shape::Bounds) -> Self {
        Self {
            cell,
            bounds,
            recess: 0,
            octants: 0,
            board: None,
        }
    }

    /// Keep the logical mining target while lowering the outline onto
    /// the support. A climbing strand still reaches the next cell.
    pub fn wire(
        cell: [i32; 3],
        mut bounds: rustcraft_voxel::shape::Bounds,
        base: rustcraft_voxel::Block,
    ) -> Self {
        let recess = rustcraft_voxel::shape::wire_recess(base);
        if bounds.max[1] == 16 {
            bounds.max[1] += recess;
        }
        Self {
            recess,
            ..Self::single(cell, bounds)
        }
    }

    /// A world-aligned box around a diagonal sign can put its nearest
    /// edge across the writing. Keep the picking shape in the voxel layer.
    pub fn for_block(
        cell: [i32; 3],
        bounds: rustcraft_voxel::shape::Bounds,
        board: Option<rustcraft_voxel::signs::Board>,
    ) -> Self {
        Self {
            board,
            ..Self::single(cell, bounds)
        }
    }

    fn edge_count(self) -> u32 {
        if self.octants != 0 {
            54
        } else if self
            .board
            .is_some_and(|b| b.mount == rustcraft_voxel::signs::Mount::Bracket)
        {
            // The thick wooden beam above the thin board has its own box.
            24
        } else {
            12
        }
    }

    pub fn stairs(cell: [i32; 3], octants: u8) -> Self {
        Self {
            cell,
            recess: 0,
            bounds: rustcraft_voxel::shape::Bounds {
                min: [0; 3],
                max: [16; 3],
            },
            octants,
            board: None,
        }
    }
}

struct WorldView {
    scene: Landscape,
    paused: bool,
    // The camera and the mounted avatar have already sampled this gait.
    // A slow UI frame must not move the horse ahead of the saddle.
    rider_blend: Option<f32>,
}

impl Landscape {
    pub(crate) fn onscreen(self, paused: bool) -> impl CallbackTrait {
        self.onscreen_at(paused, None)
    }

    pub(crate) fn onscreen_at(self, paused: bool, rider_blend: Option<f32>) -> impl CallbackTrait {
        WorldView {
            scene: self,
            paused,
            rider_blend,
        }
    }
}

impl WorldView {
    fn draw(&self, gpu: &TerrainGpu, pass: &mut wgpu::RenderPass<'_>, framebuffer: [u32; 2]) {
        #[cfg(not(target_arch = "wasm32"))]
        let timer = self
            .scene
            .benchmark_drawn
            .as_ref()
            .and_then(|drawn| drawn.timing.as_ref())
            .map(|slot| (slot, std::time::Instant::now()));
        let instances = self.scene.draw(gpu, pass);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((slot, start)) = timer {
            let end = std::time::Instant::now();
            *slot.lock().unwrap() = Some((end, end - start));
        }
        if let Some(drawn) = &self.scene.benchmark_drawn {
            drawn.record(framebuffer, instances);
        }
    }
}

impl CallbackTrait for WorldView {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let gpu = resources.get_mut::<TerrainGpu>().expect("GPU initialized");

        let blend = self
            .rider_blend
            .unwrap_or_else(|| gpu.actors.interpolation());
        #[cfg(feature = "interaction-trace")]
        gpu.actors.trace_peer(blend);
        let height = gpu.actors.has_contours().then(|| {
            if self.paused {
                screen.size_in_pixels[1].div_ceil(3)
            } else {
                crate::resolution::pixels(screen.size_in_pixels, self.scene.resolution)[1]
            }
        });
        self.scene
            .upload_sized_view(gpu, device, queue, blend, height);
        #[cfg(not(target_arch = "wasm32"))]
        let timer = self
            .scene
            .benchmark_drawn
            .as_ref()
            .and_then(|r| r.gpu.as_ref());
        #[cfg(not(target_arch = "wasm32"))]
        let timestamps = timer.map(timing::Timer::writes);
        #[cfg(target_arch = "wasm32")]
        let timestamps = None;
        gpu.world_pass.resize(
            device,
            screen.size_in_pixels,
            self.scene.resolution,
            self.paused,
            timestamps.is_some(),
        );
        if let Some(mut world) = gpu.world_pass.begin(encoder, timestamps) {
            self.draw(gpu, &mut world, screen.size_in_pixels);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(timer) = timer {
            timer.resolve(encoder);
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let gpu = resources.get::<TerrainGpu>().expect("GPU initialized");
        #[cfg(feature = "interaction-trace")]
        crate::interaction::mark("paint", u64::from(self.scene.damage > 0.), 0);
        if !gpu.world_pass.present(pass) {
            self.draw(gpu, pass, info.screen_size_px);
        }
    }
}

impl Landscape {
    #[cfg(feature = "item-studio")]
    fn upload_view(
        &self,
        gpu: &mut TerrainGpu,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        interpolation: f32,
    ) {
        self.upload_sized_view(gpu, device, queue, interpolation, None);
    }

    fn upload_sized_view(
        &self,
        gpu: &mut TerrainGpu,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        interpolation: f32,
        rim_height: Option<u32>,
    ) {
        let camera = CameraUniform::new(self, interpolation);
        self.upload_camera(gpu, device, queue, camera, rim_height);
    }

    fn upload_camera(
        &self,
        gpu: &mut TerrainGpu,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut camera: CameraUniform,
        rim_height: Option<u32>,
    ) {
        gpu.actors
            .order_translucent(self.view, camera.interpolation());
        gpu.clouds.prepare(self, device, queue);
        gpu.hand_vertices.clear();
        if let Some(hand) = self.hand {
            hand.vertices(&mut gpu.hand_vertices);
            if self.vision.invisible {
                gpu.hand_vertices
                    .retain(|v| crate::terrain::tile_index(v.tile) != 400);
            }
            gpu.columns
                .illuminate_at(&mut gpu.hand_vertices, self.eye.to_array());
        }
        upload_mesh(&mut gpu.hand, &gpu.hand_vertices, device, queue);
        if gpu.columns.tall_overworld {
            camera.tall_overworld();
        }
        camera.lids = gpu.lids;
        camera.bells = gpu.bells;
        camera.pistons = gpu.actors.pistons;
        if let Some(height) = rim_height {
            camera.rim(height);
        }
        camera.upload(queue, &gpu.bindings.uniform, &gpu.actors.banners);
    }

    fn draw(&self, gpu: &TerrainGpu, pass: &mut wgpu::RenderPass<'_>) -> usize {
        pass.set_bind_group(0, &gpu.bindings.group, &[]);
        let instances = gpu.actors.draw(pass, &gpu.pipelines);
        if let Some((buffer, count)) = &gpu.indicators {
            pass.set_pipeline(&gpu.pipelines.actors);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
        let water = gpu
            .columns
            .draw_opaque(pass, self.view, self.eye, &gpu.pipelines);

        // Shade sky only where opaque geometry left the far plane untouched.
        pass.set_pipeline(&gpu.pipelines.sky);
        pass.draw(0..3, 0..1);
        if let Some((buffer, count)) = &gpu.clouds.mesh {
            pass.set_pipeline(&gpu.pipelines.clouds);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..*count);
        }
        gpu.actors.contacts.draw(pass);
        gpu.actors.draw_beams(pass, &gpu.pipelines);
        gpu.actors.draw_translucent(pass, &gpu.pipelines);
        water.draw(pass, &gpu.pipelines);
        if !self.medium.is_fluid()
            && let Some((buffer, count)) = &gpu.weather.mesh
            && *count > 0
        {
            pass.set_pipeline(&gpu.pipelines.particles);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..*count);
        }
        gpu.actors.draw_contours(pass, &gpu.pipelines);
        if let Some(selection) = self.target {
            pass.set_pipeline(&gpu.pipelines.outline);
            let edges = selection.edge_count();
            pass.draw(0..edges * 6, 0..1);
        }
        self.draw_hand(gpu, pass);
        instances
    }

    fn draw_hand(&self, gpu: &TerrainGpu, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((buffer, count)) = &gpu.hand {
            pass.set_pipeline(&gpu.pipelines.hand);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }
}

#[test]
fn edit_reaches_the_next_draw_once() {
    let receipt = DrawReceipt::default();
    receipt.edit(web_time::Instant::now());
    assert_eq!(receipt.take_edit_ms(), None);
    receipt.record([1280, 720], 0);
    assert!(receipt.take_edit_ms().is_some());
    receipt.record([1280, 720], 0);
    assert_eq!(receipt.take_edit_ms(), None);
}
