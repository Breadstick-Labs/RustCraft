//! A pack is a 256 × 384 RGBA PNG in the player's texturepacks directory.
//! Tiles are 16 × 16 pixels. Launch block n owns tiles 3n (side), 3n+1
//! (top) and 3n+2 (underside), from left to right in rows of sixteen.
//! Air needs no artwork. Its spare slots 1 and 2 hold the shared concrete masks.
pub(crate) mod amber;
pub(crate) mod ancient;
pub(crate) mod apiary;
pub(crate) mod automation;
mod building;
pub(crate) mod bulb;
pub(crate) mod candles;
pub(crate) mod canopy;
pub(crate) mod chain;
pub(crate) mod channel;
pub(crate) mod chests;
pub(crate) mod concrete;
pub(crate) mod copper;
pub(crate) mod crafts;
pub(crate) mod currents;
mod devices;
pub(crate) mod earth;
pub(crate) mod earthen;
pub(crate) mod effigy;
pub(crate) mod finishes;
pub(crate) mod flora;
pub(crate) mod forge;
pub(crate) mod frost;
pub(crate) mod garden;
pub(crate) mod geodes;
mod geology;
pub(crate) mod glaze;
mod grove;
pub(crate) mod heads;
pub(crate) mod hearth;
pub(crate) mod hopper;
pub(crate) mod incubation;
pub(crate) mod indicators;
pub(crate) mod joinery;
pub(crate) mod kilns;
pub(crate) mod logic;
mod look;
#[cfg(not(target_arch = "wasm32"))]
mod refresh;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use refresh::Refresh;
pub(crate) mod lush;
pub(crate) mod masonry;
pub(crate) mod meadow;
mod millwater;
pub(crate) mod mob;
mod nether;
pub(crate) mod ocean;
pub(crate) mod orchard;
pub(crate) mod ores;
pub(crate) mod pale;
pub(crate) mod passage;
pub(crate) mod pennants;
pub(crate) mod pots;
pub(crate) mod prism;
pub(crate) mod purpur;
pub(crate) mod reef;
pub(crate) mod relic;
pub(crate) mod resources;
pub(crate) mod rime;
pub(crate) mod scaffolding;
pub(crate) mod sculk;
pub(crate) mod sediment;
pub(crate) mod sensors;
pub(crate) mod shelves;
pub(crate) mod staves;
pub(crate) mod sulfur;
pub(crate) mod village;
pub(crate) mod volcanic;
pub(crate) mod wild_growth;
pub use look::{Art, Look};
pub(crate) mod fixtures;
mod mips;
mod panels;
mod plants;
pub(crate) mod powder;
pub(crate) mod power;
pub(crate) mod quarry;
pub(crate) mod shulker;
mod storybook;
pub(crate) mod straw;
mod surfaces;
pub(crate) mod test_blocks;
pub(crate) mod timber;
pub(crate) mod variants;
mod workshop;
use image::{ImageReader, Rgba, RgbaImage};
use std::{
    fs, io,
    path::{Component, Path},
};

const WIDTH: u32 = 256;
const HEIGHT: u32 = 384;
pub fn installed(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join("texturepacks")) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file())
                && let Some(name) = e.file_name().to_str()
                && name.to_ascii_lowercase().ends_with(".png")
            {
                names.push(name.to_owned());
            }
        }
    }
    names.sort();
    names
}
pub fn load(root: &Path, name: &str) -> io::Result<RgbaImage> {
    if name.is_empty() {
        return Ok(original());
    }
    let mut components = Path::new(name).components();
    if !matches!(components.next(), Some(Component::Normal(_)))
        || components.next().is_some()
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err(io::Error::other(
            "Choose a PNG from the texturepacks folder",
        ));
    }
    load_png(&root.join("texturepacks").join(name))
}

