use super::Desktop;
use eframe::egui::{self, Color32};
use rustcraft_survival::environment::Weather;
use rustcraft_voxel::{
    HEIGHT,
    climate::{self, Biome},
};

impl Desktop {
    pub(super) fn paint_weather(&mut self, painter: &egui::Painter, viewport: egui::Rect) {
        let weather = self.life.environment.weather;
        if weather == Weather::Clear {
            return;
        }
        let [x, y, z] = self.player.feet.map(|n| n.floor() as i32);
        let biome = climate::surface(self.world.seed(), x.into(), z.into()).biome;
        if biome == Biome::Desert
            || (y.saturating_add(2)..HEIGHT as i32).any(|h| self.world.get(x, h, z).is_solid())
        {
            return;
        }
        if let Some(strike) = self.life.environment.lightning {
            let age = self.life.time.saturating_sub(strike.tick);
            if matches!(age, 0..=2 | 5..=6) {
                painter.rect_filled(
                    viewport,
                    0.,
                    Color32::from_white_alpha(if age < 3 { 62 } else { 29 }),
                );
                let (eye, look) = self.camera_pose();
                let camera = self.view_matrix(eye, look, viewport.aspect_ratio());
                let [x, y, z] = strike.at.map(|v| v as f32 + 0.5);
                let mut previous = None;
                for segment in 0..12 {
                    let offset = ((strike.tick.rotate_left(segment * 5) % 43) as f32 - 21.) / 16.;
                    let clip =
                        camera * glam::Vec4::new(x + offset, y + segment as f32 * 4.0, z, 1.);
                    if clip.w <= 0.05 {
                        break;
                    }
                    let screen = viewport.center()
                        + egui::vec2(
                            clip.x / clip.w * viewport.width() * 0.5,
                            -clip.y / clip.w * viewport.height() * 0.5,
                        );
                    if let Some(start) = previous {
                        painter
                            .line_segment([start, screen], (2.4, Color32::from_rgb(222, 228, 255)));
                    }
                    previous = Some(screen);
                }
            }
        }
        let snow = matches!(biome, Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga);
        let w = viewport.width().max(1.);
        let h = viewport.height().max(1.);
        let count = if weather == Weather::Thunder { 130 } else { 70 };
        // The physics remainder resets every step and never reaches 17 ms.
        let t = painter.ctx().input(|input| input.time) as f32;
        for i in 0..count {
            let x = ((i * 241) as f32
                + if snow {
                    12. * (t + i as f32).sin()
                } else {
                    -t * 90.
                })
            .rem_euclid(w);
            let y = ((i * 163) as f32 + t * (if snow { 64. } else { 520. } + (i % 9) as f32 * 4.))
                .rem_euclid(h);
            let p = viewport.left_top() + egui::vec2(x, y);
            if snow {
                painter.circle_filled(p, 1.6, Color32::from_white_alpha(160));
            } else {
                painter.line_segment(
                    [p, p + egui::vec2(-1.5, 9.)],
                    (1., Color32::from_rgba_unmultiplied(165, 199, 235, 115)),
                );
            }
        }
    }
}
