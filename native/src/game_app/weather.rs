use super::Desktop;
use eframe::egui::{self, Color32};

impl Desktop {
    pub(super) fn paint_weather(&mut self, painter: &egui::Painter, viewport: egui::Rect) {
        let weather = self.life.environment.weather;
        if self.life.environment.lightning.is_none()
            || weather
                .precipitation(&mut self.world, self.player.feet)
                .is_none()
        {
            return;
        };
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
    }
}
