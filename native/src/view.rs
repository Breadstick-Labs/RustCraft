//! The camera uses the same cell rectangle for drawing and targeting.
use crate::{
    explorer_art,
    panorama::rgb,
    terrain_art::{Backdrop, NAMES, Sky, TILE, Tile, hue},
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use rustcraft::expedition::{DAY_LENGTH, Expedition, HEIGHT, WIDTH};
use std::time::{Duration, Instant};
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
        let cell = (panel.width() / 96.)
            .clamp(4., 21.)
            .max(panel.height() / HEIGHT as f32);
        let cols = (panel.width() / cell).ceil() as usize;
        let rows = (panel.height() / cell).ceil() as usize;
        let left = (p.x as i32 - cols as i32 / 2).clamp(0, WIDTH.saturating_sub(cols) as i32);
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
    pub fn cell(&self) -> f32 {
        self.cell
    }
    pub fn target(&self, p: Pos2) -> (i32, i32) {
        let v = (p - self.panel.min) / self.cell;
        (
            self.left + v.x.floor() as i32,
            self.top + v.y.floor() as i32,
        )
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(
            self.panel.min + vec2(x - self.left as f32, y - self.top as f32) * self.cell,
            vec2(w, h) * self.cell,
        )
    }
}
#[derive(Default)]
pub struct View {
    texture: Option<egui::TextureHandle>,
    cached: Option<(u32, i32, i32, usize, usize)>,
    impact: Option<(Instant, i32, i32, Color32)>,
}
impl View {
    pub fn strike(&mut self, x: i32, y: i32, material: u8) {
        self.cached = None;
        self.impact = Some((Instant::now(), x, y, hue(material)));
    }
    fn raster(&mut self, ctx: &egui::Context, g: &Expedition, c: &Camera) {
        let key = (g.tick(), c.left, c.top, c.cols, c.rows);
        if self.cached == Some(key) {
            return;
        }
        self.cached = Some(key);
        let phase = (g.tick() % DAY_LENGTH) as f32 / DAY_LENGTH as f32;
        let day = (0.58 + 0.5 * (phase * std::f32::consts::TAU).sin()).clamp(0.08, 1.);
        let (w, h) = (c.cols.max(1) * TILE, c.rows.max(1) * TILE);
        let sky = Sky::new(w, h, phase);
        let mut image = egui::ColorImage::new([w, h], Color32::BLACK);
        for col in 0..c.cols {
            let x = c.left + col as i32;
            if x >= WIDTH as i32 {
                continue;
            }
            let ground = g.ground(x as usize);
            let back = Backdrop::new(x, c.top, c.rows, c.left, ground);
            for row in 0..c.rows {
                let y = c.top + row as i32;
                let i = y.clamp(0, HEIGHT as i32 - 1) as usize * WIDTH + x as usize;
                let kind = if (0..HEIGHT as i32).contains(&y) {
                    g.materials()[i]
                } else {
                    0
                };
                let exposed = y <= 0 || g.materials()[i - WIDTH] == 0;
                let tile = Tile {
                    kind,
                    x,
                    y,
                    tick: g.tick(),
                    heat: g.heat()[i],
                    grass: exposed && matches!(kind, 1 | 8) && (y - ground).abs() < 4,
                    exposed,
                    shade: -((y - ground).clamp(0, 70) / 5) as i16 - (31. * (1. - day)) as i16,
                };
                for v in 0..TILE {
                    let start = (row * TILE + v) * w + col * TILE;
                    for u in 0..TILE {
                        image.pixels[start + u] = if kind == 0 {
                            back.color(x, y, u, v, &sky)
                        } else {
                            tile.pixel(u, v)
                        };
                    }
                }
            }
        }
        if let Some(t) = &mut self.texture {
            t.set(image, egui::TextureOptions::NEAREST);
        } else {
            self.texture =
                Some(ctx.load_texture("Island tiles", image, egui::TextureOptions::NEAREST));
        }
    }
    pub fn draw(&mut self, ui: &mut egui::Ui, g: &Expedition, c: &Camera, aim: Option<(i32, i32)>) {
        self.raster(ui.ctx(), g, c);
        let p = ui.painter_at(c.panel);
        if let Some(t) = &self.texture {
            p.image(
                t.id(),
                Rect::from_min_size(c.panel.min, vec2(c.cols as f32, c.rows as f32) * c.cell),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let e = g.explorer();
        if e.rescue {
            p.rect_filled(
                c.rect(g.spawn_column() as f32 - 3., -8., 7., 0.3),
                0.,
                rgb(0xe5ba77),
            );
        }
        let active = self
            .impact
            .filter(|(at, _, _, _)| at.elapsed() < Duration::from_millis(230));
        explorer_art::draw(&p, c, e.x, e.y, e.facing, false, active.is_some());
        if let Some((at, x, y, color)) = active {
            let t = (at.elapsed().as_secs_f32() / 0.23).min(1.);
            for (dx, dy) in [(-1.7, -1.6), (1.1, -2.8), (1.9, -0.7), (-0.5, -2.2)] {
                p.rect_filled(
                    c.rect(
                        x as f32 + 0.5 + dx * t,
                        y as f32 + 0.5 + dy * t + 1.8 * t * t,
                        0.27,
                        0.27,
                    ),
                    0.,
                    color,
                );
            }
        }
        if let Some((x, y)) = aim {
            let reachable = g.can_reach(x, y);
            let tint = if reachable {
                rgb(0xffd586)
            } else {
                rgb(0xc78278)
            };
            let cell = c.rect(x as f32, y as f32, 1., 1.);
            p.rect_stroke(
                cell.expand(1.),
                0.,
                Stroke::new(1.0_f32, rgb(0x273039)),
                StrokeKind::Outside,
            );
            p.rect_stroke(cell, 0., Stroke::new(1.5_f32, tint), StrokeKind::Outside);
            if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
                let kind = g.materials()[y as usize * WIDTH + x as usize];
                if kind != 0 && reachable {
                    p.text(
                        cell.right_top() + vec2(7., -2.),
                        egui::Align2::LEFT_BOTTOM,
                        NAMES[kind as usize],
                        egui::FontId::monospace(11.),
                        rgb(0xffe5bd),
                    );
                }
            }
        }
    }
}
