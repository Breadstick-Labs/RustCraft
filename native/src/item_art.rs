//! Original small-scale inventory drawings. All geometry is expressed in a
//! 16-pixel square so the hotbar, inventory and crafting screens share the art.
use crate::textures::earthen;
use eframe::egui::{self, Color32, Painter, Rect, Stroke};
use rustcraft_survival::Stack;
pub(crate) mod banners;
mod fixtures;
#[cfg(test)]
mod projection_tests;
mod slot;
pub(crate) use slot::paint_slot;
mod sprites;
pub(crate) use sprites::{dyed_tack, open_bottle, pigment, solution};

/// Facets shared by the forged point on the inventory icon and in hand.
pub(crate) fn spear_head(id: u16) -> [[u8; 3]; 3] {
    match id {
        533 => [[100, 53, 26], [168, 100, 48], [235, 175, 96]],
        534 => [[63, 61, 70], [119, 114, 110], [188, 186, 170]],
        535 => [[123, 58, 42], [203, 100, 54], [255, 180, 120]],
        536 => [[85, 105, 120], [171, 198, 207], [250, 255, 248]],
        537 => [[164, 74, 24], [246, 177, 30], [255, 249, 157]],
        538 => [[23, 106, 124], [44, 192, 174], [174, 255, 233]],
        _ => [[40, 31, 47], [89, 78, 98], [182, 152, 174]],
    }
}

// Grow downward only. Each row keeps all 16 historical tile addresses,
// and the 1 MiB RGBA sheet stays below the mobile texture limits.
pub(crate) const SPRITE_SIZE: [u32; 2] = [256, 1024];
pub(crate) const SPRITE_TILES: usize = (SPRITE_SIZE[0] * SPRITE_SIZE[1] / 256) as usize;

/// Icons for placed states normally have their own material entry.
/// Crops without one use the same inventory stack as the pick action.
pub(crate) fn material_stack(block: rustcraft_voxel::Block) -> Stack {
    let id = block.launch_id();
    // Currents and soul flames have no portable stack. Keep their real
    // world poses in Studio under the corresponding liquid and fire.
    match id {
        4379 | 4389 | 4391 => return Stack::one(id),
        4390 => {
            return Stack {
                id,
                count: 1,
                meta: 1 + u64::from(block.light_level().unwrap()),
            };
        }
        4229 => return Stack::one(9),
        4233 => return Stack::one(51),
        // Studio groups temporary Frost Walker poses under ice. There is no stack.
        4386 => return Stack::one(79),
        4385 | 4387 | 4388 => return Stack::one(id),
        _ => {}
    }
    if matches!(id, 4380 | 4381) {
        return Stack::one(id);
    }
    if block.bee_home()
        || rustcraft_voxel::Block::is_logic_item(id)
        || block.automation().is_some()
        || block.is_shulker_box()
        || block.is_head()
        || block.is_banner()
        || block.anchor_charges().is_some()
        || block.loom_turn().is_some()
    {
        return Stack::one(id);
    }
    let sample = Stack {
        id,
        meta: u64::from(block.variant()),
        count: 1,
    };
    // A state family can also name an older item that has no variants.
    // Use the pickable material for the nonportable states of that family.
    if (!sample.valid()
        || block.is_sign() && block.is_inscription_addition()
        || id == 75 && block.support().is_some())
        && let Some(held) = rustcraft_survival::placement::pick(block)
    {
        return held;
    }
    sample
}

pub(crate) fn sprite_uv(x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(x / SPRITE_SIZE[0] as f32, y / SPRITE_SIZE[1] as f32)
}

pub(crate) fn sprite_sheet() -> &'static image::RgbaImage {
    sprites::sheet()
}
pub(crate) const fn sprite_item(id: u16) -> bool {
    !rustcraft_survival::placement::is_block_id(id) || sprite_block(id)
}

pub(crate) const fn sprite_block(id: u16) -> bool {
    matches!(id, 4278 | 4279 | 4281 | 4282)
        || matches!(
            id,
            190 | 195..=201 | 203 | 210 | 214 | 215 | 217 | 228 | 249 | 254 | 323 | 324 | 600
        )
}

pub(crate) fn sprite_origin(s: Stack) -> [u32; 2] {
    sprites::origin(s)
}

// The launch items and beds end at 141. The dyes start at 160.
pub(crate) fn armor_tile(id: u16) -> Option<u32> {
    match id {
        668..=671 => Some(984),
        725..=728 => Some(690),
        298..=317 => Some(150 + u32::from((id - 298) / 4)),
        rustcraft_survival::alchemy::SHELL => Some(526),
        _ => None,
    }
}

// The sprite sheet is immutable and shared by slots, the wardrobe and
// Studio. Reloading a terrain pack only replaces the block icons.
pub(crate) fn sprite_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let key = egui::Id::new("item-sprites");
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return handle;
    }
    let texture = ctx.load_texture(
        "Items",
        egui::ColorImage::from_rgba_unmultiplied(
            SPRITE_SIZE.map(|n| n as usize),
            sprite_sheet().as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    );
    ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
    texture
}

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
}
fn block_color(id: u16, meta: u64) -> Rgb {
    if let Some(host) = rustcraft_voxel::Block::from_item(id, meta).and_then(|b| b.infested_host())
    {
        return block_color(host.launch_id(), host.variant().into());
    }
    match id {
        4320..=4326 => crate::textures::heads::pigment(id),
        4379 => crate::textures::scaffolding::PIGMENT,
        2 | 6 | 18 | 31 | 59 | 81 | 83 | 103..=106 | 111 => [89, 145, 69],
        3 | 17 | 25 | 54 | 58 | 60 | 64 | 72 | 84 | 85 | 96 | 107 => WOOD,
        5 if matches!(meta, 1..=11) => {
            let block = rustcraft_voxel::Block::from_item(id, meta).unwrap();
            crate::terrain::color(block, 1, true).map(|v| (255. * v) as u8)
        }
        5 | 47 | 53 | 65 | 86 | 91 | 4153 => [189, 143, 85],
        7 | 49 | 119 | 122 => [68, 58, 78],
        8 | 9 => [65, 140, 186],
        10 | 11 | 51 => [237, 115, 41],
        4336 => [140, 130, 122],
        12 | 24 | 121 | 4335 => [217, 198, 141],
        14 | 41 | 50 | 89 => GOLD,
        15 | 42 => STEEL,
        20 | 79 | 102 => [149, 202, 211],
        21 | 22 => [69, 102, 168],
        4278..=4283 => crate::textures::ocean::pigment(id),
        4394..=4398 => crate::textures::logic::pigment(id),
        4399 | 4400 => crate::textures::test_blocks::pigment(id),
        4380 | 4381 => crate::textures::channel::pigment(id),
        4317..=4319 => crate::textures::relic::pigment(id),
        4327 | 4328 => crate::textures::earthen::pigment(id),
        4337..=4353 => crate::textures::shulker::pigment(id),
        4173 => crate::textures::straw::pigment(),
        4291..=4293 => crate::textures::crafts::pigment(id),
        4294 | 4295 => crate::textures::kilns::pigment(id),
        4174..=4177 | 4179..=4186 => crate::textures::fixtures::pigment(id),
        26 => DYES[rustcraft_voxel::Block::bed_wool(meta as u8) as usize],
        35 | 147 | 148 | 171 => crate::terrain::FLEECE[meta as usize & 15],
        160 | 253 => DYES[(meta as usize) & 15],
        159 => rustcraft_voxel::maps::TERRACOTTA[meta as usize & 15],
        172 => rustcraft_voxel::maps::TERRACOTTA[16],
        235 | 251 | 252 => crate::textures::concrete::pigment(id, meta as u8),
        37 => GOLD,
        250 if meta < 13 => crate::textures::flora::pigment(meta as u8),
        4288..=4290 => crate::textures::village::pigment(id),
        4305..=4308 => crate::textures::pale::pigment(id),
        4367..=4371 => crate::textures::ancient::pigment(id),
        4382..=4384 => crate::textures::passage::pigment(id),
        4187..=4199 => crate::textures::meadow::pigment(id),
        4200..=4216 => crate::textures::candles::pigment(id),
        4253..=4256 | 4273 | 4274 => crate::textures::orchard::pigment(id),
        4284..=4287 => crate::textures::sensors::pigment(id),
        4301..=4304 => crate::textures::wild_growth::pigment(
            rustcraft_voxel::Block::from_launch_id(id).unwrap(),
        ),
        4096..=4102 => crate::textures::resources::pigment(id),
        4103..=4110 => crate::textures::ores::pigment(id),
        4111..=4121 => crate::textures::prism::pigment(id),
        4309..=4316 => crate::textures::effigy::pigment(id),
        4163..=4170 => crate::textures::bulb::pigment((id - 4163) as u8, false),
        4122..=4152
        | 4154..=4162
        | 4171
        | 4172
        | 4217..=4239
        | 4246..=4252
        | 4354..=4366
        | 4373..=4378
        | 4385..=4388 => crate::textures::finishes::pigment(id),
        75 | 76 | 4275..=4277 => {
            crate::textures::power::pigment(rustcraft_voxel::Block::from_item(id, 0).unwrap())
        }
        38 | 46 | 55 | 73 | 74 | 93 | 94 => [188, 67, 53],
        45 | 108 => [177, 95, 72],
        56 | 57 => DIAMOND,
        78 | 80 => WHITE,
        87 | 112..=115 => [127, 65, 70],
        90 => [144, 76, 183],
        236 => [224, 161, 59],
        237 => [176, 125, 79],
        238 => [236, 144, 34],
        _ => [138, 144, 136],
    }
}
const STATES: usize = rustcraft_voxel::Block::ALL.len();
// One egui mesh uses one texture. The 16 extra glaze tiles leave room
// for exactly 5,456 ordinary triplets on page zero. On subsequent pages
// leave the last tile empty so a triplet never straddles two textures.
const PAGE_TILES: usize = (2048 / 16) * (2048 / 16);
const EXTRA_PAGE_TILES: usize = PAGE_TILES / 3 * 3;
const fn icon_address(tile: usize) -> (usize, u32) {
    if tile < PAGE_TILES {
        (0, tile as u32)
    } else {
        let offset = tile - PAGE_TILES;
        (
            1 + offset / EXTRA_PAGE_TILES,
            (offset % EXTRA_PAGE_TILES) as u32,
        )
    }
}

// Keep tile boundaries exactly representable. The last page can be as
// small as one 256 x 16 row. Append strips after the first 2048 pixels.
fn icon_size(tiles: usize) -> [usize; 2] {
    let capacity = tiles.max(16).next_power_of_two();
    let height = capacity.min(2048);
    [256 * (capacity / height), height]
}

fn page_size(tiles: usize, page: usize) -> [usize; 2] {
    let (last, end) = icon_address(tiles - 1);
    icon_size(if page == last {
        end as usize + 1
    } else {
        PAGE_TILES
    })
}

fn empty_pages(tiles: usize) -> Vec<image::RgbaImage> {
    let (last, _) = icon_address(tiles - 1);
    (0..=last)
        .map(|page| {
            let [w, h] = page_size(tiles, page);
            image::RgbaImage::new(w as u32, h as u32)
        })
        .collect()
}

// Keep every older tile, including the sixteen fourth glaze turns.
// New sign poses share three faces within one species and physical form.
// Orientation and water affect geometry only. Later states resume the
// ordinary three-face layout immediately after these 52 groups.
const GLAZE: usize = rustcraft_voxel::Block::IronChain as usize * 3;
const FIRST_SIGN: usize = rustcraft_voxel::Block::OakHangingSign as usize;
const AFTER_SIGNS: usize = rustcraft_voxel::Block::WetBambooWallSignW as usize + 1;
const SIGN_GROUPS: usize = rustcraft_voxel::wood::ALL.len() * 4;
// A copper door has two power states with identical faces. A hatch
// also shares the same faces underwater. Keep the full pose on the block,
// reserving distinct icon groups for finish, rotation, swing, half and hinge.
const DOORS: usize = rustcraft_voxel::Block::CopperDoor as usize;
const HATCHES: usize = rustcraft_voxel::Block::CopperTrapdoor as usize;
const AFTER_PANELS: usize =
    rustcraft_voxel::Block::WetPoweredUpperOpenWaxedOxidizedCopperTrapdoorWest as usize + 1;
const PANEL_GROUPS: usize = 256 + 128;
const _: () =
    assert!(DOORS >= AFTER_SIGNS && HATCHES == DOORS + 512 && AFTER_PANELS == DOORS + 1024);
const fn panel_source(id: usize) -> usize {
    if id < DOORS || id >= AFTER_PANELS {
        id
    } else if id < HATCHES {
        DOORS + (id - DOORS) % 256
    } else {
        HATCHES + (id - HATCHES) % 128
    }
}
const fn panel_slot(id: usize) -> usize {
    if id >= AFTER_PANELS {
        DOORS + PANEL_GROUPS + (id - AFTER_PANELS)
    } else if id >= HATCHES {
        DOORS + 256 + (panel_source(id) - HATCHES)
    } else {
        panel_source(id)
    }
}
// The wardrobe can show all six sides of carried blocks. Append a
// triplet after the entire state palette for the extra station faces.
const CRAFT_EXTRAS: usize = (FIRST_SIGN + SIGN_GROUPS + panel_slot(STATES) - AFTER_SIGNS) * 3 + 16;
const SERVICE_PLATES: usize = CRAFT_EXTRAS + 3;
const LOGIC_BACKS: usize = SERVICE_PLATES + 2;
const ICON_TILES: usize = LOGIC_BACKS + 10;
const _: () = assert!(GLAZE + 16 <= PAGE_TILES && (PAGE_TILES - 16).is_multiple_of(3));

