//! Original, hand-composed 384 by 216 pixel panorama of the Copper Ridge mine.
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, Ui, pos2, vec2};

const W: usize = 384;
const H: usize = 216;

pub(crate) fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

struct Canvas(ColorImage);
impl Canvas {
    fn pixel(&mut self, x: i32, y: i32, c: u32) {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.0.pixels[y as usize * W + x as usize] = rgb(c);
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y..y + h {
            for i in x..x + w {
                self.pixel(i, j, c);
            }
        }
    }
    fn line(&mut self, from: (i32, i32), to: (i32, i32), width: i32, c: u32) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let n = dx.abs().max(dy.abs()).max(1);
        for i in 0..=n {
            self.rect(from.0 + i * dx / n, from.1 + i * dy / n, width, width, c);
        }
    }
    fn ridge(&mut self, points: &[(i32, i32)], color: u32) {
        for ab in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (ab[0], ab[1]);
            for x in x0..x1 {
                let y = y0 + (y1 - y0) * (x - x0) / (x1 - x0);
                self.rect(x, y, 1, H as i32 - y, color);
            }
        }
    }
    fn pine(&mut self, x: i32, base: i32, h: i32, shadow: u32, light: u32) {
        self.rect(x - 1, base - h, 2, h, shadow);
        for row in 1..h * 4 / 5 {
            let radius = (row / 4 - (row % 7) / 3).max(0);
            self.rect(x - radius, base - h + row, 2 * radius + 1, 1, shadow);
            self.rect(x - radius, base - h + row, radius / 2 + 1, 1, light);
        }
    }
}
fn landscape() -> ColorImage {
    let mut c = Canvas(ColorImage::new([W, H], Color32::BLACK));
    let bands = [
        0x405679, 0x586789, 0x776f8d, 0xa27e8d, 0xc89189, 0xe1a184, 0xefb57f, 0xf6c995,
    ];
    for y in 0..H as i32 {
        c.rect(0, y, W as i32, 1, bands[(y as usize / 14).min(7)]);
    }
    // A stepped rim and a narrow unbroken horizon give the sky the scale of a basin.
    for y in -19_i32..=19 {
        let w = ((19 * 19 - y * y) as f32).sqrt() as i32;
        c.rect(286 - w, 51 + y, w * 2 + 1, 1, 0xffdf9a);
    }
    for (x, y, w) in [
        (12, 30, 62),
        (86, 39, 40),
        (168, 17, 34),
        (249, 74, 78),
        (294, 33, 51),
        (325, 58, 68),
    ] {
        c.rect(x + 6, y - 2, w / 2, 2, 0xf5bca1);
        c.rect(x, y, w, 2, 0xffc99f);
        c.rect(x + 10, y + 2, w - 15, 1, 0xcf9692);
    }
    c.ridge(
        &[
            (0, 92),
            (34, 84),
            (57, 90),
            (96, 64),
            (132, 92),
            (160, 87),
            (200, 56),
            (232, 84),
            (268, 79),
            (283, 67),
            (319, 93),
            (350, 80),
            (384, 84),
        ],
        0x887b8d,
    );
    c.ridge(
        &[
            (0, 106),
            (41, 89),
            (66, 101),
            (116, 78),
            (145, 110),
            (183, 106),
            (206, 87),
            (229, 100),
            (254, 83),
            (292, 101),
            (348, 68),
            (384, 98),
        ],
        0x626d82,
    );
    c.ridge(
        &[
            (0, 122),
            (43, 101),
            (62, 109),
            (88, 104),
            (111, 115),
            (154, 94),
            (177, 113),
            (213, 103),
            (250, 115),
            (306, 88),
            (351, 111),
            (384, 92),
        ],
        0x455e71,
    );
    for x in (0..385).step_by(3) {
        let y = 123 + ((x as f32 * 0.05).sin() * 5.) as i32;
        c.pine(x, y, 7 + (x * 31 % 8), 0x375966, 0x496471);
    }
    c.ridge(
        &[
            (0, 126),
            (46, 120),
            (93, 128),
            (141, 119),
            (180, 126),
            (224, 124),
            (282, 116),
            (329, 119),
            (384, 123),
        ],
        0x38616b,
    );
    c.rect(0, 128, 384, 34, 0x758e91);
    for i in 0..120 {
        let (x, y) = ((i * 97 + 13) % 384, 128 + (i * 23) % 32);
        c.rect(
            x,
            y,
            3 + (i * 7 % 18),
            1,
            if x > 223 && x < 310 {
                0xe9bb8e
            } else {
                0x91a5a3
            },
        );
    }
    // A cutaway cliff supports the headframe, rail deck, and hanging lift.
    let banks: &[(i32, i32)] = &[
        (0, 157),
        (45, 148),
        (79, 154),
        (107, 166),
        (145, 174),
        (187, 160),
        (223, 153),
        (245, 140),
        (261, 140),
        (261, 125),
        (281, 125),
        (281, 115),
        (331, 115),
        (331, 123),
        (353, 123),
        (353, 109),
        (384, 109),
    ];
    for pair in banks.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        for x in x0..x1 {
            let top = y0 + (y1 - y0) * (x - x0) / (x1 - x0);
            for y in top..216 {
                let d = y - top;
                let h = (x / 4 * 97 + y / 2 * 31 + (x / 11) * 13).rem_euclid(37);
                let color = match d {
                    0..=1 => 0xa9ad74,
                    2..=4 => 0x667a64,
                    5..=8 => 0x795c54,
                    _ if (y + x / 11).rem_euclid(19) <= 1 => 0x9c705c,
                    _ if h < 3 && d < 35 => 0xc38969,
                    _ if h < 8 => 0x59535b,
                    _ if d < 30 => 0x79615f,
                    _ => 0x4c4d58,
                };
                c.pixel(x, y, color);
            }
        }
    }
    for (x, b, h) in [
        (31, 151, 26),
        (43, 150, 18),
        (76, 152, 17),
        (216, 155, 15),
        (236, 144, 18),
        (269, 125, 29),
        (342, 123, 21),
        (367, 109, 36),
        (378, 109, 27),
    ] {
        c.pine(x, b, h, 0x274b4e, 0x42675b);
    }
    // Timber hoist with copper roof, cross-bracing, a wheel and two lamp-lit landings.
    for (a, b) in [
        ((292, 115), (304, 69)),
        ((318, 115), (310, 69)),
        ((298, 97), (315, 111)),
        ((296, 111), (313, 91)),
    ] {
        c.line(a, b, 3, 0x483c43);
        c.line(a, b, 1, 0xaf7556);
    }
    c.rect(297, 85, 20, 3, 0xb57b53);
    c.rect(296, 82, 23, 2, 0x473d44);
    c.rect(301, 63, 14, 14, 0x59454a);
    c.rect(304, 66, 8, 7, 0x283c46);
    c.rect(306, 67, 3, 4, 0xffca77);
    c.rect(298, 62, 20, 3, 0x493e46);
    c.rect(301, 60, 14, 2, 0xbf7957);
    c.rect(304, 58, 9, 2, 0xe4a470);
    c.line((295, 69), (261, 93), 1, 0x483f47);
    c.line((295, 70), (261, 94), 1, 0xcb9071);
    c.rect(260, 92, 1, 12, 0x453f44);
    c.rect(255, 104, 11, 6, 0x573e3c);
    c.rect(256, 104, 8, 2, 0xd89863);
    c.rect(276, 113, 56, 3, 0x4e4244);
    c.rect(277, 112, 54, 1, 0xdca06d);
    for x in (278..331).step_by(7) {
        c.rect(x, 110, 1, 3, 0x654e49);
    }
    c.rect(320, 103, 13, 10, 0x895d4b);
    c.rect(318, 101, 17, 3, 0x434b50);
    c.rect(322, 106, 3, 4, 0xffbb6b);
    c.ridge(
        &[
            (0, 173),
            (28, 169),
            (59, 180),
            (89, 176),
            (124, 198),
            (169, 204),
            (218, 199),
            (261, 211),
            (320, 205),
            (356, 191),
            (384, 196),
        ],
        0x273e48,
    );
    for (x, b, h) in [
        (4, 182, 38),
        (17, 174, 29),
        (81, 181, 20),
        (360, 199, 25),
        (380, 201, 33),
    ] {
        c.pine(x, b, h, 0x233d45, 0x2b4851);
    }
    c.0
}

