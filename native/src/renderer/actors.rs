//! Batch shared creature models separately from dynamic geometry such as
//! players, world items and block particles.
mod archaeology;
mod auras;
mod bees;
#[cfg(feature = "item-studio")]
mod capture;
mod cart_smoke;
mod channel;
mod collections;
mod contours;
mod displays;
mod elixirs;
mod fireflies;
mod glow;
mod hearth;
mod leads;
mod motes;
mod perched;
mod pistons;
mod rides;
mod shelves;
mod signals;
mod spawners;
#[cfg(all(feature = "item-studio", any(test, not(target_arch = "wasm32"))))]
pub(super) use spawners::preview_model;
mod spider;
mod strider;
use web_time::Instant;

use super::{
    ActorFrame,
    columns::Columns,
    debris::{Burst, Chip},
    motion::{Arrows, Instance, Inversion, Motion},
    pipeline::{Bindings, Pipelines},
};
use crate::{
    avatars::{self, CreatureModel},
    contact::Contacts,
    terrain::Vertex,
};
use rustcraft_net::MAX_PEERS;
use rustcraft_survival::life::{
    ActorView, Body, Collection, Creature, DEATH_TICKS, MobSignal, horses::HorseView,
};
use std::{
    collections::{HashMap, VecDeque},
    ops::Range,
};
use wgpu::util::DeviceExt;

pub(super) const MAX_ACTORS: usize = 512;
// A body can wear four separate armor layers and carry one item.
const INSTANCE_LIMIT: usize = MAX_ACTORS * 6 + spawners::LIMIT;
pub(super) const MAX_OFFSETS: usize = MAX_ACTORS + MAX_PEERS + 1;

// A nursery stack keeps its existing seats when the calf converts, even
// when the rider and mount change species on different ticks.
pub(super) fn jockey_mount<'a>(
    rider: &ActorView,
    horses: Option<&HorseView>,
    entities: &'a [ActorView],
) -> Option<&'a ActorView> {
    if rider.health == 0 {
        return None;
    }
    let pair = horses?.jockeys.iter().find(|j| j.rider == rider.id)?;
    entities.iter().find(|e| {
        e.id == pair.mount
            && matches!(
                e.body,
                Body::Young(
                    Creature::Chicken
                        | Creature::Hoglin
                        | Creature::Zoglin
                        | Creature::Piglin
                        | Creature::Pigman
                ) | Body::Creature(
                    Creature::Chicken
                        | Creature::Ravager
                        | Creature::Spider
                        | Creature::ZombieNautilus
                        | Creature::Strider
                        | Creature::ZombieHorse
                        | Creature::CamelHusk
                )
            )
    })
}

// Offset copies in the rotating item's local space. They share one motion
// sample, light probe, shadow and authoritative entity, even at count 64.
fn pile(vertices: &mut Vec<Vertex>, at: [f32; 3], yaw: f32, stack: rustcraft_survival::Stack) {
    const OFFSETS: [[f32; 3]; 4] = [
        [0.14, 0.10, -0.09],
        [-0.10, 0.06, 0.13],
        [0.09, 0.15, 0.12],
        [-0.13, 0.12, -0.11],
    ];
    let start = vertices.len();
    avatars::miniature(vertices, at, yaw, stack);
    if stack.count <= 1 {
        return;
    }
    let end = vertices.len();
    let turn = glam::Quat::from_rotation_y(-yaw);
    let copies = usize::from(stack.count.div_ceil(16)).min(4);
    for offset in &OFFSETS[..copies] {
        let shift = turn * glam::Vec3::from_array(*offset);
        let first = vertices.len();
        vertices.extend_from_within(start..end);
        for v in &mut vertices[first..] {
            v.pos = (glam::Vec3::from_array(v.pos) + shift).to_array();
        }
    }
}

#[test]
fn pile_copy_counts_are_stable_for_both_blocks_and_sprites() {
    use rustcraft_survival::Stack;
    for id in [45, 264] {
        let mut mesh = Vec::new();
        avatars::miniature(&mut mesh, [0.; 3], 0., Stack::one(id));
        let size = mesh.len();
        assert_ne!(size, 0);
        for (count, copies) in [
            (1, 1),
            (2, 2),
            (5, 2),
            (16, 2),
            (17, 3),
            (32, 3),
            (33, 4),
            (48, 4),
            (49, 5),
            (64, 5),
        ] {
            mesh.clear();
            pile(
                &mut mesh,
                [0.; 3],
                0.8,
                Stack {
                    count,
                    ..Stack::one(id)
                },
            );
            assert_eq!(mesh.len(), size * copies);
            for i in 1..copies {
                let offset = glam::Vec3::from(mesh[i * size].pos) - glam::Vec3::from(mesh[0].pos);
                assert!((0.1..0.25).contains(&offset.length()));
            }
        }
    }
}

/// A one-based motion index lets an entire item move
/// between snapshots without increasing the vertex stride.
fn interpolate(vertices: &mut [Vertex], offsets: &mut Vec<[f32; 4]>, offset: [f32; 4]) {
    const { assert!(MAX_OFFSETS < (crate::terrain::BRIGHT >> 20) as usize) }
    offsets.push(offset);
    debug_assert!(offsets.len() <= MAX_OFFSETS);
    let index = offsets.len() as u32;
    for v in vertices {
        v.set_motion(index);
    }
}

// The cookie causes a brief green pulse before the ordinary death cloud.
fn parrot_poison(vertices: &mut Vec<Vertex>, feet: [f32; 3], age: u8, yaw: f32) {
    let t = f32::from(age) / 7.;
    for i in 0..6 {
        let angle = i as f32 * 2.4 + t;
        let size = 0.039 * (1. - t);
        let radius = 0.26 + t * 0.17;
        avatars::cuboid(
            vertices,
            feet,
            yaw,
            [
                radius * angle.cos(),
                0.2 + (i % 3) as f32 * 0.18 + t * 0.35,
                radius * angle.sin(),
            ],
            [size, size, 0.01],
            [0.41, 0.78, 0.15],
        );
    }
}

// The body leaves the authoritative scene at the end of its roll.
// Only the local particles outlive it, without a shadow or collision.
struct DeathCloud {
    at: [f32; 3],
    start: u64,
    scale: f32,
}

impl DeathCloud {
    fn append(&self, vertices: &mut Vec<Vertex>, id: u64, age: u64, yaw: f32) {
        for i in 0..14 {
            let phase = i as f32 * 2.4 + (id % 32) as f32;
            let t = age as f32 / (9 + i % 6) as f32;
            if t >= 1. {
                continue;
            }
            let radius = (0.24 + 0.15 * (i % 4) as f32 + 0.4 * t) * self.scale;
            let center = [
                self.at[0] + radius * phase.cos(),
                self.at[1] + (0.15 + 0.15 * (i % 5) as f32 + t * 0.67) * self.scale,
                self.at[2] + radius * phase.sin(),
            ];
            let unit = (0.03 + 0.01 * (i % 3) as f32) * (1. - t) * self.scale;
            let color = [1. - 0.08 * (i % 3) as f32; 3];
            // Stepped silhouettes always face the camera.
            for [x, y] in [[1., 3.], [2., 2.], [3., 1.]] {
                avatars::cuboid(
                    vertices,
                    center,
                    yaw,
                    [0.; 3],
                    [x * unit, y * unit, 0.01],
                    color,
                );
            }
        }
    }
}

// Face the camera and alternate the atlas orientation on successive
// layers. The same animated cutout as world fire keeps the body visible.
fn flames(v: &mut Vec<Vertex>, e: &ActorView, yaw: f32) {
    let Some((radius, height)) = e.flame_bounds() else {
        return;
    };
    let (sin, cos) = yaw.sin_cos();
    let [x, y, z] = e.at;
    let width = (radius * 2.9).min(height * 1.6);
    let layers = (height / width).ceil().clamp(1., 4.) as i32;
    let step = height / (layers as f32 + 0.55);
    for layer in 0..layers {
        let half = width * (0.54 - 0.045 * layer as f32);
        let depth = radius * (1.03 - 0.22 * layer as f32);
        let bottom = y + step * layer as f32;
        let vertex = |u: f32, t: f32| {
            let dx = half * (2. * u - 1.);
            let mut vert = Vertex {
                pos: [
                    x + dx * cos - depth * sin,
                    bottom + t * step * 1.55,
                    z + dx * sin + depth * cos,
                ],
                color: [
                    if layer % 2 == 0 { u } else { 1. - u },
                    t,
                    -1. - 0x006aff as f32,
                ],
                tile: crate::terrain::MINIATURE | 153,
            };
            vert.light(0xff);
            vert
        };
        let (a, b, c, d) = (
            vertex(0., 0.),
            vertex(1., 0.),
            vertex(1., 1.),
            vertex(0., 1.),
        );
        v.extend([a, b, c, a, c, d]);
    }
}

#[test]
fn fleeing_adds_no_marker_and_flames_follow_only_the_burning_view() {
    let mob = ActorView::staged(
        1,
        [0.; 3],
        Body::Creature(Creature::Sheep),
        rustcraft_survival::life::Form::Natural,
    )
    .with_mob_pose(MobSignal::Flee, 0., 0., false);
    assert_eq!(mob.mob_signal(), MobSignal::Flee);
    let mut vertices = Vec::new();
    reaction_details(&mut vertices, &mob);
    flames(&mut vertices, &mob, 0.);
    assert!(vertices.is_empty());

    let mut mob = ActorView::staged(
        2,
        [0.; 3],
        Body::Creature(Creature::Skeleton),
        rustcraft_survival::life::Form::Natural,
    )
    .with_mob_pose(MobSignal::Draw(4), 0., 0., true);
    assert_eq!(mob.mob_signal(), MobSignal::Draw(4));
    assert!(mob.aim_yaw().is_some());
    let height = mob.flame_bounds().unwrap().1;
    flames(&mut vertices, &mob, 0.5);
    assert!(vertices.len() >= 12 && vertices.len().is_multiple_of(6));
    assert!(
        vertices
            .iter()
            .all(|v| v.pos[1] >= 0. && v.pos[1] <= height + 0.001)
    );
    assert!(vertices.iter().any(|v| v.pos[1] >= height - 0.001));
    mob.health = 0;
    vertices.clear();
    flames(&mut vertices, &mob, 0.);
    assert!(vertices.is_empty());
}

