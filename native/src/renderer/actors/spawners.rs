//! A cage preview shares the creature mesh and paint, with no motion
//! history, shadow, simulation or network identity.
use super::{ActorFrame, Actors, Columns, Creature, CreatureModel, Instance, Vertex};
use glam::Vec3;

// Keep the nearest cages in dense Creative play. Studio budgets all of them.
pub(super) const LIMIT: usize = 24;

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
            let mut kind = rustcraft_survival::eggs::configured(block)?.kind;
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
            let model = if egg.spawner == rustcraft_voxel::Block::TrialBabyZombieSpawner {
                CreatureModel::Young(egg.kind, 0)
            } else {
                CreatureModel::Adult(egg.kind, u8::from(egg.infected()))
            };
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
fn every_configured_model_spins_inside_the_cage_in_both_looks() {
    let mut mesh = Vec::new();
    let center = Vec3::new(8.5, 109.5, 8.5);
    for egg in rustcraft_survival::eggs::EGGS {
        for ornate in [true, false] {
            mesh.clear();
            CreatureModel::Adult(egg.kind, u8::from(egg.infected()))
                .append_with_style(&mut mesh, [0.; 3], ornate);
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