pub(crate) fn load_png(path: &Path) -> io::Result<RgbaImage> {
    let reader = || ImageReader::open(path)?.with_guessed_format();
    if reader()?.into_dimensions().map_err(io::Error::other)? != (WIDTH, HEIGHT) {
        return Err(io::Error::other(
            "The texture atlas must be 256 × 384 pixels",
        ));
    }
    let mut atlas = reader()?.decode().map_err(io::Error::other)?.to_rgba8();
    concrete::restore_masks(&mut atlas);
    // Old packs end with unused transparent tiles. Fill only missing faces.
    for tile in (123 * 3)..384 {
        let (x, y) = (tile % 16 * 16, tile / 16 * 16);
        if (0..256).all(|i| atlas[(x + i % 16, y + i / 16)][3] == 0) {
            for i in 0..256 {
                atlas[(x + i % 16, y + i / 16)] = Rgba(pixel(tile / 3, tile % 3, i % 16, i / 16));
            }
        }
    }
    Ok(atlas)
}
// Face-sized indexed art. A dot reveals the material below, or air for
// a cutout. Row lengths and tile height are checked at compile time.
struct Tile {
    colors: &'static [u32],
    rows: &'static [&'static [u8; 16]; 16],
}

impl Tile {
    fn sample(&self, x: u32, y: u32) -> Option<[u8; 3]> {
        let mark = self.rows[y as usize][x as usize];
        if mark == b'.' {
            return None;
        }
        let [_, r, g, b] = self.colors[usize::from(mark - b'0')].to_be_bytes();
        Some([r, g, b])
    }

    fn solid(&self, x: u32, y: u32) -> [u8; 3] {
        self.sample(x, y).expect("an opaque base in every cell")
    }
}

// Match each parent face independently. Reloading a built-in PNG must
// preserve its details, even when a different face was hand-edited.
fn builtin(pack: &RgbaImage, id: u32, face: u32) -> Option<Look> {
    let tile = id * 3 + face;
    Look::ALL.into_iter().find(|look| {
        (0..256).all(|i| {
            let (x, y) = (i % 16, i / 16);
            let base = pixel(id, face, x, y);
            let expected = match look {
                Look::Classic => base,
                Look::Storybook => storybook::pixel(id, face, x, y, base),
            };
            pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0 == expected
        })
    })
}

fn grain(id: u32, x: u32, y: u32) -> u32 {
    let mut v =
        x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b) ^ id.wrapping_mul(0xc2b2_ae35);
    v ^= v >> 16;
    v = v.wrapping_mul(0x85eb_ca6b);
    v ^ (v >> 13)
}
fn brick_mortar(x: u32, y: u32) -> bool {
    // Two staggered courses fit a half slab. One mortar row per
    // course keeps the joint a single texel wide across tile edges.
    y.is_multiple_of(4) || (x + (y / 4) * 4).is_multiple_of(8)
}

// Keep joints continuous between slabs, stairs, gates and full blocks.
fn material(id: u32) -> u32 {
    match id {
        53 | 85 | 107 => 5,
        43 | 44 => 1,
        108 => 45,
        109 => 98,
        113 | 114 => 112,
        _ => id,
    }
}

fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    if id == 0 && face != 0 {
        return concrete::pixel(face, x, y, false);
    }
    let n = grain(material(id), x, y);
    let rgb = match id {
        1
        | 4
        | 7
        | 12..=16
        | 19
        | 21
        | 22
        | 24
        | 41
        | 42
        | 48
        | 49
        | 56
        | 57
        | 67
        | 73
        | 74
        | 78
        | 80
        | 82
        | 87..=89
        | 97
        | 121 => return geology::pixel(id, face, x, y),
        2
        | 3
        | 6
        | 17
        | 18
        | 31
        | 32
        | 37..=40
        | 51
        | 59
        | 81
        | 83
        | 99
        | 100
        | 103..=106
        | 111
        | 115 => return grove::pixel(id, face, x, y),
        60 => surfaces::farmland(face, x, y),
        5 | 53 | 85 | 107 => workshop::plank(x, y),
        23 => workshop::dispenser(face, x, y),
        29 | 33 => workshop::piston(id == 29, face, x, y),
        25 | 84 => workshop::music(id == 84, face, x, y),
        20 => {
            let Some(rgb) = building::glass(x, y) else {
                return [0; 4];
            };
            rgb
        }
        79 => building::ice(x, y),
        35 => building::wool(x, y),
        // Keep the two launch slots editable in packs. Built-in stone
        // slabs expose the same rough cut as their source block. The
        // polished bevel belongs to the separate smooth stone recipe.
        43 | 44 => return geology::pixel(1, face, x, y),
        45 | 98 | 108 | 109 | 112..=114 => building::brick(id, x, y),
        46 => workshop::bundle(face, x, y),
        47 if face == 0 => workshop::shelf(x, y),
        58 => workshop::table(face, x, y),
        50 => surfaces::torch(face, x, y),
        52 | 64 | 65 | 71 | 96 | 101 | 102 => {
            let paint = match id {
                52 => panels::spawner(x, y),
                64 | 71 => panels::door(id == 64, face, x, y),
                65 => panels::ladder(face, x, y),
                96 => panels::hatch(x, y),
                101 => panels::bars(face, x, y),
                _ => panels::pane(face, x, y),
            };
            let Some(rgb) = paint else { return [0; 4] };
            rgb
        }
        54 => workshop::chest(face, x, y),
        61 | 62 => workshop::furnace(id == 62, face, x, y),
        47 => workshop::plank(x, y),
        110 => surfaces::mycelium(face, x, y),
        116 => surfaces::enchanting(face, x, y),
        86 | 91 => workshop::pumpkin(id == 91, face, x, y),
        8 | 9 => currents::water(x, y),
        10 | 11 => currents::lava(x, y),
        26 => building::quilt(face, x, y),
        27 | 28 | 66 => {
            let Some(rgb) = devices::rail(id, x, y) else {
                return [0; 4];
            };
            rgb
        }
        30 => {
            let Some(rgb) = currents::web(x, y) else {
                return [0; 4];
            };
            rgb
        }
        34 | 36 | 63 | 68..=70 | 72 | 75..=77 | 93 | 94 => devices::face(id, face, x, y),
        55 => {
            let Some(rgb) = devices::wire(x, y) else {
                return [0; 4];
            };
            rgb
        }
        90 | 119 => currents::portal(id == 119, x, y),
        92 => surfaces::cake(face, x, y),
        95 => workshop::strongbox(face, x, y),
        117 => surfaces::stand(face, x, y),
        118 => surfaces::cauldron(face, x, y),
        120 => surfaces::portal_frame(face, x, y),
        123..=127 => {
            let Some(rgb) = millwater::pixel(id, face, x, y) else {
                return [0; 4];
            };
            rgb
        }
        122 => surfaces::dragon_egg(face, x, y),
        _ => return [0; 4],
    };
    finish(rgb, n)
}

fn finish(rgb: [u8; 3], n: u32) -> [u8; 4] {
    let offset = (n % 9) as i16 - 4;
    [
        (rgb[0] as i16 + offset).clamp(0, 255) as u8,
        (rgb[1] as i16 + offset).clamp(0, 255) as u8,
        (rgb[2] as i16 + offset).clamp(0, 255) as u8,
        255,
    ]
}
pub fn original() -> RgbaImage {
    RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let index = (y / 16) * 16 + x / 16;
        Rgba(pixel(index / 3, index % 3, x % 16, y % 16))
    })
}
pub fn texture(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("RustCraft block faces"),
        size: atlas_extent(finishes::END),
        mip_level_count: mips::LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

// The pack and each generated sheet stay 256 pixels wide. Stack them
// virtually, then continue to the right at the WebGL height limit.
// Keep finish_origin in voxel.wgsl in sync.
const BANK_HEIGHT: u32 = 2048;
const _: () = assert!(finishes::END <= 2 * BANK_HEIGHT);

fn atlas_extent(end: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: WIDTH * end.div_ceil(BANK_HEIGHT),
        height: end.min(BANK_HEIGHT),
        depth_or_array_layers: 1,
    }
}

