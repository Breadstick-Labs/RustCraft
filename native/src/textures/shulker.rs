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
        [176, 123, 172]
    } else {
        crate::item_art::DYES[usize::from(id - 4338)]
    }
}

// A cut shell grows a pair of stepped lobes above the dark mouth.
const SIDE: [&[u8; 16]; 16] = [
    b"2333344444433332",
    b"3566654444566653",
    b"3544555555554453",
    b"2444334444334442",
    b"2344443443444432",
    b"2333555555553332",
    b"1222334664332221",
    b"0000112332110000",
    b"1100000000000011",
    b"2332211111122332",
    b"2455443333445542",
    b"2344444444444432",
    b"2334333443334332",
    b"2233333333333322",
    b"1222223333222221",
    b"1111122222211111",
];

fn band(face: u32, x: usize, y: usize) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let radius = 14 - u - v;
    match face {
        0 => usize::from(SIDE[y][x] - b'0'),
        // A pearl set in four facets. The collar is interrupted at each axis.
        1 => match (edge, radius) {
            (0, _) => 2,
            (1, _) => 5,
            (_, 0..=1) => 6,
            (_, 2) => 5,
            (_, 3) => 3,

            (_, 4) => 2,
            (_, 5..=6) if u.max(v) < 7 => 5,
            (_, 9..) => 3,
            _ => 4,
        },
        // The socket is recessed and square, with four feet.
        2 => match (edge, u.max(v)) {
            (0, _) => 1,
            (1..=3, 1..=3) => 4,
            (1, _) | (5, _) => 2,

            (6.., _) => 1,
            _ => 3,
        },
        _ => match edge {
            0 => 3,
            1 => 2,
            2 => 1,
            _ => 0,
        },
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
                let weight = [88, 57, 34, 14, 0, 18, 43][tone];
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
                let [r, g, b] = std::array::from_fn(|c| {
                    let paint = (i32::from(body[c]) * (100 - weight) + tint[c] * weight) / 100;
                    (paint + wash[c]).clamp(0, 255) as u8
                });
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    sheet
}