fn reaction_details(v: &mut Vec<Vertex>, e: &ActorView) {
    use rustcraft_survival::life::MobSignal::*;
    match e.mob_signal() {
        Draw(n) if matches!(e.body, Body::Creature(Creature::Blaze | Creature::Ghast)) => {
            let Some(yaw) = e.aim_yaw() else {
                return;
            };
            let ghast = matches!(e.body, Body::Creature(Creature::Ghast));
            let r = (0.1 + 0.012 * f32::from(n)) * if ghast { 2. } else { 1. };
            let center = if ghast {
                [0., 1.4, -2.1]
            } else {
                [0., 1.15, -0.52]
            };
            avatars::cuboid(v, e.at, yaw, center, [r; 3], [1., 0.26, 0.035]);
            avatars::cuboid(
                v,
                e.at,
                yaw,
                center,
                [r * 0.62, r * 0.62, r * 1.05],
                [1., 0.88, 0.36],
            );
        }
        _ => {}
    }
}

/// A small, solid enamel heart tracks the same motion as the animal. It
/// turns with the camera, bobs on the simulation clock and stays occluded
/// by terrain. No extra instances are needed while a pen is idle.
fn courtship_marker(vertices: &mut Vec<Vertex>, entity: &ActorView, tick: u64, yaw: f32) {
    let phase = ((tick % 32 + entity.id % 32) % 32) as f32 * std::f32::consts::TAU / 32.;
    let height = match entity.body {
        Body::Creature(Creature::Chicken) => 1.13,
        Body::Creature(k) if k.horse_mount() => k.species().adult[1] + 0.6,
        Body::Creature(Creature::Sheep) => 1.60,
        Body::Creature(Creature::Cow | Creature::Mooshroom) => 1.70,
        _ => 1.55,
    } + phase.sin() * 0.05;
    let unit = 0.038 + 0.003 * (phase * 2.).cos();
    let mut band = |x: f32, y: f32, width: f32, color| {
        avatars::cuboid(
            vertices,
            entity.at,
            yaw,
            [x * unit, height + y * unit, 0.],
            [width * 0.5 * unit, unit * 0.5, unit * 0.54],
            color,
        );
    };
    band(-1.75, 2., 2., [1., 0.58, 0.48]);
    band(1.75, 2., 2., [1., 0.36, 0.31]);
    band(0., 1., 7., [1., 0.26, 0.25]);
    band(0., 0., 7., [0.99, 0.15, 0.21]);
    band(0., -1., 5., [0.94, 0.12, 0.2]);
    band(0., -2., 3., [0.83, 0.09, 0.18]);
    band(0., -3., 1., [0.71, 0.07, 0.15]);
}

#[test]
fn heart_faces_the_camera_and_floats_clear_of_the_head() {
    let mut life = crate::avatars::Cast::default();
    for kind in [
        Creature::Chicken,
        Creature::Wolf,
        Creature::Cow,
        Creature::Sheep,
        Creature::Pig,
        Creature::Mooshroom,
    ] {
        life.entity([0.; 3], Body::Creature(kind), 4);
        let e = life.entities.last().unwrap();
        let base = match kind {
            Creature::Chicken => 0.84,
            Creature::Sheep => 1.30,
            Creature::Cow | Creature::Mooshroom => 1.41,
            _ => 1.24,
        };
        for step in 0..32 {
            let yaw = step as f32 * std::f32::consts::TAU / 32.;
            let mut v = Vec::new();
            courtship_marker(&mut v, e, step, yaw);
            assert_eq!(v.len(), 7 * 36);
            assert!(v.iter().all(|v| {
                let [x, y, z] = v.pos;
                y > base && y < base + 0.6 && (x * yaw.sin() - z * yaw.cos()).abs() < 0.025
            }));
        }
    }
}

// Correct the newest baked pose back to the *displayed* pose. Both head
// and shoulders turn around local -Y, so the GPU offset around +Y starts
// at the target minus the previous angle. Keep each on the short arc.
#[derive(Default)]
struct StandingTurn {
    target: Option<[f32; 2]>,
    offset: [f32; 2],
}

impl StandingTurn {
    fn sample(&mut self, target: [f32; 2], blend: f32) -> [f32; 2] {
        if let Some(old) = self.target.replace(target) {
            self.offset = std::array::from_fn(|i| {
                let delta = target[i] - old[i] + self.offset[i] * (1. - blend);
                delta.sin().atan2(delta.cos())
            });
        }
        self.offset
    }
}

#[derive(Default)]
struct Gait {
    turn: StandingTurn,
    meal: crate::held::crumbs::Observed,
    gaze: rides::Gaze,
    look: avatars::look::Look,
    session: Option<u64>,
    epoch: u64,
    from: [f32; 3],
    feet: [f32; 3],
    phase: f32,
}

impl Gait {
    // Move the complete animation state, including look and held effects,
    // before sampling any new arrival. Its slot may contain a later peer.
    fn align(slots: &mut [Self], sessions: impl Iterator<Item = u64>) {
        for (i, id) in sessions.take(slots.len()).enumerate() {
            if id != 0
                && slots[i].session != Some(id)
                && let Some(old) = slots.iter().position(|g| g.session == Some(id))
            {
                slots.swap(i, old);
            }
        }
    }

    fn sample(&mut self, session: u64, epoch: u64, feet: [f32; 3], blend: f32) -> ([f32; 3], f32) {
        if self.session != Some(session)
            || self.epoch != epoch
            || glam::Vec3::from(self.feet).distance_squared(feet.into()) > 4.
        {
            // The final meal burst can coincide with a chorus teleport.
            // Its timestamp still belongs to this session after the warp.
            if self.session != Some(session) {
                self.meal = Default::default();
            }
            self.session = Some(session);
            self.epoch = epoch;
            self.gaze = Default::default();
            self.turn = Default::default();
            self.look = Default::default();
            self.from = feet;
            self.feet = feet;
            self.phase = 0.;
        }
        let last = std::mem::replace(&mut self.feet, feet);
        // An early reply must start at the position currently on screen.
        let from = glam::Vec3::from(self.from);
        self.from = (from + (glam::Vec3::from(last) - from) * blend).to_array();
        let distance = (last[0] - feet[0]).hypot(last[2] - feet[2]).min(0.45);
        self.phase = (self.phase + distance * 3.6) % std::f32::consts::TAU;
        (self.from, self.phase.sin() * 0.58 * (distance * 7.).min(1.))
    }
}

#[derive(Clone, Copy)]
struct CreaturePose {
    motion: Motion,
    instance: Instance,
    key: CreatureModel,
    tack: Option<Creature>,
    contact: Option<f32>,
}

// A single simulation sample can feed several cameras. Use linear
// view depth for each one. The translation in row Z is common to all
// instances, and dropping it works for both projections.
fn order_layers(
    layers: &mut [(f32, CreatureModel, u32)],
    instances: &[Instance],
    view: glam::Mat4,
    blend: f32,
) {
    if layers.len() < 2 {
        return;
    }
    let forward = view.row(2).truncate();
    for (depth, _, i) in layers.iter_mut() {
        *depth = instances[*i as usize]
            .interpolated_position(blend)
            .dot(forward);
    }
    layers.sort_unstable_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.skin().cmp(b.1.skin()))
            .then_with(|| a.2.cmp(&b.2))
    });
}

#[test]
fn translucent_order_follows_the_camera_and_interpolated_poses() {
    use glam::{Mat4, Vec3};
    let bee = CreatureModel::Adult(Creature::Bee, 0);
    let mut layers = [(0., bee, 0), (0., bee, 1)];
    // A cage uses its live position even halfway through a tick.
    let cage = Instance::preview(Vec3::ZERO, 8. * Vec3::Z, 1., 0., 0);
    let mut crossing = Instance::preview(Vec3::Z, Vec3::NEG_Z, 1., 0., 0);
    crossing.lighting = 0;
    let instances = [cage, crossing];
    for projection in [
        Mat4::orthographic_rh(-2., 2., -2., 2., 0.1, 80.),
        Mat4::perspective_rh(1., 1., 0.1, 80.),
    ] {
        for (side, t, first) in [
            (1., 0.25, 1),
            (-1., 0.25, 0),
            (-1., 0.75, 1),
            (1., 0.5, 0), // tied after a reversed draw
            (1., 0.75, 0),
        ] {
            let view = Mat4::look_at_rh(5. * side * Vec3::Z, Vec3::ZERO, Vec3::Y);
            order_layers(&mut layers, &instances, projection * view, t);
            assert_eq!(layers.map(|layer| layer.2), [first, 1 - first]);
        }
    }
}

struct Herd {
    model: wgpu::Buffer,
    fit: spawners::Fit,
    count: u32,
    opaque: u32,
    cutouts: bool,
    indexed: bool,
    attachment: Option<u8>,
    instances: Vec<Instance>,
    range: Range<u32>,
}

