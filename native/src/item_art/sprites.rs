//! One immutable 16-pixel sheet shared by inventory, hand and world sprites.
//! Each icon is rasterized only once. Silhouettes get one pixel of dark edging.
use super::*;
mod bottles;
mod fittings;
mod food;
mod gear;
mod harvest;
mod keepsakes;
mod materials;

pub(super) fn origin(s: Stack) -> [u32; 2] {
    let tile = match s.id {
        351 => 160 + (s.meta as u32 & 15),
        373 => bottles::tile(s.meta as u16),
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
        gear::fabric(&mut sheet);
        for def in rustcraft_survival::ITEMS.iter().filter(|i| i.id >= 256) {
            let mut paint = |meta| {
                rasterize(
                    &mut sheet,
                    Stack {
                        meta,
                        ..Stack::one(def.id)
                    },
                )
            };
            match def.id {
                351 => (0..16).for_each(paint),
                373 => bottles::variants().map(u64::from).for_each(paint),
                263 => (0..2).for_each(paint),
                _ => paint(0),
            }
        }
        sheet
    })
}

fn rasterize(sheet: &mut image::RgbaImage, s: Stack) {
    let mut canvas = Sprite::default();
    draw(&mut canvas, s);
    paint(sheet, origin(s), &canvas, tool(s.id).is_some());
}

// Only the raised hand needs an open bottle. Give its mesh the same
// pixel outline without claiming more slots in the inventory atlas.
pub(crate) fn open_bottle(s: Stack) -> image::RgbaImage {
    let mut tile = image::RgbaImage::new(16, 16);
    let mut canvas = Sprite::default();
    bottles::draw(&mut canvas, s, true);
    paint(&mut tile, [0, 0], &canvas, false);
    tile
}

