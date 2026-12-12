//! Batch shared creature models separately from dynamic geometry such as
//! players, world items and block particles.

use super::{
    ActorFrame,
    columns::Columns,
    motion::{Instance, Motion},
    pipeline::{Bindings, Pipelines},
};
use crate::{
    avatars::{self, CreatureModel},
    contact::Contacts,
    terrain::Vertex,
};
use glam::Vec3;
use rustcraft_net::MAX_PEERS;
use rustcraft_survival::life::{Body, Creature, Entity};
use std::{
    collections::{HashMap, VecDeque},
    ops::Range,
    time::Instant,
};
use wgpu::util::DeviceExt;

const MAX_ACTORS: usize = 512;

struct Herd {
    model: wgpu::Buffer,
    count: u32,
    instances: Vec<Instance>,
    range: Range<u32>,
}

impl Herd {
    fn new(device: &wgpu::Device, entity: &Entity) -> Self {
        let mut local = entity.clone();
        local.at = [0.; 3];
        let mut mesh = Vec::new();
        avatars::append_entity(&mut mesh, &local);
        Self {
            count: mesh.len() as u32,
            model: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Creature model"),
                contents: bytemuck::cast_slice(&mesh),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            instances: Vec::new(),
            range: 0..0,
        }
    }
}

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

pub(super) struct Actors {
    pub contacts: Contacts,
    bursts: VecDeque<Burst>,
    gait: [Option<([f32; 3], f32)>; MAX_PEERS + 1],
    sampled: Instant,
    motion: HashMap<u64, Motion>,
    previous_motion: HashMap<u64, Motion>,

    instance_buffer: wgpu::Buffer,
    staging: Vec<Instance>,
    creature_models: HashMap<CreatureModel, Herd>,

    actor_vertices: Vec<Vertex>,
    dynamic_mesh: Option<(wgpu::Buffer, u32)>,
}

impl Actors {
    pub fn new(device: &wgpu::Device, contacts: Contacts) -> Self {
        Self {
            contacts,
            bursts: VecDeque::new(),
            gait: [None; MAX_PEERS + 1],
            sampled: Instant::now(),
            motion: HashMap::new(),
            previous_motion: HashMap::new(),
            staging: Vec::with_capacity(MAX_ACTORS),
            instance_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Creature transforms"),
                size: (MAX_ACTORS * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),

            creature_models: HashMap::new(),
            actor_vertices: Vec::new(),
            dynamic_mesh: None,
        }
    }

    pub fn interpolation(&self) -> f32 {
        (self.sampled.elapsed().as_secs_f32() * 20.).min(1.)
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

    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bindings: &Bindings,
        columns: &Columns,
        frame: ActorFrame<'_>,
    ) {
        self.contacts.clear();
        let mut vertices = std::mem::take(&mut self.actor_vertices);
        vertices.clear();
        self.append_peers(&mut vertices, queue, bindings, columns, &frame);
        self.append_entities(&mut vertices, device, columns, &frame);
        self.sampled = Instant::now();
        self.upload_instances(queue);
        self.append_bursts(&mut vertices, columns, frame.tick);
        self.contacts.upload(device, queue);
        crate::ending::mesh(&mut vertices, frame.encounter, frame.world.seed());
        crate::field_art::mesh(&mut vertices, frame.furnishings, frame.tick, |out, p| {
            columns.illuminate(out, p)
        });
        self.actor_vertices = vertices;
        self.upload_dynamic_mesh(device, queue);
    }

    fn append_peers(
        &mut self,
        vertices: &mut Vec<Vertex>,
        queue: &wgpu::Queue,
        bindings: &Bindings,
        columns: &Columns,
        frame: &ActorFrame<'_>,
    ) {
        for (i, peer) in frame.peers.iter().take(MAX_PEERS + 1).enumerate() {
            self.contacts.add(frame.world, peer.feet, peer.feet, 0.44);
            let local = peer.name.is_empty();
            let layer = if local {
                0
            } else if let Some(data) = &peer.skin {
                if i >= MAX_PEERS {
                    continue;
                }
                bindings.upload_skin(queue, i as u32 + 2, data);
                i as u32 + 2
            } else {
                1
            };
            let gait = &mut self.gait[if local { MAX_PEERS } else { i }];
            let (last, phase) = gait.unwrap_or((peer.feet, 0.));
            let distance = (last[0] - peer.feet[0])
                .hypot(last[2] - peer.feet[2])
                .min(0.45);
            let phase = (phase + distance * 3.6) % std::f32::consts::TAU;
            *gait = Some((peer.feet, phase));
            let start = vertices.len();
            avatars::append_peer(
                vertices,
                peer,
                layer,
                phase.sin() * 0.58 * (distance * 7.).min(1.),
            );
            columns.illuminate(&mut vertices[start..], peer.feet);
        }
    }

