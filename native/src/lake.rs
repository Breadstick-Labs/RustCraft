//! Circle a naturally generated plains village using the player's terrain,
//! lighting, textures and creature renderer. No save slot or simulation ticks.
use crate::{
    preferences::Preferences,
    renderer::{ActorFrame, Landscape, TerrainGpu},
    scene::Scene,
};
use eframe::{
    egui::{self, Color32},
    egui_wgpu::{Callback, RenderState},
};
use glam::{Mat4, Vec3};
use rustcraft_survival::{
    life::{ActorView, Body, Creature},
    travel::Dimension,
};
use rustcraft_voxel::{Block, ChunkPos, World};

// Same naturally accepted site as the Studio plains village.
const SEED: u64 = 3905553;
const CENTER: Vec3 = Vec3::new(1672.5, 66., 2808.5);
const PERIOD: f64 = 144.;
const RADIUS: i32 = 4;
const DISTANCE: f32 = 23.;

pub fn world() -> World {
    World::new(SEED)
}

pub struct Lake {
    pivot: Vec3,
    flock: Vec<ActorView>,
    started: Option<f64>,
}

impl Default for Lake {
    fn default() -> Self {
        let mut cast = crate::avatars::Cast::default();
        cast.entity(
            (CENTER + Vec3::new(16., 1., 0.)).to_array(),
            Body::Creature(Creature::Sheep),
            8,
        );
        cast.entity(
            (CENTER + Vec3::new(-16., 1., 0.)).to_array(),
            Body::Creature(Creature::Chicken),
            4,
        );
        Self {
            pivot: CENTER + Vec3::Y * 4.,
            flock: cast.entities,
            started: None,
        }
    }
}

impl Lake {
    pub fn ready(&self) -> bool {
        self.started.is_some()
    }

    fn view(&mut self, seconds: f64, aspect: f32, prefs: &Preferences) -> Landscape {
        // Reduce in f64 before taking the angle, even after a long idle session.
        let phase = (seconds.rem_euclid(PERIOD) * std::f64::consts::TAU / PERIOD) as f32;
        let (sin, cos) = (phase - 0.83).sin_cos();
        let eye = self.pivot + Vec3::new(DISTANCE * cos, 10., DISTANCE * sin);
        // Place the village beside the controls on a wide display. Keep it
        // centered on narrow screens, with a fixed horizon in both cases.
        let offset = -0.55 * ((aspect - 1.) / 0.65).clamp(0., 1.);
        let projection = Mat4::from_translation(Vec3::X * offset)
            * Mat4::perspective_rh(59f32.to_radians(), aspect.max(0.1), 0.05, 128.);
        // The two tracks stay on the gravel path to either side of the meeting point.
        self.flock[0].at[0] = CENTER.x + 16. + 2.8 * (8. * phase).sin();
        self.flock[1].at[0] = CENTER.x - 16. + 2.1 * (12. * phase).cos();
        Landscape {
            view: projection * Mat4::look_at_rh(eye, self.pivot, Vec3::Y),
            eye,
            dimension: Dimension::Overworld,
            medium: Block::Air,
            vision: Default::default(),
            clouds: prefs.clouds,
            resolution: prefs.world_resolution,
            clock: (11620. + 160. * phase.cos()) as u64,
            daylight: 0.7,
            radius: RADIUS,
            hand: None,
            player_offset: None,
            benchmark_drawn: None,
            light: None,
            damage: 0.,
            target: None,
        }
    }

    pub fn paint(
        &mut self,
        ctx: &egui::Context,
        renderer: &RenderState,
        stream: &mut Scene,
        world: &mut World,
        prefs: &Preferences,
        preview: Option<f64>,
    ) {
        let mut registry = renderer.renderer.write();
        let gpu = registry
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized");
        if !self.ready() {
            // Anchor streaming at the subject, not the orbiting camera. On
            // WebAssembly the normal streamer yields between small batches.
            stream.set_radius(RADIUS);
            let center = ChunkPos::at(self.pivot.x as i32, self.pivot.z as i32);
            stream.prepare(world, center, gpu, &renderer.device);
            if stream.metrics.meshes < (2 * RADIUS + 1).pow(2) as usize {
                loading(ctx);
                ctx.request_repaint();
                return;
            }
        }
        let area = ctx.screen_rect();
        let now = ctx.input(|i| i.time);
        let elapsed = now - *self.started.get_or_insert(now);
        let seconds = preview.unwrap_or(elapsed);
        let view = self.view(seconds, area.aspect_ratio(), prefs);
        gpu.update_actors(
            &renderer.device,
            &renderer.queue,
            ActorFrame {
                cages: Default::default(),
                local_craft: false,
                #[cfg(feature = "item-studio")]
                shot_seats: None,
                campfires: &[],
                peers: &[],
                entities: &self.flock,
                courting: &[],
                leads: &[],
                village: None,
                horses: None,
                fish: None,
                elixirs: None,
                notes: &[],
                devices: Default::default(),
                listener: view.eye.to_array(),
                view_yaw: 0.,
                encounter: &Default::default(),
                furnishings: &Default::default(),
                daylight: view.daylight,
                tick: (seconds * 20.) as u64,
                world,
            },
        );
        drop(registry);
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.add(Callback::new_paint_callback(area, view.onscreen(false)));
        let fade = if preview.is_some() {
            0.
        } else {
            (1. - elapsed * 2.5).max(0.) as f32
        };
        tint(ctx, fade);
    }
}