fn strips(
    top: u32,
    sheet: &RgbaImage,
) -> impl Iterator<Item = (wgpu::Origin3d, wgpu::Extent3d, &[u8])> {
    debug_assert_eq!(sheet.width(), WIDTH);
    let end = top + sheet.height();
    let mut row = top;
    std::iter::from_fn(move || {
        if row == end {
            return None;
        }
        let origin = wgpu::Origin3d {
            x: WIDTH * (row / BANK_HEIGHT),
            y: row % BANK_HEIGHT,
            z: 0,
        };
        let height = (end - row).min(BANK_HEIGHT - origin.y);
        let first = ((row - top) * WIDTH * 4) as usize;
        row += height;
        let last = ((row - top) * WIDTH * 4) as usize;
        Some((origin, atlas_extent(height), &sheet.as_raw()[first..last]))
    })
}

// Stitch the virtual rows before reducing. One write per level also avoids
// submitting a separate padded transfer for each small generated sheet.
fn atlas(pixels: &RgbaImage) -> RgbaImage {
    let size = atlas_extent(finishes::END);
    let mut atlas = RgbaImage::new(size.width, size.height);
    let mut place = |top, sheet: &RgbaImage| {
        for (origin, _, data) in strips(top, sheet) {
            for (j, src) in data
                .as_chunks::<{ WIDTH as usize * 4 }>()
                .0
                .iter()
                .enumerate()
            {
                let start = ((origin.y as usize + j) * size.width as usize + origin.x as usize) * 4;
                atlas.as_mut()[start..start + src.len()].copy_from_slice(src);
            }
        }
    };
    place(0, pixels);
    let variants = variants::row(pixels);
    let logs = timber::sheet(pixels, &variants);
    let canopy = canopy::sheet(pixels);
    let flowers = pots::sheet_with_plants(pixels, &variants, &canopy);
    let quarry = quarry::sheet(pixels);
    let ores = ores::sheet(pixels, &quarry);
    for (offset, row) in [
        (0, variants),
        (16, glaze::row(pixels)),
        (32, masonry::row(pixels)),
        (48, crate::terrain::stonecutter::row(pixels)),
        (64, logs),
        (64 + timber::HEIGHT, canopy),
        (64 + timber::HEIGHT + canopy::HEIGHT, quarry),
        (
            64 + timber::HEIGHT + canopy::HEIGHT + quarry::HEIGHT,
            garden::row(pixels),
        ),
        (
            64 + timber::HEIGHT + canopy::HEIGHT + quarry::HEIGHT + 16,
            joinery::sheet(pixels),
        ),
        (
            64 + timber::HEIGHT + canopy::HEIGHT + quarry::HEIGHT + 16 + joinery::HEIGHT,
            crate::terrain::brewing::row(pixels),
        ),
        (
            64 + timber::HEIGHT + canopy::HEIGHT + quarry::HEIGHT + 32 + joinery::HEIGHT,
            lush::sheet(pixels),
        ),
        (
            64 + timber::HEIGHT
                + canopy::HEIGHT
                + quarry::HEIGHT
                + 32
                + joinery::HEIGHT
                + lush::HEIGHT,
            hopper::row(pixels),
        ),
        (
            64 + timber::HEIGHT
                + canopy::HEIGHT
                + quarry::HEIGHT
                + 48
                + joinery::HEIGHT
                + lush::HEIGHT,
            reef::sheet(pixels),
        ),
        (
            64 + timber::HEIGHT
                + canopy::HEIGHT
                + quarry::HEIGHT
                + 48
                + joinery::HEIGHT
                + lush::HEIGHT
                + reef::HEIGHT,
            copper::sheet(pixels),
        ),
        (apiary::TOP - HEIGHT, apiary::row(pixels)),
        (chests::TOP - HEIGHT, chests::sheet(pixels)),
        (earth::TOP - HEIGHT, earth::sheet(pixels)),
        (pots::TOP - HEIGHT, flowers),
        (flora::TOP - HEIGHT, flora::sheet(pixels)),
        (resources::TOP - HEIGHT, resources::sheet(pixels)),
        (chain::TOP - HEIGHT, chain::sheet(pixels)),
        (ores::TOP - HEIGHT, ores),
        (prism::TOP - HEIGHT, prism::sheet(pixels)),
    ]
    .into_iter()
    .chain(finishes::sheets(pixels).map(|(top, row)| (top - HEIGHT, row)))
    {
        place(HEIGHT + offset, &row);
    }
    atlas
}

