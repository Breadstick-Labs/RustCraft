//! One immutable 16-pixel sheet shared by inventory, hand and world sprites.
//! Each icon is rasterized only once. Silhouettes get one pixel of dark edging.
use super::*;
mod amber;
mod ancient;
mod aquatic;
mod archaeology;
mod barding;
mod bottles;
mod copper;
mod eggs;
mod elixirs;
mod furniture;
mod travel;
pub(crate) use elixirs::{pigment, solution};
mod channel;
mod chorus;
mod fittings;
mod food;
mod game_meals;
mod gear;
mod harvest;
mod hopper;
mod inlays;
pub(crate) use inlays::engraving;
mod inscriptions;
mod keepsakes;
mod lush;
mod materials;
mod ocean;
mod operator;
mod powders;
mod prism;
mod relic;
mod shields;
pub(crate) use shields::painted_shield;
mod resources;
mod scrap;
mod scutes;
mod stencils;

const COPPER_TOOL: Rgb = [226, 120, 67];
const NETHERITE: Rgb = [88, 78, 94];

pub(super) fn origin(s: Stack) -> [u32; 2] {
    let tile = match s.id {
        // The four water breathing bottles end at 271. Slot 95 is the pig egg.
        351 if s.is_variant("bone_meal") => 272,
        721 => 175,
        722 => 291,
        344 if s.is_variant("blue_egg") => 963,
        344 if s.is_variant("brown_egg") => 989,
        351 => 160 + u32::from(s.dye_color().unwrap_or_default()),
        // Keep the original red bed at 99. The other quilts occupy
        // 127..=141, after the last launch item (382).
        355 => s
            .bed_color()
            .filter(|&color| color != 0)
            .map_or(99, |color| 126 + u32::from(color)),
        373 if s.elixir_item() => elixirs::tile(s),
        373 => u16::try_from(s.meta).map_or(255, bottles::tile),
        580 | 581 => elixirs::tile(s),
        582..=591 => 516 + u32::from(s.id - 582),
        383 => eggs::tile(s.meta),
        2256..=2266 => 192 + u32::from(s.id - 2256),
        2267..=2269 => 682 + u32::from(s.id - 2267),
        2270..=2278 => 1089 + u32::from(s.id - 2270),
        817..=819 => 1098 + u32::from(s.id - 817),
        820..=835 => 1101 + u32::from(s.id - 820),
        838..=841 => 1117 + u32::from(s.id - 838),
        800..=815 => 1152 + u32::from(s.id - 800),
        263 if s.is_variant("charcoal") => 203,
        386 => 973,
        842..=846 => 1121 + u32::from(s.id - 842),
        403 => 1009,
        388 => 247, // No extended duration for instant splash damage.
        405 => 207, // Unused bottle index 19, including potion aliases.
        512 => 223,
        513 => 225,
        417 => 228,
        418 => 237,
        419 => 240,
        514 => 244,
        515..=522 => 256 + u32::from(s.id - 515),
        526..=530 => 276 + u32::from(s.id - 526),
        531 => 281,
        532 => 282 + u32::from(s.loaded_arrow().is_some()),
        533..=536 => 284 + u32::from(s.id - 533),
        537..=538 => 289 + u32::from(s.id - 537),
        539 => 292,
        560 => 288,
        602 => 736,
        621..=643 => 918 + u32::from(s.id - 621),
        689..=691 => 1005 + u32::from(s.id - 689),
        675..=678 => 985 + u32::from(s.id - 675),
        249 => 955,
        4279 => 964,
        4278 => 965,
        4281 => 966,
        4282 => 967,
        653..=655 => 956 + u32::from(s.id - 653),
        662..=671 => 974 + u32::from(s.id - 662),
        684..=688 => 995 + u32::from(s.id - 684),
        656 => 941,
        657..=661 => 968 + u32::from(s.id - 657),
        679..=682 => 990 + u32::from(s.id - 679),
        683 => 994,
        692 => 1008,
        700 => 1017,
        523 => 1018,
        411..=413 => 1000 + u32::from(s.id - 411),
        423..=424 => 1003 + u32::from(s.id - 423),
        415 => 1019,
        701 => 1020,
        702 => 959,
        703 => 960,
        704 => 961,
        720 => 962,
        705 => 274,
        707 => 293,
        708 if s.meta < 16 => 294 + s.meta as u32,
        524 => 1021,
        525 => 1022,
        693..=699 => 1010 + u32::from(s.id - 693),
        644..=646 => 942 + u32::from(s.id - 644),
        647 => 949,
        648..=652 => 950 + u32::from(s.id - 648),
        254 if s.meta < 8 => 945 + s.meta as u32 % 4,
        620 => 917, // The honey bottle follows the bee egg.
        603..=606 => 784 + u32::from(s.id - 603),
        228 if s.meta < 8 => 788 + s.meta as u32 % 4,
        324 if (1..=12).contains(&s.meta) => 576 + s.meta as u32 - 1,
        190 | 195..=201 => 528 + u32::from(s.id - 190),
        203 => 588,
        210 => 680,
        215 if s.meta < 10 => 752 + s.meta as u32,
        217 if s.meta < 10 => 772 + s.meta as u32,
        408 => 681,
        323 if (1..=12).contains(&s.meta) => 704 + s.meta as u32 - 1,
        600 if s.meta < 13 => 716 + s.meta as u32,
        452 => 729,
        214 => 730,
        601 => 731,
        420 => 155, // First tile after the five armor swatches.
        385 => 273,
        723 => 275,
        724 => 527,
        725..=728 => 685 + u32::from(s.id - 725),
        729 => 689,
        730..=775 => 1024 + u32::from(s.id - 730),
        780..=796 => 1072 + u32::from(s.id - 780),
        816 => 1151,
        836 => 1132,
        837 => 1133,
        421 => 1023,
        256..=382 => u32::from(s.id - 256),
        _ => 255,
    };
    [(tile % 16) * 16, (tile / 16) * 16]
}
pub(super) fn sheet() -> &'static image::RgbaImage {
    static ATLAS: std::sync::OnceLock<image::RgbaImage> = std::sync::OnceLock::new();
    ATLAS.get_or_init(|| {
        let mut sheet = image::RgbaImage::new(SPRITE_SIZE[0], SPRITE_SIZE[1]);
        gear::fabric(&mut sheet);
        for def in rustcraft_survival::ITEMS
            .iter()
            .filter(|i| sprite_item(i.id))
        {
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
                532 => {
                    paint(0);
                    paint(rustcraft_survival::Stack::charged_crossbow().meta);
                }
                344 => (0..3).for_each(paint),
                351 | 355 | 708 => (0..16).for_each(paint),
                215 | 217 => (0..10).for_each(paint),
                228 | 254 => (0..4).for_each(paint),
                323 | 324 | 600 => (0..rustcraft_voxel::wood::ALL.len() as u64).for_each(paint),
                373 => {
                    use rustcraft_survival::alchemy::{Delivery, Formula};
                    bottles::variants().map(u64::from).for_each(&mut paint);
                    for f in Formula::all() {
                        for form in [Delivery::Drink, Delivery::Splash] {
                            let s = f.stack(form);
                            if s.elixir_item() {
                                paint(s.meta)
                            }
                        }
                    }
                }
                580 | 581 => rustcraft_survival::alchemy::Formula::all()
                    .for_each(|f| paint(u64::from(f.index()))),
                263 => (0..2).for_each(paint),
                383 => {
                    rustcraft_survival::eggs::all().for_each(|egg| paint(egg.meta.into()));
                    paint(rustcraft_survival::eggs::DRAGON.into());
                }
                _ => paint(0),
            }
        }
        sheet
    })
}