// Keep the menus responsive during the first terrain batches and keep the
// loading dialog legible when the previous scene has already been released.
pub fn loading(ctx: &egui::Context) {
    tint(ctx, 1.);
}

fn tint(ctx: &egui::Context, fade: f32) {
    let area = ctx.screen_rect();
    let mut mesh = egui::Mesh::default();
    for (y, rgb, alpha) in [
        (area.top(), [23, 30, 72], 90.),
        (area.center().y, [66, 38, 63], 28.),
        (area.bottom(), [10, 16, 39], 82.),
    ] {
        let [r, g, b] = rgb;
        let color = Color32::from_rgba_unmultiplied(r, g, b, (alpha + (255. - alpha) * fade) as u8);
        mesh.colored_vertex(egui::pos2(area.left(), y), color);
        mesh.colored_vertex(egui::pos2(area.right(), y), color);
    }
    for start in [0, 2] {
        mesh.add_triangle(start, start + 1, start + 2);
        mesh.add_triangle(start + 1, start + 3, start + 2);
    }
    ctx.layer_painter(egui::LayerId::background()).add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_stays_clear_and_aims_at_the_village_on_every_screen() {
        let mut lake = Lake::default();
        let mut world = world();
        let prefs = Preferences::default();
        for step in 0..720 {
            let seconds = step as f64 * PERIOD / 720.;
            for aspect in [9. / 16., 16. / 9., 21. / 9.] {
                let frame = lake.view(seconds, aspect, &prefs);
                let center = frame.view.project_point3(lake.pivot);
                let expected = if aspect < 1. { 0. } else { -0.55 };
                assert!((center.x - expected).abs() < 0.0001);
                assert!(center.y.abs() < 0.0001 && (0.0..1.0).contains(&center.z));
                let [x, y, z] = frame.eye.floor().as_ivec3().to_array();
                assert_eq!(world.get(x, y, z), Block::Air);
                assert_eq!(world.get(x, y - 1, z), Block::Air);
                for animal in &lake.flock {
                    let [x, y, z] = Vec3::from(animal.at).floor().as_ivec3().to_array();
                    assert_eq!(world.get(x, y, z), Block::Air);
                    assert_eq!(world.get(x, y - 1, z), Block::Gravel);
                }
            }
        }
    }

    #[test]
    fn camera_is_time_based_and_crosses_the_seam_at_constant_speed() {
        let mut lake = Lake::default();
        let pivot = lake.pivot;
        let mut frame = |t| lake.view(t, 16. / 9., &Preferences::default());
        let first = frame(0.);
        let last = frame(PERIOD);
        assert_eq!(first.view, last.view);
        assert_eq!(first.clock, last.clock);
        let step = 1. / 30.;
        // At the village's world Z, one f32 step exceeds the velocity tolerance.
        // Measure in orbit space and check the exact world translation at the seam.
        let mut orbit = Lake {
            pivot: Vec3::ZERO,
            ..Lake::default()
        };
        let [previous, current, next] = [PERIOD - step, PERIOD, PERIOD + step].map(|t| {
            let offset = orbit.view(t, 16. / 9., &Preferences::default()).eye;
            assert_eq!(frame(t).eye, pivot + offset);
            offset
        });
        let before = current - previous;
        let after = next - current;
        assert!((before - after).length() < 0.0001);
        assert!(
            (after.length() - DISTANCE * std::f32::consts::TAU / (PERIOD * 30.) as f32).abs()
                < 0.0001
        );
        assert_eq!(frame(7.).view, frame(7. + 10000. * PERIOD).view);
    }
}
