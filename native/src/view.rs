//! The camera maps the same cell rectangle to draw coordinates and cursor targets.
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use faultglass::expedition::{DAY_LENGTH, Expedition, HEIGHT, WIDTH};

pub const NAMES: [&str; 7] = ["Stone", "Clay", "Sand", "Gravel", "Ice", "Basalt", "Glass"];
const MATERIALS: [[u8; 3]; 11] = [
    [0, 0, 0],
    [119, 124, 122],
    [45, 132, 173],
    [225, 188, 115],
    [255, 110, 39],
    [182, 190, 202],
    [73, 70, 85],
    [161, 157, 144],
    [169, 98, 76],
    [168, 219, 234],
    [119, 181, 154],
];

fn color(rgb: [u8; 3], shade: i16) -> Color32 {
    let [r, g, b] = rgb.map(|c| (i16::from(c) + shade).clamp(0, 255) as u8);
    Color32::from_rgb(r, g, b)
}

pub fn item_color(slot: usize) -> Color32 {
    color(
        MATERIALS[faultglass::expedition::ITEM_MATERIALS[slot] as usize],
        0,
    )
}

pub struct Camera {
    panel: Rect,
    cell: f32,
    left: i32,
    top: i32,
    cols: usize,
    rows: usize,
}

impl Camera {
    pub fn follow(panel: Rect, game: &Expedition) -> Self {
        let p = game.explorer();
        let cell = (panel.width() / 136.0)
            .clamp(4.0, 13.0)
            .max(panel.height() / HEIGHT as f32);
        let cols = (panel.width() / cell).ceil() as usize;
        let rows = (panel.height() / cell).ceil() as usize;
        let left = (p.x as i32 - cols as i32 / 2).clamp(0, (WIDTH.saturating_sub(cols)) as i32);
        let top = (p.y as i32 - rows as i32 / 2).clamp(-32, (HEIGHT as i32 - rows as i32).max(-32));
        Self {
            panel,
            cell,
            left,
            top,
            cols,
            rows,
        }
    }
    pub fn target(&self, p: Pos2) -> (i32, i32) {
        let offset = (p - self.panel.min) / self.cell;
        (
            self.left + offset.x.floor() as i32,
            self.top + offset.y.floor() as i32,
        )
    }
    fn position(&self, x: f32, y: f32) -> Pos2 {
        self.panel.min + vec2(x - self.left as f32, y - self.top as f32) * self.cell
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.position(x, y), vec2(w, h) * self.cell)
    }
}

#[derive(Default)]
pub struct View {
    texture: Option<egui::TextureHandle>,
}

fn terrain_pixel(game: &Expedition, x: i32, y: i32, daylight: f32) -> Color32 {
    if !(0..WIDTH as i32).contains(&x) {
        return Color32::from_rgb(28, 38, 50);
    }
    let row = y.clamp(0, HEIGHT as i32 - 1) as usize;
    let i = row * WIDTH + x as usize;
    let kind = if y < 0 { 0 } else { game.materials()[i] };
    let ground = game.ground(x as usize);
    let grain = (((x * 3719) ^ (y * 7829) ^ ((x * y) * 13)) & 15) as i16;
    if kind == 0 {
        if y >= ground + 2 {
            return color([37, 41, 49], grain / 4 - ((y - ground) / 12).min(18) as i16);
        }
        let ridge = 45.0 + (x as f32 * 0.029).sin() * 8.0 + (x as f32 * 0.083).sin() * 3.0;
        let rgb = if y as f32 > ridge {
            [95, 132, 141]
        } else {
            [127, 178, 189]
        };
        return color(rgb, (daylight * 65.0) as i16 - 66 + (y / 8) as i16);
    }
    let depth = (y - ground).clamp(0, 70) / 5;
    let shade = if kind == 4 {
        grain * 2 - 10
    } else {
        grain - 8 - depth as i16 - (30.0 * (1.0 - daylight)) as i16
    };
    color(MATERIALS[kind as usize], shade)
}

