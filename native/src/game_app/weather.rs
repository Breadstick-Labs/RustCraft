use super::Desktop;
use crate::renderer::weather::Flash;
use eframe::egui::{self, Color32};

impl Desktop {
    pub(super) fn lightning(&self) -> Option<Flash> {
        Flash::at(self.life.environment.lightning, self.life.time)
    }

    pub(super) fn paint_weather(&mut self, painter: &egui::Painter, viewport: egui::Rect) {
        // The bolt can be seen through a window. Only an exposed player
        // gets the full-screen flash.
        if let Some(flash) = self.lightning()
            && self
                .life
                .environment
                .weather
                .precipitation(&mut self.world, self.player.feet)
                .is_some()
        {
            painter.rect_filled(viewport, 0., Color32::from_white_alpha(flash.alpha()));
        }
    }
}