fn sign_group(block: rustcraft_voxel::Block) -> Option<usize> {
    if !(FIRST_SIGN..AFTER_SIGNS).contains(&(block as usize)) {
        return None;
    }
    let form = match block.launch_id() {
        63 => 0,
        68 => 1,
        212 => 2,
        213 => 3,
        _ => unreachable!(),
    };
    Some(usize::from(block.variant()) * 4 + form)
}

// Append whole 256 × 2048 strips. Reflowing the existing 16-column
// rows when the atlas widens also changes subpixel rounding on angled
// quads. Fixed texel addresses keep every earlier face stable.
fn icon_texel(tile: u32, x: u32, y: u32) -> (u32, u32) {
    let strip = tile / 2048;
    let local = tile % 2048;
    (strip * 256 + local % 16 * 16 + x, local / 16 * 16 + y)
}

fn icon_tile(block: rustcraft_voxel::Block, face: usize) -> usize {
    // A worn carving can expose its nape and underside. Borrow two
    // slots from the next identical pose and keep all five on one page.
    if let Some(head) = block.head() {
        let first =
            (FIRST_SIGN + SIGN_GROUPS + panel_slot(head.base as usize) - AFTER_SIGNS) * 3 + 16;
        let shift = if icon_address(first).0 == icon_address(first + 4).0 {
            0
        } else {
            3
        };
        return first + shift + face;
    }
    if block.launch_id() == 4328 && !block.pot_cracked() {
        // The eight intact turns/water poses share their three faces.
        // Twelve tiles take four triplets. If the page ends inside the
        // group, skip three triplets to avoid splitting the cutouts.
        let base = rustcraft_voxel::Block::DecoratedPot as usize;
        let first = (FIRST_SIGN + SIGN_GROUPS + panel_slot(base) - AFTER_SIGNS) * 3 + 16;
        let last = first + 2 + earthen::SHERDS.len();
        let shift = if icon_address(first).0 == icon_address(last).0 {
            0
        } else {
            9
        };
        return first + shift + face;
    }
    if face == 3 && block.timber_axis() == Some(2) {
        // The fourth face of a Z beam is the upright block's bark.
        block.attached([0, 1, 0]).unwrap() as usize * 3
    } else if face == 3 && block.is_barrel() {
        // The top grain of a horizontal barrel is already baked on the
        // side of an upright (north) or inverted (south) barrel.
        let turn = if block.barrel_front()[2] > 0 { 5 } else { 4 };
        icon_tile(block.barrel_pose(turn, false), 0)
    } else if face == 3 && matches!(block.launch_id(), 4291..=4293) {
        CRAFT_EXTRAS + usize::from(block.launch_id() - 4291)
    } else if face == 3 && matches!(block.launch_id(), 4394..=4397) {
        LOGIC_BACKS + crate::textures::logic::back(block)
    } else if face == 3 && block.automation().is_some() {
        SERVICE_PLATES + usize::from(block.launch_id() - 4377)
    } else if face == 3 && block.launch_id() == 235 {
        GLAZE + usize::from(block.variant())
    } else if (block as usize) < rustcraft_voxel::Block::IronChain as usize {
        block as usize * 3 + face
    } else {
        let slot = if let Some(group) = sign_group(block) {
            FIRST_SIGN + group
        } else if (block as usize) >= AFTER_SIGNS {
            FIRST_SIGN + SIGN_GROUPS + (panel_slot(block as usize) - AFTER_SIGNS)
        } else {
            block as usize
        };
        slot * 3 + 16 + face
    }
}
#[cfg(test)]
fn icon_pixel(pages: &[image::RgbaImage], tile: u32, x: u32, y: u32) -> image::Rgba<u8> {
    let (page, local) = icon_address(tile as usize);
    pages[page][icon_texel(local, x, y)]
}

#[test]
fn honey_inventory_faces_keep_the_full_amber_layer_in_both_looks() {
    use crate::textures::{Look, apiary};
    use rustcraft_voxel::Block::HoneyBlock;
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let row = apiary::row(&pack);
        assert!(visible[HoneyBlock as usize]);
        for face in 0..3 {
            let tile = icon_tile(HoneyBlock, face as usize) as u32;
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        icon_pixel(&icons, tile, x, y),
                        row[((8 + face) * 16 + x, y)]
                    );
                }
            }
        }
    }
}

struct Icons {
    pages: Vec<egui::TextureHandle>,
    visible: Box<[bool; STATES]>,
}

// Face a flat cutout toward the viewer at slot size. Projecting a lily
// pad like a solid block compresses its notch and veins into a few rows.
fn flat_icon_face(block: rustcraft_voxel::Block) -> Option<u32> {
    if matches!(
        block,
        rustcraft_voxel::Block::LilyPad | rustcraft_voxel::Block::SculkVein
    ) {
        Some(1)
    } else if block.is_banner() {
        // Reserve the first two faces for the equipped cloth in the wardrobe.
        Some(2)
    } else if crate::terrain::plant(block)
        || matches!(
            block.launch_id(),
            65 | 101 | 226 | 4200..=4216 | 4246 | 4247 | 4373..=4376 | 4389..=4391
        )
    {
        Some(0)
    } else {
        None
    }
}

// Bake the faces for every block state, including variants. This is only
// done on pack changes. Shared tile indices keep slabs and stair faces in sync.
fn icon_pixels(pixels: &image::RgbaImage) -> (Vec<image::RgbaImage>, [bool; STATES]) {
    use rustcraft_voxel::Block;
    let mut pages = empty_pages(ICON_TILES);
    let mut visible = [false; STATES];
    let mut signs = [None; SIGN_GROUPS];
    let variants = crate::textures::variants::row(pixels);
    let timber = crate::textures::timber::sheet(pixels, &variants);
    let canopy = crate::textures::canopy::sheet(pixels);
    let garden = crate::textures::garden::row(pixels);
    let brewing = crate::terrain::brewing::row(pixels);
    let lush = crate::textures::lush::sheet(pixels);
    let hoppers = crate::textures::hopper::row(pixels);
    let reef = crate::textures::reef::sheet(pixels);
    let copper = crate::textures::copper::inventory_sheet(pixels);
    let chests = crate::textures::chests::sheet(pixels);
    let earth = crate::textures::earth::sheet(pixels);
    let pots = crate::textures::pots::sheet_with_plants(pixels, &variants, &canopy);
    let flora = crate::textures::flora::sheet(pixels);
    let resources = crate::textures::resources::sheet(pixels);
    let chain = crate::textures::chain::sheet(pixels);
    let apiary = crate::textures::apiary::row(pixels);
    let glaze = crate::textures::glaze::row(pixels);
    let masonry = crate::textures::masonry::row(pixels);
    let quarry = crate::textures::quarry::sheet(pixels);
    let ores = crate::textures::ores::sheet(pixels, &quarry);
    let prism = crate::textures::prism::sheet(pixels);
    let finishes = crate::textures::finishes::sheets(pixels);
    let joinery = crate::textures::joinery::sheet(pixels);
    let cutter = crate::terrain::stonecutter::row(pixels);
    for &block in Block::ALL {
        let id = block as usize;
        if let Some(group) = sign_group(block) {
            let first = *signs[group].get_or_insert(id);
            if first != id {
                visible[id] = visible[first];
                continue;
            }
        }
        if let Some(head) = block.head()
            && block != head.base
        {
            visible[id] = visible[head.base as usize];
            continue;
        }
        let canonical = panel_source(id);
        if canonical != id {
            visible[id] = visible[canonical];
            continue;
        }
        let mut available = true;
        // A pane can still use its broad face when a custom pack omits
        // the thin rim. Its projection no longer depends on this fallback.
        let required = if matches!(block.launch_id(), 102 | 160) {
            Some(0)
        } else {
            flat_icon_face(block)
        };
        let four_faces = matches!(block.launch_id(), 235 | 4291..=4293 | 4377 | 4378 | 4394..=4397);
        let solid = if block.is_wall() {
            Some(crate::terrain::color(block, 1, true).map(|c| (255. * c).round() as u8))
        } else {
            matches!(block.launch_id(), 35 | 147 | 148 | 171)
                .then(|| block_color(block.launch_id(), block.variant().into()))
        };
        let count = if block == Block::DecoratedPot {
            3 + earthen::SHERDS.len() as u32
        } else if block.is_head() {
            5
        } else if four_faces {
            4
        } else {
            3
        };
        for face in 0..count {
            let packed = if block == Block::DecoratedPot && face >= 3 {
                crate::terrain::pack_tile(earthen::mark_tile(face - 3))
            } else {
                crate::terrain::face_tile(block, face)
            };
            // Cropping a paired flower to its lower cell hides the blossom.
            let tile = block
                .banner()
                .filter(|_| face == 2)
                .map(|b| crate::textures::pennants::icon(b.color))
                .or_else(|| {
                    (block == rustcraft_voxel::Block::StructureBlock)
                        .then_some(crate::textures::logic::BLANK)
                })
                .or_else(|| crate::textures::meadow::icon(block.launch_id()))
                .or_else(|| crate::textures::pale::icon(block.launch_id()))
                .or_else(|| crate::textures::ancient::icon(block.launch_id()))
                .or_else(|| crate::textures::geodes::icon(block.launch_id()))
                .or_else(|| crate::textures::rime::icon(block.launch_id()))
                .or_else(|| crate::textures::sulfur::icon(block.launch_id()))
                .or_else(|| crate::textures::staves::icon(block.launch_id()))
                .or_else(|| crate::textures::hearth::icon(block.launch_id()))
                .or_else(|| crate::textures::candles::icon(block.launch_id()))
                .or_else(|| crate::textures::incubation::icon(block.launch_id()))
                .unwrap_or_else(|| crate::terrain::tile_index(packed));
            let motif = crate::textures::glaze::decode(tile);
            let (pixels, src) = if motif.is_some() {
                (&glaze, tile)
            } else if let Some(index) = crate::textures::copper::index(tile) {
                (&copper, index)
            } else if let Some(index) = crate::textures::hopper::index(tile) {
                (&hoppers, index)
            } else if let Some(index) = crate::textures::reef::index(tile) {
                (&reef, index)
            } else if let Some(index) = crate::textures::chests::index(tile) {
                (&chests, index)
            } else if let Some(index) = crate::textures::earth::index(tile) {
                (&earth, index)
            } else if let Some(index) = crate::textures::pots::index(tile) {
                (&pots, index)
            } else if let Some(index) = crate::textures::flora::index(tile) {
                (&flora, index)
            } else if let Some(index) = crate::textures::chain::index(tile) {
                (&chain, index)
            } else if let Some(index) = crate::textures::ores::index(tile) {
                (&ores, index)
            } else if let Some(index) = crate::textures::prism::index(tile) {
                (&prism, index)
            } else if let Some((sheet, index)) = crate::textures::finishes::index(tile) {
                (&finishes[sheet].1, index)
            } else if let Some(index) = crate::textures::resources::index(tile) {
                (&resources, index)
            } else if let Some(index) = crate::textures::apiary::index(tile) {
                (&apiary, index)
            } else if let Some(index) = crate::terrain::brewing::index(tile) {
                (&brewing, index)
            } else if let Some(index) = crate::textures::lush::index(tile) {
                (&lush, index)
            } else if let Some(index) = crate::textures::garden::index(tile) {
                (&garden, index)
            } else if let Some(index) = crate::textures::masonry::index(tile) {
                (&masonry, index)
            } else if let Some(index) = crate::terrain::stonecutter::index(tile) {
                (&cutter, index)
            } else if let Some(index) = crate::textures::timber::index(tile) {
                (&timber, index)
            } else if let Some(index) = crate::textures::canopy::index(tile) {
                (&canopy, index)
            } else if let Some(index) = crate::textures::quarry::index(tile) {
                (&quarry, index)
            } else if let Some(index) = crate::textures::joinery::index(tile) {
                (&joinery, index)
            } else if tile >= crate::textures::variants::START {
                (&variants, tile - crate::textures::variants::START)
            } else {
                (pixels, tile)
            };
            let (page, dest) = icon_address(icon_tile(block, face as usize));
            let out = &mut pages[page];
            let tint = (packed & crate::terrain::VARIANT_TINT != 0)
                .then(|| crate::textures::variants::tint_for(block));
            let mut painted = false;
            for y in 0..16 {
                for x in 0..16 {
                    let source = if let Some((color, turn)) = motif {
                        crate::textures::glaze::texel(color, turn, x, y)
                    } else {
                        (src % 16 * 16 + x, src / 16 * 16 + y)
                    };
                    let mut pixel = pixels[source];
                    painted |= pixel[3] != 0;
                    if let Some(apply) = &tint {
                        pixel = apply(pixel);
                    }
                    // As in the terrain shader, a missing texel on
                    // wool or masonry reveals the solid pigment.
                    if let Some(base) = solid
                        && pixel[3] != 255
                    {
                        let a = u32::from(pixel[3]);
                        for c in 0..3 {
                            let sum = u32::from(pixel[c]) * a + u32::from(base[c]) * (255 - a);
                            pixel[c] = ((sum + 127) / 255) as u8;
                        }
                        pixel[3] = 255;
                    }
                    out[icon_texel(dest, x, y)] = pixel;
                }
            }
            // A pack may leave unused faces completely transparent.
            available &= painted || required.map_or(face == 2, |required| face != required);
        }
        visible[id] = available;
    }
    (pages, visible)
}