impl Herd {
    // Sword grips can share a depth sample with fingers, just as a
    // bridle can share one with a coat. Resolve ties in wearing order
    // in every process. Visit only occupied layers, without sorting or
    // allocating a command list for bare herds.
    fn draw_layers<'a>(
        pass: &mut wgpu::RenderPass<'_>,
        herds: impl Iterator<Item = &'a Self> + Clone,
        pipelines: &Pipelines,
    ) {
        let mut current = None;
        let mut draw = |herd: &Self| {
            let cutout = herd.cutouts || pipelines.mob_cutouts;
            if current != Some(cutout) {
                pass.set_pipeline(pipelines.creatures(cutout));
                current = Some(cutout);
            }
            herd.draw_range(pass, 0..herd.opaque, herd.range.clone());
        };
        let active = herds.filter(|herd| !herd.range.is_empty());
        let mut pending = 0u8;
        for herd in active.clone() {
            if let Some(layer) = herd.attachment {
                pending |= 1 << layer;
            } else {
                draw(herd);
            }
        }
        while pending != 0 {
            let layer = pending.trailing_zeros() as u8;
            pending &= pending - 1;
            for herd in active.clone().filter(|h| h.attachment == Some(layer)) {
                draw(herd);
            }
        }
    }

    fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        faces: Range<u32>,
        instances: Range<u32>,
    ) {
        pass.set_vertex_buffer(0, self.model.slice(..));
        if self.indexed {
            pass.draw_indexed(faces, 0, instances);
        } else {
            pass.draw(faces, instances);
        }
    }

    fn bytes(&self) -> u64 {
        let mesh = self.model.size();
        mesh + (self.instances.capacity() * std::mem::size_of::<Instance>()) as u64
    }

    fn new(device: &wgpu::Device, key: CreatureModel) -> Self {
        let mut points = Vec::new();
        key.build(&mut points, [0.; 3]);
        let opaque = avatars::rig::opaque_count(&mut points);
        let mut mesh = avatars::rig::bake(key, &points);
        let count = mesh.len() as u32;
        let indexed = avatars::rig::compact(&mut mesh);
        Self {
            count,
            opaque,
            cutouts: crate::textures::mob::catalog()
                .skin(key.skin())
                .unwrap()
                .cutouts,
            indexed,
            attachment: key.attachment_layer(),
            fit: spawners::Fit::new(mesh.iter().map(|v| v.pos)),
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

/// All the parts of a remote pose travel the same fraction of the way to
/// the latest sample. Durations are in simulation ticks, positions stay
/// between the endpoints and the simulation never waits on this clock.
struct PoseClock {
    sampled: Instant,
    tick: Option<u64>,
    span: f32,
}

impl PoseClock {
    fn new() -> Self {
        Self {
            sampled: Instant::now(),
            tick: None,
            span: 1.,
        }
    }

    fn blend(&self, now: Instant) -> f32 {
        let age = now.saturating_duration_since(self.sampled).as_secs_f32();
        (age / (self.span * rustcraft_net::TICK_DURATION.as_secs_f32())).min(1.)
    }

    fn receive(&mut self, now: Instant, tick: u64) -> f32 {
        let blend = self.blend(now);
        // With 30 draws per second, consecutive ticks can show up one
        // then two draws apart. An early sample must include the time
        // left to reach the old one or the actor speeds up, then stalls.
        let remaining = match self.tick.and_then(|last| tick.checked_sub(last)) {
            Some(1) => (1. - blend) * self.span,
            Some(2..) => 1.,
            _ => 0.,
        };
        // Retire 1/8 of any excess per update. Even a burst can add
        // less than one tick, and punctual samples return to one tick.
        self.span = 1. + remaining.min(1.) * (7. / 8.);
        #[cfg(feature = "interaction-trace")]
        crate::interaction::mark(
            "pose",
            tick,
            (self.span * rustcraft_net::TICK_DURATION.as_secs_f32() * 1e6).round() as u64,
        );
        self.sampled = now;
        self.tick = Some(tick);
        blend
    }
}

pub(super) struct Actors {
    pub contacts: Contacts,
    contours: contours::Contours,

    pub(super) gateway_beams: crate::ending::GatewayBeams,
    pub(super) vehicle_lids: Vec<(u64, f32)>,
    cart_smoke: cart_smoke::Smoke,
    bursts: VecDeque<Burst>,
    pulls: collections::Pulls,
    fireflies: fireflies::Swarm,
    chips: Vec<Chip>,
    chip_buffer: Option<(wgpu::Buffer, u32)>,
    gait: [Gait; MAX_PEERS + 1],
    clock: PoseClock,
    previous_blend: f32,
    rides: rides::Rides,
    nearby_carts: Vec<(rustcraft_voxel::vehicles::VehicleView, glam::Vec3)>,
    pub(super) network: bool,
    // A staged shoot advances exactly once per output frame. Keep model
    // submission in first-appearance order for coincident surfaces.
    #[cfg(feature = "item-studio")]
    capture_order: Option<Vec<CreatureModel>>,
    #[cfg(feature = "item-studio")]
    capture: capture::Cast,
    motion: HashMap<u64, Motion>,
    previous_motion: HashMap<u64, Motion>,
    death_clouds: HashMap<u64, DeathCloud>,
    arrows: Arrows,
    offsets: Vec<[f32; 4]>,

    face_indices: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    staging: Vec<Instance>,
    translucent: Vec<(f32, CreatureModel, u32)>,
    creature_models: HashMap<CreatureModel, Herd>,

    actor_vertices: Vec<Vertex>,
    pub(super) banners: Vec<[u32; 4]>,
    pub(super) pistons: super::PistonCells,
    boards: crate::field_art::BoardView,
    dynamic_mesh: Option<(wgpu::Buffer, u32)>,
    beam_mesh: Option<(wgpu::Buffer, u32)>,
}

impl super::TerrainGpu {
    pub(crate) fn viewer_meal(&mut self, serving: Option<crate::held::crumbs::Serving>) {
        self.actors.gait[MAX_PEERS].meal.finished = serving;
    }

    pub(crate) fn nearby_carts(
        &self,
    ) -> (&[(rustcraft_voxel::vehicles::VehicleView, glam::Vec3)], f32) {
        (&self.actors.nearby_carts, self.actors.interpolation())
    }

    pub fn face_boards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world: &rustcraft_voxel::World,
        view: &super::Furnishings,
        eye: [f32; 3],
    ) {
        let actors = &mut self.actors;
        let vertices = &mut actors.actor_vertices;
        let Some(start) = actors
            .boards
            .face_camera(vertices, view, world, eye, |out, p| {
                self.columns.illuminate(out, p)
            })
        else {
            return;
        };
        if let Some((buffer, count)) = &mut actors.dynamic_mesh
            && buffer.size() >= std::mem::size_of_val(vertices.as_slice()) as u64
        {
            let offset = std::mem::size_of_val(&vertices[..start]) as u64;
            if vertices.len() > start {
                queue.write_buffer(buffer, offset, bytemuck::cast_slice(&vertices[start..]));
            }
            *count = vertices.len() as u32;
        } else {
            super::upload_mesh(&mut actors.dynamic_mesh, vertices, device, queue);
        }
    }
}

impl Actors {
    pub fn craft_sample(
        &self,
        feet: [f32; 3],
        fixed: Option<f32>,
    ) -> (glam::Vec3, f32, Option<f32>) {
        let blend = fixed.unwrap_or_else(|| self.interpolation());
        (
            self.rides.viewer_offset(feet, blend),
            blend,
            self.rides.boat_heading(feet, blend),
        )
    }

    pub fn horse_sample(&self, id: u64, feet: [f32; 3]) -> (glam::Vec3, f32) {
        let blend = self.interpolation();
        let offset = self
            .motion
            .get(&id)
            .and_then(|m| m.seat_offset(feet, blend))
            .unwrap_or_default();
        (offset, blend)
    }

    pub fn new(device: &wgpu::Device, contacts: Contacts) -> Self {
        Self {
            contacts,
            gateway_beams: [None; 2],
            vehicle_lids: Vec::new(),
            cart_smoke: Default::default(),
            contours: Default::default(),

            bursts: VecDeque::new(),
            pulls: Default::default(),
            fireflies: Default::default(),
            chips: Vec::new(),
            chip_buffer: None,
            gait: std::array::from_fn(|_| Gait::default()),
            clock: PoseClock::new(),
            previous_blend: 1.,
            rides: Default::default(),
            nearby_carts: Vec::new(),
            network: false,
            #[cfg(feature = "item-studio")]
            capture_order: None,
            #[cfg(feature = "item-studio")]
            capture: Default::default(),
            motion: HashMap::new(),
            previous_motion: HashMap::new(),
            death_clouds: HashMap::new(),
            arrows: Arrows::default(),
            offsets: Vec::new(),
            staging: Vec::with_capacity(INSTANCE_LIMIT),
            translucent: Vec::new(),
            face_indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Shared creature face indices"),
                contents: bytemuck::cast_slice(&avatars::rig::face_indices()),
                usage: wgpu::BufferUsages::INDEX,
            }),
            instance_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Creature transforms"),
                size: (INSTANCE_LIMIT * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),

            creature_models: HashMap::new(),
            actor_vertices: Vec::new(),
            banners: Vec::new(),
            pistons: Default::default(),
            boards: Default::default(),
            dynamic_mesh: None,
            beam_mesh: None,
        }
    }

    // Trace only the first remote player on the walking fixture. Sample
    // the same linear offset and uniform as the shader at view upload.
    #[cfg(feature = "interaction-trace")]
    pub(super) fn trace_peer(&self, blend: f32) {
        let first = &self.gait[0];
        crate::interaction::peer(
            first.session.map(|session| (session, first.epoch)),
            first.from,
            first.feet,
            blend,
        );
    }

    pub fn viewer_feet(&self) -> [f32; 3] {
        self.gait[MAX_PEERS].feet
    }

    #[cfg(feature = "item-studio")]
    pub(super) fn begin_capture(&mut self) {
        self.capture_order = Some(Vec::new());
    }

    pub fn interpolation(&self) -> f32 {
        #[cfg(feature = "item-studio")]
        if self.capture_order.is_some() {
            return 1.;
        }
        self.clock.blend(Instant::now())
    }

    pub fn collect(&mut self, now: u64, event: Collection) {
        self.pulls.push(now, event);
    }

    #[cfg(feature = "item-studio")]
    pub(super) fn clear_preview_bursts(&mut self) {
        self.bursts.clear();
    }

    pub fn block_effect(&mut self, burst: Burst) {
        if self.bursts.len() == 6 {
            self.bursts.pop_front();
        }
        self.bursts.push_back(burst);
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
        self.contours.begin();
        super::camera::banners(&mut self.banners, frame.furnishings, frame.world);
        let mut vertices = std::mem::take(&mut self.actor_vertices);
        vertices.clear();
        self.offsets.clear();
        self.nearby_carts.clear();
        self.previous_blend = if self.network {
            self.clock.receive(Instant::now(), frame.tick)
        } else {
            self.interpolation()
        };
        self.rides.sample(
            &frame,
            MAX_ACTORS,
            if self.network {
                self.previous_blend
            } else {
                1.
            },
        );
        if !self.rides.pivots.is_empty() {
            queue.write_buffer(
                &bindings.pivots,
                0,
                bytemuck::cast_slice(&self.rides.pivots),
            );
            queue.write_buffer(
                &bindings.pivots,
                std::mem::size_of::<[[f32; 4]; MAX_OFFSETS]>() as u64,
                bytemuck::cast_slice(&self.rides.grades),
            );
        }
        self.append_peers(&mut vertices, queue, bindings, columns, &frame);
        self.append_entities(&mut vertices, device, columns, &frame);
        leads::append(&mut vertices, columns, &frame);
        archaeology::append(&mut vertices, columns, &frame);
        shelves::append(&mut vertices, columns, &frame);
        displays::append(&mut vertices, columns, &frame);
        for (&cell, &stack) in &frame.furnishings.pots {
            let Some(block) = frame.world.loaded_block(cell) else {
                continue;
            };
            let center = cell.map(|v| v as f32 + 0.5);
            let start = vertices.len();
            crate::terrain::sherds::placed(&mut vertices, center, block, stack);
            columns.illuminate_at(&mut vertices[start..], center);
        }
        self.fireflies.update(&frame, columns);
        spawners::relics(&mut vertices, &frame);
        self.channels(&mut vertices, &frame, device, queue);
        motes::append(&mut vertices, &frame, &self.fireflies, &self.motion);
        for (center, kind) in spawners::nearby(&frame).take(spawners::LIMIT) {
            self.preview(device, columns, kind, center, frame.tick);
        }
        self.pulls.append(
            &mut vertices,
            &mut self.offsets,
            columns,
            frame.tick,
            frame.listener,
        );
        self.pistons = pistons::append(&mut vertices, &mut self.offsets, columns, &frame);
        signals::append(
            &mut vertices,
            frame.notes,
            frame.tick,
            frame.listener,
            frame.view_yaw,
        );
        if !self.offsets.is_empty() {
            queue.write_buffer(&bindings.offsets, 0, bytemuck::cast_slice(&self.offsets));
        }
        if !self.network {
            self.clock = PoseClock::new();
        }
        self.upload_instances(queue);
        self.contours.upload(device, queue);
        self.upload_chips(device, queue, frame.tick);
        self.contacts.upload(device, queue);
        crate::ending::gateway_beams(&mut vertices, self.gateway_beams);
        crate::ending::mesh(&mut vertices, frame.encounter, frame.world.seed());
        if self.boards.retain(
            vertices.len(),
            frame.furnishings,
            frame.world,
            frame.tick,
            |p| columns.light_at(p),
        ) && let Some((buffer, count)) = &self.dynamic_mesh
            && (*count as usize) > vertices.len()
        {
            // Keep the previous total draw count and untouched board bytes.
            if !vertices.is_empty() {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
            }
            self.actor_vertices = vertices;
            return;
        }
        self.boards.append(
            &mut vertices,
            frame.furnishings,
            frame.world,
            frame.listener,
            frame.tick,
            |out, p| columns.illuminate(out, p),
        );
        self.actor_vertices = vertices;
        super::upload_mesh(&mut self.dynamic_mesh, &self.actor_vertices, device, queue);
    }

    fn upload_chips(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tick: u64) {
        self.chips.clear();
        self.bursts.retain(|b| b.active(tick));
        for burst in &self.bursts {
            burst.append(&mut self.chips, tick);
        }
        super::upload_mesh(&mut self.chip_buffer, &self.chips, device, queue);
    }

    fn append_peers(
        &mut self,
        vertices: &mut Vec<Vertex>,
        queue: &wgpu::Queue,
        bindings: &Bindings,
        columns: &Columns,
        frame: &ActorFrame<'_>,
    ) {
        let blend = self.previous_blend;
        #[cfg(feature = "item-studio")]
        let staged = self.capture_order.is_some();
        #[cfg(not(feature = "item-studio"))]
        let staged = false;
        Gait::align(
            &mut self.gait[..MAX_PEERS],
            frame.peers.iter().map(|peer| peer.session),
        );
        for (i, peer) in frame.peers.iter().take(MAX_PEERS + 1).enumerate() {
            let local = peer.name.is_empty();
            let status = frame
                .elixirs
                .and_then(|e| e.peers.get(i))
                .copied()
                .unwrap_or_default();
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
            let moving = gait.session == Some(peer.session)
                && gait.epoch == peer.epoch
                && (peer.feet[0] - gait.feet[0]).hypot(peer.feet[2] - gait.feet[2]) > 0.001;
            let (last, stride) = gait.sample(peer.session, peer.epoch, peer.feet, blend);
            if !local {
                gait.meal.update(peer, frame.tick);
            }
            let start = vertices.len();
            let passenger = if local { 0 } else { (i + 1) as u8 };
            let horse = frame.horses.and_then(|h| {
                h.animals.iter().find(|m| {
                    m.rider == Some(passenger) || h.passengers(m.id).any(|p| p == passenger)
                })
            });
            let seat = self.rides.seat(peer.feet).filter(|_| {
                (!local || frame.local_craft)
                    && horse.is_none()
                    && peer.gesture.bed.is_none()
                    && !peer.gesture.sitting
            });
            let mut head = None;
            let mut standing = None;
            let resting = peer.gesture.bed.is_some() || peer.gesture.sitting;
            if local || staged || seat.is_some() || horse.is_some() || resting {
                gait.turn = Default::default();
            }
            if seat.is_none() {
                gait.gaze = Default::default();
            }
            if let Some((ride, index)) = seat {
                gait.look = Default::default();
                let ranges = avatars::rider::craft(
                    vertices,
                    peer,
                    layer,
                    ride.view,
                    index,
                    ride.stroke.angles(),
                    ride.rail,
                );
                let angle =
                    gait.gaze
                        .update(ride, index, peer.yaw, if self.network { blend } else { 1. });
                head = Some((ranges, angle, ride));
            } else if let Some(view) = horse {
                gait.look = Default::default();
                avatars::rider::append(
                    vertices,
                    peer,
                    layer,
                    (view, self.motion.get(&view.id).and_then(Motion::mount_kind)),
                    moving,
                    frame.tick,
                );
            } else if resting {
                gait.look = Default::default();
                avatars::append_peer(vertices, peer, layer, stride);
            } else {
                let body = if staged {
                    gait.look = Default::default();
                    peer.yaw
                } else {
                    gait.look.sample(peer, moving, frame.tick)
                };
                let (ranges, _) = avatars::append_explorer(
                    vertices,
                    peer,
                    layer,
                    stride,
                    body,
                    None,
                    (moving && last != peer.feet).then_some(frame.tick),
                );
                if !local && !staged {
                    let angles = gait.turn.sample([peer.yaw, body], blend);
                    if angles != [0.; 2] {
                        standing = Some((ranges, angles));
                    }
                }
            }
            if let Some((head, _)) = peer.gesture.bed {
                // This pose is already fixed to a world cell. A walking
                // offset or shadow at the old standing spot would drift.
                columns.illuminate(&mut vertices[start..], head.map(|v| v as f32 + 0.5));
                self.contours.player(vertices, start, status);
                continue;
            }
            let crumbs = vertices.len();
            gait.meal.append(vertices, peer, frame.tick, seat.is_some());
            let end = vertices.len();
            columns.illuminate(&mut vertices[start..], peer.feet);
            if let Some(progress) = peer.gesture.rescue_progress(frame.tick) {
                glow::rescue(vertices, peer.feet, progress);
            }
            let offset = if let Some((ride, _)) = seat {
                ride.offset(local)
            } else if local {
                // Use the same per-draw translation as the camera, exactly once.
                if horse.is_none() && !status.invisible {
                    self.contacts.add_viewer(frame.world, peer.feet);
                }
                [0., 0., 0., 1.]
            } else if let Some(view) = horse {
                self.motion
                    .get(&view.id)
                    .and_then(|m| m.seat_offset(peer.feet, self.previous_blend))
                    .unwrap_or_default()
                    .extend(0.)
                    .to_array()
            } else {
                if !status.invisible {
                    self.contacts.add(frame.world, peer.feet, last, 0.44);
                }
                (glam::Vec3::from(last) - glam::Vec3::from(peer.feet))
                    .extend(0.)
                    .to_array()
            };
            interpolate(&mut vertices[start..], &mut self.offsets, offset);
            if let Some((ranges, angle, ride)) = head {
                // Each moving peer owns exactly one offset, allocated
                // before the entity offsets. The head uses its own pivot.
                let index = self.offsets.len();
                debug_assert!(index <= MAX_PEERS + 1);
                self.rides.heads.resize(index, [0.; 4]);
                self.rides.heads[index - 1] = glam::Vec3::from(peer.feet).extend(angle).to_array();
                self.rides.heads[index - 1][1] = ride.rail.pitch;
                if self.rides.grades[ride.slot][1] != 0. {
                    for range in ranges.upper {
                        for v in &mut vertices[range] {
                            v.set_motion((MAX_OFFSETS + MAX_PEERS + 1 + index) as u32);
                        }
                    }
                }
                for range in ranges.head {
                    for v in &mut vertices[range] {
                        v.set_motion((MAX_OFFSETS + index) as u32);
                    }
                }
            } else if let Some((ranges, [face, body])) = standing {
                // Use the same bounded peer pivots. A standing player
                // needs no rail pitch, so Y carries the shoulder turn.
                let index = self.offsets.len();
                debug_assert!(index <= MAX_PEERS + 1);
                self.rides.heads.resize(index, [0.; 4]);
                self.rides.heads[index - 1] = [peer.feet[0], body, peer.feet[2], face];
                for v in &mut vertices[start..crumbs] {
                    v.set_motion((MAX_OFFSETS + MAX_PEERS + 1 + index) as u32);
                }
                for range in ranges.into_iter().chain(std::iter::once(crumbs..end)) {
                    for v in &mut vertices[range] {
                        v.set_motion((MAX_OFFSETS + index) as u32);
                    }
                }
            }
            self.contours.player(vertices, start, status);
        }
        if !self.rides.heads.is_empty() {
            queue.write_buffer(
                &bindings.pivots,
                std::mem::size_of::<[[f32; 4]; MAX_ACTORS]>() as u64,
                bytemuck::cast_slice(&self.rides.heads),
            );
        }
        let remote = frame
            .peers
            .iter()
            .take(MAX_PEERS)
            .take_while(|p| !p.name.is_empty())
            .count();
        // First person omits the local mesh. A later F5 starts at current aim.
        if remote == frame.peers.len() {
            self.gait[MAX_PEERS].meal = Default::default();
            self.gait[MAX_PEERS].look = Default::default();
            self.gait[MAX_PEERS].gaze = Default::default();
        }
        self.gait[remote..MAX_PEERS].fill_with(Gait::default);
    }

    fn append_entities(
        &mut self,
        vertices: &mut Vec<Vertex>,
        device: &wgpu::Device,
        columns: &Columns,
        frame: &ActorFrame<'_>,
    ) {
        self.begin_entities();
        for entity in frame.entities.iter().take(MAX_ACTORS) {
            if perched::in_camera(frame, entity) {
                continue;
            }
            self.append_entity(vertices, device, columns, frame, entity, true);
            if let Some(age) = entity.parrot_poison_age() {
                let first = vertices.len();
                parrot_poison(vertices, entity.at, age, frame.view_yaw);
                columns.illuminate(&mut vertices[first..], entity.at);
            }
            if let MobSignal::Defeat(n) = entity.mob_signal() {
                self.death_clouds.insert(
                    entity.id,
                    DeathCloud {
                        at: entity.at,
                        start: frame.tick.saturating_add(u64::from(DEATH_TICKS - n)),
                        scale: if let Body::Young(kind) = entity.body {
                            CreatureModel::young_scale(kind)
                        } else {
                            1.
                        },
                    },
                );
            } else {
                self.death_clouds.remove(&entity.id);
            }
        }
        self.cart_smoke
            .append(&mut motes::Dust::new(vertices, frame));
        self.death_clouds.retain(|&id, cloud| {
            let Some(age) = frame.tick.checked_sub(cloud.start) else {
                return cloud.start - frame.tick <= u64::from(DEATH_TICKS);
            };
            if age >= 14 {
                return false;
            }
            let first = vertices.len();
            cloud.append(vertices, id, age, frame.view_yaw);
            columns.illuminate(&mut vertices[first..], cloud.at);
            true
        });
    }

    fn begin_entities(&mut self) {
        self.arrows.advance();
        std::mem::swap(&mut self.previous_motion, &mut self.motion);
        self.motion.clear();
        // Use the exact same frame sample as vehicle seats and tack.
        // Studio seeks and wipes always use the complete prior step.
        if self.network && self.previous_blend < 1. {
            for motion in self.previous_motion.values_mut() {
                motion.rebase(self.previous_blend);
            }
        }
        for herd in self.creature_models.values_mut() {
            herd.instances.clear();
        }
    }

    fn append_entity(
        &mut self,
        vertices: &mut Vec<Vertex>,
        device: &wgpu::Device,
        columns: &Columns,
        frame: &ActorFrame<'_>,
        entity: &ActorView,
        blend: bool,
    ) {
        if let Some(key) = CreatureModel::of(entity) {
            let (previous, flip) =
                self.instance_creature(Some(vertices), device, columns, frame, entity, key);
            let start = vertices.len();
            let mut hand = None;
            if !frame
                .elixirs
                .is_some_and(|v| v.creature(entity.id).invisible)
            {
                let held = frame.village.and_then(|view| match entity.body {
                    Body::Creature(Creature::Allay) if entity.allay().holding => {
                        view.allay_item(entity.id)
                    }
                    // Natural adult finds already have a model on the head joint.
                    Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                        if entity.fox_find().is_none() =>
                    {
                        view.fox_item(entity.id)
                    }
                    _ => None,
                });
                if entity.health > 0
                    && let Some(stack) = held
                    && let Some(motion) = self.motion.get(&entity.id)
                {
                    let last = self
                        .previous_motion
                        .get(&entity.id)
                        .filter(|m| m.at == previous);
                    let offset = match entity.body {
                        Body::Creature(Creature::Fox) => {
                            motion.carry_in_jaws(vertices, stack, false, last)
                        }
                        Body::Young(Creature::Fox) => {
                            motion.carry_in_jaws(vertices, stack, true, last)
                        }
                        _ => motion.carry(vertices, stack, entity.id, last),
                    };
                    let offset = if let Some(flip) = flip {
                        flip.mesh(&mut vertices[start..], motion.at);
                        flip.vector(offset)
                    } else {
                        offset
                    };
                    hand = Some((offset, vertices.len()));
                }
                reaction_details(vertices, entity);
                avatars::projectiles::casting(vertices, entity, frame.tick);
                if vertices.len() > start {
                    columns.illuminate(&mut vertices[start..], entity.at);
                }
            }
            if entity.glow_squid() || entity.ink_age().is_some() {
                // Crystals and ink remain visible through Invisibility.
                glow::particles(vertices, entity, frame.tick, frame.listener);
            } else if (frame.courting.binary_search(&entity.id).is_ok()
                || entity.mob_signal() == rustcraft_survival::life::MobSignal::Affection)
                && entity.health > 0
                && !frame
                    .elixirs
                    .is_some_and(|v| v.creature(entity.id).invisible)
            {
                courtship_marker(vertices, entity, frame.tick, frame.view_yaw);
                columns.illuminate(&mut vertices[start..], entity.at);
            }
            if let Some(gear) = entity.display_gear() {
                let first = vertices.len();
                avatars::display::append_gear(vertices, entity, gear);
                if let Some(flip) = flip {
                    flip.mesh(&mut vertices[first..], entity.at);
                }
                columns.illuminate(&mut vertices[first..], entity.at);
            }
            flames(vertices, entity, frame.view_yaw);
            if start != vertices.len() && blend {
                let offset = self.rides.seat(entity.at).map_or_else(
                    || {
                        // Share the entity's offset slot. Flames and other
                        // effects must never follow a rotating hand.
                        let shift = hand
                            .filter(|(_, end)| *end == vertices.len())
                            .map_or(glam::Vec3::ZERO, |(shift, _)| shift);
                        (glam::Vec3::from(previous) - glam::Vec3::from(entity.at) + shift)
                            .extend(0.)
                            .to_array()
                    },
                    |(ride, _)| ride.offset(false),
                );
                interpolate(&mut vertices[start..], &mut self.offsets, offset);
            }
            return;
        }
        let start = vertices.len();
        if let Body::ShulkerBullet { velocity } = entity.body {
            let (motion, prior) =
                Motion::pickup(self.previous_motion.get(&entity.id).copied(), entity.at);
            self.motion.insert(entity.id, motion);
            avatars::projectiles::guided(
                vertices, entity.at, velocity, frame.tick, entity.id, prior,
            );
            if blend {
                interpolate(
                    &mut vertices[start..],
                    &mut self.offsets,
                    (glam::Vec3::from(prior) - glam::Vec3::from(entity.at))
                        .extend(0.)
                        .to_array(),
                );
            }
        } else if let Body::Drop(stack) = entity.body {
            let (pos, phase) = collections::pose(entity.at, entity.id, frame.tick);
            let (motion, prior) =
                Motion::pickup(self.previous_motion.get(&entity.id).copied(), pos);
            self.motion.insert(entity.id, motion);
            self.contacts.add(frame.world, entity.at, prior, 0.19);
            pile(vertices, pos, phase, stack);
            // Actor-height sampling can hit the solid log above a pickup.
            columns.illuminate_at(&mut vertices[start..], pos);
            if blend {
                interpolate(
                    &mut vertices[start..],
                    &mut self.offsets,
                    (glam::Vec3::from(prior) - glam::Vec3::from(pos))
                        .extend(0.)
                        .to_array(),
                );
            }
        } else {
            if let Body::Vehicle(kind, yaw) = entity.body {
                let angle = self
                    .vehicle_lids
                    .iter()
                    .find(|(id, _)| *id == entity.id)
                    .map_or(0., |pair| pair.1);
                let ride = self.rides.vehicle(entity.id);
                // Cache nearby walking obstacles during the existing actor pass.
                // Four blocks cover a full window of pending sprint steps.
                if !kind.boat()
                    && let Some(ride) = ride
                    && glam::Vec3::from(entity.at).distance_squared(frame.listener.into()) < 16.
                {
                    let translation = if blend {
                        ride.translation
                    } else {
                        glam::Vec3::ZERO
                    };
                    self.nearby_carts.push((ride.view, translation));
                }
                crate::machine_art::moving_vehicle(
                    vertices,
                    entity.at,
                    yaw,
                    kind,
                    angle,
                    ride.filter(|r| r.occupied).map(|r| r.stroke.angles()),
                );
                self.cart_smoke.emit(entity, frame.tick);
                if matches!(kind, rustcraft_voxel::vehicles::VehicleKind::TntCart)
                    && entity.ride().flashes() % 2 == 1
                {
                    let (_, size) = crate::machine_art::cargo(kind).unwrap();
                    crate::avatars::cuboid(
                        vertices,
                        entity.at,
                        -yaw,
                        [0., crate::machine_art::cart_top(kind) - size[1] * 0.5, 0.],
                        size.map(|v| v * 0.5 + 0.003),
                        [1., 0.93, 0.78],
                    );
                }
                if let Some(ride) = ride {
                    ride.rail.place(&mut vertices[start..], entity.at, yaw);
                }
                columns.illuminate(&mut vertices[start..], entity.at);
                if blend && let Some(ride) = ride {
                    interpolate(
                        &mut vertices[start..],
                        &mut self.offsets,
                        ride.offset(false),
                    );
                }
                return;
            } else if !frame
                .elixirs
                .and_then(|view| view.projectile(entity.id))
                .is_some_and(|stack| avatars::projectiles::payload(vertices, entity, stack))
            {
                avatars::append_entity(vertices, entity);
            }
            if let Some((velocity, age)) = entity.projectile_sample() {
                // Sample the exposed shaft, outside the supporting block.
                let velocity = glam::Vec3::from(velocity);
                let mut shaft = glam::Vec3::from(entity.at) - velocity.normalize_or_zero() * 0.4;
                let offset = if blend {
                    self.arrows
                        .offset(entity, velocity, age, frame.tick, frame.listener)
                } else {
                    None
                };
                if blend && age == 0 {
                    let launch = self.arrows.launch(entity.id, frame.listener, frame.world);
                    shaft += launch;
                    for v in &mut vertices[start..] {
                        v.pos = (glam::Vec3::from(v.pos) + launch).to_array();
                    }
                }
                columns.illuminate_at(&mut vertices[start..], shaft.to_array());
                if let Some(offset) = offset {
                    interpolate(&mut vertices[start..], &mut self.offsets, offset);
                }
            } else if let Body::FallingBlock { descent, .. } = entity.body {
                columns.illuminate_at(&mut vertices[start..], entity.at);
                if blend {
                    interpolate(
                        &mut vertices[start..],
                        &mut self.offsets,
                        [0., f32::from(descent.min(2048)) / 1024., 0., 0.],
                    );
                }
            } else {
                columns.illuminate(&mut vertices[start..], entity.at);
            }
        }
    }

    fn herd(&mut self, device: &wgpu::Device, key: CreatureModel) -> &mut Herd {
        #[cfg(feature = "item-studio")]
        if let Some(order) = &mut self.capture_order
            && !self.creature_models.contains_key(&key)
        {
            order.push(key);
        }
        self.creature_models
            .entry(key)
            .or_insert_with(|| Herd::new(device, key))
    }

    // Pose evaluation has no dependency on art. Both sides of a
    // Studio wipe, the body and all attachments consume this one result.
    fn sample_creature(
        &self,
        columns: &Columns,
        frame: &ActorFrame<'_>,
        entity: &ActorView,
        mut key: CreatureModel,
    ) -> CreaturePose {
        let light = columns.light_at(entity.at).map_or(511, u32::from);
        let (mut motion, mut instance) = Motion::sample(
            self.previous_motion.get(&entity.id).copied(),
            entity.at,
            entity.health,
            frame.tick,
            light,
        );

        if let CreatureModel::Adult(Creature::Shulker, state) = key {
            motion.shulker(&mut instance, self.previous_motion.get(&entity.id), state);
        } else {
            instance.react(entity);
            if matches!(
                key,
                CreatureModel::Adult(
                    Creature::Spider | Creature::CaveSpider | Creature::Silverfish,
                    _
                ) | CreatureModel::Young(
                    Creature::Spider | Creature::CaveSpider | Creature::Silverfish,
                    _
                )
            ) {
                motion.crawl(&mut instance);
            }
            if matches!(
                entity.body,
                Body::Creature(Creature::Evoker | Creature::Illusioner)
            ) {
                motion.archer(
                    &mut instance,
                    self.previous_motion.get(&entity.id),
                    entity,
                    frame.tick,
                );
            } else if matches!(
                key,
                CreatureModel::Adult(
                    Creature::Pig
                        | Creature::Creeper
                        | Creature::Ghast
                        | Creature::SnowGolem
                        | Creature::Blaze
                        | Creature::Slime
                        | Creature::MagmaCube
                        | Creature::Breeze,
                    _
                ) | CreatureModel::Young(
                    Creature::Pig
                        | Creature::Creeper
                        | Creature::Slime
                        | Creature::MagmaCube
                        | Creature::Blaze
                        | Creature::Ghast
                        | Creature::SnowGolem,
                    _
                ) | CreatureModel::Adult(Creature::Wolf, _)
                    | CreatureModel::Young(Creature::Wolf, _)
                    | CreatureModel::Companion { .. }
                    | CreatureModel::SaddledPig(_)
                    | CreatureModel::ChargedCreeper
            ) || matches!(key, CreatureModel::Adult(k, _) | CreatureModel::Young(k, _) if CreatureModel::hinged(k) && !matches!(entity.body, Body::Creature(Creature::Piglin)))
            {
                motion.watch(
                    &mut instance,
                    self.previous_motion.get(&entity.id),
                    entity,
                    frame.tick,
                );
            }
            if let Body::Creature(k) | Body::Young(k) = entity.body
                && (CreatureModel::soldier(k)
                    || matches!(entity.body, Body::Creature(Creature::Piglin)))
            {
                let prior = self.previous_motion.get(&entity.id);
                if CreatureModel::archer(k)
                    && entity.weapon() == rustcraft_survival::life::Weapon::Bow
                {
                    motion.archer(&mut instance, prior, entity, frame.tick);
                    if k == Creature::Skeleton
                        && entity.health != 0
                        && let Some(seat) = frame
                            .horses
                            .and_then(|h| h.animals.iter().find(|a| a.jockey == Some(entity.id)))
                        && let Some(mount) = frame.entities.iter().find(|e| {
                            e.id == seat.id
                                && matches!(e.body, Body::Creature(Creature::SkeletonHorse))
                                && e.health > 0
                        })
                    {
                        Motion::seat_archer(
                            &mut instance,
                            mount,
                            self.previous_motion.get(&mount.id),
                            frame.tick,
                            self.previous_blend,
                        );
                    }
                } else {
                    motion.soldier(&mut instance, prior, entity, frame.tick);
                }
            }
        }
        // Ordinary squid strokes and the ghast's hover share the unlit
        // clock. Copy the phase to the harness with its instance.
        if matches!(
            entity.body,
            Body::Creature(Creature::HappyGhast | Creature::Squid)
                | Body::Young(Creature::HappyGhast | Creature::Squid)
        ) {
            instance.pulse(frame.tick, entity.id, false);
        }
        if spider::carrying_archer(entity, frame.horses, frame.entities) {
            key = CreatureModel::RIDDEN_SPIDER;
        }
        let mount = jockey_mount(entity, frame.horses, frame.entities);
        let mut tack = None;
        let chilled = strider::chill(&mut key, frame.world, entity, mount);
        // Full horse gait and the other equines' hinged joints share only
        // the rider anchor. Neither may overwrite the death pose.
        if entity.health > 0
            && let CreatureModel::Adult(kind, _) | CreatureModel::Young(kind, _) = key
            && kind.tack_mount()
            && (!kind.nautilus() || entity.bonded())
            && !matches!(entity.body, Body::Young(Creature::HappyGhast))
        {
            let look = frame.horses.and_then(|h| h.animal(entity.id));
            let rider_yaw = look.and_then(|h| h.rider).and_then(|index| match index {
                0 => Some(frame.view_yaw),
                n => frame.peers.get(usize::from(n - 1)).map(|p| p.yaw),
            });
            let previous = self.previous_motion.get(&entity.id);
            if kind == Creature::Horse {
                motion.horse(
                    &mut instance,
                    previous,
                    look,
                    rider_yaw,
                    self.previous_blend,
                );
            } else {
                let steer = if (kind.camel() || kind == Creature::HappyGhast)
                    && look.is_some_and(|h| h.rider.is_some())
                {
                    // Multiple seats must follow the authority's axis even
                    // when the passenger looks around or a turn is obstructed.
                    let front = look.and_then(|h| h.rider).and_then(|index| match index {
                        0 => frame.peers.iter().find(|peer| peer.name.is_empty()),
                        n => frame.peers.get(usize::from(n - 1)),
                    });
                    front
                        .map(|p| (p.feet[0] - entity.at[0]).atan2(entity.at[2] - p.feet[2]))
                        .or(rider_yaw)
                } else {
                    rider_yaw.filter(|_| {
                        look.is_some_and(|h| h.tack.saddle.is_some() || h.tack.harness().is_some())
                    })
                };
                motion.mount_anchor(kind, &mut instance, previous, steer, self.previous_blend);
                if chilled {
                    // Copy the turn to the saddle without changing the rider's heading.
                    instance.turn(strider::shiver(frame.tick, entity.id));
                }
                if let CreatureModel::Adult(_, ref mut code) = key
                    && kind != Creature::HappyGhast
                    && look.is_some_and(|h| h.tame)
                {
                    *code |= 16;
                }
            }
            tack = look.map(|_| kind);
        }
        if let Some(fish) = frame.fish.and_then(|view| view.animal(entity)) {
            key = CreatureModel::Fish(fish);
            instance.swim(frame.tick, entity.id);
        }
        let radius = match key {
            CreatureModel::Fish(fish) => match fish {
                rustcraft_survival::fish::Fish::Salmon(s) => 0.3 * s.scale(),
                rustcraft_survival::fish::Fish::Pufferfish(p) => p.width() * 0.47,
                _ => 0.19,
            },
            CreatureModel::Adult(Creature::Bee, _) | CreatureModel::Young(Creature::Bee, _) => {
                // Reuse the per-resident 20-tick phase, even while hovering.
                instance.swim(frame.tick, entity.id);
                if matches!(entity.body, Body::Young(_)) {
                    0.12
                } else {
                    0.24
                }
            }
            CreatureModel::Adult(Creature::GlowSquid, _)
            | CreatureModel::Young(Creature::GlowSquid, _) => {
                instance.pulse(frame.tick, entity.id, entity.dark_ticks() == 0);
                if matches!(entity.body, Body::Young(_)) {
                    0.24
                } else {
                    0.38
                }
            }
            CreatureModel::Adult(Creature::HappyGhast, _)
            | CreatureModel::Young(Creature::HappyGhast, _) => {
                if matches!(entity.body, Body::Young(_)) {
                    instance.lighting |= 1 << 10;
                    0.42
                } else {
                    1.8
                }
            }
            CreatureModel::Young(Creature::Frog, _) => {
                instance.swim(frame.tick, entity.id);
                0.14
            }
            CreatureModel::Adult(Creature::Frog, _) => 0.24,
            CreatureModel::Adult(Creature::Turtle, _) => 0.54,
            CreatureModel::Adult(Creature::Sniffer, _) => 0.94,
            CreatureModel::Young(Creature::Sniffer | Creature::Turtle, _) => {
                instance.lighting |= 1 << 10;
                if matches!(entity.body, Body::Young(Creature::Turtle)) {
                    0.16
                } else {
                    0.47
                }
            }
            CreatureModel::Young(Creature::Horse, _) => {
                instance.lighting |= 1 << 10;
                0.42
            }
            CreatureModel::Adult(Creature::Horse, _) => 0.64,
            CreatureModel::Young(..) | CreatureModel::Companion { young: true, .. } => {
                // The shader uses a lower hip pivot on young models.
                instance.lighting |= 1 << 10;
                0.27
            }
            CreatureModel::Adult(Creature::Chicken, _) => 0.31,
            _ => 0.48,
        };
        let mut contact = None;
        let seat = self.rides.seat(entity.at);
        #[cfg(feature = "item-studio")]
        let seat = match frame.shot_seats {
            Some(cast) => cast
                .mobs
                .get(&entity.id)
                .and_then(|binding| self.rides.assigned(binding)),
            None => seat,
        };
        if let Some(mount) = mount {
            instance.sit_on_mob(
                &entity.body,
                mount,
                self.previous_motion.get(&mount.id).copied(),
                frame.tick,
            );
        } else if let Some((ride, index)) = seat {
            instance.sit(
                ride.slot,
                ride.visual_translation(),
                ride.rail,
                (ride.view, index),
                entity,
            );
        } else if !instance.rest_on_bed(entity, frame.world)
            && entity.parrot_shoulder().is_none()
            && !matches!(key, CreatureModel::Adult(Creature::Shulker, _))
        {
            contact = Some(radius);
        }
        CreaturePose {
            motion,
            instance,
            key,
            tack,
            contact,
        }
    }

    fn instance_creature(
        &mut self,
        vertices: Option<&mut Vec<Vertex>>,
        device: &wgpu::Device,
        columns: &Columns,
        frame: &ActorFrame<'_>,
        entity: &ActorView,
        key: CreatureModel,
    ) -> ([f32; 3], Option<Inversion>) {
        let status = frame
            .elixirs
            .map(|e| e.creature(entity.id))
            .unwrap_or_default();
        #[cfg(feature = "item-studio")]
        let captured = self.capture_order.is_some() && vertices.is_some();
        #[cfg(feature = "item-studio")]
        let cached = if captured {
            self.capture.motion.get(&entity.id).copied()
        } else {
            None
        };
        #[cfg(not(feature = "item-studio"))]
        let pose = self.sample_creature(columns, frame, entity, key);
        #[cfg(feature = "item-studio")]
        let pose = cached.unwrap_or_else(|| self.sample_creature(columns, frame, entity, key));
        #[cfg(feature = "item-studio")]
        if captured && cached.is_none() {
            self.capture.motion.insert(entity.id, pose);
        }
        let CreaturePose {
            motion,
            mut instance,
            mut key,
            tack,
            contact,
        } = pose;
        if let Some(radius) = contact
            && !status.invisible
        {
            self.contacts
                .add(frame.world, entity.at, instance.previous, radius);
        }
        // Contact shadows and world-space effects stay on the actual
        // path. Only the resident and its worn pieces turn upside down.
        let previous = instance.previous;
        let flip = instance.orient_name(entity, frame.village.and_then(|v| v.name_for(entity.id)));
        // A mount in a vehicle and a seated pet share the finished
        // transform with each attached piece. Sample motion only once.
        if let Some(kind) = tack
            && let Some(appearance) = frame.horses.and_then(|h| h.animal(entity.id))
        {
            for gear in CreatureModel::tack(kind, appearance) {
                let (model, tint) = gear.batch();
                let mut piece = instance;
                piece.tint = tint;
                self.herd(device, model).instances.push(piece);
            }
        }
        if matches!(entity.body, Body::Creature(Creature::Wolf))
            && entity.health > 0
            && let Some(stack) = frame.village.and_then(|v| v.wolf_armor(entity.id))
        {
            let (model, tint) = CreatureModel::wolf_armor(stack, entity.seated()).batch();
            let mut piece = instance;
            piece.tint = tint;
            self.herd(device, model).instances.push(piece);
        }
        self.motion.insert(entity.id, motion);
        let mut legacy = [0; 5];
        let mut sheen = 0;
        if let Some(view) = frame.village {
            (legacy[0], sheen) = view.equipment_for(entity.id);
            if entity.zombie_villager().is_some()
                && let Some(p) = view.patient(entity.id)
            {
                if p.remaining > 0 {
                    instance.turn(
                        (f32::from(p.remaining % 20) * std::f32::consts::TAU * 0.35).sin() * 0.075,
                    );
                }
                legacy = p.gear;
            } else if entity.villager().is_some()
                && !entity.villager_sleeping()
                && view.dizzy.contains(&entity.id)
            {
                instance
                    .turn(((frame.tick % 40) as f32 * std::f32::consts::TAU / 40.).sin() * 0.16);
            }
        }
        if legacy[0] != 0 && !rustcraft_survival::life::Weapon::patient_hand(legacy[0]).spear() {
            instance.patient_tool();
        }
        let trims = frame.village.map_or([0; 4], |v| v.trims_for(entity.id));
        let gear = CreatureModel::dressed(entity, legacy, trims);
        if let Some(outfit) = entity.zombie_villager()
            && gear[1].is_some()
        {
            key = CreatureModel::Helmeted {
                outfit: outfit.code(),
                young: matches!(entity.body, Body::Young(_)),
            };
        }
        if status.invisible && matches!(entity.body, Body::Creature(Creature::Illusioner)) {
            let copies = instance.mirrors(entity.id, frame.tick, &motion);
            // Every image makes the same gesture. Drawing the particles at
            // the hidden body's origin instead would disclose the target.
            if entity.spell().is_some()
                && let Some(vertices) = vertices
            {
                let mut mirror = entity.clone();
                for copy in copies {
                    mirror.at = copy.position();
                    mirror.at[1] -= flip.map_or(0., |f| f.lift);
                    let start = vertices.len();
                    avatars::projectiles::casting(vertices, &mirror, frame.tick);
                    columns.illuminate(&mut vertices[start..], mirror.at);
                }
            }
            for layer in gear.into_iter().flatten() {
                self.herd(device, layer).instances.extend(copies);
            }
            self.herd(device, key).instances.extend(copies);
            if status.glowing {
                // Glowing reveals the actual caster, not the illusions.
                self.contours.creature(key, instance);
            }
            return (previous, flip);
        }
        // Bows and some raider weapons are part of the base rig. The
        // shader restricts their sheen to the weapon, including at rest.
        let embedded = gear[0].is_none() && sheen & 1 != 0;
        for (slot, layer) in gear.into_iter().enumerate() {
            if let Some(layer) = layer {
                let piece = if sheen & (1 << slot) != 0 {
                    instance.enchanted(slot == 0, frame.tick)
                } else {
                    instance
                };
                self.herd(device, layer).instances.push(piece);
            }
        }
        if embedded {
            instance = instance.enchanted(true, frame.tick);
        }
        (key, instance.tint) = key.batch();
        if status.glowing {
            self.contours.creature(key, instance);
        }
        if !status.invisible {
            self.herd(device, key).instances.push(instance);
        } else if status.glowing {
            // The hidden body still supplies the contour mesh.
            self.herd(device, key);
        }
        (previous, flip)
    }

    pub(in crate::renderer) fn idle_mesh_bytes(&self) -> u64 {
        self.creature_models
            .values()
            .filter(|h| h.instances.is_empty())
            .map(Herd::bytes)
            .sum()
    }

    fn retain_models(&mut self) {
        // A wardrobe can cycle through thousands of valid trims. Cap
        // idle meshes, including spare capacities and both sides of a
        // wipe. Sweeping the idle set together preserves draw order
        // independently of the randomized hash iteration order.
        const IDLE_BYTES: u64 = 16 << 20;
        self.trim_idle_models(IDLE_BYTES);
    }

    pub(in crate::renderer) fn trim_idle_models(&mut self, budget: u64) {
        // Dye and reef colors live on instances. Keep their canonical
        // shape warm when Studio scrubs across a cut or a herd returns.
        if self.idle_mesh_bytes() <= budget {
            return;
        }
        self.creature_models
            .retain(|key, herd| !herd.instances.is_empty() || self.contours.needs(key));
        #[cfg(feature = "item-studio")]
        if let Some(order) = &mut self.capture_order {
            order.retain(|key| self.creature_models.contains_key(key));
        }
    }

    #[cfg(all(test, feature = "item-studio", not(target_arch = "wasm32")))]
    pub(in crate::renderer) fn active_meshes(&self) -> Vec<wgpu::Buffer> {
        self.creature_models
            .values()
            .filter(|herd| !herd.range.is_empty())
            .map(|herd| herd.model.clone())
            .collect()
    }

    fn upload_instances(&mut self, queue: &wgpu::Queue) {
        self.retain_models();
        self.staging.clear();
        self.translucent.clear();
        let mut append = |key, herd: &mut Herd| {
            let first = self.staging.len() as u32;
            self.staging.extend_from_slice(&herd.instances);
            herd.range = first..self.staging.len() as u32;
            if herd.opaque != herd.count {
                self.translucent
                    .extend(herd.range.clone().map(|i| (0., key, i)));
            }
        };
        // Keep instance indices in shot order, including coincident
        // variants that use the same skin but different meshes.
        #[cfg(feature = "item-studio")]
        let order = self.capture_order.as_deref();
        #[cfg(not(feature = "item-studio"))]
        let order = None::<&[CreatureModel]>;
        if let Some(keys) = order {
            for &key in keys {
                append(key, self.creature_models.get_mut(&key).unwrap());
            }
        } else {
            for (&key, herd) in &mut self.creature_models {
                append(key, herd);
            }
        }

        if !self.staging.is_empty() {
            queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.staging),
            );
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) -> usize {
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        self.draw_herds(pass, pipelines);
        #[cfg(feature = "item-studio")]
        if self.capture_order.is_some() {
            self.capture.draw(pass, pipelines);
        }
        if let Some((buffer, count)) = &self.dynamic_mesh {
            pass.set_pipeline(&pipelines.actors);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
        if let Some((buffer, count)) = &self.chip_buffer {
            pass.set_pipeline(&pipelines.chips);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..*count);
        }
        self.staging.len()
    }

    pub fn has_contours(&self) -> bool {
        self.contours.active()
    }

    pub fn draw_contours(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        pass.set_index_buffer(self.face_indices.slice(..), wgpu::IndexFormat::Uint16);
        self.contours.draw(&self.creature_models, pass, pipelines);
    }

    pub(super) fn order_translucent(&mut self, view: glam::Mat4, blend: f32) {
        order_layers(&mut self.translucent, &self.staging, view, blend);
    }

    pub(super) fn draw_translucent(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        if self.translucent.is_empty() {
            return;
        }
        pass.set_pipeline(pipelines.translucent_creatures());
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(self.face_indices.slice(..), wgpu::IndexFormat::Uint16);
        for &(_, key, i) in &self.translucent {
            let herd = &self.creature_models[&key];
            herd.draw_range(pass, herd.opaque..herd.count, i..i + 1);
        }
    }

    fn draw_herds(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &Pipelines) {
        pass.set_index_buffer(self.face_indices.slice(..), wgpu::IndexFormat::Uint16);
        #[cfg(feature = "item-studio")]
        if let Some(keys) = &self.capture_order {
            return Herd::draw_layers(
                pass,
                keys.iter().map(|key| &self.creature_models[key]),
                pipelines,
            );
        }
        Herd::draw_layers(pass, self.creature_models.values(), pipelines);
    }

    pub fn clear(&mut self) {
        #[cfg(feature = "item-studio")]
        if let Some(order) = &mut self.capture_order {
            order.clear();
            self.capture = Default::default();
        }
        self.translucent.clear();
        self.contacts.clear();
        self.contours = Default::default();
        self.creature_models.clear();
        self.cart_smoke = Default::default();
        self.bursts.clear();
        self.pulls = Default::default();
        self.fireflies = Default::default();
        self.chips.clear();
        self.chip_buffer = None;
        self.gait.fill_with(Gait::default);
        self.dynamic_mesh = None;
        self.beam_mesh = None;
        self.motion.clear();
        self.rides = Default::default();
        self.network = false;
        self.clock = PoseClock::new();
        self.previous_motion.clear();
        self.death_clouds.clear();
        self.arrows = Arrows::default();
        self.offsets.clear();
        self.actor_vertices = Vec::new();
        self.boards = Default::default();
        self.banners.clear();
        self.staging.clear();
    }
}

