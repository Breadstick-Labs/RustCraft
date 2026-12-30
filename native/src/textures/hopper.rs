//! Dark folded metal. Each face takes its own pack's iron grain and
//! keeps the open throat legible even with uniform or very pale iron.
use super::{Rgba, RgbaImage, grain};

pub(crate) const FIRST: u32 = 1408;
pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 3).contains(&tile).then(|| tile - FIRST)
}

pub(crate) const fn source(face: u32) -> u32 {
    42 * 3 + face
}

fn steel(face: u32, x: u32, y: u32) -> i16 {
    let rim = x.min(15 - x).min(y.min(15 - y));
    match face {
        1 => match rim {
            0 if y == 0 || x == 0 => 131,
            0 => 90,
            1 => 85,
            2 if y == 2 || x == 2 => 56,
            2 => 105,
            3 => 25,
            _ if (6..=9).contains(&x) && (6..=9).contains(&y) => 16,
            _ => 25,
        },
        2 if rim >= 6 => 19,
        2 => 42,
        _ => match (x, y) {
            (_, 0) => 108,
            (_, 1) => 79,
            (2 | 13, 3) => 89,
            (2 | 13, 4) => 36,
            (_, 5 | 11) => 35,
            (_, 6 | 12) => 20,
            (_, 7 | 13) => 85,
            (4 | 6, 7..=15) => 74,
            (11 | 9, 7..=15) => 45,
            (0 | 15, _) => 50,
            _ => 58,
        },
    }
}

pub(crate) fn row(pixels: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for face in 0..3 {
        let tile = source(face);
        for y in 0..16 {
            for x in 0..16 {
                let swatch = pixels[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
                let metal = steel(face, x, y) + (grain(210, x / 3, y) % 11) as i16 - 5;
                let mut color = [255; 4];
                for c in 0..3 {
                    let reflection = (i16::from(swatch[c]) - 160) / 7;
                    let cool = [0, 1, 5][c];
                    color[c] = (metal + reflection + cool).clamp(8, 230) as u8;
                }
                out.put_pixel(face * 16 + x, y, Rgba(color));
            }
        }
    }
    out
}