// Build the RGBA pages on the same bounded worker as a terrain edit.
// The egui handles belong to the frame that installs the complete look.
pub(crate) struct PreparedIcons {
    pages: Vec<egui::ColorImage>,
    visible: Box<[bool; STATES]>,
}

impl PreparedIcons {
    pub(crate) fn new(pixels: &image::RgbaImage) -> Self {
        let (pages, visible) = icon_pixels(pixels);
        Self::from_pages(pages, visible)
    }

    // Reuse the atlas allocation when premultiplying a complete RGBA8 page.
    // An unusual spare capacity need not be a whole number of pixels.
    fn page(image: image::RgbaImage) -> egui::ColorImage {
        let size = [image.width() as usize, image.height() as usize];
        let mut pixels = match bytemuck::allocation::try_cast_vec::<u8, Color32>(image.into_raw()) {
            Ok(pixels) => pixels,
            Err((_, raw)) => return egui::ColorImage::from_rgba_unmultiplied(size, &raw),
        };
        for pixel in &mut pixels {
            let [r, g, b, a] = pixel.to_array();
            if a != 255 {
                *pixel = Color32::from_rgba_unmultiplied(r, g, b, a);
            }
        }
        egui::ColorImage { size, pixels }
    }

    fn from_pages(pages: Vec<image::RgbaImage>, visible: [bool; STATES]) -> Self {
        let pages = pages.into_iter().map(Self::page).collect();
        Self {
            pages,
            visible: Box::new(visible),
        }
    }

    pub(crate) fn install(self, ctx: &egui::Context) {
        let visible = self.visible;
        let pages = self
            .pages
            .into_iter()
            .map(|pixels| {
                ctx.load_texture("Inventory faces", pixels, egui::TextureOptions::NEAREST)
            })
            .collect();
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("item-atlas"),
                std::sync::Arc::new(Icons { pages, visible }),
            )
        });
    }
}

pub fn install(ctx: &egui::Context, pixels: &image::RgbaImage) {
    PreparedIcons::new(pixels).install(ctx);
}

pub fn quad(mesh: &mut egui::Mesh, points: [egui::Pos2; 4], uv: Rect, shade: u8) {
    let base = mesh.vertices.len() as u32;
    for (pos, uv) in points.into_iter().zip([
        uv.left_top(),
        uv.right_top(),
        uv.right_bottom(),
        uv.left_bottom(),
    ]) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv,
            color: Color32::from_gray(shade),
        });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

pub(crate) struct BlockIcon {
    pub texture: egui::TextureId,
    block: rustcraft_voxel::Block,
    first: u32,
    size: [usize; 2],
}

impl BlockIcon {
    fn new(block: rustcraft_voxel::Block, tile: usize, pages: &[egui::TextureHandle]) -> Self {
        let (page, first) = icon_address(tile);
        let atlas = &pages[page];
        Self {
            texture: atlas.id(),
            block,
            first,
            size: atlas.size(),
        }
    }

    #[cfg(test)]
    fn for_test(block: rustcraft_voxel::Block) -> Self {
        let (page, first) = icon_address(icon_tile(block, 0));
        let size = page_size(ICON_TILES, page);
        Self {
            texture: egui::TextureId::default(),
            block,
            first,
            size,
        }
    }

    // Variant tiles may start on any column, including a single shared
    // plant tile. Resolve from the same assignments as the game mesh.
    pub fn face(&self, tile: u32) -> usize {
        let tile = crate::terrain::tile_index(tile);
        if let Some((_, turn)) = crate::textures::glaze::decode(tile) {
            return turn as usize;
        }
        if self.block.launch_id() == 4328
            && let Some(index) = earthen::mark_index(tile)
        {
            return 3 + index;
        }
        if self.block == rustcraft_voxel::Block::StructureBlock
            && tile == crate::textures::logic::BLANK
        {
            return 0;
        }
        if self.block.is_head()
            && let Some(slot) = crate::textures::heads::index(tile)
        {
            return (slot % 5) as usize;
        }
        (0..if self.block.timber_axis() == Some(2)
            || (self.block.is_barrel() && self.block.barrel_front()[2] != 0)
            || matches!(self.block.launch_id(), 4291..=4293 | 4394..=4397)
            || self.block.automation().is_some()
        {
            4
        } else {
            3
        })
            .find(|&i| crate::terrain::tile_index(crate::terrain::face_tile(self.block, i)) == tile)
            .unwrap_or(0) as usize
    }

    pub fn uv(&self, face: usize, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let tile = if face < 3 || self.block.is_head() {
            self.first + face as u32
        } else {
            // Fourth faces can be noncontiguous within this page.
            icon_address(icon_tile(self.block, face)).1
        };
        let (u, v) = icon_texel(tile, 0, 0);
        let [width, height] = self.size.map(|n| n as f32);
        Rect::from_min_size(
            egui::pos2(
                (u as f32 + x + 0.05) / width,
                (v as f32 + y + 0.05) / height,
            ),
            egui::vec2((w - 0.1) / width, (h - 0.1) / height),
        )
    }
}

pub(crate) fn block_icon(ctx: &egui::Context, block: rustcraft_voxel::Block) -> Option<BlockIcon> {
    let icons = installed_icons(ctx)?;
    let id = block as usize;
    (icons.visible[id] || block.is_wall() || matches!(block.launch_id(), 35 | 147 | 148 | 171))
        .then(|| BlockIcon::new(block, icon_tile(block, 0), &icons.pages))
}

fn installed_icons(ctx: &egui::Context) -> Option<std::sync::Arc<Icons>> {
    ctx.data(|d| d.get_temp(egui::Id::new("item-atlas")))
}

// A 45° turn and about 28° of elevation. A unit cube fills 14 × 15¼
// design pixels, with more room for upright grain than for the lid.
// Use the same basis for the procedural fallback if a pack omits a tile.
const LEFT_LIGHT: u8 = 204;
const RIGHT_LIGHT: u8 = 146;

fn project(id: u16, x: f32, y: f32, z: f32) -> egui::Vec2 {
    match id {
        4381 => egui::vec2(x * 1.44 - z * 0.90, x * 0.36 + z * 0.50 - y * 1.59),
        4284 | 4285 => egui::vec2((x - z) * 0.46, (x + z) * 0.26 - y * 0.62),
        4288 => egui::vec2(x * 0.71 - z * 0.36, x * 0.12 + z * 0.27 - y * 0.71),
        4289 => egui::vec2((x - z) * 0.46, (x + z) * 0.24 - y * 0.46),
        4321 => egui::vec2(x * 0.94 - z * 0.6, x * 0.17 + z * 0.26 - y * 0.94),
        4322 => egui::vec2(x * 0.81 - z * 0.46, x * 0.16 + z * 0.28 - y * 1.1),
        4320 | 4323..=4326 => egui::vec2(x * 1.26 - z * 0.56, x * 0.18 + z * 0.32 - y * 1.29),
        // Separate the rails from the post, and retain the egg's taper.
        85 | 107 => egui::vec2(x * 0.40 - z * 0.72, (x + z) * 0.23 - y * 0.65),
        113 | 150 | 166 | 173 | 177 => {
            egui::vec2(x * 0.72 - z * 0.40, x * 0.19 + z * 0.26 - y * 0.65)
        }
        // A shallow view keeps the 2/16 edge visible even in a small slot.
        102 | 160 => egui::vec2(x * 0.655 - z * 0.53, x * 0.255 + z * 0.27 - y * 0.65),
        4302 => egui::vec2((x - z) * 0.56, (x + z) * 0.25 - y * 0.71),
        4304 => egui::vec2((x - z) * 0.70, (x + z) * 0.34 - y * 0.85),
        // Favor the expression without losing the projecting nose or the stride.
        4309..=4316 => egui::vec2(x * 0.78 - z * 0.45, x * 0.15 + z * 0.21 - y * 0.82),
        4354..=4366 => egui::vec2(x * 0.67 - z * 0.57, x * 0.18 + z * 0.23 - y * 0.69),
        122 => egui::vec2((x - z) * 0.49, (x + z) * 0.14 - y * 0.81),
        // Thin shafts need enough width to keep their two surfaces distinct.
        221 | 4177 => egui::vec2((x - z) * 0.81, (x + z) * 0.29 - y * 0.795),
        4174 | 4175 | 4179..=4186 => egui::vec2((x - z) * 0.88, (x + z) * 0.32 - y * 0.96),
        75 | 76 | 223 | 4176 => egui::vec2((x - z) * 0.9, (x + z) * 0.32 - y * 1.1),
        // Keep the narrow rim legible on a six-unit button face.
        206 => egui::vec2((x - z) * 1.125, (x + z) * 0.5625 - y * 1.375),
        _ => egui::vec2((x - z) * 7., (x + z) * 3.25 - y * 8.75) / 16.,
    }
}

// Center the projected silhouette, not the containing block cell. The
// extreme points can belong to different parts of a stair or fence.
fn icon_center(id: u16, parts: &[rustcraft_voxel::shape::Bounds]) -> egui::Vec2 {
    let mut extent = Rect::NOTHING;
    for part in parts {
        let [x, y, z] = part.min.map(f32::from);
        let [a, b, d] = part.max.map(f32::from);
        for p in [
            project(id, x, b, z),
            project(id, a, y, d),
            project(id, x, b, d),
            project(id, a, b, z),
        ] {
            extent.extend_with(p.to_pos2());
        }
    }
    extent.center().to_vec2()
}

// A slot shows a complete stretch of fence. The in-world post and its
// neighbor-dependent arms still use the normal block model. The nearer
// upright comes last because the inventory painter has no depth buffer.
fn rail_icon(id: u16) -> &'static [rustcraft_voxel::shape::Bounds] {
    use rustcraft_voxel::shape::Bounds;
    const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
        Bounds { min, max }
    }
    const FENCE: [Bounds; 4] = [
        piece([6, 0, 0], [10, 16, 4]),
        piece([7, 4, 4], [9, 7, 12]),
        piece([7, 11, 4], [9, 14, 12]),
        piece([6, 0, 12], [10, 16, 16]),
    ];
    const GATE: [Bounds; 5] = [
        piece([6, 3, 0], [10, 15, 3]),
        piece([7, 4, 3], [9, 7, 13]),
        piece([7, 7, 7], [9, 11, 9]),
        piece([7, 11, 3], [9, 14, 13]),
        piece([6, 3, 13], [10, 15, 16]),
    ];
    match id {
        85 => &FENCE,
        107 => &GATE,
        _ => &[],
    }
}

/// Inventory, Studio's default model and miniature stacks show the same
/// south face. Explicit world and State Browser poses never enter here.
pub(crate) fn item_pose(block: rustcraft_voxel::Block) -> rustcraft_voxel::Block {
    use rustcraft_voxel::Block;
    if block.command().is_some() {
        return block.command_pose([0, 0, 1], false);
    }
    if block.jigsaw().is_some() {
        return Block::jigsaw_pose([0, 0, 1], [0, 1, 0]);
    }
    if block.structure_mode().is_some() {
        return Block::StructureBlock;
    }

    if block.automation().is_some() {
        block.automation_pose([0, 0, 1], [0, 1, 0], false, false)
    } else if let Some(mask) = block.shelf_mask() {
        rustcraft_voxel::Block::chiseled_bookshelf(2, mask)
    } else if let Some((_, large)) = block.shelf() {
        rustcraft_voxel::Block::shelf_mushroom(2, large)
    } else if block.is_barrel() {
        block.barrel_pose(2, false)
    } else if let Some((_, hydration, wet)) = block.dried_ghast_state() {
        rustcraft_voxel::Block::dried_ghast(2, hydration, wet)
    } else if block.launch_id() == 4290 {
        rustcraft_voxel::Block::LecternSouth
    } else if block.bee_home()
        || block.is_wood_shelf()
        || block.launch_id() == 4329
        || block.vault_state().is_some()
        || block.copper_statue().is_some()
        || block.launch_id() == 4256
        || block.loom_turn().is_some()
        || matches!(block.launch_id(), 4294 | 4295)
    {
        block.facing([0., 0., -1.])
    } else {
        block
    }
}

// Resolve only the base model here. Keep the original stack when
// drawing the layers on a banner or the marks on a decorated pot.
pub(crate) fn model_block(stack: Stack) -> Option<rustcraft_voxel::Block> {
    if matches!(stack.id, 4257..=4272 | 4328) {
        rustcraft_survival::placement::block(stack)
    } else {
        rustcraft_voxel::Block::from_item(stack.id, stack.meta)
    }
}

