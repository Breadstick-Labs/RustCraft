//! One immutable 16-pixel sheet shared by inventory, hand and world sprites.
//! Each icon is rasterized only once. Silhouettes get one pixel of dark edging.
use super::*;

pub(super) fn origin(s: Stack) -> [u32; 2] {
    let tile = match s.id {
        351 => 160 + (s.meta as u32 & 15),
        373 => 176 + (s.meta as u32 & 15),
        2256..=2266 => 192 + u32::from(s.id - 2256),
        263 if s.meta & 1 != 0 => 203,
        256..=405 => u32::from(s.id - 256),
        _ => 255,
    };
    [(tile % 16) * 16, (tile / 16) * 16]
}
pub(super) fn sheet() -> &'static image::RgbaImage {
    static ATLAS: std::sync::OnceLock<image::RgbaImage> = std::sync::OnceLock::new();
    ATLAS.get_or_init(|| {
        let mut sheet = image::RgbaImage::new(256, 256);
        for def in rustcraft_survival::ITEMS.iter().filter(|i| i.id >= 256) {
            let variants = match def.id {
                351 | 373 => 16,
                263 => 2,
                _ => 1,
            };
            for meta in 0..variants {
                let s = Stack {
                    meta,
                    ..Stack::one(def.id)
                };
                let [ox, oy] = origin(s);
                let mut canvas = Sprite([[None; 16]; 16]);
                draw(&mut canvas, s);
                let bevel = tool(s.id).is_some();
                for j in 0..16 {
                    for i in 0..16 {
                        let pixel = canvas.0[j][i].or_else(|| {
                            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                                .into_iter()
                                .find_map(|(dx, dy)| {
                                    let color = canvas
                                        .0
                                        .get(j.wrapping_add_signed(dy))?
                                        .get(i.wrapping_add_signed(dx))?
                                        .as_ref()?;
                                    // Extruded edges face the player on the downswing.
                                    // Keep the wood and metal distinguishable there.
                                    Some(if bevel {
                                        shade(*color, 113)
                                    } else {
                                        [36, 29, 39]
                                    })
                                })
                        });
                        if let Some([r, g, b]) = pixel {
                            sheet[(ox + i as u32, oy + j as u32)] = image::Rgba([r, g, b, 255]);
                        }
                    }
                }
            }
        }
        sheet
    })
}

