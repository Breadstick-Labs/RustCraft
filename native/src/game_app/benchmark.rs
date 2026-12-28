//! Drive the benchmark through the same physics clock and draw callback as gameplay.

use super::{Desktop, play::PHYSICS_STEP};
use crate::benchmark::{Route, RoutePose};
use eframe::egui;
use glam::Vec2;
use rustcraft_voxel::Block;
use std::{io, ops::ControlFlow};
use web_time::{Duration, Instant};

impl Desktop {
    /// Return true once the previous draw was measured and the next pose is ready.
    pub(super) fn benchmark_frame(&mut self, ctx: &egui::Context, dt: f32) -> bool {
        if self.benchmark_done.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return false;
        }
        // A failed autosave pauses play and draws the menu over the scene.
        #[cfg(not(target_arch = "wasm32"))]
        if self.saves.can_retry() {
            self.finish_benchmark(ctx, Err(io::Error::other(self.error.clone())));
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.slot.is_none()
            && self
                .benchmark
                .as_ref()
                .is_some_and(|b| !b.route.camera_only())
            && let Err(error) = self.prepare_simulation()
        {
            self.finish_benchmark(ctx, Err(io::Error::other(error)));
            return false;
        }
        let Some(benchmark) = &self.benchmark else {
            return false;
        };
        let Some(draw) = benchmark.drawn.take() else {
            if benchmark.render_stalled() {
                self.finish_benchmark(
                    ctx,
                    Err(io::Error::other(
                        "No terrain draw callback in the last 30 seconds",
                    )),
                );
            } else {
                self.backdrop(ctx);
                ctx.request_repaint();
            }
            return false;
        };

        // Historical runs include completion. Live modes retain the normal
        // frame queue and let the surface apply backpressure.
        let gpu_wait = if benchmark.presentation.timing == crate::benchmark::Timing::Completed {
            let wait_start = Instant::now();
            self.renderer.device.poll(wgpu::Maintain::Wait);
            wait_start.elapsed()
        } else {
            Duration::ZERO
        };
        let route = benchmark.route;
        let target = benchmark.framebuffer;
        let movement = benchmark.flight_input();

        let sim = self.measure_simulation(ctx, dt, route, movement);
        let actual = ctx.screen_rect().size() * ctx.pixels_per_point();
        let size = [actual.x.round() as u32, actual.y.round() as u32];
        if !cfg!(target_arch = "wasm32") && size != target {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                egui::vec2(target[0] as f32, target[1] as f32) / ctx.pixels_per_point(),
            ));
        }

        let benchmark = self.benchmark.as_mut().expect("active benchmark");
        benchmark.observe_gpu(
            self.renderer
                .renderer
                .write()
                .callback_resources
                .get_mut::<crate::renderer::TerrainGpu>()
                .expect("GPU initialized")
                .columns
                .take_counters(),
        );
        match benchmark.step(size, self.scene.metrics, gpu_wait, sim, draw) {
            Ok(ControlFlow::Continue(pose)) => {
                self.apply_pose(pose, route);
                true
            }
            Ok(ControlFlow::Break(report)) => {
                let result = self.publish_benchmark(&report);
                self.finish_benchmark(ctx, result);
                false
            }
            Err(error) => {
                self.finish_benchmark(ctx, Err(error));
                false
            }
        }
    }

    fn publish_benchmark(&mut self, report: &serde_json::Value) -> io::Result<()> {
        // Finish both the pending autosave and the final snapshot outside
        // the timed interval. Never publish a route that could not be saved.
        #[cfg(not(target_arch = "wasm32"))]
        if self.slot.is_some() {
            if !self.finish_save() {
                return Err(io::Error::other(self.error.clone()));
            }
            self.save();
            if !self.finish_save() {
                return Err(io::Error::other(self.error.clone()));
            }
            self.slot = None;
        }
        self.benchmark
            .as_ref()
            .expect("active benchmark")
            .publish(report)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn prepare_simulation(&mut self) -> anyhow::Result<()> {
        let (mut slot, _) = super::Slot::create(&self.root, "Walk".into(), self.world.seed())?;
        self.embedded = Some(slot.attach(
            &mut self.world,
            &mut self.life,
            &mut self.player,
            &mut self.explorer,
        )?);
        self.slot = Some(slot);
        Ok(())
    }

    fn finish_benchmark(&mut self, ctx: &egui::Context, result: io::Result<()>) {
        #[cfg(target_arch = "wasm32")]
        if let Err(error) = &result {
            crate::web::benchmark_report(
                &serde_json::json!({"error": error.to_string()}).to_string(),
            );
        }
        if let Some(done) = self.benchmark_done.take() {
            let _ = done.send(result);
        }
        #[cfg(not(target_arch = "wasm32"))]
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    fn measure_simulation(
        &mut self,
        ctx: &egui::Context,
        dt: f32,
        route: Route,
        movement: f32,
    ) -> Duration {
        let start = Instant::now();
        if !route.camera_only() {
            let before = self.tick;
            self.advance_private(
                ctx,
                dt,
                super::input::FrameInput {
                    walk: Vec2::Y * movement,
                    ..Default::default()
                },
            );
            return start
                .elapsed()
                .checked_div(self.tick.wrapping_sub(before))
                .unwrap_or_default();
        }
        self.elapsed += dt.min(0.1);
        let mut steps = 0;
        while self.elapsed >= PHYSICS_STEP {
            self.player
                .step(&mut self.world, Vec2::ZERO, false, PHYSICS_STEP);
            self.elapsed -= PHYSICS_STEP;
            steps += 1;
        }

        start.elapsed().checked_div(steps).unwrap_or_default()
    }

    fn apply_pose(&mut self, pose: RoutePose, route: Route) {
        if route.camera_only() {
            self.player.feet = route.origin();
            self.player.feet[0] = pose.x;
        }
        self.player.yaw = pose.yaw;
        self.player.pitch = if route == Route::Walk { -0.13 } else { -0.40 };
        if let Some(place) = pose.edit {
            #[cfg(target_arch = "wasm32")]
            crate::web::benchmark_mark(if place { "placed" } else { "removed" });
            let [x, y, z] = route.edit_cell(self.player.feet[1]);
            self.world
                .set(x, y, z, if place { Block::Stone } else { Block::Air });
            self.scene.invalidate(x, z);
        }
    }
}
