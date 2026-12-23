//! A 16 × 32 bolt per dye. Keep one coordinate system over the whole
//! length so a woven pattern can cross the middle without a seam.
pub(crate) mod masks;
use super::{Look, Rgba, RgbaImage, builtin};
use crate::terrain::FLEECE;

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

// The dark dyes need a glint of their own. Lift the ridge on a fold
// without bleaching its shadow or pushing white wool off the ramp.
fn thread(color: u8, tone: i32) -> Rgba<u8> {
    let [r, g, b] = FLEECE[usize::from(color)].map(|v| {
        let v = i32::from(v);
        let mid = v + (246 - v) / 12;
        let step = if tone > 0 {
            (266 - v) / 21 + 3
        } else {
            mid / 14 + 2
        };
        (mid + tone * step).clamp(0, 255) as u8
    });
    Rgba([r, g, b, 255])
}

fn weave(x: u32, y: u32, story: bool) -> i32 {
    // Turned edges, a running stitch along the hem and tension at the rod.
    match (x, y) {
        (_, 0) => 2,
        (_, 1) => -3,
        (0 | 15, _) | (_, 31) => -4,
        (1, _) => 1,
        (14, _) => -2,
        (_, 29) => -2,
        (_, 30) => i32::from((x / 2).is_multiple_of(2)),
        _ if story => {
            // Rounded gathers settle into wider folds toward the foot.
            let drift = i32::from(y >= 10) + i32::from(y >= 24);
            let u = x as i32 - drift;
            match u {
                2 | 3 | 9 => 2,
                4 | 10 | 11 => 1,
                6 | 7 => -2,
                5 | 8 | 13 => -1,
                _ => 0,
            }
        }
        _ => {
            // Compact ridges in staggered pairs of warp and weft.
            let pleat = [0, 0, -1, 1, 1, 0, -2, -1, 0, 1, 0, -1, 0, 1, 0, 0][x as usize];
            let twill = [0, 1, 0, -1, 0, 0, 1, 0][((x / 2 + y) % 8) as usize];
            pleat + twill
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = builtin(pack, SOURCE / 3, 0);
    let story = look == Some(Look::Storybook);
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for dye in 0..16u8 {
        let left = u32::from(dye) * 16;
        let cloth = |x, y| {
            let mut tone = weave(x, y, story);
            if look.is_none() {
                // Let a custom wool tile add its own thread to the folds.
                let [r, g, b, a] = pack[(SOURCE % 16 * 16 + x, SOURCE / 16 * 16 + y % 16)].0;
                if a > 0 {
                    tone += (i32::from(r) + i32::from(g) + i32::from(b) - 540) / 180;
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
            Rgba([79, 47, 30, 255]),
            Rgba([150, 94, 49, 255]),
            Rgba([217, 167, 94, 255]),
        ];
        for x in 3..13 {
            sheet[(left + x, 33)] = oak[if x == 3 || x == 12 { 1 } else { 2 }];
            sheet[(left + x, 34)] = oak[0];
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
