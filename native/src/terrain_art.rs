//! A four-pixel tile atlas. Patterns use world coordinates so tiles stay fixed while panning.
use crate::panorama::rgb;
use eframe::egui::Color32;
pub const TILE: usize = 4;
pub const PALETTE: [u32; 11] = [
    0, 0x898488, 0x3187a4, 0xe6bd7c, 0xe96c36, 0xb6cbd0, 0x514f64, 0xac9b86, 0xb57557, 0x9bdce3,
    0x63bba8,
];
pub const NAMES: [&str; 11] = [
    "Air", "Stone", "Water", "Sand", "Lava", "Steam", "Basalt", "Gravel", "Clay", "Ice", "Glass",
];
pub fn tint(base: Color32, amount: i16) -> Color32 {
    let channel = |n: u8| (i16::from(n) + amount).clamp(0, 255) as u8;
    Color32::from_rgb(channel(base.r()), channel(base.g()), channel(base.b()))
}
pub fn hue(material: u8) -> Color32 {
    rgb(PALETTE[usize::from(material)])
}

pub struct Tile {
    pub kind: u8,
    pub x: i32,
    pub y: i32,
    pub tick: u32,
    pub heat: u8,
    pub grass: bool,
    pub exposed: bool,
    pub shade: i16,
}
impl Tile {
    pub fn pixel(&self, u: usize, v: usize) -> Color32 {
        let (u, v) = (u as i32, v as i32);
        let (x, y) = (self.x, self.y);
        let grain = (x * 59 + y * 29 + x * y * 5).rem_euclid(17);
        let a = (u + v * 3 + grain) % 9;
        let wave = (x * 3 + u + self.tick.wrapping_div(6) as i32).rem_euclid(12);
        let shade = match self.kind {
            1 => {
                if (u + 2 * v + grain / 3) % 13 == 2 {
                    -19
                } else if a == 1 {
                    12
                } else {
                    grain as i16 / 3 - 3
                }
            }
            2 => {
                if self.exposed && v == 0 {
                    39
                } else if wave < 4 && (v + y) % 3 == 0 {
                    14
                } else {
                    -3
                }
            }
            3 => {
                if a == 1 {
                    -17
                } else if a == 4 {
                    14
                } else {
                    1
                }
            }
            4 => {
                if (wave + v + y).rem_euclid(9) < 3 {
                    52
                } else if a < 2 {
                    -22
                } else {
                    4
                }
            }
            5 => {
                if a < 5 {
                    12
                } else {
                    -9
                }
            }
            6 => {
                if (x + u + y / 2).rem_euclid(8) == 0 {
                    -16
                } else if a == 3 {
                    13
                } else {
                    0
                }
            }
            7 => {
                if (u + grain) % 4 <= 1 && (v + y) % 3 <= 1 {
                    -18
                } else if a <= 1 {
                    18
                } else {
                    0
                }
            }
            8 => {
                if (v + grain / 6) % 4 == 1 {
                    -14
                } else if a == 1 {
                    11
                } else {
                    0
                }
            }
            9 | 10 => {
                if (u + v + grain / 4) % 7 <= 1 {
                    28
                } else if u == 3 && v == 3 {
                    -20
                } else {
                    0
                }
            }
            _ => 0,
        };
        if self.grass && v <= i32::from((u + x) % 3 == 0) {
            return tint(rgb(if v == 0 { 0xb5bd72 } else { 0x758957 }), self.shade);
        }
        let base = if self.kind == 1 && self.heat > 130 {
            rgb(0xb67a65)
        } else {
            hue(self.kind)
        };
        let edge = if self.exposed && v == 0 { 9 } else { 0 };
        tint(
            base,
            shade + edge + if self.kind == 4 { 0 } else { self.shade },
        )
    }
}