/// Keep one completed set of terrain mips and inventory faces only while
/// publishing a desktop edit. Initial and browser uploads stream each mip.
pub(crate) struct TerrainUpdate {
    pub icons: crate::item_art::PreparedIcons,
    levels: Vec<RgbaImage>,
}

impl TerrainUpdate {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn changed(previous: &RgbaImage, next: &RgbaImage) -> Option<Self> {
        if previous == next {
            return None;
        }
        let icons = crate::item_art::PreparedIcons::new(next);
        let mut levels = Vec::with_capacity(mips::LEVELS as usize);
        levels.push(atlas(next));
        for level in 1..mips::LEVELS {
            levels.push(mips::reduce(&levels[0], level));
        }
        Some(Self { icons, levels })
    }

    pub fn upload(&self, queue: &wgpu::Queue, texture: &wgpu::Texture) {
        for (level, image) in self.levels.iter().enumerate() {
            write_level(queue, texture, level as u32, image);
        }
    }
}

fn write_level(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, image: &RgbaImage) {
    let mut destination = texture.as_image_copy();
    destination.mip_level = level;
    queue.write_texture(
        destination,
        image.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width() * 4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: image.width(),
            height: image.height(),
            depth_or_array_layers: 1,
        },
    );
}

pub fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &RgbaImage) {
    let base = atlas(pixels);
    write_level(queue, texture, 0, &base);
    for level in 1..mips::LEVELS {
        write_level(queue, texture, level, &mips::reduce(&base, level));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn prepared_terrain_uses_the_same_levels_as_an_initial_upload() {
        let mut pixels = original();
        assert!(TerrainUpdate::changed(&pixels, &pixels).is_none());
        let before = pixels.clone();
        pixels.get_pixel_mut(0, 0)[0] ^= 255;
        let prepared = TerrainUpdate::changed(&before, &pixels).unwrap();
        let base = atlas(&pixels);
        assert_eq!(prepared.levels.len(), mips::LEVELS as usize);
        assert!(prepared.levels[0] == base);
        for level in 1..mips::LEVELS {
            assert!(prepared.levels[level as usize] == mips::reduce(&base, level));
        }
    }

    #[test]
    fn atlas_grows_right_without_reflowing_pack_rows() {
        for (end, width, height) in [
            (1888, 256, 1888),
            (2048, 256, 2048),
            (2064, 512, 2048),
            (4096, 512, 2048),
        ] {
            let size = atlas_extent(end);
            assert_eq!((size.width, size.height), (width, height));
        }
        let sheet = RgbaImage::from_fn(256, 48, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        for (top, expected) in [
            (2000, &[(0, 2000, 48)][..]),
            (2032, &[(0, 2032, 16), (256, 0, 32)]),
            (2048, &[(256, 0, 48)]),
            (4048, &[(256, 2000, 48)]),
        ] {
            let mut copies = strips(top, &sheet);
            let mut source = 0;
            for &(x, y, rows) in expected {
                let (origin, size, data) = copies.next().unwrap();
                assert_eq!((origin.x, origin.y), (x, y));
                assert_eq!((size.width, size.height), (256, rows));
                let end = source + (rows * 256 * 4) as usize;
                assert_eq!(data, &sheet.as_raw()[source..end]);
                source = end;
            }
            assert_eq!(source, sheet.as_raw().len());
            assert!(copies.next().is_none());
        }
    }

    #[test]
    fn brick_courses_continue_across_tiles_and_half_slabs() {
        for y in 0..16 {
            let joints = (0..16).filter(|&x| brick_mortar(x, y)).count();
            assert_eq!(joints, if y % 4 == 0 { 16 } else { 2 });
            for x in 0..16 {
                let joint = brick_mortar(x, y);
                assert_eq!(joint, brick_mortar(x + 16, y));
                assert_eq!(joint, brick_mortar(x, y + 8));
                assert_eq!(joint, brick_mortar(x + 4, y + 4));
            }
        }
    }

    #[test]
    fn both_looks_share_cutouts_and_join_matching_materials() {
        let classic = Look::Classic.terrain();
        let storybook = Look::Storybook.terrain();
        for (a, b) in classic.pixels().zip(storybook.pixels()) {
            assert_eq!(a[3], b[3]);
        }
        for art in [&classic, &storybook] {
            for (id, parent) in [
                (97, 1),
                (67, 4),
                (78, 80),
                (53, 5),
                (85, 5),
                (107, 5),
                (43, 1),
                (44, 1),
                (108, 45),
                (109, 98),
                (113, 112),
                (114, 112),
            ] {
                for face in 0..3 {
                    let tile = |n: u32| {
                        let slot = n * 3 + face;
                        image::imageops::crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16)
                            .to_image()
                    };
                    assert_eq!(
                        tile(id),
                        tile(parent),
                        "blocks {id}/{parent} on face {face}"
                    );
                }
            }
        }
    }

    #[test]
    fn leaves_let_the_canopy_show_through_without_losing_its_silhouette() {
        for face in 0..3 {
            let gaps = (0..256)
                .filter(|i| pixel(18, face, i % 16, i / 16)[3] == 0)
                .count();
            assert!(
                (38..=94).contains(&gaps),
                "leaf face {face} has {gaps} gaps"
            );
        }
    }

    #[test]
    fn legacy_packs_get_only_the_missing_millwater_faces() {
        let folder = tempfile::tempdir().unwrap();
        let packs = folder.path().join("texturepacks");
        fs::create_dir(&packs).unwrap();
        let mut art = original();
        let mut expected = art.clone();
        for tile in 123 * 3..384 {
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            for i in 0..256 {
                art[(x + i % 16, y + i / 16)] = Rgba([0; 4]);
            }
        }
        // Keep a custom face with one painted pixel and transparent gaps.
        for image in [&mut art, &mut expected] {
            for y in 368..384 {
                for x in 240..256 {
                    image[(x, y)] = Rgba([0; 4]);
                }
            }
            image[(241, 369)] = Rgba([1, 2, 3, 255]);
            image[(5, 25)] = Rgba([9, 7, 5, 255]);
        }
        art.save(packs.join("Legacy.png")).unwrap();
        assert_eq!(load(folder.path(), "Legacy.png").unwrap(), expected);
    }

    #[test]
    fn installed_atlas_replaces_original_and_guards_dimensions() {
        let folder = tempfile::tempdir().unwrap();
        let packs = folder.path().join("texturepacks");
        fs::create_dir(&packs).unwrap();
        let art = original();
        art.save(packs.join("Copper.png")).unwrap();
        assert_eq!(installed(folder.path()), ["Copper.png"]);
        assert_eq!(load(folder.path(), "Copper.png").unwrap(), art);
        RgbaImage::new(1, 1).save(packs.join("Tiny.png")).unwrap();
        assert!(load(folder.path(), "Tiny.png").is_err());
        assert!(load(folder.path(), "../Copper.png").is_err());
    }
}

#[test]
fn original_atlas_covers_every_registered_block_face() {
    let art = original();
    for &block in rustcraft_voxel::Block::ALL.iter() {
        let id = u32::from(block.launch_id());
        // Air and invisible tools have no terrain artwork. The held marks
        // use the indicator bank, and wet forms draw the water separately.
        let invisible = block.is_air() || matches!(id, 4389..=4391);
        if !block.is_air() && invisible {
            assert!(indicators::selector(block).is_some(), "{block:?}");
        }
        for face in 0..3 {
            let source = crate::terrain::source_tile(block, face);
            let tile = source & 511;
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            if invisible {
                assert_eq!(source, 0, "{block:?} face {face}");
            }
            let painted = (0..256).any(|i| art[(x + i % 16, y + i / 16)][3] > 0);
            assert_eq!(
                painted, !invisible,
                "{block:?} ({id}) face {face} tile {tile}"
            );
        }
    }
}