#[test]
fn motion_indices_preserve_sprite_and_block_lighting_in_a_full_snapshot() {
    let mut offsets = Vec::new();
    for i in 1..=MAX_OFFSETS {
        let tile = match i % 4 {
            0 => 480 | (185 << 9),
            1 => crate::terrain::MINIATURE | 12 | (185 << 9),
            2 => crate::terrain::MINIATURE | crate::terrain::pack_tile(512 + i as u32) | (185 << 9),
            _ => u32::MAX,
        };
        let mut vertices = [Vertex {
            pos: [0.; 3],
            color: [1.; 3],
            tile,
        }; 6];
        interpolate(&mut vertices, &mut offsets, [0.125, -0.06, 0.25, 0.]);
        for v in vertices {
            let mask = crate::terrain::MOTION;
            if tile == u32::MAX {
                assert_eq!(v.tile & crate::terrain::BRIGHT, crate::terrain::BRIGHT);
                assert_eq!(
                    (((v.tile >> 20) & 3) << 8) | ((v.tile >> 9) & 255),
                    i as u32
                );
            } else {
                assert_eq!(v.tile & !mask, tile & !mask);
                assert_eq!(((v.tile & mask) >> 20) as usize, i);
            }
            assert_eq!(
                crate::terrain::tile_index(v.tile),
                crate::terrain::tile_index(tile)
            );
        }
        assert_eq!(offsets[i - 1], [0.125, -0.06, 0.25, 0.]);
    }
}