pub fn paint(ui: &Ui) {
    let id = egui::Id::new("copper-ridge-panorama");
    let texture = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let t =
                ui.ctx()
                    .load_texture("Copper Ridge", landscape(), egui::TextureOptions::NEAREST);
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            t
        });
    let rect = ui.max_rect();
    let scale = (rect.width() / W as f32).max(rect.height() / H as f32);
    let shown = rect.size() / scale;
    let offset = (vec2(W as f32, H as f32) - shown) * 0.5;
    let uv = Rect::from_min_max(
        pos2(offset.x / W as f32, offset.y / H as f32),
        pos2(
            (offset.x + shown.x) / W as f32,
            (offset.y + shown.y) / H as f32,
        ),
    );
    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
}

// A five-column chiseled alphabet with a stepped copper extrusion.
pub fn wordmark(ui: &mut Ui, width: f32) {
    let glyphs: [[u8; 7]; 9] = [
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
    let u = (width / 55.).floor().clamp(3., 9.);
    let (rect, _) = ui.allocate_exact_size(vec2(55. * u, 10. * u), egui::Sense::hover());
    let p = ui.painter();
    for (offset, tint) in [
        (vec2(u, u * 1.45), 0x202e34),
        (vec2(0., u * 0.88), 0xa45e40),
        (vec2(0., 0.), 0xffe6b3),
    ] {
        for (n, rows) in glyphs.iter().enumerate() {
            for (row, mask) in rows.iter().enumerate() {
                for col in 0..5 {
                    if mask & (16 >> col) != 0 {
                        let pt = rect.min + offset + vec2((n * 6 + col) as f32 * u, row as f32 * u);
                        let tint = if offset == egui::Vec2::ZERO && row >= 5 {
                            0xf4c78e
                        } else {
                            tint
                        };
                        p.rect_filled(
                            Rect::from_min_size(Pos2::new(pt.x.round(), pt.y.round()), vec2(u, u)),
                            0.,
                            rgb(tint),
                        );
                    }
                }
            }
        }
    }
}
