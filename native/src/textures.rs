//! A pack is a 256 × 384 RGBA PNG in the player's texturepacks directory.
//! Tiles are 16 × 16 pixels. Launch block n owns tiles 3n (side), 3n+1
//! (top) and 3n+2 (underside), from left to right in rows of sixteen.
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
    let path = root.join("texturepacks").join(name);
    let reader = || ImageReader::open(&path)?.with_guessed_format();
    if reader()?.into_dimensions().map_err(io::Error::other)? != (WIDTH, HEIGHT) {
        return Err(io::Error::other(
            "The texture atlas must be 256 × 384 pixels",
        ));
    }
    Ok(reader()?.decode().map_err(io::Error::other)?.to_rgba8())
}
fn grain(id: u32, x: u32, y: u32) -> u32 {
    let mut v =
        x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b) ^ id.wrapping_mul(0xc2b2_ae35);
    v ^= v >> 16;
    v = v.wrapping_mul(0x85eb_ca6b);
    v ^ (v >> 13)
}
fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    let n = grain(id, x, y);
    let stone = [126, 131, 128];
    let dirt = [129, 89, 54];
    let grass = [90, 146, 60];
    let stone_joint =
        (y.is_multiple_of(7) && (x + y) % 9 < 6) || (x + y / 5 * 3).is_multiple_of(11) && y % 7 < 4;
    let rgb = match id {
        1 => {
            if stone_joint {
                [110, 116, 114]
            } else {
                stone
            }
        }
        2 => {
            if face == 1 || (face == 0 && y < 3 + grain(1, x / 2, 0) % 4) {
                grass
            } else {
                dirt
            }
        }
        3 | 60 => {
            if n.is_multiple_of(14) {
                [154, 123, 78]
            } else {
                dirt
            }
        }
        4 | 48 => {
            if y.is_multiple_of(6) || (x + (y / 6) * 5).is_multiple_of(8) {
                [68, 75, 74]
            } else if id == 48 && n % 7 < 3 {
                [90, 114, 62]
            } else {
                [119, 126, 123]
            }
        }
        5 | 53 | 85 | 107 => {
            if y.is_multiple_of(5) || (x + (y / 5) * 6).is_multiple_of(16) {
                [119, 81, 48]
            } else {
                [176, 132, 78]
            }
        }
        12 | 24 => {
            if n % 8 < 2 {
                [206, 180, 126]
            } else {
                [224, 204, 153]
            }
        }
        14..=16 | 21 | 56 | 73 | 74 => {
            if grain(id, x / 2, y / 2).is_multiple_of(5) && !n.is_multiple_of(6) {
                match id {
                    14 => [230, 179, 54],
                    15 => [208, 161, 127],
                    16 => [49, 53, 51],
                    21 => [52, 82, 168],
                    56 => [72, 207, 202],
                    _ => [208, 48, 45],
                }
            } else {
                stone
            }
        }
        17 if face == 0 => {
            if grain(2, x, y / 6).is_multiple_of(4) {
                [82, 61, 41]
            } else {
                [126, 89, 53]
            }
        }
        17 => {
            let radius = x.abs_diff(7).max(y.abs_diff(8));
            if radius.is_multiple_of(3) {
                [132, 95, 55]
            } else {
                [182, 139, 81]
            }
        }
        18 => {
            if grain(3, x / 3, y / 2).is_multiple_of(3) {
                [57, 98, 47]
            } else {
                [73, 126, 57]
            }
        }
        20 | 79 | 102 => {
            if (x + y) % 17 == 1 || x == 0 || y == 0 {
                [177, 221, 231]
            } else {
                [148, 193, 204]
            }
        }
        45 | 98 | 108 | 109 | 112..=114 => {
            let mortar = y.is_multiple_of(5) || (x + (y / 5) * 5).is_multiple_of(10);
            match id {
                45 | 108 => {
                    if mortar {
                        [187, 163, 140]
                    } else {
                        [162, 84, 54]
                    }
                }
                112..=114 => {
                    if mortar {
                        [59, 40, 46]
                    } else {
                        [87, 50, 51]
                    }
                }
                _ => {
                    if mortar {
                        [85, 91, 88]
                    } else {
                        [142, 145, 137]
                    }
                }
            }
        }
        46 if face == 0 => {
            if (5..11).contains(&y) {
                [226, 209, 166]
            } else if x.is_multiple_of(5) {
                [106, 45, 36]
            } else {
                [196, 78, 57]
            }
        }
        47 if face == 0 => {
            if y % 8 < 2 {
                [141, 96, 53]
            } else {
                [[145, 62, 48], [71, 105, 119], [177, 132, 73], [86, 114, 72]]
                    [(grain(6, x / 2, y / 8) % 4) as usize]
            }
        }
        49 => {
            if stone_joint {
                [75, 57, 96]
            } else {
                [47, 42, 62]
            }
        }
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
        54 | 58 => {
            if y.is_multiple_of(8) || x.is_multiple_of(8) {
                [85, 60, 37]
            } else if id == 54 && face == 0 && x / 3 == 2 && y / 4 == 2 {
                [197, 174, 109]
            } else {
                [161, 117, 69]
            }
        }
        61 | 62 if face == 0 => {
            if (3..13).contains(&x) && (8..14).contains(&y) {
                if id == 62 {
                    [235, 138, 48]
                } else {
                    [47, 51, 50]
                }
            } else {
                stone
            }
        }
        80 => [224, 235, 234],
        81 => {
            if x % 5 == 1 {
                [55, 99, 49]
            } else {
                [84, 144, 62]
            }
        }
        87 => {
            if n.is_multiple_of(4) {
                [104, 55, 56]
            } else {
                [138, 71, 68]
            }
        }
        89 => {
            if grain(8, x / 3, y / 3).is_multiple_of(4) {
                [157, 99, 54]
            } else {
                [236, 189, 100]
            }
        }
        121 => {
            if grain(5, x / 2, y / 2).is_multiple_of(6) {
                [176, 173, 117]
            } else {
                [216, 214, 163]
            }
        }
        _ => return [0; 4],
    };
    let offset = (n % 21) as i16 - 10;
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
        size: extent(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
const fn extent() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: WIDTH,
        height: HEIGHT,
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
        extent(),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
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