fn paint(sheet: &mut image::RgbaImage, [ox, oy]: [u32; 2], canvas: &Sprite, bevel: bool) {
    for j in 0..16 {
        for i in 0..16 {
            let pixel = canvas.pixels[j][i].or_else(|| {
                if canvas.open[j] & (1 << i) != 0 {
                    return None;
                }
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .find_map(|(dx, dy)| {
                        let color = canvas
                            .pixels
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

fn light(rgb: Rgb, amount: u8) -> Rgb {
    rgb.map(|v| v + ((255 - u16::from(v)) * u16::from(amount) / 255) as u8)
}

#[derive(Default)]
struct Sprite {
    pixels: [[Option<Rgb>; 16]; 16],
    open: [u16; 16],
}
impl Sprite {
    // Stamp a hand-drawn pixel pattern. A dot leaves the layer beneath intact.
    // Hex digits index the local palette. An underscore cuts a hole through
    // the automatic outline. The row width is checked at compile time.
    fn stamp<const W: usize>(&mut self, [x, y]: [usize; 2], rows: &[&[u8; W]], palette: &[Rgb]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, &key) in row.iter().enumerate() {
                if key == b'_' {
                    self.open[y + j] |= 1 << (x + i);
                    self.pixels[y + j][x + i] = None;
                } else if key != b'.' {
                    let ink = char::from(key).to_digit(16).expect("invalid pixel");
                    self.pixels[y + j][x + i] = Some(palette[ink as usize]);
                }
            }
        }
    }
    fn fill(&mut self, c: Rgb, inside: impl Fn(f32, f32) -> bool) {
        for (y, row) in self.pixels.iter_mut().enumerate() {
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
    let ramp = [
        shade(rgb, 116),
        shade(rgb, 174),
        rgb,
        light(rgb, 74),
        light(rgb, 160),
        WOOD,
    ];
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
                    c.pixels[y][x] = Some(metal);
                    c.pixels[15 - x][15 - y] = Some(metal);
                }
            }
            c.rect([9., 3.], [12., 6.], dark);
            c.rect([9., 3.], [11., 5.], rgb);
            c.rect([11., 4.], [13., 6.], rgb);
            c.rect([11., 4.], [12., 5.], WOOD);
        }

        Tool::Axe => {
            c.stamp(
                [4, 1],
                &[
                    b"..34432....",
                    b".34432231..",
                    b".432222231.",
                    b".3222105231",
                    b".3211001221",
                    b".31....011.",
                    b".2.........",
                ],
                &ramp,
            );
        }
        Tool::Shovel => {
            c.stamp(
                [7, 1],
                &[
                    b"....3443",
                    b"..343222",
                    b".3322111",
                    b".3220111",
                    b"3210111.",
                    b"1211121.",
                    b".01121..",
                    b"..010...",
                ],
                &ramp,
            );
        }
        Tool::Sword => {
            c.stamp(
                [3, 1],
                &[
                    b"..........34",
                    b".........341",
                    b"........3411",
                    b".......3411.",
                    b"......3411..",
                    b".....3411...",
                    b".32.3411....",
                    b".123411.....",
                    b"..1201......",
                    b"...121......",
                    b"....122.....",
                    b".....01.....",
                ],
                &ramp,
            );
        }
        Tool::Hoe => {
            c.stamp(
                [4, 1],
                &[
                    b"233332....",
                    b"..232332..",
                    b"....12232.",
                    b".....12131",
                    b".....05221",
                    b".......110",
                    b"........11",
                ],
                &ramp,
            );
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
        259 => gear::striker(c),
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
        261 => {
            c.line([2., 14.], [6., 6.], 1.6, WOOD);
            c.line([6., 6.], [14., 2.], 1.8, WOOD);
            c.line([2., 14.], [14., 2.], 0.55, WHITE);
        }
        262 => {
            c.line([3., 14.], [13., 3.], 2.4, WOOD);
            c.poly(&[[10., 3.], [15., 1.], [13., 6.]], STEEL);
            c.line([2., 10.], [5., 13.], 1.5, WHITE);
        }
        263 => materials::coal(c, s.meta & 1 != 0),
        264 => materials::diamond(c),
        265 | 266 => materials::ingot(c, id == 266),
        280 | 352 | 369 => materials::rod(c, id),
        281 | 282 => food::bowl(c, id == 282),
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
        289 | 331 | 348 | 353 | 377 => {
            let color = match id {
                289 => [109, 115, 118],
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
        295 | 361 | 362 => harvest::seeds(c, id),
        296 => harvest::wheat(c),
        297 => {
            c.line([5., 11.], [11., 6.], 7., [145, 75, 27]);
            c.line([5., 10.], [11., 5.], 6., [225, 157, 71]);
            for (x, y) in [(5., 8.), (8., 6.), (10., 4.)] {
                c.line([x, y], [x + 1., y + 2.], 1.25, [169, 94, 39]);
            }
        }
        298..=317 => gear::armor(c, id),
        318 => materials::flint(c),
        319 | 320 => food::pork(c, id == 320),
        321 => fittings::painting(c),
        323 => fittings::sign(c),
        324 | 330 => fittings::door(c, id == 330),
        325..=327 | 335 => fittings::bucket(c, id),
        328 | 342 | 343 => fittings::cart(c, id),
        329 => fittings::saddle(c),
        332 | 337 | 341 => materials::ball(c, id),
        333 => fittings::boat(c),
        334 => fittings::leather(c),
        336 | 405 => materials::brick(c),
        338 => harvest::cane(c),
        339 => keepsakes::paper(c),
        340 => keepsakes::book(c),
        344 => materials::egg(c),
        345 => keepsakes::compass(c),
        346 => {
            c.line([2., 14.], [12., 2.], 1.8, WOOD);
            c.circle([6., 12.], 1.8, STEEL);
            c.line([12., 2.], [14., 11.], 1., WHITE);
            c.rect([12., 9.], [15., 11.], [186, 56, 50]);
            c.rect([12., 11.], [15., 13.], WHITE);
        }
        347 => keepsakes::clock(c),
        349 | 350 => food::fish(c, id == 350),
        351 => materials::dye(c, s.meta),
        354 => food::cake(c),
        355 => fittings::bed(c),
        356 => fittings::repeater(c),
        357 => {
            c.circle([8., 8.], 6., [185, 116, 52]);
            c.circle([7., 7.], 5.25, [218, 160, 84]);
            for (x, y) in [(5., 5.), (10., 4.), (8., 8.), (4., 9.), (10., 11.)] {
                c.rect([x, y], [x + 2., y + 2.], [79, 41, 28]);
            }
        }
        358 => keepsakes::map(c),
        359 => gear::shears(c),
        360 | 382 => food::melon(c, id == 382),
        363 | 364 => food::beef(c, id == 364),
        365 | 366 => food::chicken(c, id == 366),
        367 => food::spoiled(c),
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
        370 => materials::tear(c),
        371 => materials::nugget(c),
        372 => harvest::wart(c),
        373 | 374 => bottles::draw(c, s, false),
        375 => {
            c.circle([8., 8.], 5.8, [108, 43, 56]);
            c.circle([8., 7.], 4., [206, 64, 69]);
            c.rect([7., 4.], [9., 10.], INK);
            c.rect([9., 4.], [11., 6.], WHITE);
        }
        376 => materials::fermented_eye(c),
        378 => materials::magma(c),
        379 => fittings::stand(c),
        380 => fittings::cauldron(c),
        2256..=2266 => keepsakes::disc(c, id),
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

#[test]
fn openings_survive_automatic_edging() {
    let atlas = sheet();
    for id in [324, 330] {
        let [x, y] = origin(Stack::one(id));
        for u in [x + 5, x + 9] {
            for v in [y + 3, y + 7] {
                assert!((u..u + 2).all(|i| (v..v + 3).all(|j| atlas[(i, j)][3] == 0)));
            }
        }
    }
    for id in 2256..=2266 {
        let [x, y] = origin(Stack::one(id));
        assert_eq!(atlas[(x + 7, y + 7)][3], 0);
        assert_eq!(atlas[(x + 6, y + 7)][3], 255);
    }
}

#[test]
fn unrelated_items_do_not_share_a_cutout() {
    // Material and preparation variants may share an outline. Here the
    // shape itself must carry the identity, even on a monochrome display.
    let atlas = sheet();
    for group in [
        &[354, 355, 356, 379, 380][..],
        &[263, 264, 318, 351, 370, 378],
        &[289, 332, 337, 341, 344, 371, 376],
        &[259, 359],
        &[280, 352, 369],
        &[296, 338, 372],
        &[329, 334],
        &[345, 347, 2256],
        &[319, 363, 365, 367],
    ] {
        let mut seen = std::collections::HashSet::new();
        for &id in group {
            let [x, y] = origin(Stack::one(id));
            let mask = std::array::from_fn::<_, 256, _>(|i| {
                atlas[(x + i as u32 % 16, y + i as u32 / 16)][3] > 0
            });
            assert!(
                seen.insert(mask),
                "shared silhouette for item {id} in {group:?}"
            );
        }
    }
}
