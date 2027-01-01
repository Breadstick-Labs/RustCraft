//! A cage preview shares the creature mesh and paint, with no motion
//! history, shadow, simulation or network identity.
use super::{ActorFrame, Actors, Columns, Creature, CreatureModel, Instance, Vertex};
use crate::item_art::particles::Particle;
use glam::Vec3;

use rustcraft_survival::life::{CageView, SpawnSpec};

pub(super) const LIMIT: usize = CageView::LIMIT;

fn model(spec: SpawnSpec) -> Option<CreatureModel> {
    Some(match spec {
        SpawnSpec::Adult(kind) => CreatureModel::Adult(kind, 0),
        SpawnSpec::Young(kind) => CreatureModel::Young(kind, 0),
        SpawnSpec::ZombieVillager => CreatureModel::Adult(Creature::Zombie, 1),
        SpawnSpec::Dragon => return None,
    })
}

#[cfg(any(test, feature = "item-studio"))]
pub(in crate::renderer) fn preview_model(egg: rustcraft_survival::eggs::Egg) -> CreatureModel {
    model(SpawnSpec::from_egg(egg)).expect("ordinary mob egg")
}

pub(super) fn nearby<'a>(
    frame: &'a ActorFrame<'_>,
) -> impl Iterator<Item = (Vec3, CreatureModel)> + 'a {
    frame.cages.iter().filter_map(|cage| {
        let at = Vec3::from(cage.cell.map(|v| v as f32 + 0.5));
        Some((at, model(cage.occupant)?))
    })
}

impl Actors {
    /// Studio sections already select visible cages. They can be much farther
    /// than the gameplay activation radius, especially in the global view.
    #[cfg(feature = "item-studio")]
    pub(in crate::renderer) fn draw_structure_cages(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        state: &eframe::egui_wgpu::RenderState,
        pipelines: &super::Pipelines,
        view: glam::Mat4,
        columns: &Columns,
        cages: &[(Vec3, rustcraft_survival::eggs::Egg)],
    ) {
        self.begin_entities();
        for &(center, egg) in cages.iter().take(super::INSTANCE_LIMIT) {
            let model = preview_model(egg);
            // A fixed pose faces the open side of the Special cutaway.
            self.preview(&state.device, columns, model, center, 32);
        }
        self.upload_instances(&state.queue);
        self.order_translucent(view, 1.);
        // Only the creature batches belong here. The shared stage may still
        // hold dynamic meshes from a previous item or actor inspection.
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        self.draw_herds(pass, pipelines);
    }

    pub(super) fn preview(
        &mut self,
        device: &wgpu::Device,
        columns: &Columns,
        model: CreatureModel,
        center: Vec3,
        tick: u64,
    ) {
        // Passing a creature through the dynamic block mesh would interpret
        // limb joints and coat coordinates as terrain texture indices.
        let herd = self.herd(device, model);
        let light = display_light(columns.sample(center.into()).unwrap_or(0));
        herd.instances.push(herd.fit.preview(center, tick, light));
    }
}

fn display_light(light: u8) -> u8 {
    (light & 0xf0) | (light & 15).max(10)
}

#[test]
fn the_preview_keeps_skylight_and_a_visible_nighttime_silhouette() {
    assert_eq!(display_light(0xe0), 0xea);
    assert_eq!(display_light(0), 10);
    assert_eq!(display_light(0x4e), 0x4e);
}

pub(super) struct Fit {
    center: Vec3,
    scale: f32,
}

impl Fit {
    pub(super) fn new(mesh: impl Iterator<Item = [f32; 3]>) -> Self {
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in mesh {
            lo = lo.min(v.into());
            hi = hi.max(v.into());
        }
        let span = hi - lo;
        Self {
            center: (lo + hi) * 0.5,
            scale: 0.79 / span.y.max(span.x.hypot(span.z)),
        }
    }

    fn preview(&self, at: Vec3, tick: u64, light: u8) -> Instance {
        // Models face -Z. Start facing Studio's default camera.
        let angle = std::f32::consts::TAU * (tick % 80) as f32 / 80.;
        let yaw = std::f32::consts::PI + 0.25 + angle;
        Instance::preview(at, self.center, self.scale, yaw, light)
    }
}

#[test]
fn frog_and_tadpole_preview_the_right_age() {
    let preview = |meta| preview_model(rustcraft_survival::eggs::from_meta(meta).unwrap());
    assert!(matches!(
        preview(171),
        CreatureModel::Adult(Creature::Frog, 0)
    ));
    assert!(matches!(
        preview(172),
        CreatureModel::Young(Creature::Frog, 0)
    ));
}