#[test]
fn duplicate_names_keep_their_motion_across_entry_and_reordering() {
    let mut gaits: [Gait; 3] = std::array::from_fn(|_| Gait::default());
    let a = [0., 1., 1.];
    let b = [1., 1., 1.];
    gaits[0].sample(10, 0, a, 1.);
    gaits[1].sample(11, 0, b, 1.);
    // A newcomer takes the first slot. Both existing players shift.
    Gait::align(&mut gaits, [12, 10, 11].into_iter());
    assert_eq!(gaits[0].sample(12, 0, b, 0.), (b, 0.));
    assert_eq!(gaits[1].sample(10, 0, b, 1.).0, a);
    assert_eq!(gaits[2].sample(11, 0, a, 1.).0, b);
    // A same-name reconnect and a short teleport cannot blend.
    assert_eq!(gaits[2].sample(13, 0, b, 0.), (b, 0.));
    assert_eq!(gaits[1].sample(10, 1, b, 0.), (b, 0.));
}

#[test]
fn standing_turns_follow_the_short_arc_even_when_samples_arrive_early() {
    let mut gait = Gait::default();
    gait.sample(1, 0, [0.; 3], 1.);
    let angles = |head: f32, shoulders: f32| [head.to_radians(), shoulders.to_radians()];
    assert_eq!(gait.turn.sample(angles(179., 15.), 1.), [0.; 2]);
    let [head, shoulders] = gait.turn.sample(angles(-179., 10.), 1.);
    assert!((head.to_degrees() - 2.).abs() < 0.001);
    assert!((shoulders.to_degrees() + 5.).abs() < 0.001);
    let [head, shoulders] = gait.turn.sample(angles(-175., 5.), 0.5);
    assert!((head.to_degrees() - 5.).abs() < 0.001);
    assert!((shoulders.to_degrees() + 7.5).abs() < 0.001);
    gait.sample(1, 1, [0.; 3], 0.);
    assert_eq!(gait.turn.sample(angles(12., 2.), 0.), [0.; 2]);
    gait.sample(2, 1, [0.; 3], 0.);
    assert_eq!(gait.turn.sample(angles(80., 75.), 0.), [0.; 2]);
}