struct Sprite([[Option<Rgb>; 16]; 16]);
impl Sprite {
    fn fill(&mut self, c: Rgb, inside: impl Fn(f32, f32) -> bool) {
        for (y, row) in self.0.iter_mut().enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                if inside(x as f32 + 0.5, y as f32 + 0.5) {
                    *p = Some(c);
                }
            }
        }
    }
    fn rect(&mut self, [x0, y0]: [f32; 2], [x1, y1]: [f32; 2], c: Rgb) {
        self.fill(c, |x, y| (x0..x1).contains(&x) && (y0..y1).contains(&y));
    }
    fn circle(&mut self, [cx, cy]: [f32; 2], radius: f32, c: Rgb) {
        self.fill(c, |x, y| {
            (x - cx).powi(2) + (y - cy).powi(2) < radius * radius
        });
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, c: Rgb) {
        let a = glam::Vec2::from(a);
        let ab = glam::Vec2::from(b) - a;
        let len = ab.length_squared().max(f32::EPSILON);
        self.fill(c, |x, y| {
            let d = glam::Vec2::new(x, y) - a;
            let along = (d.dot(ab) / len).clamp(0., 1.);
            (d - along * ab).length_squared() <= width * width * 0.25
        });
    }
    fn poly(&mut self, points: &[[f32; 2]], c: Rgb) {
        self.fill(c, |x, y| {
            let [mut a, mut b] = points[points.len() - 1];
            let mut inside = false;
            for &[u, v] in points {
                if (b > y) != (v > y) && x < a + (u - a) * (y - b) / (v - b) {
                    inside = !inside;
                }
                [a, b] = [u, v];
            }
            inside
        });
    }
    fn gem(&mut self, c: Rgb) {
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
    fn bowl(&mut self, c: Rgb) {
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
fn draw_tool(c: &mut Sprite, t: Tool, rgb: Rgb) {
    c.line([2., 14.], [11., 5.], 2., shade(WOOD, 203));
    c.line([2., 14.], [11., 5.], 1.3, [185, 131, 73]);
    match t {
        Tool::Pick => {
            // A shallow forged head with a bright bevel on both tips and a
            // recessed collar where the wooden shaft comes through.
            let dark = shade(rgb, 152);
            let highlight = rgb.map(|v| v.saturating_add(41));
            for (i, (top, bottom)) in [
                (3, 4),
                (2, 4),
                (2, 4),
                (2, 4),
                (2, 5),
                (2, 5),
                (3, 6),
                (4, 7),
            ]
            .into_iter()
            .enumerate()
            {
                for y in top..bottom {
                    let x = i + 2;
                    let metal = if y == bottom - 1 && y != top {
                        dark
                    } else if y == top && (2..=4).contains(&i) {
                        highlight
                    } else {
                        rgb
                    };
                    c.0[y][x] = Some(metal);
                    c.0[15 - x][15 - y] = Some(metal);
                }
            }
            c.rect([9., 3.], [12., 6.], dark);
            c.rect([9., 3.], [11., 5.], rgb);
            c.rect([11., 4.], [13., 6.], rgb);
            c.rect([11., 4.], [12., 5.], WOOD);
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
fn draw(c: &mut Sprite, s: Stack) {
    let id = s.id;
    if let Some((t, col)) = tool(id) {
        draw_tool(c, t, col);
        return;
    }
    match id {
        346 => {
            c.line([2., 14.], [12., 2.], 1.8, WOOD);
            c.circle([6., 12.], 1.8, STEEL);
            c.line([12., 2.], [14., 11.], 1., WHITE);
            c.rect([12., 9.], [15., 11.], [186, 56, 50]);
            c.rect([12., 11.], [15., 13.], WHITE);
        }
        261 => {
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
        295 | 361 | 362 => {
            let color = match id {
                295 => [122, 166, 65],
                361 => [231, 192, 132],
                _ => [107, 74, 56],
            };
            for (x, y) in [(3., 10.), (7., 6.), (7., 12.), (11., 8.), (12., 3.)] {
                c.line([x, y], [x - 1., y + 2.], 2., shade(color, 183));
                c.rect([x - 1., y], [x + 1., y + 1.], color);
            }
        }
        331 | 348 | 353 | 377 => {
            let color = match id {
                331 => [215, 42, 36],
                348 => [252, 210, 72],
                353 => WHITE,
                _ => [248, 122, 30],
            };
            c.poly(
                &[
                    [1., 12.],
                    [4., 8.],
                    [8., 6.],
                    [12., 8.],
                    [15., 12.],
                    [12., 14.],
                    [3., 14.],
                ],
                shade(color, 166),
            );
            c.poly(
                &[
                    [1., 12.],
                    [6., 6.],
                    [10., 5.],
                    [14., 11.],
                    [10., 10.],
                    [7., 12.],
                ],
                color,
            );
            for (x, y) in [(5., 4.), (9., 2.), (12., 6.), (10., 9.)] {
                c.rect([x, y], [x + 1., y + 1.], color);
            }
            c.line([4., 10.], [7., 7.], 1., shade(WHITE, 220));
        }
        368 | 381 => {
            c.circle([8., 8.], 6.5, [29, 73, 83]);
            c.circle(
                [7., 7.],
                5.25,
                if id == 381 {
                    [135, 191, 68]
                } else {
                    [49, 169, 146]
                },
            );
            if id == 381 {
                c.rect([7., 4.], [9., 12.], INK);
            }
            c.line([4., 6.], [6., 4.], 1.5, WHITE);
        }
        263 | 264 | 318 | 351 | 370 | 378 => {
            let col = match id {
                263 if s.meta & 1 != 0 => [86, 66, 55],
                263 => INK,
                264 => DIAMOND,
                351 => DYES[15 - (s.meta as usize & 15)],
                370 => WHITE,
                378 => [167, 85, 55],
                _ => STEEL,
            };
            c.gem(col);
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
                    DYES[((s.meta.wrapping_add(2)) % 16) as usize]
                },
            );
        }
        298..=317 => {
            let col = [WOOD, [122, 138, 155], STEEL, DIAMOND, GOLD][usize::from((id - 298) / 4)];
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
        260 | 322 => {
            let color = if id == 322 { GOLD } else { [220, 61, 42] };
            c.circle([5.5, 8.], 4., color);
            c.circle([10.5, 8.], 4., color);
            c.poly(
                &[[2., 9.], [14., 9.], [11., 14.], [6., 14.]],
                shade(color, 214),
            );
            c.line([4., 8.], [6., 6.], 1.3, WHITE);
            c.line([8., 5.], [9., 1.], 1.5, WOOD);
            c.rect([10., 2.], [13., 4.], [97, 159, 65]);
        }
        297 => {
            c.line([5., 11.], [11., 6.], 7., [145, 75, 27]);
            c.line([5., 10.], [11., 5.], 6., [225, 157, 71]);
            for (x, y) in [(5., 8.), (8., 6.), (10., 4.)] {
                c.line([x, y], [x + 1., y + 2.], 1.25, [169, 94, 39]);
            }
        }
        349 | 350 => {
            let body = if id == 349 {
                [59, 156, 178]
            } else {
                [188, 117, 65]
            };
            c.poly(
                &[
                    [1., 9.],
                    [6., 5.],
                    [11., 6.],
                    [14., 4.],
                    [13., 8.],
                    [15., 12.],
                    [11., 10.],
                    [5., 12.],
                ],
                body,
            );
            c.poly(&[[5., 5.], [9., 3.], [10., 6.]], shade(body, 172));
            c.line([4., 10.], [10., 9.], 1.4, [224, 211, 162]);
            c.rect([4., 7.], [5., 8.], INK);
        }
        357 => {
            c.circle([8., 8.], 6., [185, 116, 52]);
            c.circle([7., 7.], 5.25, [218, 160, 84]);
            for (x, y) in [(5., 5.), (10., 4.), (8., 8.), (4., 9.), (10., 11.)] {
                c.rect([x, y], [x + 2., y + 2.], [79, 41, 28]);
            }
        }
        360 | 382 => {
            c.poly(
                &[
                    [1., 4.],
                    [15., 4.],
                    [13., 10.],
                    [10., 13.],
                    [6., 13.],
                    [3., 10.],
                ],
                if id == 382 { GOLD } else { [71, 134, 47] },
            );
            c.poly(
                &[[2., 4.], [14., 4.], [11., 10.], [6., 11.], [4., 9.]],
                [218, 66, 57],
            );
            for (x, y) in [(5., 6.), (8., 8.), (11., 6.)] {
                c.rect([x, y], [x + 1., y + 2.], INK);
            }
        }
        365 | 366 => {
            c.line([3., 13.], [9., 7.], 2.5, WHITE);
            c.circle([3., 12.], 1.6, WHITE);
            c.circle(
                [10., 6.],
                4.75,
                if id == 365 {
                    [226, 175, 158]
                } else {
                    [187, 107, 47]
                },
            );
            c.line([7., 5.], [9., 3.], 1.25, [255, 211, 161]);
        }
        375 => {
            c.circle([8., 8.], 5.8, [108, 43, 56]);
            c.circle([8., 7.], 4., [206, 64, 69]);
            c.rect([7., 4.], [9., 10.], INK);
            c.rect([9., 4.], [11., 6.], WHITE);
        }
        319 | 320 | 363 | 364 | 367 => {
            let col = match id {
                319 => [235, 151, 141],
                320 => [187, 121, 65],
                363 => [187, 56, 46],
                364 => [123, 61, 38],
                _ => [127, 101, 47],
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
            c.line([4., 7.], [8., 5.], 1.5, shade(WHITE, 218));
            if id == 319 || id == 320 {
                c.circle([10., 9.], 2., WHITE);
            } else {
                c.line([9., 10.], [12., 6.], 1.4, shade(col, 163));
            }
        }
        339 | 340 | 358 => {
            let col = if id == 340 { WOOD } else { WHITE };
            c.poly(&[[2., 4.], [12., 2.], [15., 12.], [5., 15.]], col);
            c.line([6., 7.], [11., 6.], 1., [126, 131, 106]);
            c.line([7., 10.], [12., 9.], 1., [126, 131, 106]);
            if id == 358 {
                c.line([5., 4.], [7., 12.], 1.4, [83, 158, 196]);
                c.poly(&[[8., 5.], [11., 4.], [12., 8.], [10., 9.]], [108, 153, 84]);
                c.rect([8., 10.], [10., 12.], [196, 50, 36]);
            }
            if id == 340 {
                c.line([5., 14.], [14., 11.], 1.5, WHITE);
            }
        }
        345 | 347 | 2256..=2266 => {
            let col = if id == 347 { GOLD } else { STEEL };
            c.circle([8., 8.], 6.35, if id > 2000 { INK } else { col });
            c.circle(
                [8., 8.],
                3.1,
                if id > 2000 {
                    DYES[(id % 16) as usize]
                } else {
                    shade(col, 120)
                },
            );
            if id < 2000 {
                c.line([5., 11.], [11., 5.], 1.4, [224, 80, 63]);
            }
        }
        296 | 338 | 372 => {
            let col = if id == 372 {
                [163, 63, 67]
            } else if id == 296 {
                GOLD
            } else {
                [145, 169, 69]
            };
            for i in 0..3 {
                let x = 4. + 3. * i as f32;
                c.line([x, 14.], [x + 2., 3. + i as f32], 1.4, col);
                c.line([x + 1., 8.], [x - 1., 6.], 1.7, col);
                if id == 296 {
                    c.rect([x, 2. + i as f32], [x + 3., 6. + i as f32], [220, 170, 70]);
                }
                if id == 338 {
                    c.rect([x, 10.], [x + 2., 11.], [76, 134, 47]);
                }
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
        _ => {}
    }
}

#[test]
fn every_registered_item_has_its_own_slot_and_silhouette() {
    let atlas = sheet();
    let mut seen = std::collections::HashSet::new();
    for item in rustcraft_survival::ITEMS.iter().filter(|i| i.id >= 256) {
        let [x, y] = origin(Stack::one(item.id));
        assert!(seen.insert((x, y)), "duplicate sprite for {}", item.name);
        let painted = (x..x + 16)
            .flat_map(|u| (y..y + 16).map(move |v| (u, v)))
            .filter(|p| atlas[*p][3] != 0)
            .count();
        assert!(
            (10..256).contains(&painted),
            "missing sprite for {} ({})",
            item.name,
            item.id
        );
    }
}

#[test]
fn distinct_registered_items_have_distinct_art() {
    let mut seen = std::collections::HashMap::new();
    let atlas = sheet();
    let mut duplicates = Vec::new();
    for def in rustcraft_survival::ITEMS.iter().filter(|d| d.id >= 256) {
        let [x, y] = origin(Stack::one(def.id));
        let pixels = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        if let Some(first) = seen.insert(pixels, def.id) {
            duplicates.push((first, def.id));
        }
    }
    assert!(duplicates.is_empty(), "identical items {duplicates:?}");
}
