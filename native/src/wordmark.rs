use eframe::egui::{self, Color32, Rect};

// Original 5×7 lettering for the title, drawn at an integer scale.
pub fn show(ui: &mut egui::Ui) {
    let letters = [
        [30, 17, 17, 30, 20, 18, 17],
        [17, 17, 17, 17, 17, 17, 14],
        [15, 16, 16, 14, 1, 1, 30],
        [31, 4, 4, 4, 4, 4, 4],
        [15, 16, 16, 16, 16, 16, 15],
        [30, 17, 17, 30, 20, 18, 17],
        [14, 17, 17, 31, 17, 17, 17],
        [31, 16, 16, 30, 16, 16, 16],
        [31, 4, 4, 4, 4, 4, 4],
    ];
    let size = (ui.available_width() / 53.).floor().clamp(2., 5.);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(53. * size, 7. * size + 4.), egui::Sense::hover());
    for (letter, rows) in letters.iter().enumerate() {
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) == 0 {
                    continue;
                }
                let corner =
                    rect.min + egui::vec2((letter * 6 + col) as f32 * size, row as f32 * size);
                let cell = Rect::from_min_size(corner, egui::Vec2::splat(size));
                ui.painter().rect_filled(
                    cell.translate(egui::vec2(0., 3.)),
                    0.,
                    Color32::from_rgb(112, 78, 44),
                );
                let cream = if row < 2 {
                    Color32::from_rgb(255, 240, 195)
                } else {
                    Color32::from_rgb(231, 203, 151)
                };
                ui.painter().rect_filled(cell, 0., cream);
            }
        }
    }
}