#[test]
fn every_configured_model_spins_inside_the_cage() {
    let mut mesh = Vec::new();
    let center = Vec3::new(8.5, 109.5, 8.5);
    for egg in rustcraft_survival::eggs::all() {
        {
            mesh.clear();
            preview_model(*egg).append(&mut mesh, [0.; 3]);
            assert!(!mesh.is_empty());
            let fit = Fit::new(mesh.iter().map(|v| v.pos));
            let first = fit.preview(center, 0, 0xea);
            assert_eq!(first.lighting, 0xea | 2048);
            for tick in [0, 10, 20, 30, 40, 80] {
                let instance = fit.preview(center, tick, 0xea);
                assert!(
                    mesh.iter()
                        .all(
                            |v| (instance.preview_point(v.pos) - center).abs().max_element() < 0.4
                        ),
                    "{}",
                    egg.name
                );
                assert_eq!(
                    first.preview_point(mesh[0].pos) == instance.preview_point(mesh[0].pos),
                    tick % 80 == 0
                );
            }
        }
    }
}

// A display has no entity, collision, pickup shadow or motion history. Use
// the shared preview stream only while a vault is offering an opening.
pub(super) fn relics(vertices: &mut Vec<Vertex>, frame: &ActorFrame<'_>) {
    use rustcraft_survival::life::Life;
    for cage in frame.cages.iter().take(LIMIT) {
        if cage.occupant == SpawnSpec::Dragon {
            let center = Vec3::from(cage.cell.map(|n| n as f32 + 0.5));
            crate::ending::cage_dragon(vertices, center, frame.tick);
        }
    }
    let mut dust = super::motes::Dust::new(vertices, frame);
    let eye = Vec3::from(frame.listener);
    // Reuse the bounded list of visible occupants. Empty, unloaded
    // and spent cages cannot leave a trail of fire in an empty cell.
    for cage in frame.cages.iter().take(LIMIT) {
        if !frame
            .world
            .loaded_block(cage.cell)
            .is_some_and(|b| b.launch_id() == 52)
        {
            continue;
        }
        let center = Vec3::from(cage.cell.map(|n| n as f32 + 0.5));
        let [x, y, z] = cage.cell;
        let phase = (x ^ y ^ z).rem_euclid(32) as u64;
        for i in 0..8 {
            let age = (frame.tick % 32 + phase + i * 11) % 32;
            let t = age as f32 / 32.;
            let angle = i as f32 * 2.4 + t * 1.8;
            let radius = 0.33 - 0.09 * t;
            let at =
                center + Vec3::new(angle.cos() * radius, t * 0.68 - 0.34, angle.sin() * radius);
            dust.mote(
                if i % 2 == 0 {
                    Particle::Ember
                } else {
                    Particle::Flame
                },
                age / 3,
                at,
                0.104 - 0.051 * t,
                [255, 129, 29],
                0.66,
            );
        }
    }
    // A wall of dormant vaults must not exhaust the active effect budget.
    let active = frame
        .world
        .spawners_near(frame.listener)
        .filter_map(|(p, block)| {
            let (omen, vent) = match (block.trial_state(), block.vault_state()) {
                (Some((_, omen, phase @ 2..=4)), _) => (omen, phase == 4),
                (_, Some((_, omen, phase @ 1..=3))) => (omen, phase == 3),
                _ => return None,
            };
            let center = Vec3::from(p.map(|v| v as f32 + 0.5));
            (center.distance_squared(eye) < 16. * 16.).then_some((p, block, center, omen, vent))
        });
    for (p, block, center, omen, vent) in active.take(LIMIT) {
        if let Some(stack) = Life::vault_preview(p, block, frame.tick) {
            let yaw = (frame.tick % 60) as f32 * std::f32::consts::TAU / 60.;
            let start = dust.vertices.len();
            crate::avatars::miniature(dust.vertices, center.into(), yaw, stack);
            let size = if stack.id == 4317 { 3. } else { 1.5 };
            for v in &mut dust.vertices[start..] {
                v.pos = (center + (Vec3::from(v.pos) - center) * size).into();
            }
        }
        let hue = if omen { [73, 247, 234] } else { [255, 154, 38] };
        for i in 0..if vent { 9 } else { 5 } {
            let t = ((frame.tick % 31 + i * 7 + (p[0] ^ p[2]) as u64 % 31) % 31) as f32 / 31.;
            let theta = i as f32 * 2.4 + t * 2.;
            let radius = if vent { t * 0.36 } else { 0.34 };
            let rise = if vent {
                0.42 + t * 0.64
            } else {
                t * 0.76 - 0.38
            };
            let at = center + Vec3::new(theta.cos() * radius, rise, theta.sin() * radius);
            dust.mote(
                Particle::Flame,
                (t * 8.) as u64,
                at,
                0.056 * (1. - t * t),
                hue,
                0.8,
            );
        }
    }
}

