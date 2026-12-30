//! Dyeable shells. The overlapping cap takes the first ten rows. Miniatures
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
    // The shell is a deeper satin shade than wool. Keep pale shells
    // cool on top and tint the contact shadow with the dye beneath it.
    const DYES: [[u8; 3]; 17] = [
        [151, 101, 154],
        [227, 230, 232],
        [232, 112, 30],
        [193, 77, 182],
        [74, 169, 217],
        [239, 188, 50],
        [125, 190, 52],
        [225, 133, 171],
        [65, 68, 74],
        [153, 152, 147],
        [39, 130, 145],
        [119, 47, 167],
        [55, 71, 157],
        [125, 78, 47],
        [79, 111, 38],
        [176, 46, 42],
        [34, 31, 41],
    ];
    DYES[usize::from(id - 4337)]
}

// The contact shadow steps up where each outer corner has worn away.
// Keep the highlights off the center of the shell.
const SIDE: [&[u8; 16]; 16] = [
    b"3456655444456553",
    b"3555444454444554",
    b"3445444444444443",
    b"4344443444444344",
    b"3444444444554444",
    b"3544544444444444",
    b"4454444444444434",
    b"3444434444434453",
    b"3344544444444433",
    b"1233444334443321",
    b"3211221111122113",
    b"4333443333333334",
    b"4444454444434443",
    b"3544444444444444",
    b"3443444444443453",
    b"2333344334443332",
];
const CAP: [&[u8; 16]; 16] = [
    b"3344454444444433",
    b"3556544444444553",
    b"4565444444444564",
    b"4544444444454455",
    b"4544444454444444",
    b"4444454444444444",
    b"4444444444444434",
    b"4444444444444444",
    b"4444444445444444",
    b"4444444444444444",
    b"4444544444444445",
    b"4444444444444455",
    b"5544444444444454",
    b"4655444444444554",
    b"3555454444455653",
    b"3344444444445433",
];

fn band(face: u32, x: usize, y: usize) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let corner = u.max(v);
    match face {
        0 => usize::from(SIDE[y][x] - b'0'),
        1 => usize::from(CAP[y][x] - b'0'),
        2 => match (edge, corner) {
            (0, _) | (5.., _) => 2,
            (1..=3, 1..=3) => 4,
            (4, 4..=5) => 3,
            _ => usize::from(CAP[15 - y][x] - b'0') - 1,
        },
        // A little reflected light on the seat, fading into the hollow.
        _ => match (edge, corner) {
            (0, 1..=4) | (1, 1) => 5,
            (0, _) | (1, 2..=4) => 4,
            (1, _) | (2, 2) => 3,
            (2, _) | (3, 3) => 2,
            (3, 4..=6) | (4, 4) => 1,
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
        let ink = [28, 13, 28];
        let pearl = [255, 250, 255];
        for y in 0..16 {
            for x in 0..16 {
                let tone = band(face, x as usize, y as usize);
                let weight = if lining {
                    [78, 59, 37, 22, 0, 13, 23][tone]
                } else {
                    [39, 26, 15, 7, 0, 5, 10][tone]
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
                    match (x / 2 + 3 * (y / 2) + x * y / 12) % 9 {
                        0 => -3,
                        3 => 2,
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