#[test]
fn steady_walks_at_thirty_frames_per_second_keep_a_steady_stride() {
    let mut clock = PoseClock::new();
    let mut gait = Gait::default();
    let start = clock.sampled;
    let mut last = 0.;
    for draw in 0..90u64 {
        let at = start + std::time::Duration::from_secs_f64(draw as f64 / 30.);
        let tick = draw * 2 / 3;
        if clock.tick != Some(tick) {
            let old = clock.receive(at, tick);
            gait.sample(1, 0, [tick as f32 * 0.216, 65., 0.], old);
        }
        let x = gait.from[0] + (gait.feet[0] - gait.from[0]) * clock.blend(at);
        if draw >= 3 {
            // 4.32 blocks per second. Stopping at every other update
            // would make alternating steps about 0.10 and 0.19 blocks.
            assert!((x - last - 0.144).abs() < 0.005, "frame {draw}");
        }
        last = x;
    }
}

#[test]
fn interrupted_walks_settle_and_cannot_build_up_display_delay() {
    let mut clock = PoseClock::new();
    let mut at = clock.sampled;
    let step = rustcraft_net::TICK_DURATION;
    clock.receive(at, 1);
    at += step;
    assert_eq!(clock.receive(at, 3), 1.);
    // Catch up to a skipped view, without moving beyond the new pose.
    let halfway = clock.blend(at + step);
    assert!((0.5..0.55).contains(&halfway));
    assert_eq!(clock.blend(at + step * 2), 1.);
    for tick in 4..80 {
        assert_eq!(clock.receive(at, tick), 0.);
        assert!((1.0..2.0).contains(&clock.span));
    }
    let mut before = clock.span;
    for tick in 80..160 {
        at += step;
        clock.receive(at, tick);
        assert!(clock.span <= before);
        before = clock.span;
    }
    assert!(clock.span < 1.01);
    clock.receive(at, 1);
    assert_eq!(clock.span, 1.);
    clock.receive(at, 1);
    assert_eq!(clock.blend(at + step), 1.);
}