pub(super) fn painted_star(stack: Stack) -> Option<image::RgbaImage> {
    let rustcraft_survival::Components::FireworkStar(burst) = stack.components()? else {
        return None;
    };
    let mut sprite = Sprite::default();
    travel::star(&mut sprite, burst);
    let mut image = image::RgbaImage::new(16, 16);
    paint(&mut image, [0, 0], &sprite, false);
    Some(image)
}

pub(crate) fn dyed_tack(stack: Stack) -> Option<image::RgbaImage> {
    rustcraft_survival::life::horses::Armor::tint(stack).or_else(|| stack.wolf_tint())?;
    let mut sprite = Sprite::default();
    if stack.id == 703 {
        scutes::armor(&mut sprite, stack);
    } else {
        barding::draw(&mut sprite, stack);
    }
    let mut image = image::RgbaImage::new(16, 16);
    paint(&mut image, [0, 0], &sprite, false);
    Some(image)
}

fn rasterize(sheet: &mut image::RgbaImage, s: Stack) {
    if let Some(index) = crate::textures::orchard::icon(s.id) {
        let [ox, oy] = origin(s);
        for y in 0..16 {
            for x in 0..16 {
                sheet[(ox + x, oy + y)] = crate::textures::orchard::portrait(index, x, y);
            }
        }
        return;
    }
    let mut canvas = Sprite::default();
    draw(&mut canvas, s);
    paint(
        sheet,
        origin(s),
        &canvas,
        tool(s.id).is_some() || s.id == 679,
    );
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
        663..=667 => NETHERITE,
        722 | 761..=764 => COPPER_TOOL,
        276..=279 | 293 => DIAMOND,
        283..=286 | 294 => GOLD,
        _ => STEEL,
    };
    let shape = match id {
        256 | 269 | 273 | 277 | 284 | 665 | 763 => Shovel,
        257 | 270 | 274 | 278 | 285 | 664 | 762 => Pick,
        258 | 271 | 275 | 279 | 286 | 666 | 764 => Axe,
        267 | 268 | 272 | 276 | 283 | 663 | 761 => Sword,
        290..=294 | 667 | 722 => Hoe,
        _ => return None,
    };
    Some((shape, material))
}
fn draw_tool(c: &mut Sprite, t: Tool, rgb: Rgb) {
    c.line([2., 14.], [11., 5.], 2., [103, 60, 33]);
    c.line([2., 14.], [11., 5.], 1.3, [187, 126, 67]);
    c.stamp(
        [2, 11],
        &[b"..1", b".0.", b"1.."],
        &[[144, 84, 44], [211, 152, 80]],
    );
    // Cool reflected edges on metal and gems, a broad matte highlight on stone.
    let [deep, low, lit, bright] = match rgb {
        COPPER_TOOL => [
            [117, 50, 34],
            [159, 69, 42],
            [253, 165, 90],
            [255, 220, 152],
        ],
        NETHERITE => [[38, 31, 43], [60, 49, 67], [150, 132, 150], [233, 208, 198]],
        WOOD => [[81, 42, 30], [111, 63, 34], [192, 134, 74], [233, 184, 112]],
        STEEL => [
            [66, 77, 96],
            [113, 137, 154],
            [219, 231, 225],
            [254, 255, 238],
        ],
        GOLD => [
            [129, 65, 28],
            [187, 105, 23],
            [255, 218, 92],
            [255, 247, 170],
        ],
        DIAMOND => [
            [21, 74, 96],
            [33, 131, 145],
            [122, 235, 216],
            [212, 255, 238],
        ],
        _ => [
            [68, 76, 85],
            [101, 111, 116],
            [166, 174, 163],
            [201, 207, 185],
        ],
    };
    let ramp = [deep, low, rgb, lit, bright, WOOD];
    match t {
        Tool::Pick => {
            // A shallow forged head with a bright bevel on both tips and a
            // recessed collar where the wooden shaft comes through.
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
                        low
                    } else if y == top && i == 2 {
                        bright
                    } else if y == top && (3..=5).contains(&i) {
                        lit
                    } else {
                        rgb
                    };
                    c.pixels[y][x] = Some(metal);
                    c.pixels[15 - x][15 - y] = Some(metal);
                }
            }
            c.rect([9., 3.], [12., 6.], low);
            c.rect([9., 3.], [11., 5.], rgb);
            c.rect([11., 4.], [13., 6.], rgb);
            c.rect([11., 4.], [12., 5.], WOOD);
            c.stamp([9, 3], &[b"10", b"0."], &[lit, bright]);
        }

        Tool::Axe => {
            c.stamp(
                [4, 1],
                &[
                    b"..34432....",
                    b".34332231..",
                    b".432221221.",
                    b".3221105231",
                    b".3210001221",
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
                    b"..343221",
                    b".3322110",
                    b".3221011",
                    b"3210110.",
                    b"1211221.",
                    b".01111..",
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
                    b"233322....",
                    b"..232331..",
                    b"....11232.",
                    b".....12031",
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
        if col == NETHERITE {
            // Leather grip with a pair of bright ferrules.
            c.stamp(
                [1, 11],
                &[b"..32", b".10.", b"21..", b"0..."],
                &[[49, 34, 44], [127, 70, 56], [206, 142, 91], [231, 203, 164]],
            );
        }
        return;
    }
    match id {
        4278 | 4279 | 4281 | 4282 => ocean::draw(c, id),
        689..=691 => channel::draw(c, id),
        675..=678 => relic::draw(c, id),
        679..=682 | 693..=699 | 730..=743 => archaeology::draw(c, id),
        190 | 195..=201 => lush::draw(c, id),
        259 => gear::striker(c),
        385 => materials::fire_charge(c),
        723 => materials::wind_charge(c),
        724 => materials::end_crystal(c),
        729 => materials::tide(c),
        744..=760 => inlays::template(c, id),
        765..=774 => stencils::draw(c, id),
        775 => materials::lapis(c),
        780..=796 => travel::bundle(c, id),
        816 => materials::armor_stand(c),
        836 => operator::command_cart(c),
        837 => operator::debug_stick(c),
        260 | 322 => food::apple(c, id == 322),
        411..=413 | 415 | 423 | 424 | 701 | 720 => game_meals::draw(c, id),
        261 => gear::bow(c),
        531 => gear::trident(c),
        532 => gear::crossbow(c, s.loaded_arrow().is_some()),
        533..=539 => gear::spear(c, s.id),
        702 => scutes::draw(c),
        703 => scutes::armor(c, s),
        // A carved mouthpiece at the tip of a curved, ridged horn.
        704 => c.stamp(
            [1, 1],
            &[
                b"........44532.",
                b".......4611132",
                b".......4610012",
                b".......3510022",
                b".......2452331",
                b"......2424431.",
                b".....2453231..",
                b"....2542431...",
                b"...2543431....",
                b".4253231......",
                b"4631231.......",
                b"13111.........",
                b"..............",
            ],
            &[
                [29, 24, 32],
                [55, 41, 45],
                [87, 65, 58],
                [122, 91, 69],
                [167, 132, 95],
                [211, 180, 132],
                [247, 224, 177],
            ],
        ),
        // A jade seed suspended inside a gilded sunbird.
        705 => c.stamp(
            [1, 1],
            &[
                b"......55......",
                b"....355542....",
                b"...35433442...",
                b"...42....31...",
                b"55.42.77.31.44",
                b"4554.7877.3432",
                b"1434.7766.4211",
                b".2442.66.3421.",
                b"..1344224311..",
                b"....254431....",
                b"...24.33.31...",
                b"...1.3442.1...",
                b"....12..21....",
                b".....1..1.....",
            ],
            &[
                [44, 24, 32],
                [109, 55, 30],
                [170, 87, 25],
                [224, 138, 35],
                [254, 192, 57],
                [255, 245, 151],
                [13, 113, 99],
                [30, 212, 153],
                [195, 255, 220],
            ],
        ),
        // Banded oak, a split chevron and a raised brass boss.
        700 => c.stamp(
            [2, 1],
            &[
                b"..23333332..",
                b"233445544332",
                b"346768768643",
                b"257668668752",
                b"258675576852",
                b"248752257842",
                b"24752ba25742",
                b"14752a925741",
                b"146752257641",
                b"147675576741",
                b".1467867641.",
                b"..14687641..",
                b"...146641...",
                b"....1111....",
            ],
            &[
                [27, 29, 38],
                [51, 57, 66],
                [89, 102, 112],
                [201, 221, 221],
                [145, 170, 174],
                [53, 111, 118],
                [115, 66, 43],
                [160, 97, 53],
                [199, 137, 75],
                [145, 78, 35],
                [225, 157, 62],
                [255, 231, 148],
            ],
        ),
        262 => c.stamp(
            [1, 1],
            &[
                b"...........655",
                b".........65445",
                b"........654433",
                b".........2336.",
                b"........120.6.",
                b".......120....",
                b"......120.....",
                b".....120......",
                b"..7.120.......",
                b".78120........",
                b"785209........",
                b"782098........",
                b".20987........",
                b"00987.........",
            ],
            &[
                [99, 57, 35],
                [224, 165, 86],
                [171, 107, 53],
                [112, 137, 150],
                STEEL,
                [234, 247, 250],
                [72, 88, 103],
                [252, 244, 211],
                [213, 211, 189],
                [148, 151, 147],
            ],
        ),
        263 => materials::coal(c, s.is_variant("charcoal")),
        264 => materials::diamond(c),
        388 => materials::emerald(c),
        560 => materials::quartz(c),
        265 | 266 => materials::ingot(c, id == 266),
        280 | 352 | 369 => materials::rod(c, id),
        281 | 282 => food::bowl(c, id == 282),
        287 => materials::string(c),
        288 => materials::feather(c),
        289 => powders::ash(c),
        684..=688 => ancient::draw(c, id),
        295 | 361 | 362 => harvest::seeds(c, id),
        296 => harvest::wheat(c),
        297 => food::bread(c),
        662 => gear::upgrade(c),
        298..=317 | 668..=671 | 725..=728 => gear::armor(c, id),
        318 => materials::flint(c),
        319 | 320 => food::pork(c, id == 320),
        321 => fittings::painting(c),
        323 if s.meta == 0 => fittings::sign(c),
        323 | 600 => inscriptions::board(c, s),
        214 => inscriptions::chain(c),
        254 => copper::chain(c, s.meta as usize % 4),
        452 => inscriptions::nugget(c),
        601 => inscriptions::ink(c),
        603..=606 => copper::draw(c, id),
        228 => copper::door(c, s.meta as usize % 4),
        203 => fittings::bamboo(c),
        210 => hopper::draw(c),
        249 => fittings::flower_pot(c),
        215 | 217 if s.meta < 10 => {
            let meta = s.meta as u8;
            let rows = crate::textures::reef::shape(meta, id == 217);
            let palette = crate::textures::reef::palette(meta);
            c.stamp([1, 15 - rows.len()], rows, &palette);
        }
        408 => hopper::cart(c),
        324 => fittings::wood_door(
            c,
            rustcraft_voxel::wood::get(s.meta).map_or(0, |k| u32::from(k.meta)),
        ),
        330 => fittings::iron_door(c),
        325..=327 | 335 | 523 | 652 => fittings::bucket(c, id),
        328 | 342 | 343 | 407 => fittings::cart(c, id),
        329 => fittings::saddle(c),
        417..=419 | 512..=514 => barding::draw(c, s),
        526..=530 => barding::shell(c, s),
        515..=522 | 524 | 525 => aquatic::draw(c, id),
        331 => powders::redstone(c),
        332 | 337 | 341 => materials::ball(c, id),
        333 => fittings::boat(c),
        632..=641 => {
            fittings::boat(c);
            c.line(
                [3., 10.],
                [12., 6.],
                1.8,
                crate::item_art::chest_wood(id - 10),
            );
        }
        644..=646 | 656 => resources::draw(c, id),
        647 => scrap::draw(c),
        // A single flared valve, tilted to show its violet lining.
        683 => c.stamp(
            [1, 2],
            &[
                b".....34444....",
                b"...345665543..",
                b"..34554445543.",
                b".3454443345543",
                b".3543332233443",
                b"34432221122332",
                b"33211234454321",
                b"22345665555421",
                b"2455443211111.",
                b"155321001121..",
                b".2211001111...",
                b"...11111......",
            ],
            &[
                [35, 17, 56],
                [66, 34, 80],
                [99, 55, 115],
                [138, 83, 147],
                [175, 119, 176],
                [213, 163, 207],
                [250, 218, 234],
            ],
        ),
        648 | 649 => prism::draw(c, id),
        650 | 651 => chorus::draw(c, id),
        653..=655 => amber::draw(c, id),
        642 => {
            c.rect([2., 6.], [7., 14.], [130, 73, 34]);
            c.line([5., 9.], [11., 4.], 2., [179, 175, 171]);
            c.circle([11., 4.], 2., [211, 210, 197]);
            c.circle([11., 4.], 1., [52, 43, 35]);
        }
        621..=631 => {
            fittings::boat(c);
            c.stamp(
                [4, 1],
                &[
                    b"00000000",
                    b"01111110",
                    b"02222220",
                    b"00033000",
                    b"01133110",
                    b"01111110",
                    b"00000000",
                ],
                &[
                    [49, 29, 18],
                    crate::item_art::chest_wood(id),
                    [211, 141, 64],
                    [255, 225, 145],
                ],
            );
        }
        334 => fittings::leather(c),
        336 => materials::brick(c),
        405 => c.stamp(
            [1, 3],
            &[
                b".......3444...",
                b".....3442334..",
                b"...3443322234.",
                b".3442222333324",
                b"43222333211120",
                b"24433211110120",
                b"12321110011120",
                b".121110011110.",
                b"..121111000...",
                b"...12000......",
                b"....0.........",
            ],
            &[
                [38, 17, 29],
                [69, 25, 38],
                [101, 38, 51],
                [139, 59, 66],
                [207, 111, 91],
            ],
        ),
        338 => harvest::cane(c),
        339 => keepsakes::paper(c),
        340 => keepsakes::book(c),
        403 => keepsakes::frost_book(c),
        386 => keepsakes::manuscript(c),
        845 => keepsakes::sealed(c),
        846 => keepsakes::knowledge(c),
        344 => materials::egg(c, s.meta),
        345 => keepsakes::compass(c),
        692 => keepsakes::lodestone_compass(c),
        708 if s.meta < 16 => barding::harness(c, s.meta as usize),
        707 => {
            c.line([2., 14.], [11., 2.], 1.8, WOOD);
            c.line([11., 2.], [12., 8.], 1., WHITE);
            c.stamp(
                [8, 7],
                &[
                    b"...00...",
                    b"..12210.",
                    b".1232110",
                    b"01111220",
                    b"0004400.",
                    b"...54...",
                    b"..54....",
                ],
                &[
                    [9, 64, 71],
                    [12, 141, 135],
                    [32, 207, 178],
                    [251, 124, 57],
                    [105, 57, 89],
                    [188, 115, 128],
                ],
            );
        }
        643 => {
            c.line([2., 14.], [11., 2.], 1.8, WOOD);
            c.line([11., 2.], [13., 8.], 1., WHITE);
            c.stamp(
                [10, 6],
                &[b".0.0.", b"..1..", b".2332", b".224.", b".32..", b"2...."],
                &[
                    [86, 160, 53],
                    [49, 95, 33],
                    [212, 79, 11],
                    [251, 143, 25],
                    [255, 195, 64],
                ],
            );
        }
        346 => {
            c.line([2., 14.], [12., 2.], 1.8, WOOD);
            c.circle([6., 12.], 1.8, STEEL);
            c.stamp(
                [5, 10],
                &[b"32.", b"201", b"011", b"00."],
                &[[62, 78, 96], [108, 130, 148], STEEL, WHITE],
            );
            c.line([12., 2.], [14., 11.], 1., WHITE);
            c.rect([12., 9.], [15., 11.], [186, 56, 50]);
            c.rect([12., 11.], [15., 13.], WHITE);
            c.stamp(
                [12, 9],
                &[b"20.", b"..0", b"3.1", b".11"],
                &[
                    [138, 39, 42],
                    [142, 174, 179],
                    [255, 116, 72],
                    [250, 255, 236],
                ],
            );
        }
        347 => keepsakes::clock(c),
        348 => powders::glowstone(c),
        349 | 350 => food::fish(c, id == 350),
        351 if s.is_variant("bone_meal") => materials::bone_meal(c),
        351 => materials::dye(c, u64::from(s.dye_color().unwrap_or_default())),
        721 => materials::dye(c, 15),
        353 => powders::sugar(c),
        354 => food::cake(c),
        355 => fittings::bed(c, u64::from(s.bed_color().unwrap_or_default())),
        356 => fittings::repeater(c),
        357 => food::cookie(c),
        358 => keepsakes::map(c),
        359 => gear::shears(c),
        360 | 382 => food::melon(c, id == 382),
        363 | 364 => food::beef(c, id == 364),
        365 | 366 => food::chicken(c, id == 366),
        367 => food::spoiled(c),
        368 => materials::pearl(c),
        370 => materials::tear(c),
        371 => materials::nugget(c),
        372 => harvest::wart(c),
        373 | 374 | 580 | 620 => bottles::draw(c, s, false),
        581 | 582 => elixirs::arrow(c, s),
        583..=591 => elixirs::ingredient(c, id),
        375 => food::spider_eye(c),
        376 => materials::fermented_eye(c),
        377 => powders::blaze(c),
        378 => materials::magma(c),
        379 => fittings::stand(c),
        380 => fittings::cauldron(c),
        381 => materials::eye(c),
        383 => eggs::draw(c, s.meta),
        420 => materials::lead(c),
        421 => keepsakes::name_tag(c),
        602 => aquatic::glow_ink(c),
        2256..=2278 => keepsakes::disc(c, id),
        817 => travel::fragment(c),
        818 => travel::echo(c),
        819 => travel::recovery(c),
        800..=815 => furniture::cushion(c, id),
        838..=839 => furniture::frame(c, id == 839),
        840 => travel::spyglass(c),
        841 => travel::experience(c),
        842 => travel::wings(c),
        843 => travel::star(c, Default::default()),
        844 => travel::rocket(c),
        820..=835 => travel::map(c, id),
        _ => {}
    }
}

#[test]
fn honey_bottle_keeps_its_fluid_when_the_cork_is_removed() {
    let stack = Stack::one(620);
    let [x, y] = origin(stack);
    assert_eq!(y + x / 16, 917);
    assert_eq!(
        origin(Stack {
            meta: 127,
            ..Stack::one(383)
        }),
        [x - 16, y]
    );
    let sealed = image::imageops::crop_imm(sheet(), x, y, 16, 16).to_image();
    let open = open_bottle(stack);
    assert_eq!(sealed[(7, 1)][3], 255);
    assert_eq!(open[(7, 1)][3], 0);
    assert_eq!(sealed[(7, 10)].0, [246, 153, 25, 255]);
    for row in 5..16 {
        for col in 0..16 {
            assert_eq!(open[(col, row)], sealed[(col, row)]);
        }
    }
    for other in [373, 374, 580] {
        let [u, v] = origin(Stack::one(other));
        assert_ne!(
            sealed,
            image::imageops::crop_imm(sheet(), u, v, 16, 16).to_image()
        );
    }
}

#[test]
fn loose_brick_and_emerald_have_no_bottle_or_fallback_alias() {
    assert_eq!(origin(Stack::one(388)), [112, 240]);
    let brick = origin(Stack::one(405));
    assert_eq!(brick, [240, 192]);
    assert_eq!(origin(Stack::one(u16::MAX)), [240, 240]);
    assert_eq!(
        origin(Stack {
            id: 383,
            meta: 0,
            count: 1
        }),
        [240, 240]
    );
    for meta in 0..=u16::MAX {
        assert!(
            !matches!(bottles::tile(meta), 220 | 223 | 225 | 228 | 237 | 240 | 244),
            "potion {meta}"
        );
        assert_ne!(bottles::tile(meta), 207, "potion {meta}");
        assert_ne!(bottles::tile(meta), 247, "potion {meta}");
    }
}

#[test]
fn every_registered_item_has_its_own_slot_and_silhouette() {
    let atlas = sheet();
    let mut seen = std::collections::HashSet::new();
    for item in rustcraft_survival::ITEMS
        .iter()
        .filter(|i| sprite_item(i.id))
    {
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
    for def in rustcraft_survival::ITEMS
        .iter()
        .filter(|d| sprite_item(d.id))
    {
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
    for id in rustcraft_survival::furnishings::Record::DISCS {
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
        &[263, 264, 318, 351, 370, 378, 385],
        &[289, 332, 337, 341, 344, 371, 376],
        &[289, 331, 348, 353, 377],
        &[259, 359],
        &[280, 352, 369, 679],
        &[336, 337, 680, 681, 693, 694, 695, 696, 697, 698, 699],
        &[281, 282, 413, 682],
        &[296, 338, 372],
        &[329, 334, 415],
        &[345, 347, 2256],
        &[319, 363, 365, 367, 411, 423],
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

// Draw a stepped wave inside the existing silhouette. Do not tint the
// background or allocate separate atlas entries for every inlay.
pub(super) fn trimmed_armor(stack: Stack) -> Option<image::RgbaImage> {
    let mut image = if let Some(dye) = stack.leather_tint() {
        let mut sprite = Sprite::default();
        gear::draw_armor(&mut sprite, stack.id, Some(dye));
        let mut image = image::RgbaImage::new(16, 16);
        paint(&mut image, [0, 0], &sprite, false);
        image
    } else {
        stack.trim()?;
        let [ox, oy] = origin(stack);
        image::imageops::crop_imm(sheet(), ox, oy, 16, 16).to_image()
    };
    let Some(trim) = stack.trim() else {
        return Some(image);
    };
    let [_, r, g, b] = trim.color().to_be_bytes();
    if trim.template() != rustcraft_survival::trim::TIDE {
        let patches: &[(u32, u32)] = match stack.armor_slot()? {
            0 | 2 => &[(5, 3)],
            1 => &[(5, 6)],
            _ => &[(2, 8), (9, 8)],
        };
        for &(left, top) in patches {
            for (y, row) in engraving(trim.template()).iter().enumerate() {
                for (x, &ink) in row.iter().enumerate() {
                    let pixel = &mut image[(left + x as u32, top + y as u32)];
                    if ink == b'#' && pixel[3] > 0 {
                        *pixel = image::Rgba([r, g, b, 255]);
                    }
                }
            }
        }
        return Some(image);
    }
    let base = [6, 7, 5, 8][usize::from(stack.armor_slot()?)];
    for x in 2..14 {
        let y = base + [2, 1, 0, 0, 1, 2][x as usize % 6];
        for row in [y, y + 3] {
            if image[(x, row)].0[3] > 0 {
                image[(x, row)] = image::Rgba([r, g, b, 255]);
            }
        }
    }
    Some(image)
}

#[test]
fn tide_icons_keep_the_armor_silhouette_in_each_slot() {
    use rustcraft_survival::{
        life::{Explorer, Station},
        workshop::Kind,
    };
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Smithing);
    for id in (298..=317)
        .chain(668..=671)
        .chain(725..=728)
        .chain([rustcraft_survival::alchemy::SHELL])
    {
        let plain = Stack::one(id);
        assert!(trimmed_armor(plain).is_none());
        let [ox, oy] = origin(plain);
        for material in [266, 388] {
            actor.pack.grid.slots[..3]
                .copy_from_slice(&[729, id, material].map(|x| Some(Stack::one(x))));
            let gear = actor.workshop().unwrap().result;
            let decorated = trimmed_armor(gear).unwrap();
            let [_, r, g, b] = gear.trim().unwrap().color().to_be_bytes();
            let mut changed = 0;
            for (x, y, pixel) in decorated.enumerate_pixels() {
                let base = sheet()[(ox + x, oy + y)];
                assert_eq!(pixel[3], base[3]);
                if *pixel != base {
                    assert_eq!(pixel.0, [r, g, b, 255]);
                    changed += 1;
                }
            }
            assert!(changed >= 3, "{id} + {material}: {changed}");
        }
    }
}

#[test]
fn copper_blades_match_the_hoe_and_keep_each_tools_silhouette() {
    let atlas = sheet();
    let shape = |id| {
        let [x, y] = origin(Stack::one(id));
        (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)][3])
            .collect::<Vec<_>>()
    };
    let mut seen = std::collections::HashSet::new();
    seen.insert(shape(722));
    for (id, steel) in [(761, 267), (762, 257), (763, 256), (764, 258)] {
        assert!(seen.insert(shape(id)));
        assert_eq!(shape(id), shape(steel));
        assert_eq!(tool(id).unwrap().1, tool(722).unwrap().1);
    }
}