impl View {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        game: &Expedition,
        camera: &Camera,
        aim: Option<(i32, i32)>,
    ) {
        let painter = ui.painter_at(camera.panel);
        let phase = (game.tick() % DAY_LENGTH) as f32 / DAY_LENGTH as f32;
        let sunlight = (0.49 + 0.55 * (phase * std::f32::consts::TAU).sin()).clamp(0.0, 1.0);
        let mut image =
            egui::ColorImage::new([camera.cols.max(1), camera.rows.max(1)], Color32::BLACK);
        for (idx, cell) in image.pixels.iter_mut().enumerate() {
            let x = camera.left + (idx % image.size[0]) as i32;
            let y = camera.top + (idx / image.size[0]) as i32;
            *cell = terrain_pixel(game, x, y, sunlight);
        }
        let texture = match self.texture.as_mut() {
            Some(texture) => {
                texture.set(image, egui::TextureOptions::NEAREST);
                texture
            }
            None => self.texture.insert(ui.ctx().load_texture(
                "island",
                image,
                egui::TextureOptions::NEAREST,
            )),
        };
        let extent = vec2(camera.cols as f32, camera.rows as f32) * camera.cell;
        painter.image(
            texture.id(),
            Rect::from_min_size(camera.panel.min, extent),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let p = game.explorer();
        if p.rescue {
            painter.rect_filled(
                camera.rect(game.spawn_column() as f32 - 3.0, -8.0, 7.0, 0.3),
                0.0,
                Color32::KHAKI,
            );
        }
        let dark = Color32::from_rgb(32, 39, 46);
        painter.rect_filled(camera.rect(p.x, p.y, 3.0, 6.0), 0.0, dark);
        painter.rect_filled(
            camera.rect(p.x, p.y, 3.0, 1.3),
            0.0,
            Color32::from_rgb(245, 179, 68),
        );
        painter.rect_filled(
            camera.rect(p.x + 0.5, p.y + 1.3, 2.0, 1.0),
            0.0,
            Color32::from_rgb(218, 160, 123),
        );
        painter.rect_filled(
            camera.rect(p.x + 0.3, p.y + 2.4, 2.4, 2.2),
            0.0,
            Color32::from_rgb(58, 150, 140),
        );
        let lamp_x = if p.facing > 0 { p.x + 2.25 } else { p.x };
        painter.rect_filled(
            camera.rect(lamp_x, p.y + 0.4, 0.75, 0.5),
            0.0,
            Color32::LIGHT_YELLOW,
        );
        if let Some((x, y)) = aim {
            let tint = if game.can_reach(x, y) {
                Color32::WHITE
            } else {
                Color32::from_rgb(227, 131, 111)
            };
            painter.rect_stroke(
                camera.rect(x as f32, y as f32, 1.0, 1.0),
                0.0,
                Stroke::new(2.0_f32, tint),
                StrokeKind::Outside,
            );
        }
    }
}

pub fn horizon(ui: &egui::Ui) {
    let rect = ui.max_rect();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, Color32::from_rgb(29, 56, 68));
    let unit = (rect.width() / 120.0).max(3.0);
    let sun = rect.min + rect.size() * vec2(0.76, 0.23);
    p.rect_filled(
        Rect::from_center_size(sun, Vec2::splat(unit * 7.0)),
        0.0,
        Color32::from_rgb(239, 190, 111),
    );
    for (layer, rgb) in [[67, 97, 104], [41, 71, 78], [26, 48, 55]]
        .into_iter()
        .enumerate()
    {
        for i in 0..=(rect.width() / unit).ceil() as usize {
            let x = i as f32;
            let y = rect.top()
                + rect.height() * (0.48 + 0.12 * layer as f32)
                + unit
                    * (5.0 * (x * 0.07 + layer as f32).sin()
                        + 2.0 * (x * 0.17 + layer as f32 * 2.0).cos())
                    .round();
            p.rect_filled(
                Rect::from_min_max(
                    pos2(rect.left() + x * unit, y),
                    pos2(rect.left() + (x + 1.0) * unit, rect.bottom()),
                ),
                0.0,
                color(rgb, 0),
            );
        }
    }
}
