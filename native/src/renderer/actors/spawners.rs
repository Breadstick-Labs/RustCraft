//! A cage preview shares the creature mesh and paint, with no motion
//! history, shadow, simulation or network identity.
use super::{ActorFrame, Actors, Columns, Creature, CreatureModel, Instance, Vertex};
use glam::Vec3;

// Keep the nearest cages in dense Creative play. Studio budgets all of them.
pub(super) const LIMIT: usize = 24;

fn preview_model(egg: rustcraft_survival::eggs::Egg) -> CreatureModel {
    if egg.tadpole() || egg.spawner == rustcraft_voxel::Block::TrialBabyZombieSpawner {
        CreatureModel::Young(egg.kind, 0)
    } else {
        CreatureModel::Adult(egg.kind, u8::from(egg.infected()))
    }
}

pub(super) fn nearby(
    frame: &ActorFrame<'_>,
) -> impl ExactSizeIterator<Item = (Vec3, CreatureModel)> {
    let mut cages = frame
        .world
        .spawners_near(frame.listener)
        .filter_map(|(p, block)| {
            let center = Vec3::from(p.map(|n| n as f32 + 0.5));
            let d = center.distance_squared(frame.listener.into());
            if d >= 16. * 16. {
                return None;
            }
            let block = match block.trial_state() {
                Some((cage, _, 1 | 2)) => cage,
                Some(_) => return None,
                None => block,
            };
            let mut kind = rustcraft_survival::eggs::configured(block)?.kind;
            if kind == Creature::Pig && frame.village.is_some_and(|v| v.dragon_cage(p)) {
                return None;
            }
            if kind == Creature::Pig
                && let Some(egg) = frame.village.and_then(|v| v.assigned_egg(p))
            {
                return Some((d, center, preview_model(egg)));
            }
            if kind == Creature::Cow
                && frame
                    .horses
                    .is_some_and(|h| h.cages.binary_search(&p).is_ok())
            {
                kind = Creature::Horse;
            }
            if kind == Creature::Squid
                && let Some(egg) = frame.fish.and_then(|fish| fish.cage(p))
            {
                kind = egg.kind;
            }
            let infected = kind == Creature::Zombie
                && frame.village.is_some_and(|view| view.cages.contains(&p));
            let model = if block == rustcraft_voxel::Block::TrialBabyZombieSpawner {
                CreatureModel::Young(kind, 0)
            } else {
                CreatureModel::Adult(kind, u8::from(infected))
            };
            Some((d, center, model))
        })
        .collect::<Vec<_>>();
    cages.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    cages.into_iter().map(|(_, center, kind)| (center, kind))
}

impl Actors {
    /// Studio sections already select visible cages. They can be much farther
    /// than the gameplay activation radius, especially in the global view.
    #[cfg(feature = "item-studio")]
    pub(in crate::renderer) fn draw_structure_cages(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        state: &eframe::egui_wgpu::RenderState,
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
        // Only the creature batches belong here. The shared stage may still
        // hold dynamic meshes from a previous item or actor inspection.
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        self.draw_herds(pass);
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
    pub(super) fn new(mesh: &[Vertex]) -> Self {
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in mesh {
            lo = lo.min(v.pos.into());
            hi = hi.max(v.pos.into());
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
fn every_configured_model_spins_inside_the_cage_in_both_looks() {
    let mut mesh = Vec::new();
    let center = Vec3::new(8.5, 109.5, 8.5);
    for egg in rustcraft_survival::eggs::EGGS {
        for ornate in [true, false] {
            mesh.clear();
            preview_model(*egg).append_with_style(&mut mesh, [0.; 3], ornate);
            assert!(!mesh.is_empty());
            let fit = Fit::new(&mesh);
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
pub(super) fn relics(vertices: &mut Vec<Vertex>, frame: &ActorFrame<'_>, ornate: bool) {
    use rustcraft_survival::life::Life;
    if let Some(v) = frame.village {
        for &(p, _) in v
            .assigned_cages
            .iter()
            .filter(|(_, m)| *m == rustcraft_survival::eggs::DRAGON)
            .take(LIMIT)
        {
            let center = Vec3::from(p.map(|n| n as f32 + 0.5));
            if frame.world.loaded_state(p) == rustcraft_voxel::Block::PigSpawner {
                crate::ending::cage_dragon(vertices, center, frame.tick, ornate);
            }
        }
    }
    let mut dust = super::motes::Dust::new(vertices, frame);
    let eye = Vec3::from(frame.listener);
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
            dust.mote(at, 0.035 * (1. - t * t), hue, 0.8);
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
        Block::TrialBabyZombieSpawner,
        Block::TrialBabyZombieSpawner.trial_pose(true, 2),
        Block::TrialBabyZombieSpawner.trial_pose(false, 3),
        Block::vault(1, false, 1),
        Block::vault(1, false, 2),
    ] {
        world.set(8, 116, 8, b);
        let frame = ActorFrame {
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
        if b.launch_id() == 52 || b.trial_state().is_some_and(|(_, _, phase)| phase == 2) {
            assert!(matches!(
                render,
                Some((_, CreatureModel::Young(Creature::Zombie, 0)))
            ));
        } else {
            assert!(render.is_none());
        }
        let mut out = Vec::new();
        relics(&mut out, &frame, false);
        let reward = rustcraft_survival::life::Life::vault_preview(cell, b, frame.tick);
        let preview: Vec<_> = out
            .iter()
            .filter(|v| crate::terrain::tile_index(v.tile) != 510)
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
