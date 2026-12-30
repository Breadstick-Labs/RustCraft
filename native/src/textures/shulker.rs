//! Dyeable shells. The split is the equator of the side tile. Miniatures
//! draw that face whole, the world draws the two halves independently.
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 3433;
pub(crate) const TOP: u32 = 3136;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const LINING: u32 = FIRST + 51;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n <= 51)
}

pub(crate) fn tile(id: u16, face: u32) -> u32 {
    FIRST + u32::from(id - 4337) * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4337 {
        [158, 105, 154]
    } else {
        crate::item_art::DYES[usize::from(id - 4338)]
    }
}

// A shallow, stepped shadow under the lip. The raised lid and the
// mortise are shaded from the same dye so even white has a warm seam.
const SIDE: [&[u8; 16]; 16] = [
    b"3344444444444433",
    b"3455544444455543",
    b"3454444554444543",
    b"4444433443344444",
    b"3444444444444443",
    b"3344454444544433",
    b"2333344444433332",
    b"3422223333222243",
    b"2311111111111132",
    b"2223333333333222",
    b"3344443333444433",
    b"3445444444454443",
    b"4444444444444444",
    b"3444433443344443",
    b"3344444444444433",
    b"2233333333333322",
];

fn band(face: u32, x: usize, y: usize) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let corner = u.max(v);
    match face {
        0 => usize::from(SIDE[y][x] - b'0'),
        // Keep the center quiet. A few facets catch light at the corners.
        1 => match (edge, corner) {
            (0, 0..=3) => 3,
            (1, 1) => 6,
            (1, 2..=4) | (2, 2) | (3, 4) => 5,
            _ => 4,
        },
        2 => match (edge, corner) {
            (0, _) => 2,
            (1..=3, 1..=3) => 4,
            (5.., _) => 1,
            _ => 3,
        },
        _ => edge.min(3).abs_diff(3),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..=51 {
        let lining = slot == 51;
        let face = if lining { 3 } else { slot % 3 };
        let source = 54 * 3 + face.min(2);
        let look = is_original_face(pack, 54, face.min(2));

        let body = if lining {
            [80, 48, 93]
        } else {
            pigment(4337 + slot as u16 / 3)
        };
        let ink = [13, 11, 24];
        let pearl = [255, 250, 255];
        for y in 0..16 {
            for x in 0..16 {
                let tone = band(face, x as usize, y as usize);
                let weight = if lining {
                    [78, 59, 37, 22, 0, 13, 23][tone]
                } else {
                    [45, 34, 22, 10, 0, 10, 19][tone]
                };
                let tint = if tone < 4 { ink } else { pearl };
                let mut wash = [0; 3];
                if !look {
                    let changed = pack[(source % 16 * 16 + x, source / 16 * 16 + y)];
                    let base = super::pixel(54, face.min(2), x, y);
                    for c in 0..3 {
                        wash[c] = (i32::from(changed[c]) - i32::from(base[c]))
                            * i32::from(changed[3])
                            / (255 * 5);
                    }
                }
                let grain = if !lining && tone >= 3 {
                    let fleck = (x / 2 + 3 * (y / 2) + (x * y) / 12) % 9;
                    match fleck {
                        0 => -5,
                        3 => 4,
                        _ => 0,
                    }
                } else {
                    0
                };
                let [r, g, b] = std::array::from_fn(|c| {
                    let paint = (i32::from(body[c]) * (100 - weight) + tint[c] * weight) / 100;
                    (paint + wash[c] + grain).clamp(0, 255) as u8
                });
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    sheet
}