#[test]
fn peer_translation_resets_on_slot_reuse_and_teleport() {
    let mut gait = Gait::default();
    let start = [8., 65., 4.];
    let next = [8.2, 65., 4.];
    assert_eq!(gait.sample(1, 0, start, 1.), (start, 0.));
    let (prior, stride) = gait.sample(1, 0, next, 1.);
    assert_eq!(prior, start);
    assert!(stride > 0.);
    let (early, _) = gait.sample(1, 0, start, 0.5);
    assert!((early[0] - 8.1).abs() < 0.00001);
    assert_eq!(gait.sample(2, 0, start, 0.1), (start, 0.));
    assert_eq!(gait.sample(2, 0, [0.; 3], 0.1), ([0.; 3], 0.));
}

#[test]
fn chorus_burst_survives_teleport_but_never_moves_to_another_player() {
    use rustcraft_survival::life::{ActionSound, Feedback, Interaction};
    let mut gait = Gait::default();
    gait.sample(1, 0, [0.; 3], 1.);
    let meal = Interaction {
        notice: Some((Feedback::Ate(650, 0), 33)),
        last_sound: Some((33, ActionSound::Finish)),
        ..Default::default()
    };
    gait.meal.finished = crate::held::crumbs::Serving::owner(meal, 33);
    gait.sample(1, 1, [5.; 3], 1.);
    assert!(gait.meal.finished.is_some());
    gait.sample(2, 0, [5.; 3], 1.);
    assert!(gait.meal.finished.is_none());
}

#[test]
fn parrot_poison_rises_and_fades_before_the_death_cloud() {
    let pulse = |age| {
        let mut v = vec![];
        parrot_poison(&mut v, [0.; 3], age, 0.);
        assert_eq!(v.len(), 6 * 36);
        assert!(
            v.iter()
                .all(|p| p.color[1] > p.color[0] && p.color[1] > p.color[2])
        );
        let ys = v[..36].iter().map(|p| p.pos[1]);
        let low = ys.clone().fold(f32::INFINITY, f32::min);
        (low, ys.fold(f32::NEG_INFINITY, f32::max) - low)
    };
    let (first, full) = pulse(0);
    let (last, faded) = pulse(6);
    assert!(last > first && faded < full * 0.2);
}
