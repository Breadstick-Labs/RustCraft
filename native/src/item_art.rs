//! Original small-scale inventory drawings. All geometry is expressed in a
//! 16-pixel square so the hotbar, inventory and crafting screens share the art.
use eframe::egui::{self, Color32, Painter, Rect, Stroke};
use rustcraft_survival::{Stack, item};

type Rgb = [u8; 3];
const WOOD: Rgb = [144, 96, 56];
const STEEL: Rgb = [186, 201, 202];
const GOLD: Rgb = [239, 192, 71];
const DIAMOND: Rgb = [83, 205, 190];
const INK: Rgb = [38, 46, 48];
const WHITE: Rgb = [231, 231, 208];
pub(crate) const DYES: [Rgb; 16] = [
    [225, 221, 207],
    [218, 124, 46],
    [187, 89, 176],
    [101, 166, 202],
    [222, 195, 77],
    [123, 174, 61],
    [217, 137, 153],
    [77, 80, 79],
    [153, 158, 151],
    [55, 133, 139],
    [133, 83, 165],
    [63, 91, 150],
    [119, 87, 61],
    [83, 114, 54],
    [165, 67, 55],
    [49, 50, 48],
];
fn shade(v: Rgb, n: u8) -> Rgb {
    v.map(|c| (u16::from(c) * u16::from(n) / 255) as u8)
}
fn color([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}
struct Canvas<'a> {
    p: &'a Painter,
    r: Rect,
}
impl Canvas<'_> {
    fn at(&self, [x, y]: [f32; 2]) -> egui::Pos2 {
        self.r.min + egui::vec2(x * self.r.width() / 16., y * self.r.height() / 16.)
    }
    fn poly(&self, points: &[[f32; 2]], c: Rgb) {
        self.p.add(egui::Shape::convex_polygon(
            points.iter().map(|p| self.at(*p)).collect(),
            color(c),
            Stroke::NONE,
        ));
    }
    fn line(&self, a: [f32; 2], b: [f32; 2], width: f32, c: Rgb) {
        self.p.line_segment(
            [self.at(a), self.at(b)],
            Stroke::new(width * self.r.width() / 16., color(c)),
        );
    }
    fn rect(&self, a: [f32; 2], b: [f32; 2], c: Rgb) {
        self.p
            .rect_filled(Rect::from_two_pos(self.at(a), self.at(b)), 0., color(c));
    }
    fn gem(&self, c: Rgb) {
        self.poly(
            &[
                [2., 6.],
                [5., 3.],
                [12., 3.],
                [15., 6.],
                [9., 14.],
                [7., 14.],
            ],
            shade(c, 180),
        );
        self.poly(&[[2., 6.], [5., 3.], [12., 3.], [15., 6.]], c);
        self.poly(&[[6., 7.], [11., 7.], [8., 13.]], c);
        self.line([5., 5.], [10., 5.], 1., WHITE);
    }
    fn bowl(&self, c: Rgb) {
        self.poly(
            &[
                [1., 7.],
                [15., 7.],
                [13., 12.],
                [10., 14.],
                [6., 14.],
                [3., 12.],
            ],
            WOOD,
        );
        self.poly(
            &[
                [2., 7.],
                [5., 5.],
                [12., 5.],
                [15., 7.],
                [12., 9.],
                [5., 9.],
            ],
            c,
        );
        self.line([3., 10.], [6., 12.], 1., [191, 135, 75]);
    }
}
fn block_color(id: u16, meta: u64) -> Rgb {
    match id {
        2 | 6 | 18 | 31 | 59 | 81 | 83 | 103..=106 | 111 => [89, 145, 69],
        3 | 17 | 25 | 54 | 58 | 60 | 64 | 72 | 84 | 85 | 96 | 107 => WOOD,
        5 | 47 | 53 | 65 | 86 | 91 => [189, 143, 85],
        7 | 49 | 119 | 122 => [68, 58, 78],
        8 | 9 => [65, 140, 186],
        10 | 11 | 51 => [237, 115, 41],
        12 | 24 | 121 => [217, 198, 141],
        14 | 41 | 50 | 89 => GOLD,
        15 | 42 => STEEL,
        20 | 79 | 102 => [149, 202, 211],
        21 | 22 => [69, 102, 168],
        35 => DYES[(meta as usize) & 15],
        37 => GOLD,
        38 | 46 | 55 | 73 | 74 | 76 | 93 | 94 => [188, 67, 53],
        45 | 108 => [177, 95, 72],
        56 | 57 => DIAMOND,
        78 | 80 => WHITE,
        87 | 112..=115 => [127, 65, 70],
        90 => [144, 76, 183],
        _ => [138, 144, 136],
    }
}
fn block(c: &Canvas<'_>, s: Stack) {
    let rgb = block_color(s.id, s.meta);
    c.poly(&[[1., 5.], [8., 1.], [15., 5.], [8., 9.]], rgb);
    let side = if s.id == 2 { WOOD } else { rgb };
    c.poly(
        &[[1., 5.], [8., 9.], [8., 15.], [1., 11.]],
        shade(side, 202),
    );
    c.poly(
        &[[8., 9.], [15., 5.], [15., 11.], [8., 15.]],
        shade(side, 151),
    );
    match s.id {
        5 | 17 | 45 | 47 | 53 | 58 | 98 | 108 | 109 | 112..=114 => {
            c.line([2., 8.], [7., 11.], 0.7, shade(rgb, 145));
            c.line([10., 11.], [14., 9.], 0.7, shade(rgb, 115));
        }
        14..=16 | 21 | 56 | 73 | 74 => {
            c.rect([3., 8.], [5., 10.], rgb);
            c.rect([10., 10.], [12., 12.], rgb);
        }
        2 => {
            c.line([1., 5.5], [8., 9.5], 1.4, shade(rgb, 210));
            c.line([8., 9.5], [15., 5.5], 1.4, shade(rgb, 170));
        }
        _ => {}
    }
}
enum Tool {
    Pick,
    Axe,
    Shovel,
    Sword,
    Hoe,
}
fn tool(id: u16) -> Option<(Tool, Rgb)> {
    use Tool::*;
    let material = match id {
        268..=271 | 290 => WOOD,
        272..=275 | 291 => [138, 148, 143],
        276..=279 | 293 => DIAMOND,
        283..=286 | 294 => GOLD,
        _ => STEEL,
    };
    let shape = match id {
        256 | 269 | 273 | 277 | 284 => Shovel,
        257 | 270 | 274 | 278 | 285 => Pick,
        258 | 271 | 275 | 279 | 286 => Axe,
        267 | 268 | 272 | 276 | 283 => Sword,
        290..=294 => Hoe,
        _ => return None,
    };
    Some((shape, material))
}
fn draw_tool(c: &Canvas<'_>, t: Tool, rgb: Rgb) {
    c.line([2., 14.], [11., 5.], 2.7, shade(WOOD, 145));
    c.line([3., 13.], [11., 5.], 1.4, WOOD);
    match t {
        Tool::Pick => {
            c.poly(
                &[
                    [3., 2.],
                    [9., 2.],
                    [13., 5.],
                    [15., 10.],
                    [14., 12.],
                    [11., 7.],
                    [7., 4.],
                    [3., 4.],
                ],
                rgb,
            );
        }
        Tool::Axe => c.poly(
            &[
                [7., 3.],
                [10., 1.],
                [14., 3.],
                [15., 7.],
                [12., 9.],
                [8., 7.],
                [9., 5.],
            ],
            rgb,
        ),
        Tool::Shovel => c.poly(
            &[
                [9., 3.],
                [13., 1.],
                [15., 2.],
                [14., 6.],
                [11., 9.],
                [8., 7.],
            ],
            rgb,
        ),
        Tool::Sword => {
            c.poly(&[[6., 9.], [13., 2.], [15., 1.], [14., 5.], [8., 11.]], rgb);
            c.line([4., 8.], [9., 13.], 1.6, shade(rgb, 190));
        }
        Tool::Hoe => {
            c.line([6., 2.], [12., 4.], 2.5, rgb);
            c.line([12., 4.], [13., 7.], 2., rgb);
        }
    }
}
pub fn icon(p: &Painter, r: Rect, s: Stack) {
    let c = Canvas { p, r };
    let id = s.id;
    if id < 256 {
        block(&c, s);
        return;
    }
    if let Some((t, col)) = tool(id) {
        draw_tool(&c, t, col);
        return;
    }
    match id {
        261 | 346 => {
            c.line([2., 14.], [6., 6.], 1.6, WOOD);
            c.line([6., 6.], [14., 2.], 1.8, WOOD);
            c.line([2., 14.], [14., 2.], 0.55, WHITE);
        }
        262 | 280 | 352 | 369 => {
            let col = match id {
                352 => WHITE,
                369 => GOLD,
                _ => WOOD,
            };
            c.line([3., 14.], [13., 3.], 2.4, col);
            if id == 262 {
                c.poly(&[[10., 3.], [15., 1.], [13., 6.]], STEEL);
                c.line([2., 10.], [5., 13.], 1.5, WHITE);
            }
        }
        263 | 264 | 318 | 331 | 348 | 351 | 362 | 368 | 370 | 377 | 378 | 381 => {
            let col = match id {
                263 => INK,
                264 => DIAMOND,
                331 => [192, 53, 45],
                348 | 377 => GOLD,
                351 => DYES[15 - (s.meta as usize & 15)],
                368 | 381 => [62, 173, 147],
                370 => WHITE,
                378 => [167, 85, 55],
                _ => STEEL,
            };
            c.gem(col);
            if id == 381 {
                c.rect([7., 5.], [9., 11.], INK);
            }
        }
        265 | 266 | 336 | 405 => {
            let col = if id == 265 {
                STEEL
            } else if id == 266 {
                GOLD
            } else {
                [177, 96, 75]
            };
            c.poly(
                &[
                    [1., 9.],
                    [8., 4.],
                    [14., 5.],
                    [15., 8.],
                    [8., 13.],
                    [2., 12.],
                ],
                shade(col, 180),
            );
            c.poly(&[[2., 8.], [8., 4.], [14., 5.], [8., 10.]], col);
        }
        281 | 282 => c.bowl(if id == 282 {
            [193, 124, 63]
        } else {
            shade(WOOD, 145)
        }),
        325..=327 | 335 => {
            c.poly(&[[2., 4.], [14., 4.], [12., 14.], [5., 14.]], STEEL);
            c.rect(
                [4., 4.],
                [12., 6.],
                match id {
                    326 => [67, 155, 199],
                    327 => [240, 122, 42],
                    335 => WHITE,
                    _ => INK,
                },
            );
        }
        373 | 374 | 384 => {
            c.rect([6., 2.], [10., 7.], STEEL);
            c.rect([6., 1.], [10., 3.], WOOD);
            c.poly(
                &[
                    [6., 6.],
                    [10., 6.],
                    [14., 10.],
                    [13., 14.],
                    [3., 14.],
                    [2., 10.],
                ],
                STEEL,
            );
            c.rect(
                [4., 10.],
                [12., 13.],
                if id == 374 {
                    [110, 149, 157]
                } else {
                    DYES[((s.meta + 2) % 16) as usize]
                },
            );
        }
        298..=317 => {
            let col = [WOOD, STEEL, STEEL, DIAMOND, GOLD][usize::from((id - 298) / 4)];
            match (id - 298) % 4 {
                0 => {
                    c.poly(
                        &[
                            [2., 11.],
                            [2., 6.],
                            [5., 3.],
                            [12., 3.],
                            [14., 6.],
                            [14., 11.],
                            [11., 11.],
                            [11., 8.],
                            [5., 8.],
                            [5., 11.],
                        ],
                        col,
                    );
                }
                1 => {
                    c.poly(
                        &[
                            [1., 5.],
                            [4., 2.],
                            [7., 4.],
                            [9., 4.],
                            [12., 2.],
                            [15., 5.],
                            [13., 9.],
                            [11., 8.],
                            [11., 14.],
                            [5., 14.],
                            [5., 8.],
                            [3., 9.],
                        ],
                        col,
                    );
                }
                2 => {
                    c.rect([3., 2.], [13., 7.], col);
                    c.rect([3., 6.], [7., 14.], col);
                    c.rect([9., 6.], [13., 14.], col);
                }
                _ => {
                    c.rect([3., 7.], [7., 13.], col);
                    c.rect([9., 7.], [13., 13.], col);
                    c.rect([1., 11.], [7., 14.], col);
                    c.rect([9., 11.], [15., 14.], col);
                }
            }
        }
        260 | 297 | 319 | 320 | 322 | 349 | 350 | 357 | 360 | 363..=367 | 375 | 382 => {
            let col = match id {
                260 | 319 | 360 | 363 | 375 => [191, 75, 60],
                322 | 382 => GOLD,
                349 | 350 => [88, 158, 174],
                _ => [192, 133, 70],
            };
            c.poly(
                &[
                    [2., 7.],
                    [5., 4.],
                    [12., 3.],
                    [15., 6.],
                    [13., 11.],
                    [8., 14.],
                    [3., 12.],
                ],
                col,
            );
            c.line([4., 7.], [8., 5.], 1., shade(WHITE, 218));
            if matches!(id, 260 | 322) {
                c.line([9., 4.], [11., 1.], 1.6, WOOD);
            }
        }
        339 | 340 | 358 => {
            let col = if id == 340 { WOOD } else { WHITE };
            c.poly(&[[2., 4.], [12., 2.], [15., 12.], [5., 15.]], col);
            c.line([6., 7.], [11., 6.], 1., [126, 131, 106]);
            c.line([7., 10.], [12., 9.], 1., [126, 131, 106]);
        }
        345 | 347 | 2256..=2266 => {
            let col = if id == 347 { GOLD } else { STEEL };
            c.p.circle_filled(
                c.at([8., 8.]),
                r.width() * 0.39,
                color(if id > 2000 { INK } else { col }),
            );
            c.p.circle_filled(
                c.at([8., 8.]),
                r.width() * 0.19,
                color(if id > 2000 {
                    DYES[(id % 16) as usize]
                } else {
                    shade(col, 120)
                }),
            );
            if id < 2000 {
                c.line([5., 11.], [11., 5.], 1.4, [224, 80, 63]);
            }
        }
        295 | 296 | 338 | 353 | 361 | 372 => {
            let col = if id == 372 {
                [163, 63, 67]
            } else if id == 353 {
                WHITE
            } else {
                [145, 169, 69]
            };
            for i in 0..3 {
                let x = 4. + 3. * i as f32;
                c.line([x, 14.], [x + 2., 3. + i as f32], 1.4, col);
                c.line([x + 1., 8.], [x - 1., 6.], 1.7, col);
            }
        }
        259 | 359 => {
            c.line([3., 14.], [12., 4.], 2.5, STEEL);
            c.line([5., 12.], [3., 6.], 2., STEEL);
            c.line([3., 6.], [6., 3.], 2., STEEL);
            if id == 359 {
                c.line([12., 4.], [13., 1.], 1.6, WHITE);
                c.line([7., 10.], [12., 13.], 2., WOOD);
            }
        }
        287 => {
            for (a, b) in [
                ([2., 11.], [4., 6.]),
                ([4., 6.], [11., 4.]),
                ([11., 4.], [14., 8.]),
                ([14., 8.], [10., 12.]),
                ([10., 12.], [5., 11.]),
                ([5., 11.], [7., 7.]),
                ([7., 7.], [11., 8.]),
            ] {
                c.line(a, b, 1.6, WHITE);
            }
        }
        288 => {
            c.poly(
                &[
                    [2., 13.],
                    [5., 6.],
                    [11., 2.],
                    [14., 2.],
                    [12., 8.],
                    [6., 12.],
                ],
                WHITE,
            );
            c.line([2., 14.], [12., 4.], 1., STEEL);
        }
        289 | 332 | 337 | 341 | 344 | 371 | 376 => {
            let rgb = match id {
                289 => [87, 92, 87],
                332 => [207, 231, 234],
                337 => [158, 170, 167],
                341 => [108, 183, 82],
                344 => [232, 218, 174],
                371 => GOLD,
                _ => [147, 67, 72],
            };
            c.poly(
                &[
                    [3., 9.],
                    [5., 5.],
                    [8., 2.],
                    [11., 4.],
                    [14., 9.],
                    [12., 13.],
                    [5., 14.],
                ],
                rgb,
            );
            c.rect([6., 6.], [8., 7.5], WHITE);
        }
        321 | 323 | 324 | 330 => {
            let rgb = if id == 330 { STEEL } else { WOOD };
            c.rect([3., 2.], [13., if id == 323 { 10. } else { 14. }], rgb);
            if id == 323 {
                c.rect([7., 9.], [9., 15.], shade(WOOD, 160));
                c.line([4., 5.], [12., 5.], 0.8, INK);
            } else if id == 321 {
                c.rect([4., 4.], [12., 12.], [108, 152, 169]);
                c.poly(
                    &[[4., 12.], [7., 7.], [10., 10.], [12., 8.], [12., 12.]],
                    [95, 128, 81],
                );
            } else {
                c.rect([5., 4.], [11., 7.], shade(rgb, 160));
                c.rect([10., 9.], [12., 10.], GOLD);
            }
        }
        328 | 342 | 343 | 333 => {
            let col = if id == 333 { WOOD } else { STEEL };
            c.poly(&[[1., 6.], [15., 6.], [13., 11.], [4., 12.]], col);
            if id != 333 {
                c.rect([4., 12.], [6., 14.], INK);
                c.rect([11., 11.], [13., 13.], INK);
            }
            if id == 342 || id == 343 {
                c.rect(
                    [4., 3.],
                    [12., 7.],
                    if id == 342 { WOOD } else { [96, 104, 102] },
                );
            }
        }
        329 | 334 => {
            c.poly(
                &[
                    [2., 4.],
                    [6., 3.],
                    [9., 6.],
                    [14., 4.],
                    [14., 8.],
                    [11., 11.],
                    [10., 14.],
                    [6., 11.],
                    [3., 12.],
                    [2., 9.],
                ],
                WOOD,
            );
            if id == 329 {
                c.line([4., 6.], [11., 8.], 1.4, [220, 160, 93]);
            }
        }
        354 | 355 | 356 | 379 | 380 => {
            let (rgb, top) = match id {
                354 => (WOOD, WHITE),
                355 => (WOOD, [179, 60, 55]),
                356 => (STEEL, [168, 51, 46]),
                379 => ([106, 114, 111], GOLD),
                _ => ([87, 98, 102], INK),
            };
            c.poly(
                &[[1., 7.], [13., 4.], [15., 8.], [13., 13.], [4., 14.]],
                rgb,
            );
            c.poly(&[[1., 7.], [11., 3.], [15., 6.], [5., 10.]], top);
            if id == 379 {
                c.line([8., 10.], [8., 2.], 2., GOLD);
            }
            if id == 354 {
                c.rect([5., 6.], [6.5, 7.5], [199, 61, 54]);
            }
        }
        _ => {
            let n = item(id).map_or("?", |i| i.name);
            let initials: String = n
                .split_whitespace()
                .take(2)
                .filter_map(|word| word.chars().next())
                .collect();
            c.p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                initials,
                egui::FontId::monospace(0.52 * r.height()),
                color(WHITE),
            );
        }
    }
}