#[test]
fn relic_display_preserves_young_and_retires_at_reward() {
    use rustcraft_voxel::{Block, World};
    let mut world = World::new(7);
    let cell = [8, 116, 8];
    for i in 0..LIMIT as i32 {
        world.set(i % 8, 115, i / 8, Block::Vault);
    }
    for b in [
        Block::EmptySpawner,
        Block::TrialBabyZombieSpawner,
        Block::TrialBabyZombieSpawner.trial_pose(true, 2),
        Block::TrialBabyZombieSpawner.trial_pose(false, 3),
        Block::vault(1, false, 1),
        Block::vault(1, false, 2),
    ] {
        world.set(8, 116, 8, b);
        let frame = ActorFrame {
            cages: rustcraft_survival::life::Life::default()
                .cage_views(&world, [8.5, 116.5, 8.5])
                .into(),
            local_craft: false,
            #[cfg(feature = "item-studio")]
            shot_seats: None,
            peers: &[],
            entities: &[],
            courting: &[],
            leads: &[],
            village: None,
            horses: None,
            fish: None,
            elixirs: None,
            notes: &[],
            devices: Default::default(),
            campfires: &[],
            listener: [8.5, 116.5, 8.5],
            view_yaw: 0.,
            encounter: &Default::default(),
            furnishings: &Default::default(),
            daylight: 1.,
            tick: 300,
            world: &world,
        };
        let render = nearby(&frame).next();
        if b.configured_spawner() || b.trial_state().is_some_and(|(_, _, phase)| phase == 2) {
            assert!(matches!(
                render,
                Some((_, CreatureModel::Young(Creature::Zombie, 0)))
            ));
        } else {
            assert!(render.is_none());
        }
        let mut out = Vec::new();
        relics(&mut out, &frame);
        if b.launch_id() == 52 {
            let lit = b.configured_spawner();
            assert_eq!(out.len(), if lit { 8 * 6 } else { 0 });
            for v in &out {
                assert_eq!(v.tile, super::motes::SPRITE);
                assert!(
                    (Vec3::from(v.pos) - Vec3::from(frame.listener))
                        .abs()
                        .max_element()
                        < 0.5
                );
            }
        }
        let reward = rustcraft_survival::life::Life::vault_preview(cell, b, frame.tick);
        let preview: Vec<_> = out
            .iter()
            .filter(|v| v.tile != super::motes::SPRITE)
            .collect();
        assert_eq!(!preview.is_empty(), reward.is_some());
        if let Some(stack) = reward {
            let mut reference = vec![];
            crate::avatars::miniature(&mut reference, frame.listener, 0., stack);
            assert_eq!(preview.len(), reference.len());
            assert!(
                preview
                    .iter()
                    .zip(reference)
                    .all(|(a, b)| a.tile == b.tile && a.color == b.color)
            );
            assert!(preview.iter().all(|v| {
                (Vec3::from(v.pos) - Vec3::from(frame.listener))
                    .abs()
                    .max_element()
                    < 0.5
            }));
        }
    }
}

#[test]
fn the_tropical_cage_keeps_the_fallback_clownfish_without_an_instance_palette() {
    use rustcraft_survival::fish::Fish;
    let egg = rustcraft_survival::eggs::EGGS
        .iter()
        .find(|egg| egg.kind == Creature::TropicalFish)
        .unwrap();
    let selected = preview_model(*egg);
    assert!(matches!(
        selected,
        CreatureModel::Adult(Creature::TropicalFish, 0)
    ));
    let preset = rustcraft_survival::fish::PRESETS[0].1;
    assert_eq!((preset.base(), preset.detail()), (1, 0));
    {
        let mesh = |model: CreatureModel| {
            let mut source = Vec::new();
            model.build(&mut source, [0.; 3]);
            crate::avatars::rig::bake(model, &source)
        };
        let preview = mesh(selected);
        let fit = Fit::new(preview.iter().map(|v| v.pos));
        assert_eq!(fit.preview(Vec3::ZERO, 7, 0xea).tint, 0);
        assert!(preview.iter().all(|p| p.color[3] & 7 == 0));
        assert!(preview.iter().any(|p| p.color[..3] == [254, 137, 53]));
        assert!(preview.iter().any(|p| p.color[..3] == [242, 244, 238]));
        let (live, tint) = CreatureModel::Fish(Fish::Tropical(preset)).batch();
        assert_eq!(tint, 1);
        let live = mesh(live);
        assert!(live.iter().any(|p| p.color[3] & 7 == 4));
        assert!(live.iter().any(|p| p.color[3] & 7 == 5));
        assert_eq!(preview.len(), live.len());
        for (a, b) in preview.iter().zip(live) {
            assert_eq!((a.pos, a.motion, a.uv), (b.pos, b.motion, b.uv));
            assert_eq!(a.color[3] >> 3, b.color[3] >> 3);
        }
    }
}