fn textured(c: &Canvas<'_>, s: Stack) -> bool {
    if s.id == 50 {
        return false;
    }
    let Some(block) = model_block(s) else {
        return false;
    };
    let block = item_pose(block);
    if crate::machine_art::special(block) {
        fixtures::paint(c, block);
        return true;
    }
    let Some(icon) = block_icon(c.p.ctx(), block) else {
        return false;
    };
    let mut mesh = egui::Mesh::with_texture(icon.texture);
    let uv = |face, x, y, w, h| icon.uv(face, x, y, w, h);
    if matches!(s.id, 64 | 71) {
        for (panel, y) in [(1, 0.), (0, 8.)] {
            let rect = Rect::from_min_max(c.at([4., y]), c.at([12., y + 8.]));
            c.p.image(
                icon.texture,
                rect,
                uv(panel, 0., 0., 16., 16.),
                Color32::WHITE,
            );
        }
        return true;
    }
    if let Some(face) = flat_icon_face(block) {
        c.p.image(
            icon.texture,
            c.r,
            uv(face as usize, 0., 0., 16., 16.),
            Color32::WHITE,
        );
        if block.is_banner() && s.meta != 0 {
            // Keep the rack and handle of the ordinary portrait.
            banners::cloth(c.p, Rect::from_min_max(c.at([4., 2.]), c.at([12., 13.])), s);
        }
        return true;
    }
    let shape;
    let parts = match rail_icon(s.id) {
        [] => {
            // Show the wide face of a wooden button in the slot. A held
            // or placed button keeps its own orientation.
            let pose = if s.id == 206 {
                block.attached([0, 0, 1]).expect("wall button")
            } else {
                block
            };
            shape = rustcraft_voxel::shape::item(pose);
            crate::terrain::portable_parts(pose, &shape)
        }
        rails => rails,
    };
    // The slot painter has no depth buffer. Draw the near parts last.
    let ordered;
    let parts = if s.id == 4299
        && let [post, cap, near, end, wheel] = parts
    {
        // The near axle cover overlaps the wheel in the slot projection.
        ordered = [*post, *cap, *wheel, *near, *end];
        &ordered[..]
    } else if matches!(s.id, 118 | 4289)
        && let [base, west, east, north, south] = parts
    {
        ordered = [*base, *west, *north, *south, *east];
        &ordered[..]
    } else {
        parts
    };
    if parts.is_empty() {
        return false;
    }
    let mut center = icon_center(s.id, parts);
    if s.id == 4290 {
        // The portable desk rises two units at the far edge.
        center.y -= 8.75 / 16.;
    }
    let point = |x, y, z| {
        let xy = project(s.id, x, y + crate::terrain::lectern_rise(block, x, y, z), z) - center;
        c.at([8. + xy.x, 8. + xy.y])
    };
    for bounds in parts {
        project_part(&mut mesh, &icon, bounds, point);
    }
    if s.id == 4328
        && let Some([_, east, south, _]) = s.pot_faces(block.storage_turn())
    {
        // Unlike a repeating clay tile, each inscription reads left to
        // right from outside the pot. The east face runs toward -Z.
        for (item, shade, corners) in [
            (south, LEFT_LIGHT, [[3., 15.], [13., 15.]]),
            (east, RIGHT_LIGHT, [[15., 13.], [15., 3.]]),
        ] {
            if let Some(tile) = earthen::mark(item) {
                let [[x, z], [a, d]] = corners;
                quad(
                    &mut mesh,
                    [
                        point(x, 13., z),
                        point(a, 13., d),
                        point(a, 4., d),
                        point(x, 4., z),
                    ],
                    icon.uv(icon.face(crate::terrain::pack_tile(tile)), 3., 3., 10., 9.),
                    shade,
                );
            }
        }
    }
    c.p.add(mesh);
    true
}

fn project_part(
    mesh: &mut egui::Mesh,
    icon: &BlockIcon,
    bounds: &rustcraft_voxel::shape::Bounds,
    point: impl Fn(f32, f32, f32) -> egui::Pos2,
) {
    let block = icon.block;
    let uv = |face, x, y, w, h| icon.uv(face, x, y, w, h);
    let [left, right, top] =
        [2, 0, 1].map(|axis| crate::terrain::part_face(block, bounds, axis, true) as usize);
    let [x, y, z] = bounds.min.map(f32::from);
    let [a, b, d] = bounds.max.map(f32::from);
    // The pot neck starts at the next whole cell. Wrap its vertical
    // crop just like the world projection, keeping the same geometry.
    let v = if block.launch_id() == 4328 && y >= 16. {
        32. - b
    } else {
        16. - b
    };
    quad(
        mesh,
        [
            point(x, b, d),
            point(a, b, d),
            point(a, y, d),
            point(x, y, d),
        ],
        uv(left, x, v, a - x, b - y),
        LEFT_LIGHT,
    );
    // On the east wall, u increases with world z. Its near edge
    // has the larger z, just as it does in the terrain shader.
    let mut east = uv(right, z, v, d - z, b - y);
    std::mem::swap(&mut east.min.x, &mut east.max.x);
    quad(
        mesh,
        [
            point(a, b, d),
            point(a, b, z),
            point(a, y, z),
            point(a, y, d),
        ],
        east,
        RIGHT_LIGHT,
    );
    quad(
        mesh,
        [
            point(x, b, z),
            point(a, b, z),
            point(a, b, d),
            point(x, b, d),
        ],
        uv(top, x, z, a - x, d - z),
        255,
    );
}

// A portable bed represents both cells. Keep the head at the far end
// and draw the low supports before the quilt that covers their tops.
fn bed(c: &Canvas<'_>, stack: Stack) -> Option<()> {
    use rustcraft_voxel::{Block, shape};
    // The pillow belongs to a composite sprite. Preserve the whole-bed
    // fallback when the pack omits its wool, even with solid wool icons.
    if stack.id != 4173 && !installed_icons(c.p.ctx())?.visible[Block::Wool as usize] {
        return None;
    }
    let mut mesh = egui::Mesh::default();
    for (block, offset) in crate::terrain::bed_halves(stack.id, stack.meta)? {
        let shape = shape::item(block);
        let point = |x, y, z| {
            let d = project(26, x, y, z + offset) * 0.7;
            c.at([d.x, d.y])
        };
        let parts = shape.parts();
        for part in parts
            .iter()
            .filter(|b| b.min[1] == 0)
            .chain(parts.iter().filter(|b| b.min[1] > 0))
        {
            let material = crate::terrain::part_material(block, part);
            let icon = block_icon(c.p.ctx(), material)?;
            mesh.texture_id = icon.texture;
            project_part(&mut mesh, &icon, part, point);
        }
    }
    // The inset pillow raises just one corner of the projected outline.
    mesh.translate(c.r.center() - mesh.calc_bounds().center());
    c.p.add(mesh);
    Some(())
}

fn block(c: &Canvas<'_>, s: Stack) {
    if textured(c, s) {
        return;
    }
    if s.id == 50 {
        c.rect([6., 6.], [10., 15.], WOOD);
        c.rect([6., 6.], [7., 15.], shade(WOOD, 156));
        c.rect([6., 7.], [10., 8.], [92, 57, 44]);
        c.rect([5., 4.], [11., 7.], [209, 95, 35]);
        c.rect([5., 3.], [11., 5.], GOLD);
        c.rect([6., 2.], [10., 4.], [255, 225, 106]);
        c.rect([7., 1.], [9., 4.], WHITE);
        return;
    }
    if matches!(s.id, 37 | 38 | 6 | 31 | 250) {
        c.rect([7., 6.], [9., 15.], [64, 126, 55]);
        c.rect([4., 9.], [8., 11.], [98, 156, 65]);
        c.rect([9., 8.], [12., 10.], [85, 139, 61]);
        let petals = block_color(s.id, s.meta);
        c.rect([4., 3.], [12., 6.], petals);
        c.rect([6., 1.], [10., 8.], petals);
        if s.id == 37 || s.id == 38 {
            c.rect([7., 4.], [9., 6.], WHITE);
        }
        return;
    }
    match s.id {
        85 | 107 | 113 | 101 | 106 => {
            let col = match s.id {
                113 => [104, 52, 62],
                101 => STEEL,
                106 => [69, 134, 57],
                _ => WOOD,
            };
            for x in [2., 11.] {
                c.rect([x, 1.], [x + 3., 15.], col);
            }
            for y in [4., 9.] {
                c.rect([1., y], [15., y + 2.], shade(col, 210));
            }
            if s.id == 107 {
                c.line([4., 5.], [12., 10.], 1.7, col);
            }
            return;
        }
        _ => {}
    }
    let rgb = block_color(s.id, s.meta);
    let point = |x: f32, y: f32, z: f32| {
        let xy = project(0, x - 8., y - 8., z - 8.);
        [8. + xy.x, 8. + xy.y]
    };
    let [back, left, front, right] = [
        point(0., 16., 0.),
        point(0., 16., 16.),
        point(16., 16., 16.),
        point(16., 16., 0.),
    ];
    let lower = point(16., 0., 16.);
    c.poly(&[back, right, front, left], rgb);
    let side = if s.id == 2 { WOOD } else { rgb };
    c.poly(
        &[left, front, lower, point(0., 0., 16.)],
        shade(side, LEFT_LIGHT),
    );
    c.poly(
        &[front, right, point(16., 0., 0.), lower],
        shade(side, RIGHT_LIGHT),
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
            c.line(left, front, 1.4, shade(rgb, 210));
            c.line(front, right, 1.4, shade(rgb, 170));
        }
        _ => {}
    }
}
pub fn icon(p: &Painter, r: Rect, s: Stack) {
    // Studio also exposes a placed-bed stack under the block number.
    let s = if s.id == 26 {
        Stack { id: 355, ..s }
    } else {
        s
    };
    if matches!(s.id, 355 | 4173) && bed(&Canvas { p, r }, s).is_some() {
        return;
    }
    if !sprite_item(s.id) {
        block(&Canvas { p, r }, s);
        return;
    }
    if let Some(image) = sprites::trimmed_armor(s).or_else(|| dyed_tack(s)) {
        // At most one piece per slot. Painting runs directly avoids a new
        // texture allocation for every one of the possible leather colors.
        let cell = r.size() / 16.;
        for y in 0..16 {
            let mut x = 0;
            while x < 16 {
                let [red, green, blue, alpha] = image[(x, y)].0;
                let start = x;
                x += 1;
                while x < 16 && image[(x, y)] == image[(start, y)] {
                    x += 1;
                }
                if alpha != 0 {
                    let a = r.min + cell * egui::vec2(start as f32, y as f32);
                    let b = r.min + cell * egui::vec2(x as f32, (y + 1) as f32);
                    p.rect_filled(
                        Rect::from_min_max(a, b),
                        0.,
                        Color32::from_rgb(red, green, blue),
                    );
                }
            }
        }
        return;
    }
    let [x, y] = sprite_origin(s).map(|v| v as f32);
    let uv = Rect::from_min_size(
        sprite_uv(x + 0.01, y + 0.01),
        sprite_uv(15.98, 15.98).to_vec2(),
    );
    p.image(sprite_texture(p.ctx()).id(), r, uv, Color32::WHITE);
}

#[test]
fn inventory_pigment_tracks_each_material_shade_and_cutout() {
    use rustcraft_voxel::Block::*;
    // Dark cutout, translucent midtone and bright edge on the same face.
    let paint = [[8, 48, 36, 0], [79, 117, 91, 128], [241, 230, 223, 255]];
    let pack =
        image::RgbaImage::from_fn(256, 384, |x, _| image::Rgba(paint[(x % 16) as usize % 3]));
    let (baked, visible) = icon_pixels(&pack);
    let samples = |block| {
        assert!(visible[block as usize]);
        let tile = icon_tile(block, 0) as u32;
        [0, 1, 2].map(|x| icon_pixel(&baked, tile, x, 0).0)
    };
    assert_eq!(samples(Stone), paint);
    assert_eq!(
        samples(SprucePlanks),
        [[62, 40, 24, 0], [89, 57, 35, 128], [147, 95, 58, 255]]
    );
    assert_eq!(
        samples(BirchPlanks),
        [
            [119, 105, 70, 0],
            [170, 150, 100, 128],
            [255, 248, 167, 255]
        ]
    );
    assert_eq!(
        samples(SpruceLeaves),
        [[22, 53, 38, 0], [50, 117, 85, 128], [70, 164, 119, 255]]
    );
    assert_eq!(
        samples(BlueStainedGlass),
        [[63, 91, 150, 87], [59, 86, 141, 156], [145, 168, 218, 225]]
    );
    assert_eq!(
        samples(RedWool),
        [[128, 30, 25, 255], [121, 28, 23, 255], [169, 39, 33, 255]]
    );
}

#[test]
fn inventory_pixels_follow_pack_edits_and_differentiate_variants() {
    use rustcraft_voxel::Block;
    let mut pack = crate::textures::original();
    pack[(48, 0)] = image::Rgba([0, 17, 43, 255]);
    let (pixels, visible) = icon_pixels(&pack);
    assert!(pixels.iter().all(|p| p.height().is_power_of_two()));
    assert!(
        pixels
            .iter()
            .map(|p| p.len() / (4 * 16 * 16))
            .sum::<usize>()
            >= ICON_TILES
    );
    let face = |b: Block| {
        let i = b as u32 * 3;
        icon_pixel(&pixels, i, 0, 0)
    };
    assert_eq!(face(Block::Stone), image::Rgba([0, 17, 43, 255]));
    assert_eq!(face(Block::BrickSlab), face(Block::Bricks));
    assert_ne!(face(Block::BrickSlab), face(Block::WoodenSlab));
    assert_ne!(face(Block::BlueWool), face(Block::RedWool));
    assert!(visible[Block::Rose as usize]);
}

