//! A 16 × 32 bolt per dye. Keep one coordinate system over the whole
//! length so a woven pattern can cross the middle without a seam.
pub(crate) mod masks;
use super::{Rgba, RgbaImage, is_original_face};

/// Light from above catches the selvedge. The broad central folds should
/// stay quiet under even the finest two-pixel stencil.
const CLOTH: [&[u8; 16]; 32] = [
    b"4888888888888882",
    b"2232222322223221",
    b"7444334454545542",
    b"7444334455445542",
    b"7444334454545553",
    b"7454334455545553",
    b"7444334445545553",
    b"7444444455555553",
    b"7444444455555553",
    b"7444444455555553",
    b"7444445555555443",
    b"7445555555555443",
    b"7445545555554443",
    b"7445455444555542",
    b"7444445444455442",
    b"7444544444455552",
    b"7444454434455552",
    b"7444444334445552",
    b"7434444333445442",
    b"7334343334445452",
    b"7333333334444543",
    b"7333333333445543",
    b"7333343333445443",
    b"7433343334445443",
    b"7444344333444443",
    b"7433344334445443",
    b"7434444444455543",
    b"7433444444455543",
    b"7334344544455543",
    b"7333444544555542",
    b"7544455555555552",
    b"4222222222222222",
];
const LINEN: [[u8; 3]; 16] = [
    [231, 235, 232],
    [230, 110, 19],
    [185, 61, 177],
    [52, 156, 204],
    [234, 195, 52],
    [126, 184, 50],
    [224, 132, 164],
    [65, 72, 77],
    [145, 145, 139],
    [34, 142, 149],
    [130, 46, 186],
    [56, 66, 153],
    [125, 76, 44],
    [83, 115, 37],
    [181, 50, 48],
    [24, 23, 30],
];

pub(crate) const FIRST: u32 = 2537;
pub(crate) const TOP: u32 = 2240;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const SOURCE: u32 = 35 * 3;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < 48)
}

pub(crate) fn fabric(color: u8, lower: bool) -> u32 {
    FIRST + 16 * u32::from(lower) + u32::from(color)
}

pub(crate) fn icon(color: u8) -> u32 {
    FIRST + 32 + u32::from(color)
}

fn thread(color: u8, tone: i32) -> Rgba<u8> {
    let [r, g, b] = LINEN[usize::from(color)].map(|v| {
        let mid = i32::from(v);
        let step = if tone > 0 { 3 } else { 2 + mid / 58 };
        (mid + tone * step).clamp(0, 255) as u8
    });
    Rgba([r, g, b, 255])
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = is_original_face(pack, SOURCE / 3, 0);

    let mut sheet = RgbaImage::new(256, HEIGHT);
    for dye in 0..16u8 {
        let left = u32::from(dye) * 16;
        let cloth = |x, y| {
            let mut tone = i32::from(CLOTH[y as usize][x as usize] - b'0') - 4;
            if !look {
                // Let a custom wool tile add its own thread to the folds.
                let [r, g, b, a] = pack[(SOURCE % 16 * 16 + x, SOURCE / 16 * 16 + y % 16)].0;
                if a > 0 {
                    tone += (i32::from(r) + i32::from(g) + i32::from(b) - 540) / 75;
                }
            }
            thread(dye, tone)
        };
        for y in 0..32 {
            for x in 0..16 {
                sheet[(left + x, y)] = cloth(x, y);
            }
        }
        // A separate broad portrait keeps the projecting rail, two
        // edges and a visible handle at one texel per inventory pixel.
        let oak = [
            Rgba([62, 37, 28, 255]),
            Rgba([119, 76, 41, 255]),
            Rgba([176, 125, 69, 255]),
        ];
        for x in 3..13 {
            let cap = x == 3 || x == 12;
            sheet[(left + x, 33)] = oak[if cap { 0 } else { 2 }];
            sheet[(left + x, 34)] = oak[0];
            if cap {
                sheet[(left + x, 32)] = oak[1];
            }
        }
        for y in 0..11 {
            for x in 0..8 {
                let u = x * 15 / 7;
                let v = y * 31 / 10;
                sheet[(left + 4 + x, 34 + y)] = cloth(u, v);
            }
        }
        for y in 45..48 {
            sheet[(left + 7, y)] = oak[if y == 45 { 1 } else { 2 }];
            sheet[(left + 8, y)] = oak[0];
        }
    }
    sheet
}
