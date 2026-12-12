//! Copper Lake. Bake the still pixel art once. Ripples, smoke, embers and
//! drifting clouds are a few small quads, independent of world streaming.
use eframe::egui::{self, Color32 as C, ColorImage, Rect, TextureHandle, pos2, vec2};

const W: usize = 640;
const H: usize = 320;
fn rgb(hex: u32) -> C {
    C::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn noise(x: i32, y: i32) -> i32 {
    let n = (x as u32).wrapping_mul(0x7feb352d) ^ (y as u32).wrapping_mul(0x846ca68b);
    let n = (n ^ (n >> 16)).wrapping_mul(0x9e3779b9);
    ((n ^ (n >> 15)) & 65535) as i32
}
fn blend(a: C, b: C, t: f32) -> C {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0., 1.)) as u8;
    C::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}
struct Art(ColorImage);
impl Art {
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32, c: C) {
        for j in y.max(0)..(y + h).min(H as i32) {
            for i in x.max(0)..(x + w).min(W as i32) {
                self.0[(i as usize, j as usize)] = c;
            }
        }
    }
    fn pine(&mut self, x: i32, y: i32, h: i32, c: C) {
        self.block(x - h / 44, y - h, 1 + h / 22, h, c);
        for i in 0..h * 9 / 10 {
            let tier = (h / 6).max(1);
            let w = i / 9 + (i % tier) * 2 / 3 + noise(x, i) % 2;
            self.block(x - w, y - h + i, w * 2 + 1, 2, c);
        }
    }
}
fn landscape() -> ColorImage {
    let mut a = Art(ColorImage::new([W, H], C::BLACK));
    for y in 0_i32..190 {
        let sky = if y < 102 {
            blend(rgb(0x202748), rgb(0xb56880), y as f32 / 102.)
        } else {
            blend(rgb(0xb56880), rgb(0xffbd74), (y - 102) as f32 / 65.)
        };
        for x in 0..W as i32 {
            let d = ((x - 476).pow(2) + (y - 134).pow(2)) as f32;
            let c = blend(sky, rgb(0xffbc68), 0.83 * (-d / 4200.).exp());
            a.block(
                x,
                y,
                1,
                1,
                if y < 89 && noise(x, y) % 593 == 1 {
                    blend(c, C::WHITE, 0.6)
                } else {
                    c
                },
            );
        }
    }
    a.block(462, 120, 28, 28, rgb(0xffeda0));
    for i in 0..60 {
        let x = noise(i, 7) % 640;
        let y = 82 + noise(i, 11) % 67;
        a.block(
            x,
            y,
            7 + noise(i, 9) % 44,
            1 + noise(i, 3) % 3,
            blend(a.0[(x as usize, y as usize)], rgb(0xffca95), 0.35),
        );
    }
    for (layer, c) in [0xa65c72, 0x754964, 0x493954, 0x292e49]
        .into_iter()
        .enumerate()
    {
        let l = layer as i32;
        for x in (0..640).step_by(3) {
            let t = x as f32 * 0.023 + l as f32 * 4.;
            let ridge = 139
                + l * 13
                + (t.sin() * 13. + (t * 2.8).cos() * 5. + (t * 6.4).sin() * 2.) as i32
                + noise(x, l) % 3;
            let y = ridge + ((1. - ((x - 476) as f32 / 76.).abs()).max(0.) * 20.) as i32;
            a.block(x, y, 3, 190 - y, rgb(c));
            if l >= 2 && y < 189 {
                a.pine(x, y + 2, 4 + noise(x, l) % 10, rgb(c));
            }
        }
    }
    for y in 190..320 {
        for x in 0..640 {
            let ripple = noise(x / 9, y) % 7;
            let reflection = a.0[(x as usize, (378 - y + ripple.min(y - 190)) as usize)];
            let water = blend(reflection, rgb(0x182842), 0.21 + (y - 190) as f32 / 150.);
            let glint = (x - 476_i32).abs() < noise(y, 9) % 26 && noise(x / 8, y) % 5 == 0;
            a.block(
                x,
                y,
                1,
                1,
                if glint {
                    blend(water, rgb(0xffb762), 0.83)
                } else {
                    water
                },
            );
        }
    }
    for x in (0..640_i32).step_by(4) {
        let y = 184 + (x.min(639 - x) / 3) + noise(x / 12, 8) % 4;
        if y < 245 {
            a.block(x, y, 4, 10, rgb(0x1b2536));
            a.block(x, y + 10, 4, 3, rgb(0x45364e));
            if !(108..184).contains(&x) && noise(x, 2) % 3 == 0 {
                a.pine(x, y + 3, 14 + noise(x, 8) % 54, rgb(0x1b2536));
            }
        }
    }
    // Lantern keeper's cabin and dock.
    let timber = rgb(0x2a2031);
    a.block(118, 195, 56, 34, timber);
    for i in 0..10 {
        a.block(111 + 3 * i, 193 - 2 * i, 70 - 6 * i, 3, timber);
    }
    a.block(155, 174, 7, 18, timber);
    for x in [125, 153] {
        a.block(x, 202, 12, 12, rgb(0xffac53));
        a.block(x, 202, 12, 4, rgb(0xffde79));
        a.block(x + 5, 202, 2, 12, timber);
        a.block(x, 207, 12, 2, timber);
        for i in 0..16 {
            a.block(
                x + noise(i, x) % 8 - 4,
                231 + i * 2,
                3 + noise(x, i) % 9,
                1,
                blend(rgb(0xf39c52), rgb(0x252940), i as f32 / 16.),
            );
        }
    }
    a.block(165, 226, 52, 3, timber);
    for x in [177, 194, 211] {
        a.block(x, 223, 3, 13, timber);
    }
    for x in 0..640_i32 {
        let y = 252 + x.min(639 - x) / 4 + noise(x / 6, 2) % 6;
        a.block(x, y, 1, 320 - y, rgb(0x111b2c));
        if noise(x, 0) % 4 == 0 {
            a.block(x, y - noise(x, 1) % 10, 2, 15, rgb(0x111b2c));
        }
    }
    for (x, h) in [
        (22, 209),
        (60, 156),
        (89, 101),
        (531, 71),
        (569, 173),
        (615, 218),
    ] {
        a.pine(x, 287, h, rgb(0x111b2c));
    }
    a.0
}
#[derive(Default)]
pub struct Lake(Option<TextureHandle>);
impl Lake {
    pub fn paint(&mut self, ctx: &egui::Context) {
        let tex = self.0.get_or_insert_with(|| {
            ctx.load_texture("Copper Lake", landscape(), egui::TextureOptions::NEAREST)
        });
        let screen = ctx.screen_rect();
        let t = ctx.input(|i| i.time) as f32;
        let p = ctx.layer_painter(egui::LayerId::background());
        let unit = vec2(
            (screen.width() / 600.).max(screen.height() / 460.),
            screen.height() / 320.,
        );
        let origin = screen.center() - unit * vec2(320. + 14. * (t * 0.083).sin(), 160.);
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(origin + unit * vec2(x, y), unit * vec2(w, h))
        };
        p.image(
            tex.id(),
            rect(0., 0., 640., 320.),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            C::WHITE,
        );
        let dot = |x: f32, y: f32, w: f32, h: f32, c| {
            p.rect_filled(rect(x, y, w, h), 0., c);
        };
        for i in 0..18 {
            let x = (noise(i, 5) as f32 + t * (0.7 + (i % 3) as f32 * 0.4)) % 720. - 80.;
            let y = 43. + (noise(i, 8) % 78) as f32;
            dot(
                x,
                y,
                24. + (i % 6) as f32 * 8.,
                1.5,
                C::from_white_alpha(24),
            );
            dot(x + 8., y - 2., 12., 2., C::from_white_alpha(19));
        }
        for i in 0..10 {
            let age = (t * 0.14 + i as f32 * 0.1).fract();
            let w = 3. + 6. * age;
            dot(
                158. - w * 0.5 + age * 17. + (age * 9.).sin() * 2.,
                174. - age * 43.,
                w,
                w,
                C::from_white_alpha((55. * (1. - age)) as u8),
            );
        }
        for i in 0..84 {
            let u = t * 1.6 + i as f32 * 3.71;
            let x = 445. + (noise(i, 11) % 66) as f32 + 4. * u.sin();
            dot(
                x,
                191. + (noise(i, 6) % 84) as f32,
                2. + (noise(i, 7) % 10) as f32,
                1.,
                C::from_rgba_unmultiplied(255, 224, 154, (50. + 50. * u.cos()) as u8),
            );
        }
        for i in 0..42 {
            let u = t * 0.74 + i as f32 * 2.61;
            let x = (noise(i, 4) % 640) as f32 + 6. * u.sin();
            let y = 225. + (noise(i, 3) % 92) as f32 + 6. * (u * 1.6).cos();
            let alpha = (125. + 120. * (u * 2.).sin()) as u8;
            dot(
                x - 1.,
                y - 1.,
                4.,
                4.,
                C::from_rgba_unmultiplied(255, 175, 60, alpha / 6),
            );
            dot(
                x,
                y,
                1.7,
                1.7,
                C::from_rgba_unmultiplied(255, 230, 118, alpha),
            );
        }
    }
}