#[test]
fn bed_quilts_keep_their_color_in_both_looks_and_have_dedicated_item_sprites() {
    use rustcraft_voxel::Block;
    use std::collections::HashSet;
    let mut origins: HashSet<_> = rustcraft_survival::ITEMS
        .iter()
        .filter(|d| sprite_item(d.id) && d.id != 355)
        .map(|d| sprite_origin(Stack::one(d.id)))
        .collect();
    let mut items = HashSet::new();
    for meta in 0..16 {
        let [x, y] = sprite_origin(Stack {
            meta,
            ..Stack::one(355)
        });
        assert!(origins.insert([x, y]));
        let pixels = (0..256)
            .map(|i| sprite_sheet()[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(items.insert(pixels));
    }
    for look in crate::textures::Look::ALL {
        let (pixels, visible) = icon_pixels(&look.terrain());
        let mut quilts = HashSet::new();
        for meta in 0..16 {
            let foot = Block::from_item(26, meta).unwrap().facing([0., 0., -1.]);
            let head = foot.bed_partner([0; 3]).unwrap().1;
            let face = |block: Block, side| {
                assert!(visible[block as usize]);
                let tile = block as u32 * 3 + side;
                (0..256)
                    .map(|i| icon_pixel(&pixels, tile, i % 16, i / 16).0)
                    .collect::<Vec<_>>()
            };
            assert_eq!(face(foot, 1), face(head, 1));
            assert_eq!(face(foot, 2), face(Block::Bed, 2));
            assert!(quilts.insert(face(head, 1)), "{look:?} {head:?}");
        }
    }
}

#[test]
fn stone_slab_slots_still_honor_custom_faces_independently() {
    use rustcraft_voxel::Block;
    let mut pack = crate::textures::Look::Classic.terrain();
    for id in [43, 44] {
        for face in 0..3 {
            let tile = id * 3 + face;
            for i in 0..256 {
                pack[(tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16)] =
                    image::Rgba([id as u8, face as u8, i as u8, 255]);
            }
        }
    }
    let (atlas, _) = icon_pixels(&pack);
    let mut checked = 0;
    for &b in Block::ALL {
        let id = b.launch_id();
        if matches!(id, 43 | 44) && b.variant() == 0 {
            checked += 1;
            for face in 0..3 {
                let tile = icon_tile(b, face);
                assert_eq!(
                    crate::terrain::face_tile(b, face as u32),
                    u32::from(id) * 3 + face as u32
                );
                for i in 0..256 {
                    assert_eq!(
                        icon_pixel(&atlas, tile as u32, i % 16, i / 16).0,
                        [id as u8, face as u8, i as u8, 255]
                    );
                }
            }
        }
    }
    assert_eq!(checked, 5);
}

#[test]
fn plank_icons_retain_the_pack_grain_in_both_looks() {
    use rustcraft_voxel::Block::{BirchPlanks, Planks, SprucePlanks};
    for look in crate::textures::Look::ALL {
        let (pixels, visible) = icon_pixels(&look.terrain());
        for face in 0..3 {
            let [dark, oak, light] = [SprucePlanks, Planks, BirchPlanks].map(|block| {
                assert!(visible[block as usize]);
                assert_eq!(crate::terrain::face_tile(block, face) & 511, 15 + face);
                let tile = block as u32 * 3 + face;
                let mut range = (255, 0);
                let mut total = 0;
                for i in 0..256 {
                    let pixel = icon_pixel(&pixels, tile, i % 16, i / 16);
                    range.0 = range.0.min(pixel[1]);
                    range.1 = range.1.max(pixel[1]);
                    total += u32::from(pixel[1]);
                }
                // A low-contrast board reads as a solid brown or cream
                // cube once its grooves are reduced to a few slot pixels.
                assert!(
                    range.1 - range.0 >= 30,
                    "{look:?} {block:?} face {face} {range:?}"
                );
                total / 256
            });
            assert!(
                dark + 20 < oak && oak + 20 < light,
                "{look:?} {dark} {oak} {light}"
            );
        }
    }
}

#[test]
fn flat_icons_only_require_the_face_shown_in_the_slot() {
    use rustcraft_voxel::Block;
    let mut pack = image::RgbaImage::new(256, 384);
    for (block, face) in [
        (Block::LilyPad, 1),
        (Block::Rose, 0),
        (Block::Ladder, 0),
        (Block::Stone, 1),
    ] {
        let tile = crate::terrain::source_tile(block, face) & 511;
        pack[(tile % 16 * 16, tile / 16 * 16)] = image::Rgba([50, 123, 42, 255]);
    }
    let (_, visible) = icon_pixels(&pack);
    assert!(visible[Block::LilyPad as usize]);
    assert!(visible[Block::Rose as usize]);
    assert!(visible[Block::Ladder as usize]);
    assert!(!visible[Block::Stone as usize]);
}

#[test]
fn equipped_faces_resolve_variant_tiles_in_inventory() {
    use rustcraft_voxel::Block;
    for &block in &Block::ALL[1..] {
        let icon = BlockIcon::for_test(block);
        for face in 0..3 {
            let tile = crate::terrain::face_tile(block, face);
            let index = icon.face(tile | crate::terrain::MINIATURE | (255 << 9));
            assert_eq!(
                crate::terrain::face_tile(block, index as u32),
                tile,
                "{block:?}"
            );
            let uv = icon.uv(index, 0., 0., 16., 16.);
            assert!(uv.min.x >= 0. && uv.min.y >= 0. && uv.max.x <= 1. && uv.max.y <= 1.);
        }
    }
}

#[test]
fn missing_or_faded_wool_faces_preserve_pigment_and_shape_in_inventory() {
    use crate::textures::variants;
    use image::Rgba;
    use rustcraft_voxel::Block;

    let mut pack = crate::textures::original();
    let faces = [
        Rgba([255, 0, 95, 0]),
        Rgba([36, 64, 75, 128]),
        Rgba([198, 202, 240, 255]),
    ];
    for (face, paint) in faces.iter().enumerate() {
        let tile = 35 * 3 + face as u32;
        for i in 0..256 {
            pack[icon_texel(tile, i % 16, i / 16)] = *paint;
        }
    }
    let (pixels, visible) = icon_pixels(&pack);
    let ctx = egui::Context::default();
    install(&ctx, &pack);
    for meta in 0..16 {
        for id in [35, 171, 147, 148] {
            let block = Block::from_item(id, meta).unwrap();
            let base = block_color(id, meta);
            assert!(!visible[block as usize]);
            assert!(block_icon(&ctx, block).is_some(), "{id}:{meta}");
            for (face, paint) in faces.iter().copied().enumerate() {
                let tile = icon_tile(block, face) as u32;
                let texel = icon_pixel(&pixels, tile, 4, 11);
                let lit = if meta == 0 {
                    paint
                } else {
                    variants::tint(paint, block)
                };
                assert_eq!(texel[3], 255);
                for c in 0..3 {
                    let coverage = f32::from(paint[3]) / 255.;
                    let expected =
                        f32::from(base[c]) * (1. - coverage) + f32::from(lit[c]) * coverage;
                    assert_eq!(texel[c], expected.round() as u8);
                }
            }
        }
    }
}

#[test]
fn all_concrete_and_powder_icons_retain_their_terrain_mask_and_pigment() {
    use crate::textures::{Look, variants};
    use rustcraft_voxel::Block;
    let mut seen = std::collections::HashSet::new();
    for look in [Look::Classic, Look::Storybook] {
        let pack = look.terrain();
        let (baked, visible) = icon_pixels(&pack);
        for (id, source) in [(251, 1), (252, 2)] {
            for meta in 0..16 {
                let block = Block::from_item(id, meta).unwrap();
                assert!(visible[block as usize]);
                let base = crate::terrain::color(block, 1, true);
                assert_eq!(
                    block_color(id, meta),
                    base.map(|c| (c * 255.).round() as u8)
                );
                for face in 0..3 {
                    let tile = block as u32 * 3 + face;
                    let mut colors = Vec::new();
                    for i in 0..256 {
                        let px = icon_pixel(&baked, tile, i % 16, i / 16);
                        let expected = variants::tint(pack[(source * 16 + i % 16, i / 16)], block);
                        assert_eq!(px, expected);
                        colors.push(px.0);
                    }
                    if face == 0 {
                        assert!(seen.insert(colors));
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), 64);
}

#[test]
fn incubation_icons_always_show_one_uncracked_or_dry_item() {
    use crate::textures::{Look, incubation};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let art = incubation::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4373..=4376))
        {
            assert_eq!(material_stack(b), Stack::one(b.launch_id()));
            assert_eq!(flat_icon_face(b), Some(0));
            assert!(visible[b as usize]);
            let tile = icon_tile(b, 0) as u32;
            let slot = incubation::index(incubation::icon(b.launch_id()).unwrap()).unwrap();
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        icon_pixel(&pages, tile, x, y),
                        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                        "{b:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn flower_icons_keep_the_full_bloom_while_pots_use_the_smaller_cutout() {
    use crate::{
        terrain,
        textures::{Look, flora, pots},
    };
    use rustcraft_voxel::Block;

    for look in Look::ALL {
        let pack = look.terrain();
        let art = flora::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for meta in 0..13 {
            let block = Block::from_item(250, meta).unwrap();
            assert!(visible[block as usize], "{block:?}");
            assert_eq!(flat_icon_face(block), Some(0));
            let face = terrain::tile_index(terrain::face_tile(block, 0));
            let slot = flora::index(face).unwrap();
            assert_eq!(slot, meta as u32);
            assert_eq!(flora::index(pots::plant_tile(block)), Some(slot + 13));
            let icon = icon_tile(block, 0) as u32;
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        icon_pixel(&icons, icon, x, y),
                        art[(16 * slot + x, y)],
                        "{block:?} ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn resource_icons_and_turned_faces_match_the_packed_terrain_in_both_looks() {
    use crate::{
        terrain,
        textures::{Look, resources},
    };
    use rustcraft_voxel::Block;
    assert_eq!((resources::FIRST, resources::TOP), (1852, 1536));
    for look in Look::ALL {
        let pack = look.terrain();
        let painted = resources::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        let mut count = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4096..=4102))
        {
            count += 1;
            assert!(visible[b as usize], "{b:?}");
            assert_eq!(material_stack(b), Stack::one(b.launch_id()));
            if let Some((_, axis)) = b.stone_pillar() {
                for normal in 0..3 {
                    for positive in [true, false] {
                        let f = terrain::face_index(b, normal, positive);
                        assert_eq!(f, [[1, 2, 2], [0, 1, 0], [2, 0, 1]][axis][normal], "{b:?}");
                    }
                }
            }
            for f in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, f));
                let slot = u32::from(b.launch_id() - 4096) * 3 + f;
                assert_eq!(resources::index(tile), Some(slot));
                let icon = icon_tile(b, f as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, icon, x, y),
                            painted[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} f{f} ({x}, {y})"
                        );
                    }
                }
            }
        }
        assert_eq!(count, 11);
    }
}

#[test]
fn ore_inventory_and_world_share_all_27_faces_in_both_looks() {
    use crate::{
        terrain,
        textures::{Look, ores, quarry},
    };
    use rustcraft_voxel::Block;
    assert!(sprite_item(647));
    assert_eq!(
        sprite_origin(Stack::one(647)),
        [(949 % 16) * 16, (949 / 16) * 16]
    );
    assert_eq!((ores::FIRST, ores::TOP), (1897, 1600));
    for look in Look::ALL {
        let pack = look.terrain();
        let painted = ores::sheet(&pack, &quarry::sheet(&pack));
        let (icons, visible) = icon_pixels(&pack);
        let mut seen = [false; 27];
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4103..=4110))
        {
            let id = b.launch_id();
            assert!(!sprite_item(id));
            assert!(visible[b as usize], "{b:?}");
            assert_eq!(material_stack(b), Stack::one(id));
            for f in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, f));
                let first = if b == Block::DeepslateGlowingOre {
                    24
                } else {
                    u32::from(id - 4103) * 3
                };
                let slot = first + f;
                assert_eq!(ores::index(tile), Some(slot), "{b:?} f{f}");
                assert!(!std::mem::replace(&mut seen[slot as usize], true));
                let icon = icon_tile(b, f as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, icon, x, y),
                            painted[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} f{f} ({x}, {y})"
                        );
                    }
                }
            }
        }
        assert_eq!(seen, [true; 27]);
    }
}

