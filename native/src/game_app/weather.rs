use super::*;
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
        let snow = matches!(biome, Biome::IcePlains | Biome::FrozenRiver | Biome::Taiga);
        let w = viewport.width().max(1.);
        let h = viewport.height().max(1.);
        let count = if weather == Weather::Thunder { 130 } else { 70 };
        for i in 0..count {
            let t = self.elapsed;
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
