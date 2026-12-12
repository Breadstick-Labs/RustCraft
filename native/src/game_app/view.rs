//! User-facing camera modes and scene submission to the terrain renderer.

use super::{Desktop, Menu, play::PHYSICS_HZ};
use crate::{
    renderer::{ActorFrame, Landscape, TerrainGpu},
    scene::Scene,
};
use eframe::{egui, egui_wgpu::Callback};
use rustcraft_net::Peer;
use rustcraft_survival::life::{Entity, Station};
use rustcraft_voxel::{ChunkPos, WIDTH};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ViewMode {
    #[default]
    FirstPerson,
    Behind,
    Facing,
}

impl ViewMode {
    pub fn next(self) -> Self {
        match self {
            Self::FirstPerson => Self::Behind,
            Self::Behind => Self::Facing,
            Self::Facing => Self::FirstPerson,
        }
    }
}

impl Desktop {
    /// The streamer and GPU caches refer to the same world and dimension.
    pub(super) fn reset_scene(&mut self) {
        self.scene = Scene::default();
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized")
            .clear();
    }

    pub(super) fn upload_actors(&self, peers: &[Peer], entities: &[Entity]) {
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized")
            .update_actors(
                &self.renderer.device,
                &self.renderer.queue,
                ActorFrame {
                    peers,
                    entities,
                    encounter: &self.encounter,
                    furnishings: &self.furnishings,
                    tick: self.life.time,
                    world: &self.world,
                },
            );
    }

    pub(super) fn self_avatar(&self) -> Option<Peer> {
        (self.view_mode != ViewMode::FirstPerson).then(|| Peer {
            name: String::new(),
            skin: None,
            armor: self
                .explorer
                .gear
                .armor
                .map(|piece| piece.map_or(0, |s| s.id)),
            held: self.explorer.pack.items.belt[self.player.slot],
            sneak: self.player.sneaking,
            pitch: self.player.pitch,
            feet: self.player.feet,
            yaw: self.player.yaw,
        })
    }

    pub(super) fn camera_pose(&mut self) -> (glam::Vec3, glam::Vec3) {
        let mut eye = self.player.eye();
        if self.explorer.flying
            && !self.online.playing
            && matches!(self.menu, Menu::Play)
            && let Some(previous) = self.previous_flight_feet
        {
            let step = glam::Vec3::from(self.player.feet) - glam::Vec3::from(previous);
            if step.length_squared() < 1. {
                eye -= step * (1. - (self.elapsed * PHYSICS_HZ).clamp(0., 1.));
            }
        }
        let forward = self.player.forward();
        if self.view_mode == ViewMode::FirstPerson
            || !matches!(self.menu, Menu::Play | Menu::Paused)
        {
            return (eye, forward);
        }
        let look = if self.view_mode == ViewMode::Behind {
            forward
        } else {
            -forward
        };
        let mut pos = eye;
        for i in 1..=16 {
            let p = eye - look * (i as f32 * 0.23);
            let c = p.floor().as_ivec3();
            if self.world.get(c.x, c.y, c.z).is_solid() {
                break;
            }
            pos = p;
        }
        (pos, look)
    }

    pub(super) fn view_matrix(&self, eye: glam::Vec3, look: glam::Vec3, aspect: f32) -> glam::Mat4 {
        glam::Mat4::perspective_rh(
            self.prefs.field_of_view.to_radians(),
            aspect.max(0.1),
            0.05,
            260.,
        ) * glam::Mat4::look_to_rh(eye, look, glam::Vec3::Y)
    }

    pub(super) fn backdrop(&mut self, ctx: &egui::Context) {
        if self.menu.is_home() {
            let t = self
                .smoke
                .as_ref()
                .and_then(|s| s.title_seconds())
                .unwrap_or_else(|| ctx.input(|i| i.time) as f32);
            self.lake.paint(ctx, t);
            return;
        }
        let area = ctx.screen_rect();
        let radius = if self.online.playing {
            self.prefs.view_chunks.min(crate::streaming::VIEW_DISTANCE)
        } else {
            self.prefs.view_chunks
        };
        self.scene.set_radius(radius);
        let (eye, look) = self.camera_pose();
        if let Some(benchmark) = &mut self.benchmark {
            benchmark.observe_camera(eye);
        }
        let center = ChunkPos {
            x: (eye.x.floor() as i32).div_euclid(WIDTH as i32),
            z: (eye.z.floor() as i32).div_euclid(WIDTH as i32),
        };
        {
            let mut renderer = self.renderer.renderer.write();
            self.scene.prepare(
                &mut self.world,
                center,
                renderer
                    .callback_resources
                    .get_mut::<TerrainGpu>()
                    .expect("GPU initialized"),
                &self.renderer.device,
            );
        }
        let target = (matches!(self.menu, Menu::Play)
            && matches!(self.explorer.station, Station::Closed))
        .then(|| {
            rustcraft_survival::placement::target(
                &mut self.world,
                &self.player,
                self.explorer.pack.items.belt[self.player.slot],
            )
        })
        .flatten()
        .map(|hit| hit.hit.0);
        let cb = Landscape {
            resolution: self.prefs.world_resolution,
            benchmark_drawn: self.benchmark.as_ref().map(|b| b.drawn.clone()),
            eye,
            dimension: rustcraft_survival::travel::Dimension::of(&self.world),
            daylight: self.life.daylight(),
            radius,
            clock: self.life.world_time(),
            light: if self.online.playing {
                self.remote.light
            } else {
                self.life.nearest_light(self.player.feet)
            },

            damage: self.mining_progress(target),
            view: self.view_matrix(eye, look, area.aspect_ratio()),
            target,
        };
        ctx.layer_painter(egui::LayerId::background())
            .add(Callback::new_paint_callback(area, cb));
    }

    fn mining_progress(&self, target: Option<[i32; 3]>) -> f32 {
        let cell = if self.online.playing {
            self.remote.mining_cell
        } else {
            self.explorer.mining_cell()
        };
        if self.input.mine_held && target.is_some() && target == cell {
            self.explorer.progress.clamp(0., 1.)
        } else {
            0.
        }
    }
}

#[test]
fn camera_cycles_from_first_person_to_behind_then_facing() {
    let first = ViewMode::default();
    assert_eq!(first, ViewMode::FirstPerson);
    assert_eq!(first.next(), ViewMode::Behind);
    assert_eq!(first.next().next(), ViewMode::Facing);
    assert_eq!(first.next().next().next(), first);
}