#[test]
fn trophy_portraits_share_all_five_projected_faces_with_the_world() {
    use crate::textures::{Look, heads};
    for look in Look::ALL {
        let pack = look.terrain();
        let pixels = heads::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        for &b in rustcraft_voxel::Block::ALL.iter().filter(|b| b.is_head()) {
            assert!(visible[b as usize]);
            let icon = BlockIcon::for_test(b);
            let first = icon_tile(b.head().unwrap().base, 0);
            for face in 0..5 {
                let tile = crate::terrain::face_tile(b, face);
                assert_eq!(icon.face(tile), face as usize);
                let dest = icon_tile(b, face as usize);
                assert_eq!(dest, first + face as usize);
                assert_eq!(icon_address(dest).0, icon_address(first).0);
                if b != b.head().unwrap().base {
                    continue;
                }
                let slot = heads::index(crate::terrain::tile_index(tile)).unwrap();
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&pages, dest as u32, x, y),
                            pixels[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn masonry_faces_agree_across_cuts_icons_and_terrain() {
    use crate::{
        terrain,
        textures::{Look, finishes, prism},
    };
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let paints = finishes::sheets(&pack);
        let (icons, visible) = icon_pixels(&pack);
        let mut count = 0;
        for &block in Block::ALL {
            let id = block.launch_id();
            let expected = match id {
                4148 | 4150 | 4151 => (1, 0, true),
                4149 => (1, 3, true),
                4152 => (1, 6, true),
                4153 => {
                    assert!(visible[block as usize]);
                    for face in 0..3 {
                        assert_eq!(
                            terrain::face_tile(block, face),
                            terrain::face_tile(Block::Planks, face)
                        );
                        let plank = icon_tile(Block::Planks, face as usize) as u32;
                        let slab = icon_tile(block, face as usize) as u32;
                        for y in 0..16 {
                            for x in 0..16 {
                                assert_eq!(
                                    icon_pixel(&icons, slab, x, y),
                                    icon_pixel(&icons, plank, x, y)
                                );
                            }
                        }
                    }
                    continue;
                }
                4154 => (2, 0, false),
                4155..=4158 => (2, 1, false),
                4159..=4162 => (2, 2, false),
                4171 => (2, 3, false),
                4172 => (2, 4, false),
                4163..=4170 => {
                    let lamp = block.copper_bulb().unwrap();
                    (
                        3,
                        4 * u32::from(lamp.finish % 4)
                            + 2 * u32::from(lamp.lit)
                            + 16 * u32::from(lamp.powered),
                        true,
                    )
                }
                4122..=4147 => {
                    let relative = u32::from(id - 4122);
                    let form = relative % 13;
                    let cut = if form < 4 { form } else { (form - 4) % 3 };
                    (0, (relative / 13 * 4 + cut) * 3, true)
                }
                _ => continue,
            };
            count += 1;
            assert!(visible[block as usize], "{block:?}");
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(block, face));
                let (sheet, slot) = finishes::index(tile).unwrap();
                let (top, pixels) = &paints[sheet];
                assert_eq!(
                    (sheet, slot),
                    (
                        expected.0,
                        expected.1
                            + if expected.0 == 3 {
                                face.min(1)
                            } else if expected.2 {
                                face
                            } else {
                                0
                            }
                    ),
                    "{block:?}"
                );
                assert_eq!(tile - prism::FIRST, *top - prism::TOP + slot);
                let icon = icon_tile(block, face as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, icon, x, y),
                            pixels[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{block:?} {face} ({x},{y})"
                        );
                    }
                }
            }
        }
        assert_eq!(count, 255);
    }
}

#[test]
fn ocean_cuts_share_their_parent_swatch_in_both_packs() {
    use crate::{
        terrain,
        textures::{Look, prism},
    };
    use rustcraft_voxel::Block;
    for (id, slot) in [(648, 950), (649, 951), (650, 952), (651, 953), (652, 954)] {
        assert!(sprite_item(id));
        assert_eq!(
            sprite_origin(Stack::one(id)),
            [(slot % 16) * 16, (slot / 16) * 16]
        );
    }
    assert_eq!((prism::FIRST, prism::TOP), (1929, 1632));
    for look in Look::ALL {
        let pack = look.terrain();
        let painted = prism::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        let mut cases = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4111..=4121))
        {
            cases += 1;
            let id = b.launch_id();
            assert!(!sprite_item(id));
            assert!(visible[b as usize], "{b:?}");
            let slot = [0, 22, 23, 24, 0, 22, 23, 0, 22, 23, 0][usize::from(id - 4111)];
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, face));
                assert_eq!(prism::index(tile), Some(slot), "{b:?} f{face}");
                let icon = icon_tile(b, face as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, icon, x, y),
                            painted[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} f{face} ({x},{y})"
                        );
                    }
                }
            }
        }
        assert_eq!(cases, 69);
    }
}

#[test]
fn mud_icons_sample_the_same_tiles_as_every_world_pose() {
    use crate::{
        terrain,
        textures::{Look, earth},
    };
    use rustcraft_voxel::Block;

    // Row origins shared with block_color in voxel.wgsl. Growing the atlas
    // must leave the previous row and every existing selector undisturbed.
    assert_eq!(crate::textures::chests::TOP, 1376);
    assert_eq!((earth::FIRST, earth::TOP), (1792, 1456));
    for look in Look::ALL {
        let pack = look.terrain();
        let pixels = earth::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 242..=246))
        {
            assert!(visible[b as usize], "{b:?}");
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, face));
                let slot = u32::from(b != Block::PackedMud);
                assert_eq!(earth::index(tile), Some(slot), "{b:?}");
                let icon = icon_tile(b, face as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, icon, x, y),
                            pixels[(16 * slot + x, y)],
                            "{b:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn wall_icons_keep_their_parent_faces_and_a_visible_profile_after_pack_changes() {
    use rustcraft_voxel::Block;
    for look in crate::textures::Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        for b in Block::ALL.iter().copied().filter(|b| b.is_wall()) {
            let parent = b.wall_source().unwrap();
            assert!(visible[b as usize]);
            for face in 0..3 {
                let tile = icon_tile(b, face) as u32;
                let material = icon_tile(parent, face) as u32;
                for i in 0..256 {
                    assert_eq!(
                        icon_pixel(&icons, tile, i % 16, i / 16),
                        icon_pixel(&icons, material, i % 16, i / 16),
                        "{b:?} {face}"
                    );
                }
            }
        }
    }
    let pack = image::RgbaImage::new(256, 384);
    let (icons, _) = icon_pixels(&pack);
    let mut colors = std::collections::BTreeSet::new();
    for b in Block::ALL.iter().copied().filter(|b| b.is_wall()) {
        colors.insert(icon_pixel(&icons, icon_tile(b, 0) as u32, 8, 8).0);
        for face in 0..3 {
            let tile = icon_tile(b, face) as u32;
            assert!(
                (0..256).all(|i| icon_pixel(&icons, tile, i % 16, i / 16)[3] == 255),
                "{b:?}"
            );
        }
    }
    assert_eq!(colors.len(), 37);
}

#[test]
fn masonry_slab_icons_read_extended_faces_in_both_looks() {
    use rustcraft_voxel::Block;
    for look in crate::textures::Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let row = crate::textures::masonry::row(&pack);
        for (block, index) in [
            (Block::ChiseledNetherBricks, 10),
            (Block::SmoothStoneSlab, 11),
            (Block::EmeraldOre, 12),
            (Block::DeepslateEmeraldOre, 13),
            (Block::EmeraldBlock, 14),
        ] {
            assert!(visible[block as usize]);
            let face = icon_tile(block, 0) as u32;
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(icon_pixel(&icons, face, x, y), row[(16 * index + x, y)]);
                }
            }
        }
    }
}

#[test]
fn glazed_icons_and_miniatures_address_the_same_four_rotations_in_both_looks() {
    use crate::{
        terrain,
        textures::{Look, glaze},
    };
    use rustcraft_voxel::Block;
    let mut selectors = std::collections::BTreeSet::new();
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let motifs = glaze::row(&pack);
        for color in 0..16 {
            let stack = rustcraft_survival::Stack {
                id: 235,
                meta: color,
                count: 1,
            };
            let block = Block::from_item(235, color).unwrap();
            let icon = BlockIcon::for_test(block);
            assert!(visible[block as usize]);
            for rotation in 0..4 {
                let selector = terrain::face_tile(block, rotation);
                selectors.insert(selector);
                assert!(matches!(selector, 434..=479 | 481..=498));
                let index = selector - 434 - u32::from(selector > 480);
                assert_eq!(index, u32::from(block.variant()) + 16 * rotation);
                let face = icon.face(selector | terrain::MINIATURE | crate::terrain::BRIGHT);
                assert_eq!(face as u32, rotation);
                let target = icon_tile(block, face) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        // The shader reads one of the sixteen physical tiles
                        // at y=400. Evaluate the four turns independently.
                        let (mut u, mut v) = (x, y);
                        for _ in 0..index / 16 {
                            (u, v) = (v, 15 - u);
                        }
                        let texel = motifs[((index % 16) * 16 + u, v)];
                        assert_eq!(texel[3], 255);
                        assert_eq!(icon_pixel(&icons, target, x, y), texel);
                    }
                }
            }
            let mut model = Vec::new();
            crate::avatars::miniature(&mut model, [1., 2., 3.], 0.8, stack);
            assert_eq!(model.len(), 36);
            for (i, face) in model.as_chunks::<6>().0.iter().enumerate() {
                let turn = terrain::face_index(block, i / 2, i % 2 == 1);
                let selector = terrain::face_tile(block, turn);
                assert!(
                    face.iter()
                        .all(|v| v.tile & 511 == selector && v.tile & terrain::MINIATURE != 0)
                );
            }
        }
    }
    assert_eq!(selectors.len(), 64);
}

#[test]
fn dark_glass_keeps_a_visible_rim_on_dark_slots() {
    use crate::textures::Look;
    use rustcraft_voxel::Block;
    for look in [Look::Classic, Look::Storybook] {
        let (atlas, _) = icon_pixels(&look.terrain());
        for id in [160, 253] {
            let block = Block::from_item(id, 15).unwrap();
            let face = icon_tile(block, 0) as u32;
            let pixels = (0..256).map(|i| icon_pixel(&atlas, face, i % 16, i / 16).0);
            let bright = pixels.filter(|p| p[3] > 200 && p[1] >= 95).count();
            assert!(
                bright >= 16,
                "{look:?} {id} only {bright} bright edge samples"
            );
        }
    }
}

#[test]
fn glass_icons_and_tinted_pane_sheets_respect_builtin_and_player_masks() {
    use crate::textures::Look;
    use rustcraft_voxel::Block;
    let custom = image::RgbaImage::from_fn(256, 384, |x, _| match x % 16 {
        0 => image::Rgba([0, 0, 0, 255]),
        1 => image::Rgba([255, 255, 255, 255]),
        _ => image::Rgba([0, 0, 0, 0]),
    });
    for pack in [Look::Classic.terrain(), Look::Storybook.terrain(), custom] {
        let original = pack.clone();
        let (baked, visible) = icon_pixels(&pack);
        assert_eq!(pack, original);
        for (id, source) in [(160, 102), (253, 20)] {
            for meta in 0..16 {
                let b = Block::from_item(id, meta).unwrap();
                assert!(visible[b as usize]);
                assert_eq!(flat_icon_face(b), None);
                let rgb = block_color(id, meta);
                assert_eq!(rgb, DYES[meta as usize]);
                let mut coverage = [false; 2];
                for face in 0..3 {
                    let src = source * 3 + face;
                    let dst = b as u32 * 3 + face;
                    assert_eq!(
                        crate::terrain::source_tile(b, face),
                        crate::terrain::VARIANT_TINT | src
                    );
                    for i in 0..256 {
                        let sample = |tile: u32| (tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16);
                        let alpha = pack[sample(src)][3];
                        let out = icon_pixel(&baked, dst, i % 16, i / 16);
                        assert_eq!(out[3], 87 + (138 * u16::from(alpha) / 255) as u8);
                        if alpha == 0 {
                            coverage[0] = true;
                            assert_eq!(out.0[..3], rgb);
                        }
                        coverage[1] |= alpha == 255;
                    }
                }
                assert_eq!(coverage, [true, true]);
            }
        }
    }
}

#[test]
fn timber_keeps_both_end_faces_and_turns_the_grain_in_each_plane() {
    use crate::{
        terrain::{MINIATURE, face_index, face_tile, source_tile, tile_index},
        textures::{Look, timber, variants},
    };
    use rustcraft_voxel::Block;
    for (idx, mut pack) in [
        Look::Classic.terrain(),
        Look::Storybook.terrain(),
        Look::Classic.terrain(),
    ]
    .into_iter()
    .enumerate()
    {
        if idx == 2 {
            for n in 0..256 {
                for face in 0..3 {
                    pack[((3 + face) * 16 + n % 16, 48 + n / 16)] = image::Rgba([
                        31 * (face + 1) as u8,
                        n as u8,
                        174,
                        if n == 7 { 0 } else { 203 },
                    ]);
                }
            }
        }
        let logs = timber::sheet(&pack, &variants::row(&pack));
        let bundles = crate::textures::joinery::sheet(&pack);
        let (pixels, visible) = icon_pixels(&pack);
        let mut counts = [0; 3];
        for &block in Block::ALL {
            let Some(direction) = block.timber_axis() else {
                continue;
            };
            counts[direction] += 1;
            assert!(visible[block as usize]);
            let icon = BlockIcon::for_test(block);
            let upright = block.attached([0, 1, 0]).unwrap();
            for axis in 0..3 {
                for sign in [true, false] {
                    let face = face_index(block, axis, sign);
                    let tile = face_tile(block, face);
                    let source = tile_index(source_tile(block, face));
                    let cap = axis == direction && matches!(block.launch_id(), 17 | 151 | 204);
                    assert_eq!(
                        source,
                        51 + if cap { if sign { 1 } else { 2 } } else { 0 },
                        "{block:?} face {face}"
                    );
                    let (sheet, index) = if block.launch_id() == 204 {
                        (
                            &bundles,
                            crate::textures::joinery::index(tile_index(tile)).unwrap(),
                        )
                    } else if let Some(index) = timber::index(tile_index(tile)) {
                        (&logs, index)
                    } else {
                        assert!(direction == 1 && block.launch_id() == 17 && block.variant() < 3);
                        continue;
                    };
                    let icon_face = icon.face(tile | MINIATURE | (255 << 9));
                    assert_eq!(face_tile(block, icon_face as u32), tile);
                    let target = icon_tile(block, icon_face) as u32;
                    let turn =
                        axis != direction && direction != 1 && !(axis == 1 && direction == 2);
                    for i in 0..256 {
                        let (x, y) = (i % 16, i / 16);
                        let texel = sheet[(index % 16 * 16 + x, index / 16 * 16 + y)];
                        assert_eq!(
                            texel,
                            icon_pixel(&pixels, target, x, y),
                            "{block:?} face {face}"
                        );
                        let (u, v) = if turn { (y, x) } else { (x, y) };
                        let parent = icon_tile(upright, if cap { face as usize } else { 0 }) as u32;
                        assert_eq!(
                            texel,
                            icon_pixel(&pixels, parent, u, v),
                            "{block:?} axis {axis}"
                        );
                        if idx == 2 {
                            assert_eq!(
                                texel[3],
                                pack[(source % 16 * 16 + u, source / 16 * 16 + v)][3]
                            );
                        } else {
                            assert_eq!(texel[3], 255);
                        }
                    }
                }
            }
        }
        assert_eq!(counts, [50; 3]);
    }
}

