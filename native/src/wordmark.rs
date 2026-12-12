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
    let size = (ui.available_width() / 53.).floor().clamp(2., 11.);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(53. * size, 8. * size + 6.), egui::Sense::hover());
    for pass in 0..3 {
        for (letter, rows) in letters.iter().enumerate() {
            for (row, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) == 0 {
                        continue;
                    }
                    let corner =
                        rect.min + egui::vec2((letter * 6 + col) as f32 * size, row as f32 * size);
                    let cell = Rect::from_min_size(corner, egui::Vec2::splat(size));
                    let p = ui.painter();
                    match pass {
                        0 => {
                            p.rect_filled(
                                cell.expand(3.).translate(egui::vec2(0., size * 0.6)),
                                0.,
                                Color32::from_rgb(32, 22, 41),
                            );
                        }
                        1 => {
                            p.rect_filled(
                                cell.translate(egui::vec2(0., size * 0.55)),
                                0.,
                                Color32::from_rgb(146, 66, 43),
                            );
                        }
                        _ => {
                            let c = match row {
                                0..=1 => [255, 247, 209],
                                2..=4 => [255, 221, 156],
                                _ => [249, 178, 101],
                            };
                            p.rect_filled(cell, 0., Color32::from_rgb(c[0], c[1], c[2]));
                            if row == 0 || rows[row - 1] & (16 >> col) == 0 {
                                p.rect_filled(
                                    Rect::from_min_size(cell.min, egui::vec2(size, 2.)),
                                    0.,
                                    Color32::WHITE,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