    fn append_entities(
        &mut self,
        vertices: &mut Vec<Vertex>,
        device: &wgpu::Device,
        columns: &Columns,
        frame: &ActorFrame<'_>,
    ) {
        std::mem::swap(&mut self.previous_motion, &mut self.motion);
        self.motion.clear();
        for herd in self.creature_models.values_mut() {
            herd.instances.clear();
        }

        for entity in frame.entities.iter().take(MAX_ACTORS) {
            if let Some(key) = CreatureModel::of(entity) {
                self.instance_creature(device, columns, frame, entity, key);
                continue;
            }
            let start = vertices.len();
            if let Body::Drop(stack) = entity.body {
                self.contacts.add(frame.world, entity.at, entity.at, 0.19);
                let phase = (frame.tick % 200) as f32 * std::f32::consts::TAU / 100.
                    + (entity.id % 31) as f32;
                let mut pos = entity.at;
                pos[1] += 0.22 + 0.055 * (phase * 2.).sin();
                avatars::miniature(vertices, pos, phase, stack);
            } else {
                avatars::append_entity(vertices, entity);
            }
            columns.illuminate(&mut vertices[start..], entity.at);
        }
    }

    fn instance_creature(
        &mut self,
        device: &wgpu::Device,
        columns: &Columns,
        frame: &ActorFrame<'_>,
        entity: &Entity,
        key: CreatureModel,
    ) {
        let light = columns.light_at(entity.at).map_or(511, u32::from);
        let herd = self
            .creature_models
            .entry(key)
            .or_insert_with(|| Herd::new(device, entity));
        let (motion, mut instance) = Motion::sample(
            self.previous_motion.get(&entity.id).copied(),
            entity.at,
            entity.health,
            frame.tick,
            light,
        );

        let radius = match key {
            CreatureModel::Young(..) => {
                // The shader uses a lower hip pivot on young models.
                instance.lighting |= 1 << 10;
                0.27
            }
            CreatureModel::Adult(Creature::Chicken, _) => 0.31,
            _ => 0.48,
        };
        self.contacts
            .add(frame.world, entity.at, instance.previous, radius);
        self.motion.insert(entity.id, motion);
        herd.instances.push(instance);
    }

    fn upload_instances(&mut self, queue: &wgpu::Queue) {
        self.staging.clear();
        for herd in self.creature_models.values_mut() {
            let first = self.staging.len() as u32;
            self.staging.extend_from_slice(&herd.instances);
            herd.range = first..self.staging.len() as u32;
        }
        if !self.staging.is_empty() {
            queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.staging),
            );
        }
    }

    fn append_bursts(&mut self, vertices: &mut Vec<Vertex>, columns: &Columns, tick: u64) {
        self.bursts.retain(|b| tick.saturating_sub(b.tick) < 9);
        for burst in &self.bursts {
            let start = vertices.len();
            burst.append(vertices, tick);
            columns.illuminate(&mut vertices[start..], burst.cell.map(|v| v as f32));
        }
    }

    fn upload_dynamic_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let vertices = &self.actor_vertices;
        if vertices.is_empty() {
            self.dynamic_mesh = None;
            return;
        }
        let needed = (vertices.len() * std::mem::size_of::<Vertex>()) as u64;
        if self
            .dynamic_mesh
            .as_ref()
            .is_some_and(|(b, _)| b.size() < needed)
        {
            self.dynamic_mesh = None;
        }
        let (buffer, count) = self.dynamic_mesh.get_or_insert_with(|| {
            (
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Dynamic geometry"),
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

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) -> usize {
        pass.set_pipeline(&pipelines.creatures);
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        for herd in self.creature_models.values() {
            if !herd.range.is_empty() {
                pass.set_vertex_buffer(0, herd.model.slice(..));
                pass.draw(0..herd.count, herd.range.clone());
            }
        }
        if let Some((buffer, count)) = &self.dynamic_mesh {
            pass.set_pipeline(&pipelines.actors);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
        self.staging.len()
    }

    pub fn clear(&mut self) {
        self.contacts.clear();
        self.creature_models.clear();
        self.bursts.clear();
        self.gait.fill(None);
        self.dynamic_mesh = None;
        self.motion.clear();
        self.previous_motion.clear();
        self.actor_vertices = Vec::new();
        self.staging.clear();
    }
}
