//! Drive the benchmark through the same physics clock and draw callback as gameplay.

use super::{
    Desktop,
    play::{PHYSICS_STEP, STEPS_PER_TICK},
};
use crate::benchmark::{FLIGHT_ORIGIN, Route, RoutePose};
use eframe::egui;
use glam::Vec2;
use rustcraft_voxel::Block;
use std::{
    io,
    time::{Duration, Instant},
};

impl Desktop {
    /// Return true once the previous draw was measured and the next pose is ready.
    pub(super) fn benchmark_frame(&mut self, ctx: &egui::Context, dt: f32) -> bool {
        // The CLI supplies a temporary profile. Give both walk drivers a
        // real slot so the comparison also exercises automatic checkpoints.
        #[cfg(not(target_arch = "wasm32"))]
        if self.slot.is_none()
            && self
                .benchmark
                .as_ref()
                .is_some_and(|b| b.route == Route::Walk)
            && let Err(error) = self.prepare_walk()
        {
            self.finish_benchmark(ctx, Err(io::Error::other(error)));
            return false;
        }
        let Some(benchmark) = &self.benchmark else {
            return false;
        };
        if self.benchmark_done.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return false;
        }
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

        // Include GPU submission completion in each measured frame interval.
        let wait_start = Instant::now();
        self.renderer.device.poll(wgpu::Maintain::Wait);
        let gpu_wait = wait_start.elapsed();
        let route = benchmark.route;
        let target = benchmark.framebuffer;
        let movement = benchmark.flight_input();

        let sim = self.measure_simulation(ctx, dt, route, movement);
        let actual = ctx.screen_rect().size() * ctx.pixels_per_point();
        let size = [actual.x.round() as u32, actual.y.round() as u32];
        if size != target {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                egui::vec2(target[0] as f32, target[1] as f32) / ctx.pixels_per_point(),
            ));
        }

        let benchmark = self.benchmark.as_mut().expect("active benchmark");
        match benchmark.step(
            size,
            self.scene.metrics,
            gpu_wait,
            sim,
            draw,
            self.embedded.is_some(),
        ) {
            Ok(Some(pose)) => {
                self.apply_pose(pose, route);
                true
            }
            done => {
                self.finish_benchmark(ctx, done.map(|_| ()));
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn prepare_walk(&mut self) -> anyhow::Result<()> {
        let (mut slot, _) = super::Slot::create(&self.root, "Walk".into(), self.world.seed())?;
        if super::embedded::enabled(&self.prefs) {
            self.embedded = Some(slot.attach(
                &mut self.world,
                &mut self.life,
                &mut self.player,
                &mut self.explorer,
            )?);
        }
        self.slot = Some(slot);
        Ok(())
    }

    fn finish_benchmark(&mut self, ctx: &egui::Context, result: io::Result<()>) {
        if let Some(done) = self.benchmark_done.take() {
            let _ = done.send(result);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn measure_simulation(
        &mut self,
        ctx: &egui::Context,
        dt: f32,
        route: Route,
        movement: f32,
    ) -> Duration {
        let start = Instant::now();
        if route == Route::Walk {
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
            if route.flies() {
                self.previous_feet = Some(self.player.feet);
                self.player
                    .fly(&mut self.world, Vec2::Y * movement, 0., PHYSICS_STEP);
                self.tick = self.tick.wrapping_add(1);
                if self.tick.is_multiple_of(STEPS_PER_TICK) {
                    self.advance_survival(ctx, movement != 0.);
                }
            } else {
                self.player
                    .step(&mut self.world, Vec2::ZERO, false, PHYSICS_STEP);
            }
            self.elapsed -= PHYSICS_STEP;
            steps += 1;
        }

        start.elapsed().checked_div(steps).unwrap_or_default()
    }

    fn apply_pose(&mut self, pose: RoutePose, route: Route) {
        if route == Route::Camera {
            self.player.feet = FLIGHT_ORIGIN;
            self.player.feet[0] = pose.x;
        }
        self.player.yaw = pose.yaw;
        self.player.pitch = if route == Route::Walk { -0.13 } else { -0.40 };
        if let Some(place) = pose.edit {
            let y = if route == Route::Walk {
                self.player.feet[1].round() as i32
            } else {
                FLIGHT_ORIGIN[1] as i32 - 2
            };
            self.world
                .set(15, y, 8, if place { Block::Stone } else { Block::Air });
            self.scene.invalidate(15, 8);
        }
    }
}