#[test]
fn switch_icons_reuse_the_full_plank_or_metal_face_in_both_looks() {
    use rustcraft_voxel::Block;
    for look in crate::textures::Look::ALL {
        let (pixels, visible) = icon_pixels(&look.terrain());
        let mut materials = std::collections::HashSet::new();
        let mut count = 0;
        for &b in Block::ALL {
            let source = match b.launch_id() {
                72 | 206 => Block::from_item(5, b.variant().into()).unwrap(),
                207 => Block::GoldBlock,
                208 => Block::IronBlock,
                _ => continue,
            };
            assert!(visible[b as usize], "{b:?}");
            assert!(!crate::machine_art::special(b));
            let face = |block, side| {
                let tile = icon_tile(block, side) as u32;
                (0..256)
                    .map(|n| icon_pixel(&pixels, tile, n % 16, n / 16).0)
                    .collect::<Vec<_>>()
            };
            for side in 0..3 {
                assert_eq!(face(b, side), face(source, side), "{b:?} side {side}");
            }
            materials.insert(face(b, 1));
            count += 1;
        }
        assert_eq!((count, materials.len()), (370, 15));
    }
}

#[test]
fn copper_icon_pixels_and_crops_follow_each_runtime_face_in_both_looks() {
    use crate::textures::{Look, copper};
    use rustcraft_voxel::{Block, shape};
    let replace =
        |level| image::RgbaImage::from_pixel(256, 384, image::Rgba([level, level, level, 255]));
    for pack in [
        Look::Classic.terrain(),
        Look::Storybook.terrain(),
        replace(12),
        replace(243),
    ] {
        let sheet = copper::inventory_sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        assert!(
            icons
                .iter()
                .all(|p| p.width() <= 2048 && p.height() <= 2048)
        );
        for &b in Block::ALL.iter().filter(|b| b.is_copper_addition()) {
            assert!(visible[b as usize], "{b:?}");
            for f in 0..3 {
                let slot = copper::index(copper::selector(b, f)).unwrap();
                let address = icon_tile(b, f as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, address, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} {f} {x} {y}"
                        );
                    }
                }
            }
        }
    }
    for s in [Block::CopperTorch, Block::LightningRod] {
        let bounds = shape::item(s);
        let parts = crate::terrain::visual_parts(s, &bounds);
        let center = icon_center(s.launch_id(), parts);
        let mut max = egui::Vec2::ZERO;
        for part in parts {
            for x in [part.min[0], part.max[0]] {
                for y in [part.min[1], part.max[1]] {
                    for z in [part.min[2], part.max[2]] {
                        max = max.max(
                            (project(s.launch_id(), x.into(), y.into(), z.into()) - center).abs(),
                        );
                    }
                }
            }
        }
        assert!(
            max.x >= 3. && max.y > 6. && max.x <= 7.75 && max.y <= 7.75,
            "{s:?}: {max:?}"
        );
    }
}

#[test]
fn copper_panel_tile_groups_preserve_all_older_and_later_addresses() {
    use rustcraft_voxel::Block;
    let mut panels = std::collections::BTreeMap::new();
    let mut occupied = std::collections::BTreeSet::new();
    for &b in Block::ALL {
        let id = b as usize;
        if id < DOORS {
            let previous = if id < Block::IronChain as usize {
                id * 3
            } else if let Some(group) = sign_group(b) {
                (FIRST_SIGN + group) * 3 + 16
            } else if id >= AFTER_SIGNS {
                (FIRST_SIGN + SIGN_GROUPS + id - AFTER_SIGNS) * 3 + 16
            } else {
                id * 3 + 16
            };
            for face in 0..3 {
                assert_eq!(icon_tile(b, face), previous + face, "{b:?}");
                occupied.insert(previous + face);
            }
            if b.launch_id() == 235 {
                assert_eq!(icon_tile(b, 3), GLAZE + usize::from(b.variant()));
                occupied.insert(icon_tile(b, 3));
            }
        } else if let Some(mut pose) = b.copper_fixture() {
            pose.powered = false;
            pose.wet = false;
            let representative = pose.block().unwrap();
            assert_eq!(Block::ALL[panel_source(id)], representative);
            let address = icon_tile(b, 0);
            let owner = panels.entry(address).or_insert((representative, 0));
            assert_eq!(owner.0, representative);
            owner.1 += 1;
            assert!(representative.state_id() <= b.state_id());
            for face in 0..3 {
                assert_eq!(icon_tile(b, face), address + face);
                assert_eq!(
                    crate::terrain::face_tile(b, face as u32),
                    crate::terrain::face_tile(representative, face as u32),
                    "{b:?}"
                );
            }
        }
        for face in 0..3 {
            let index = icon_tile(b, face);
            let (x, y) = icon_texel(icon_address(index).1, 15, 15);
            assert!(index < ICON_TILES && x < 2048 && y < 2048, "{b:?}");
        }
    }
    assert_eq!(panels.len(), 384);
    let first = icon_tile(Block::CopperDoor, 0);
    assert!(occupied.into_iter().eq(0..first));
    for (i, (slot, (source, count))) in panels.into_iter().enumerate() {
        assert_eq!(slot, first + 3 * i);
        assert_eq!(count, if source.launch_id() == 228 { 2 } else { 4 });
    }
    for extra in 0..=128 {
        assert_eq!(panel_slot(AFTER_PANELS + extra), DOORS + 384 + extra);
    }
}

pub(crate) fn chest_wood(id: u16) -> [u8; 3] {
    [
        [164, 114, 64],
        [104, 68, 39],
        [212, 195, 132],
        [174, 105, 74],
        [193, 94, 51],
        [72, 45, 28],
        [135, 55, 46],
        [231, 162, 161],
        [216, 211, 196],
        [187, 157, 80],
        [204, 181, 66],
    ][usize::from(id.saturating_sub(621).min(10))]
}

#[test]
fn chest_inventory_and_held_models_cover_both_packs() {
    for look in crate::textures::Look::ALL {
        let (_, visible) = icon_pixels(&look.terrain());
        for id in [54, 95, 239, 240, 241, 342].into_iter().chain(621..=631) {
            for meta in 0..if id == 241 { 8 } else { 1 } {
                let stack = Stack { id, meta, count: 1 };
                assert!(stack.valid(), "{stack:?}");
                if !sprite_item(id) {
                    let block = rustcraft_voxel::Block::from_item(id, meta).unwrap();
                    assert!(visible[block as usize], "{stack:?}");
                } else {
                    let [x, y] = sprites::origin(stack);
                    assert!(
                        (x..x + 16).any(|i| (y..y + 16).any(|j| sprites::sheet()[(i, j)][3] != 0))
                    );
                }
                let mut model = Vec::new();
                crate::avatars::miniature(&mut model, [0.; 3], 0., stack);
                assert!(!model.is_empty(), "{stack:?}");
            }
        }
    }
}

#[test]
fn automation_portable_faces_share_the_terrain_sheet_and_wrist_uvs() {
    use crate::{
        terrain,
        textures::{Look, automation},
    };
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let art = automation::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for id in [4377, 4378] {
            let block = item_pose(Block::from_item(id, 0).unwrap());
            assert!(visible[block as usize]);
            let mut vertices = Vec::new();
            crate::avatars::miniature(&mut vertices, [0.; 3], 0.75, Stack::one(id));
            assert_eq!(vertices.len(), 36);
            for (quad, face) in vertices.as_chunks::<6>().0.iter().zip([2, 2, 3, 1, 3, 0]) {
                let packed = terrain::face_tile(block, face);
                let tile = terrain::tile_index(packed);
                let slot = automation::index(tile).unwrap();
                assert!(
                    quad.iter()
                        .all(|v| terrain::tile_index(v.tile) == tile && v.color[2] < 0.)
                );
                assert_eq!(BlockIcon::for_test(block).face(packed), face as usize);
                let dest = icon_tile(block, face as usize) as u32;
                for x in 0..16 {
                    for y in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, dest, x, y),
                            art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ancient_inventory_keeps_seed_packets_and_both_flower_portraits() {
    use crate::textures::{Look, ancient};
    use rustcraft_voxel::Block;

    for look in Look::ALL {
        let pack = look.terrain();
        let art = ancient::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for id in [4369, 4370] {
            let block = Block::from_item(id, 0).unwrap();
            assert!(visible[block as usize]);
            assert_eq!(flat_icon_face(block), Some(0));
            let slot = ancient::index(ancient::icon(id).unwrap()).unwrap();
            let icon = icon_tile(block, 0) as u32;
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        icon_pixel(&icons, icon, x, y),
                        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                    );
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for id in 684..=688 {
        let [x, y] = sprite_origin(Stack::one(id));
        assert_eq!(y + x / 16, 995 + u32::from(id - 684));
        assert!(sprite_item(id));
        let art = image::imageops::crop_imm(sprite_sheet(), x, y, 16, 16).to_image();
        assert!((50..230).contains(&art.pixels().filter(|p| p[3] != 0).count()));
        assert!(seen.insert(art.into_raw()));
    }
}

#[test]
fn shulker_inventory_and_miniatures_ignore_payload_and_pose() {
    use crate::textures::{Look, shulker};
    use rustcraft_voxel::Block;
    assert_eq!(sprite_origin(Stack::one(683)), [32, 992]);
    let mut seen = std::collections::HashSet::new();
    for look in Look::ALL {
        let pack = look.terrain();
        let (pages, visible) = icon_pixels(&pack);
        let sheet = shulker::sheet(&pack);
        for id in 4337..=4353 {
            let item = Stack::one(id);
            let tiles = [0, 1, 2].map(|face| shulker::tile(id, face));
            for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
                assert_eq!(material_stack(b), item);
                assert!(visible[b as usize]);
                assert!(!b.can_waterlog());
                for (face, tile) in tiles.into_iter().enumerate() {
                    let slot = shulker::index(tile).unwrap();
                    let icon = icon_tile(b, face) as u32;
                    for n in 0..256 {
                        let (x, y) = (n % 16, n / 16);
                        assert_eq!(
                            icon_pixel(&pages, icon, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                        );
                    }
                }
            }
            let block = Block::from_item(id, 0).unwrap();
            let side = icon_tile(block, 0) as u32;
            assert!(
                seen.insert(
                    (0..256)
                        .map(|n| icon_pixel(&pages, side, n % 16, n / 16).0)
                        .collect::<Vec<_>>()
                )
            );
            for meta in [0, 4, (1 << 53) - 2] {
                let mut model = Vec::new();
                crate::avatars::miniature(&mut model, [0.; 3], 0.54, Stack { meta, ..item });
                assert_eq!(model.len(), 36);
                for (i, v) in model.iter().step_by(6).enumerate() {
                    let face = [0, 0, 2, 1, 0, 0][i];
                    assert_eq!(crate::terrain::tile_index(v.tile), tiles[face]);
                }
            }
        }
    }
}

#[test]
fn earthen_icons_use_world_pixels_for_all_slot_and_clay_states() {
    use crate::textures::{Look, earthen};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let sheets = crate::textures::finishes::sheets(&pack);
        for (i, item) in earthen::SHERDS.into_iter().enumerate() {
            let tile = icon_tile(Block::DecoratedPot, i + 3);
            assert!(tile < icon_tile(Block::decorated_pot(0, false, true), 0));
            let mark = earthen::mark(item).unwrap();
            let (page, slot) = crate::textures::finishes::index(mark).unwrap();
            let (top, sheet) = &sheets[page];
            assert_eq!(*top + slot, mark - earthen::FIRST + earthen::TOP);
            assert_eq!(
                icon_address(tile).0,
                icon_address(icon_tile(Block::DecoratedPot, 0)).0
            );
            for y in 0..16 {
                for x in 0..16 {
                    let pixel = icon_pixel(&icons, tile as u32, x, y);
                    assert_eq!(pixel, sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]);
                    let painted = (3..13).contains(&x)
                        && (3..12).contains(&y)
                        && earthen::sherd_motif(item)[y as usize - 3][x as usize - 3] != b'.';
                    assert_eq!(pixel[3] == 255, painted);
                }
            }
        }
        let sheet = earthen::sheet(&pack);
        for &block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4327 | 4328))
        {
            assert_eq!(material_stack(block), Stack::one(block.launch_id()));
            assert!(visible[block as usize] && !sprite_item(block.launch_id()));
            for face in 0..3 {
                let tile = icon_tile(block, face) as u32;
                let slot = earthen::selector(block, face as u32) - earthen::FIRST;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, tile, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn banner_slots_use_the_portrait_and_wardrobes_retain_both_cloth_faces() {
    use crate::textures::{Look, pennants};
    use rustcraft_voxel::Block;
    let mut prints = std::collections::HashSet::new();
    for look in Look::ALL {
        let pack = look.terrain();
        let art = pennants::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        for color in 0..16 {
            let stack = Stack::one(4257 + u16::from(color));
            let block = Block::from_item(stack.id, 0).unwrap();
            assert_eq!(block.banner().unwrap().color, color);
            assert_eq!(flat_icon_face(block), Some(2));
            assert!(visible[block as usize]);
            for face in 0..3 {
                let tile = icon_tile(block, face) as u32;
                let pixels = (0..256)
                    .map(|i| {
                        let texel = icon_pixel(&pages, tile, i % 16, i / 16);
                        assert_eq!(
                            texel,
                            art[(16 * u32::from(color) + i % 16, 16 * face as u32 + i / 16)]
                        );
                        texel.0
                    })
                    .collect::<Vec<_>>();
                assert!(prints.insert(pixels), "{look:?} {block:?} face {face}");
            }
        }
    }
}

#[test]
fn sensor_icons_share_the_projected_world_faces_for_every_pose() {
    use crate::{
        terrain,
        textures::{Look, sensors},
    };
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = sensors::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        let mut poses = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4284..=4287))
        {
            assert_eq!(material_stack(b), Stack::one(b.launch_id()));
            assert!(visible[b as usize]);
            poses += 1;
            let shape = rustcraft_voxel::shape::item(b);
            for part in terrain::visual_parts(b, &shape) {
                for axis in 0..3 {
                    let face = terrain::part_face(b, part, axis, true);
                    assert!(face < 3, "{b:?} {axis}");
                }
            }
            for face in 0..3 {
                let tile = icon_tile(b, face) as u32;
                let slot = sensors::index(terrain::tile_index(terrain::face_tile(b, face as u32)))
                    .unwrap();
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&pages, tile, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} {face}"
                        );
                    }
                }
            }
        }
        assert_eq!(poses, 76);
    }
}

