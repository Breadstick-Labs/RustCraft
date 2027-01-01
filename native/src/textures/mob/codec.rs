//! A single authoring contract for the offline baker and desktop refresh.
//! Artist PNGs use ordinary alpha. Only the private GPU page encodes a
//! material operation. Codes 1/2 are fixed/tinted and bit 2 is emissive.
use image::{ImageFormat, ImageReader, Limits, Rgba, RgbaImage};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

pub const SIDE: u32 = 2048;
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_SKIN: u32 = 1024;
pub const FIXED: u8 = 1;
pub const TINT: u8 = 2;
pub const LIGHT: u8 = 4;
pub const MATERIALS: &[&str] = &["", ".mask", ".coat"];

/// Which pixels inside this part's box net can reach its geometry?
/// An ordinary cuboid skips only the two gutters next to the top faces.
/// A dragon sail is two windings of the lower-left triangle on Front.
pub fn mapped([x, y]: [u32; 2], [w, h, d]: [u32; 3], sail: bool) -> bool {
    if !sail {
        return y >= d || (d..d + 2 * w).contains(&x);
    }
    if y < d || !(d..d + w).contains(&x) {
        return false;
    }
    // A texel has some area inside u ≤ v if its left edge precedes
    // its bottom edge in normalized coordinates. Include the same
    // 1/16-pixel guard as the two endpoints of Rect::texel.
    let left = ((x - d) * 16).saturating_sub(1);
    let bottom = (y - d + 1) * 16 - 1;
    left * (16 * h - 2) < bottom * (16 * w - 2)
}

pub fn read(path: &Path, size: Option<(u32, u32)>) -> Result<RgbaImage, String> {
    let mut bytes = Vec::new();
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err("expected a regular PNG up to 4 MiB".into());
    }
    fs::File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("PNG exceeds 4 MiB".into());
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SKIN);
    limits.max_image_height = Some(MAX_SKIN);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    if let Some((w, h)) = size
        && (image.width(), image.height()) != (w, h)
    {
        return Err(format!(
            "expected {w}×{h}, found {}×{}",
            image.width(),
            image.height()
        ));
    }
    Ok(image.into_rgba8())
}

pub fn compose(base: Rgba<u8>, layer: &str, source: Rgba<u8>) -> Result<Rgba<u8>, &'static str> {
    let [r, g, b, a] = source.0;
    let [x, y, z, op] = base.0;
    match layer {
        "" if a == 0 => Ok(Rgba([0; 4])),
        "" if a == 255 => Ok(Rgba([r, g, b, op.max(FIXED)])),
        "" => Err("skin alpha must be 0 (cutout) or 255 (solid)"),
        // A sparse mask can touch just one eye without turning the rest
        // of a dyed coat into fixed paint. Opaque black resets a pixel.
        ".mask" if a == 0 => Ok(base),
        ".mask" => {
            if a != 255 || !matches!(r, 0 | 255) || !matches!(g, 0 | 255) || b != 0 {
                return Err("mask colors must be black, red, green, yellow or transparent");
            }
            let mut code = if r > 0 { TINT } else { FIXED };
            if g > 0 {
                code |= LIGHT;
            }
            Ok(Rgba([x, y, z, if op == 0 { 0 } else { code }]))
        }
        // Paint sits on the underlying fabric. Transparent overlay pixels
        // preserve both its coverage and material, including eyes and dyes.
        ".coat" if a == 0 || op == 0 => Ok(base),
        ".coat" => {
            let mix = |lo: u8, hi: u8| {
                ((u32::from(lo) * (255 - u32::from(a)) + u32::from(hi) * u32::from(a) + 127) / 255)
                    as u8
            };
            Ok(Rgba([mix(x, r), mix(y, g), mix(z, b), op]))
        }
        _ => Err("unknown surface layer"),
    }
}

pub fn apply(
    page: &mut RgbaImage,
    origin: [u32; 2],
    layer: &str,
    source: &RgbaImage,
) -> Result<(), String> {
    let [u, v] = origin;
    if u.checked_add(source.width())
        .is_none_or(|w| w > page.width())
        || v.checked_add(source.height())
            .is_none_or(|h| h > page.height())
    {
        return Err("skin exceeds page bounds".into());
    }
    for (x, y, pixel) in source.enumerate_pixels() {
        let dest = page.get_pixel_mut(u + x, v + y);
        *dest = compose(*dest, layer, *pixel).map_err(|e| format!("({x},{y}) {e}"))?;
    }
    Ok(())
}
