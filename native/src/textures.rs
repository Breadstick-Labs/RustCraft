//! A pack is a 256 × 384 RGBA PNG in the player's texturepacks directory.
//! Tiles are 16 × 16 pixels. Launch block n owns tiles 3n (side), 3n+1
//! (top) and 3n+2 (underside), from left to right in rows of sixteen.
mod building;
mod currents;
mod geology;
mod grove;
mod look;
pub use look::{Art, Look};
mod panels;
mod plants;
mod storybook;
mod surfaces;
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

fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    // Shapes built from the same material share its grain at joins.
    let surface = match id {
        53 | 85 | 107 => 5,
        44 => 43,
        108 => 45,
        109 => 98,
        113 | 114 => 112,
        _ => id,
    };
    let n = grain(surface, x, y);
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
        25 => {
            if x < 2 || y < 2 || x > 13 || y > 13 {
                [80, 47, 29]
            } else if (x + y).is_multiple_of(2) {
                [176, 107, 67]
            } else {
                [119, 68, 51]
            }
        }
        20 => {
            let Some(rgb) = building::glass(x, y) else {
                return [0; 4];
            };
            rgb
        }
        79 => building::ice(x, y),
        35 => building::wool(x, y),
        43 | 44 => building::slab(face, x, y),
        45 | 98 | 108 | 109 | 112..=114 => building::brick(id, x, y),
        46 if face == 0 => {
            if (5..11).contains(&y) {
                [226, 209, 166]
            } else if x.is_multiple_of(5) {
                [106, 45, 36]
            } else {
                [196, 78, 57]
            }
        }
        47 if face == 0 => workshop::shelf(x, y),
        84 => {
            if face == 1 && (3..13).contains(&x) && (7..9).contains(&y) {
                [27, 23, 21]
            } else if x == 0 || y == 0 || x == 15 || y == 15 {
                [87, 54, 34]
            } else if face == 0 && (3..13).contains(&x) && (3..13).contains(&y) {
                if (x + y).is_multiple_of(2) {
                    [68, 48, 40]
                } else {
                    [125, 86, 55]
                }
            } else if y == 2 || y == 13 {
                [167, 118, 61]
            } else {
                [142, 84, 48]
            }
        }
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
        46 => {
            if (5..11).contains(&x) && (5..11).contains(&y) {
                [53, 45, 45]
            } else {
                [197, 70, 46]
            }
        }
        47 => workshop::plank(x, y),
        110 => surfaces::mycelium(face, x, y),
        116 => surfaces::enchanting(face, x, y),
        86 | 91 => workshop::pumpkin(id == 91, face, x, y),
        8 | 9 => currents::water(x, y),
        10 | 11 => currents::lava(x, y),
        26 => building::quilt(face, x, y),
        27 | 28 | 66 => {
            if matches!(x, 2 | 3 | 12 | 13) {
                if id == 27 {
                    [230, 172, 53]
                } else {
                    [178, 187, 184]
                }
            } else if id == 27 && matches!(x, 5..=10) && matches!(y, 7 | 8) {
                [230, 154, 48]
            } else if id == 28 && (5..=10).contains(&x) && (5..=10).contains(&y) {
                if matches!(x, 5 | 10) || matches!(y, 5 | 10) {
                    [159, 168, 173]
                } else {
                    [165, 47, 32]
                }
            } else if (id == 27 && matches!(x, 5 | 10) || id == 28 && matches!(x, 7 | 8))
                && (1..=14).contains(&y)
            {
                [165, 47, 32]
            } else if matches!(y % 5, 2 | 3) {
                [138, 87, 39]
            } else {
                return [0; 4];
            }
        }
        30 => {
            let Some(rgb) = currents::web(x, y) else {
                return [0; 4];
            };
            rgb
        }
        34 | 36 => {
            if !(2..14).contains(&x) || y.is_multiple_of(6) {
                [85, 84, 73]
            } else {
                [168, 116, 67]
            }
        }
        55 => {
            if x.abs_diff(8) < 2 || y.abs_diff(8) < 2 {
                [151, 39, 25]
            } else {
                return [0; 4];
            }
        }
        63 | 68 | 72 => {
            if y % 5 == 1 {
                [117, 73, 44]
            } else {
                [182, 126, 71]
            }
        }
        69 | 70 | 77 => {
            if y == 0 || x == 0 {
                [182, 183, 167]
            } else {
                [130, 135, 128]
            }
        }
        75 | 76 => {
            if y <= 5 {
                if id == 75 {
                    [85, 28, 24]
                } else {
                    [255, 64, 37]
                }
            } else {
                [136, 82, 47]
            }
        }
        90 | 119 => currents::portal(id == 119, x, y),
        92 => surfaces::cake(face, x, y),
        93 | 94 => {
            if x.abs_diff(8) <= 1 {
                [146, 38, 29]
            } else {
                [155, 160, 149]
            }
        }
        95 => workshop::strongbox(face, x, y),
        117 => surfaces::stand(face, x, y),
        118 => surfaces::cauldron(face, x, y),
        120 => surfaces::portal_frame(face, x, y),
        126 | 127 => {
            let rim = x.min(15 - x).min(y.min(15 - y));
            let dx = (x * 2).abs_diff(15) / 2;
            let dy = (y * 2).abs_diff(15) / 2;
            let brass = [217, 155, 70];
            if rim == 0 {
                [49, 46, 51]
            } else if rim == 1 && (dx.min(dy) < 2 || dx.min(dy) >= 5) {
                brass
            } else if face == 2 {
                [82, 65, 63]
            } else if id == 126 {
                if (y >= 6 && dx == 4) || (y < 6 && y == 2 + dx) || (y == 12 && dx <= 4) {
                    [211, 255, 245]
                } else if dx + dy <= 2 {
                    [70, 246, 225]
                } else if dx == 5 || y == 3 + dx {
                    [22, 64, 94]
                } else {
                    [31, 123, 152]
                }
            } else if dx * dx + dy * dy <= 5 || dx == 0 || dy == 0 || (dx == dy && dx <= 4) {
                [255, 249, 185]
            } else if dx * dx + dy * dy < 20 {
                [255, 159, 43]
            } else {
                [171, 65, 35]
            }
        }
        124 => {
            // Three seed heads above bent, broad leaves.
            let blade = x.abs_diff(7) + y.abs_diff(15);
            if matches!((x, y), (2..=4, 4..=7) | (6..=8, 1..=5) | (11..=13, 3..=6)) {
                if (x + y).is_multiple_of(3) {
                    [252, 239, 157]
                } else {
                    [241, 165, 43]
                }
            } else if (x == 7 && y >= 6) || (x == 3 && y >= 8) || (x == 12 && y >= 7) {
                [194, 177, 64]
            } else if y >= 8 && (6..=9).contains(&blade) {
                [107, 158, 53]
            } else if y >= 11 && (2..=5).contains(&blade) {
                [68, 121, 49]
            } else {
                return [0; 4];
            }
        }
        125 => {
            // A sheaf and a tied band on a painted wood panel.
            let edge = x.min(15 - x).min(y.min(15 - y));
            let dx = x.abs_diff(7);
            if edge == 0 {
                [74, 43, 31]
            } else if edge == 1 {
                [184, 116, 54]
            } else if face == 2 {
                [124, 81, 47]
            } else if (9..=10).contains(&y) && dx <= 3 {
                [239, 96, 58]
            } else if (3..=12).contains(&y)
                && (dx == 0 || dx == y.abs_diff(9) / 2 + 1 || (y == 5 && dx <= 3))
            {
                [255, 214, 106]
            } else if x.is_multiple_of(4) {
                [16, 58, 63]
            } else {
                [28, 93, 97]
            }
        }
        123 => {
            // Frosted lens, cut metal rim and three etched wave marks.
            let rim = x.min(15 - x).min(y.min(15 - y));
            if rim == 0 || rim == 2 {
                [37, 60, 67]
            } else if rim == 1 {
                [189, 139, 77]
            } else if face == 2 {
                [62, 84, 91]
            } else if (y + u32::from(x % 6 < 3)).is_multiple_of(3) && (4..12).contains(&x) {
                [218, 251, 255]
            } else {
                [69, 158, 164]
            }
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
        size: extent(HEIGHT + 16),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
const fn extent(height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: WIDTH,
        height,
        depth_or_array_layers: 1,
    }
}
pub fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &RgbaImage) {
    queue.write_texture(
        texture.as_image_copy(),
        pixels.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 4),
            rows_per_image: Some(HEIGHT),
        },
        extent(HEIGHT),
    );
    let mut destination = texture.as_image_copy();
    destination.origin.y = HEIGHT;
    queue.write_texture(
        destination,
        variants::row(pixels).as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 4),
            rows_per_image: None,
        },
        extent(16),
    );
}
#[cfg(test)]
mod tests {
    use super::*;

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
    for block in &rustcraft_voxel::Block::ALL[1..] {
        let id = u32::from(block.launch_id());
        for face in 0..3 {
            let tile = id * 3 + face;
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            assert!(
                (0..256).any(|i| art[(x + i % 16, y + i / 16)][3] > 0),
                "unpainted tile {id} face {face}"
            );
        }
    }
}