#[test]
fn craft_station_inventory_and_wardrobe_preserve_each_face() {
    use crate::textures::{Look, crafts};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = crafts::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for b in [
            Block::CartographyTable,
            Block::FletchingTable,
            Block::LoomSouth,
        ] {
            assert!(visible[b as usize]);
            let icon = BlockIcon::for_test(b);
            for f in 0..4 {
                let address = icon_tile(b, f);
                assert_eq!(icon_address(address).0, icon_address(icon_tile(b, 0)).0);
                assert_eq!(icon.face(crate::terrain::face_tile(b, f as u32)), f);
                let origin = (crafts::selector(b, f as u32) - crafts::FIRST) * 16;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, address as u32, x, y),
                            sheet[(origin + x, y)]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn kilns_bake_each_visible_face_from_its_own_row_in_both_looks() {
    use crate::textures::{Look, kilns};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let sheet = kilns::sheet(&pack);
        for (base, y0) in [(Block::BlastFurnace, 0), (Block::Smoker, 16)] {
            let block = item_pose(base);
            assert!(visible[block as usize]);
            for face in 0..3 {
                let tile = icon_tile(block, face) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, tile, x, y),
                            sheet[(face as u32 * 16 + x, y0 + y)],
                            "{look:?} {block:?} face {face}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn wild_growth_icons_bake_all_three_projected_faces_in_both_looks() {
    use crate::textures::{Look, wild_growth};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let sheet = wild_growth::sheet(&pack);
        for &block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4301..=4304))
        {
            assert!(visible[block as usize]);
            for face in 0..3 {
                let tile = icon_tile(block, face) as u32;
                let slot = wild_growth::selector(block, face as u32) - wild_growth::FIRST;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&icons, tile, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{look:?} {block:?} {face}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn pale_inventory_portraits_and_heart_faces_match_the_sheet_in_each_look() {
    use crate::textures::{Look, pale};
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let (icons, visible) = icon_pixels(&pack);
        let art = pale::sheet(&pack);
        for b in [
            Block::ClosedEyeblossom,
            Block::OpenEyeblossom,
            Block::CreakingHeart,
        ] {
            assert!(visible[b as usize]);
            let portrait = pale::icon(b.launch_id());
            assert_eq!(flat_icon_face(b), portrait.map(|_| 0));
            for face in 0..if portrait.is_some() { 1 } else { 3 } {
                let source = portrait.or_else(|| pale::selector(b, face)).unwrap();
                let slot = pale::index(source).unwrap();
                let dst = icon_tile(b, face as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(icon_pixel(&icons, dst, x, y), art[(16 * slot + x, y)]);
                    }
                }
            }
        }
    }
}

#[test]
fn effigy_icon_planes_match_every_portable_pose_and_turned_miniature() {
    use crate::{
        terrain,
        textures::{Look, effigy},
    };
    use rustcraft_voxel::{Block, shape};

    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = effigy::sheet(&pack);
        let (icons, visible) = icon_pixels(&pack);
        for id in 4309..=4316 {
            for meta in 0..4 {
                let stack = Stack {
                    meta,
                    ..Stack::one(id)
                };
                let b = item_pose(Block::from_item(id, meta).unwrap());
                assert!(visible[b as usize]);
                assert_eq!(material_stack(b), stack);
                assert_eq!(b.copper_statue().unwrap().turn, 2);
                let mut mesh = Vec::new();
                crate::avatars::miniature(&mut mesh, [0.; 3], 0.8, stack);
                assert_eq!(mesh.len(), 9 * 36);
                let shape = shape::item(b);
                let center = icon_center(id, shape.parts());
                for part in shape.parts() {
                    for x in [part.min[0], part.max[0]] {
                        for y in [part.min[1], part.max[1]] {
                            for z in [part.min[2], part.max[2]] {
                                let p = project(id, x.into(), y.into(), z.into()) - center;
                                assert!(p.x.abs().max(p.y.abs()) <= 8., "{b:?} {p:?}");
                            }
                        }
                    }
                }
                for face in 0..3 {
                    let slot = u32::from((id - 4309) % 4) * 16 + meta as u32 * 4 + face;
                    let tile = terrain::tile_index(terrain::face_tile(b, face));
                    assert_eq!(effigy::index(tile), Some(slot));
                    assert!(mesh.iter().any(|v| terrain::tile_index(v.tile) == tile));
                    let address = icon_tile(b, face as usize) as u32;
                    for y in 0..16 {
                        for x in 0..16 {
                            assert_eq!(
                                icon_pixel(&icons, address, x, y),
                                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn relic_inventory_preserves_every_visible_face_and_cutout_across_pack_changes() {
    use crate::textures::{Look, relic};
    use rustcraft_voxel::Block;
    for pack in [
        Look::Classic.terrain(),
        Look::Storybook.terrain(),
        image::RgbaImage::from_pixel(256, 384, image::Rgba([90, 140, 230, 255])),
    ] {
        let (pages, visible) = icon_pixels(&pack);
        let sheet = relic::sheet(&pack);
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4317..=4319))
        {
            assert!(visible[b as usize], "{b:?}");
            for face in 0..3 {
                let slot = relic::selector(b, face) - relic::FIRST;
                let address = icon_tile(b, face as usize) as u32;
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            icon_pixel(&pages, address, x, y),
                            sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                            "{b:?} {face} {x} {y}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn channel_art_preserves_stack_identity_and_separate_faces() {
    use crate::{
        avatars, terrain,
        textures::{Look, channel},
    };
    use rustcraft_voxel::Block;

    let mut prints = std::collections::HashSet::new();
    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = channel::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        for &block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4380 | 4381))
        {
            let id = block.launch_id();
            assert_eq!(material_stack(block), Stack::one(id));
            assert!(visible[block as usize], "{block:?}");
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(block, face));
                let slot = u32::from(id - 4380) * 3 + face;
                assert_eq!(channel::index(tile), Some(slot));
                let icon = icon_tile(block, face as usize) as u32;
                for i in 0..256 {
                    assert_eq!(
                        icon_pixel(&pages, icon, i % 16, i / 16),
                        sheet[(slot * 16 + i % 16, i / 16)]
                    );
                }
            }
        }
        for slot in 0..8 {
            let face = (0..256)
                .map(|i| sheet[(slot * 16 + i % 16, i / 16)].0)
                .collect::<Vec<_>>();
            assert!(prints.insert(face), "{look:?} {slot}");
        }
    }
    for id in [4380, 4381, 689, 690, 691] {
        let stack = Stack::one(id);
        let mut v = Vec::new();
        avatars::miniature(&mut v, [1.; 3], 0.8, stack);
        if id >= 4380 {
            let base = channel::FIRST + u32::from(id - 4380) * 3;
            for face in 0..3 {
                assert!(v.iter().any(|a| terrain::tile_index(a.tile) == base + face));
            }
        } else {
            let slot = 1005 + u32::from(id - 689);
            assert_eq!(sprite_origin(stack), [slot % 16 * 16, slot / 16 * 16]);
            assert_eq!(v.len(), 12);
            assert!(v.iter().all(
                |a| a.color[0] as u32 / 16 == slot % 16 && a.color[1] as u32 / 16 == slot / 16
            ));
        }
    }
}

#[test]
fn logic_stack_icons_and_rotated_miniatures_use_the_same_six_faces() {
    use crate::{
        terrain,
        textures::{Look, logic},
    };
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let pack = look.terrain();
        let atlas = logic::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        for id in 4394..=4398 {
            let b = item_pose(Block::from_item(id, 0).unwrap());
            assert!(visible[b as usize]);
            let mut mesh = Vec::new();
            crate::avatars::miniature(&mut mesh, [1., 2., 3.], 0.6, Stack::one(id));
            assert_eq!(mesh.len(), 36);
            for (i, quad) in mesh.as_chunks::<6>().0.iter().enumerate() {
                let face = terrain::face_index(b, i / 2, i % 2 != 0);
                let tile = if id == 4398 {
                    logic::BLANK
                } else {
                    terrain::tile_index(terrain::face_tile(b, face))
                };
                assert!(
                    quad.iter()
                        .all(|v| terrain::tile_index(v.tile) == tile && v.color[2] < 0.)
                );
                let icon = BlockIcon::for_test(b);
                let dst = icon_tile(b, icon.face(quad[0].tile)) as u32;
                let slot = logic::index(tile).unwrap();
                for p in 0..256 {
                    assert_eq!(
                        icon_pixel(&pages, dst, p % 16, p / 16),
                        atlas[(slot % 16 * 16 + p % 16, slot / 16 * 16 + p / 16)]
                    );
                }
            }
        }
    }
}

#[test]
fn test_blocks_keep_their_marks_on_every_icon_face_and_portable_stack() {
    use crate::{
        terrain,
        textures::{Look, test_blocks},
    };
    use rustcraft_voxel::Block::*;
    for look in Look::ALL {
        let pack = look.terrain();
        let atlas = test_blocks::sheet(&pack);
        let (pages, visible) = icon_pixels(&pack);
        let mut marks = std::collections::HashSet::new();
        for (pose, b) in [
            TestBlock,
            TestLog,
            TestFail,
            TestAccept,
            TestInstanceBlock,
            TestRunning,
            TestPassed,
            TestFailed,
            TestOptionalFailed,
        ]
        .into_iter()
        .enumerate()
        {
            let stack = Stack::one(if pose < 4 { 4399 } else { 4400 });
            assert_eq!(material_stack(b), stack);
            assert!(visible[b as usize]);
            for face in 0..3 {
                let slot = (pose * 3 + face) as u32;
                let tile = terrain::tile_index(terrain::face_tile(b, face as u32));
                assert_eq!(test_blocks::index(tile), Some(slot));
                let dst = icon_tile(b, face) as u32;
                let mut pixels = Vec::new();
                for i in 0..256 {
                    let pixel = icon_pixel(&pages, dst, i % 16, i / 16);
                    assert_eq!(pixel[3], 255);
                    assert_eq!(
                        pixel,
                        atlas[(slot % 16 * 16 + i % 16, slot / 16 * 16 + i / 16)]
                    );
                    pixels.push(pixel);
                }
                assert!(marks.insert(pixels), "{look:?} {b:?} {face}");
            }
            if matches!(b, TestBlock | TestInstanceBlock) {
                let mut mesh = Vec::new();
                crate::avatars::miniature(&mut mesh, [1., 2., 3.], 0.6, stack);
                assert_eq!(mesh.len(), 36);
                for (i, quad) in mesh.as_chunks::<6>().0.iter().enumerate() {
                    let face = terrain::face_index(b, i / 2, i % 2 != 0);
                    let tile = test_blocks::selector(b, face);
                    assert!(
                        quad.iter()
                            .all(|v| terrain::tile_index(v.tile) == tile && v.color[2] < 0.)
                    );
                }
            }
        }
    }
}