/// The background scrolls more slowly than the physical cells. Ridge heights are
/// framed in the outdoor viewport so a high plateau still has a visible horizon.
pub struct Sky {
    rows: Vec<Color32>,
    far: Color32,
    middle: Color32,
    forest: Color32,
    pine: Color32,
    snow: Color32,
    disc: (i32, i32, i32),
    moon: bool,
    clouds: Color32,
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
impl Sky {
    pub fn new(w: usize, h: usize, phase: f32) -> Self {
        let angle = phase * std::f32::consts::TAU;
        let height = angle.sin();
        let noon = height.max(0.);
        let night = (-height * 2.2).clamp(0., 1.);
        let tone = |dawn, day, dark| mix(mix(rgb(dawn), rgb(day), noon), rgb(dark), night);
        let top = tone(0x7883a4, 0x75aabf, 0x172538);
        let rim = tone(0xf9c090, 0xd9e4c8, 0x4c536c);
        let rows = (0..h)
            .map(|y| mix(top, rim, (y as f32 / (h as f32 * 0.48)).clamp(0., 1.)))
            .collect();
        let orbit = if height >= 0. {
            phase * 2.
        } else {
            (phase - 0.5) * 2.
        };
        let disc = (
            (w as f32 * (0.78 - 0.60 * orbit)) as i32,
            (h as f32 * (0.20 - 0.12 * height.abs())) as i32,
            (w as i32 / 32).clamp(5, 14),
        );
        Self {
            rows,
            far: tone(0xac94a0, 0x9db2b1, 0x55536c),
            middle: tone(0x7a8093, 0x768f98, 0x3f4b62),
            forest: tone(0x526f79, 0x54777c, 0x283f4e),
            pine: tone(0x496a70, 0x486d6a, 0x223c45),
            snow: tone(0xe8c0ad, 0xd4dfd1, 0x6f7286),
            clouds: tone(0xfdd5b3, 0xeaf1dc, 0x61687b),
            disc,
            moon: height < 0.,
        }
    }
}
pub struct Backdrop {
    far: i32,
    mid: i32,
    near: i32,
    top: i32,
    height: i32,
    left: i32,
    ground: i32,
}
impl Backdrop {
    pub fn new(x: i32, top: i32, rows: usize, left: i32, ground: i32) -> Self {
        let h = (rows * TILE) as f32;
        let q = x as f32 - (left as f32) * 0.65;
        let far = (h * (0.32 + 0.07 * (q * 0.095).sin() + 0.028 * (q * 0.227).sin())) as i32;
        let mid = (h * (0.41 + 0.045 * (q * 0.13 + 1.7).cos() + 0.057 * (q * 0.055).sin())) as i32;
        let near = (h * (0.56 + 0.045 * (q * 0.113).sin() + 0.06 * (q * 0.058 + 1.3).cos())) as i32;
        Self {
            far,
            mid,
            near,
            top,
            height: h as i32,
            left,
            ground,
        }
    }
    pub fn color(&self, x: i32, y: i32, u: usize, v: usize, sky: &Sky) -> Color32 {
        let (u, v) = (u as i32, v as i32);
        let sy = (y - self.top) * TILE as i32 + v;
        let sx = (x - self.left) * TILE as i32 + u;
        if y >= self.ground + 2 {
            let rock = if (y + x / 11).rem_euclid(16) < 2 {
                0x464552
            } else {
                0x373c49
            };
            return tint(rgb(rock), -((y - self.ground) / 8).clamp(0, 19) as i16);
        }
        // Clusters of tapered spruce sit on the nearest ridge with gaps of open sky.
        let forest_x = (x * 4 + u) - (self.left * 2);
        let stand = forest_x.div_euclid(19);
        let dx = (forest_x.rem_euclid(19) - (6 + (stand * 13).rem_euclid(7))).abs();
        let tree_h = 11 + (stand * 17).rem_euclid(18);
        let crown = sy - (self.near - tree_h);
        if stand.rem_euclid(5) != 0 && crown >= 0 && crown < tree_h {
            let branch = (crown / 4 - (crown % 6) / 3).max(0);
            if (crown < tree_h - 4 && dx <= branch) || dx == 0 {
                return sky.pine;
            }
        }
        if sy >= self.near {
            return tint(sky.forest, ((sy - self.near) / 6).min(5) as i16);
        }
        if sy >= self.mid {
            return sky.middle;
        }
        if sy >= self.far {
            return if self.far < self.height / 3 && sy - self.far < 2 + (x * 7).rem_euclid(4) {
                sky.snow
            } else {
                sky.far
            };
        }
        let (cx, cy, r) = sky.disc;
        let (dx, dy) = (sx - cx, sy - cy);
        if dx * dx + dy * dy <= r * r
            && (!sky.moon
                || (dx - r / 2) * (dx - r / 2) + (dy + r / 3) * (dy + r / 3) > r * r * 3 / 5)
        {
            return rgb(if sky.moon { 0xc6d8de } else { 0xffe4a0 });
        }
        let cloud_x = (sx + self.left.div_euclid(3)).rem_euclid(141);
        let cloud_y = (sy + (sx + self.left / 3).div_euclid(141) * 9).rem_euclid(49);
        if !sky.moon
            && ((cloud_x < 41 && (cloud_y == 9 || cloud_y == 10))
                || ((9..30).contains(&cloud_x) && cloud_y == 8))
        {
            return sky.clouds;
        }
        if sky.moon && (x * 517 + y * 231).rem_euclid(89) == 17 && u == 1 && v == 1 {
            return rgb(0xdbd8b8);
        }
        sky.rows[sy.clamp(0, self.height - 1) as usize]
    }
}

pub fn target_material(g: &rustcraft::expedition::Expedition, x: i32, y: i32, place: bool) -> u8 {
    use rustcraft::expedition::{HEIGHT, ITEM_MATERIALS, WIDTH};
    if place {
        ITEM_MATERIALS[g.explorer().selected]
    } else if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
        g.materials()[y as usize * WIDTH + x as usize]
    } else {
        1
    }
}
