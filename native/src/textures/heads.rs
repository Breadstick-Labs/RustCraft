//! Five local projections per carving. Front, crown and temple double as
//! inventory faces. The nape and neck are only exposed on the 3D model.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 3209;
pub(crate) const TOP: u32 = 2912;
pub(crate) const HEIGHT: u32 = 48;
const FACES: u32 = 5;
type Rgb = [u8; 3];

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 7 * FACES)
}

pub(crate) fn selector(id: u16, face: u32) -> u32 {
    FIRST + u32::from(id - 4320) * FACES + face
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = match id {
        4320 => 18,        // leaves
        4321 | 4325 => 49, // obsidian
        4322 | 4323 => 5,  // wood
        4324 => 24,        // sandstone
        4326 => 48,        // mossy stone
        _ => unreachable!(),
    };
    parent * 3 + face.min(2)
}

// Ink, deep shade, shade, mid, light, gleam, accent, detail.
fn inks(id: u16, story: bool) -> [Rgb; 8] {
    let ramp: [u32; 8] = match (id, story) {
        (4320, false) => [
            0x112323, 0x24523a, 0x398552, 0x59af54, 0x83ce5d, 0xc3ed81, 0xc7faf0, 0x55cdba,
        ],
        (4320, true) => [
            0x142339, 0x22564a, 0x248962, 0x46b970, 0x8cde69, 0xe0f782, 0xf4ffca, 0xccf77e,
        ],
        (4321, false) => [
            0x110f20, 0x252133, 0x332f43, 0x494658, 0x686478, 0xb6adc6, 0xe26bfc, 0xffe4ff,
        ],
        (4321, true) => [
            0x18112b, 0x2a1d43, 0x433460, 0x5f4e7e, 0x9083ab, 0xd4bada, 0xff70db, 0xfff2e0,
        ],
        (4322, false) => [
            0x45232a, 0x763936, 0xa45444, 0xcf8062, 0xeaa377, 0xffc38a, 0xffedbf, 0xfb9680,
        ],
        (4322, true) => [
            0x502132, 0x823246, 0xc45454, 0xec7d5d, 0xfca274, 0xffda9c, 0xfff5cc, 0xffad95,
        ],
        (4323, false) => [
            0x32232a, 0x563226, 0x78492f, 0xb86a48, 0xe19a69, 0xffbc82, 0x41948c, 0xfff1d2,
        ],
        (4323, true) => [
            0x341d35, 0x632e34, 0x914831, 0xc06a48, 0xf39d69, 0xffcb88, 0x25afa2, 0xfff5da,
        ],
        (4324, false) => [
            0x282637, 0x5b5660, 0x918b89, 0xbdb7a6, 0xe1dac7, 0xfff4d9, 0x766963, 0xffefc1,
        ],
        (4324, true) => [
            0x34273d, 0x604b58, 0x92767a, 0xd3ac92, 0xf4d6ae, 0xffffdc, 0x9c6a5a, 0xffefbb,
        ],
        (4325, false) => [
            0x0c0f18, 0x202531, 0x373c4b, 0x545969, 0x767784, 0x999ba2, 0x454252, 0xced2cb,
        ],
        (4325, true) => [
            0x101124, 0x20213c, 0x393959, 0x565983, 0x8685ab, 0xaba5ba, 0x544d74, 0xc9deea,
        ],
        (4326, false) => [
            0x172d23, 0x334a34, 0x536638, 0x798744, 0x9ead58, 0xc3c877, 0xe8e6b0, 0xa96946,
        ],
        (4326, true) => [
            0x153235, 0x255044, 0x457048, 0x74944e, 0xa8c35f, 0xe7df81, 0xffeda7, 0xdb754c,
        ],
        _ => unreachable!(),
    };
    ramp.map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

pub(crate) fn pigment(id: u16) -> Rgb {
    inks(id, false)[3]
}

// Small carved portraits, read top to bottom. The projecting snouts
// and tusks occupy their own silhouettes within the front projection.
const FACES_INK: [[&[u8]; 8]; 7] = [
    [
        b"34544323",
        b"23344543",
        b"10033001",
        b"10722701",
        b"32100123",
        b"41000014",
        b"20011002",
        b"20233202",
    ],
    [
        b"23322233",
        b"31011013",
        b"26711762",
        b"43033034",
        b"22100122",
        b"22111122",
        b"05511550",
        b"12222221",
    ],
    [
        b"3445555443",
        b"4434444344",
        b"3213333123",
        b"3602112063",
        b"3347777433",
        b"3260770623",
        b"2261221622",
        b"1232222321",
    ],
    [
        b"11221122",
        b"12211121",
        b"21455412",
        b"14444441",
        b"37644673",
        b"44333344",
        b"23411432",
        b"12233221",
    ],
    [
        b"34453443",
        b"45544354",
        b"33444433",
        b"10033001",
        b"10022001",
        b"34311343",
        b"24545452",
        b"13212131",
    ],
    [
        b"21322231",
        b"32133123",
        b"24322342",
        b"31011013",
        b"10022001",
        b"23100132",
        b"13434341",
        b"12121221",
    ],
    [
        b"23332243",
        b"33543223",
        b"34334433",
        b"21233212",
        b"10032001",
        b"23722132",
        b"72116012",
        b"12211121",
    ],
];

fn mark(id: u16, face: u32, x: u32, y: u32, story: bool) -> usize {
    let edge = x.min(15 - x);
    let h = 15 - y;
    if face == 0 {
        match id {
            4321 if h >= 8 => {
                return if h == 8 {
                    2
                } else if edge == 5 {
                    4
                } else {
                    5
                };
            }
            4322 if edge < 3 => return if edge == 1 || h == 6 { 4 } else { 2 },
            _ => {}
        }
        let left = if id == 4322 { 3 } else { 4 };
        if edge >= left && h < 8 {
            let front = FACES_INK[usize::from(id - 4320)];
            return (front[(7 - h) as usize][(x - left) as usize] - b'0') as usize;
        }
    }
    if face == 4 {
        // Recessed square neck socket. Rose lining under the dragon's muzzle.
        if id == 4321 && y >= 11 {
            return if edge == 5 { 2 } else { 0 };
        }
        return match edge.min(y.min(15 - y)) {
            7 => 0,
            6 => 1,
            5 => 2,
            _ => 3,
        };
    }
    if id == 4321 {
        if face == 1 {
            if y >= 11 {
                return if y == 14 && edge == 6 { 0 } else { 2 };
            }
            if (5..7).contains(&y) && (5..7).contains(&edge) {
                return 5;
            }
        } else if h >= 8 {
            return if x == 5 { 5 } else { 4 };
        } else if face == 2 && x >= 11 {
            return match h {
                2 => 2,
                3 => 0,
                _ => 3,
            };
        }
    }
    if id == 4322 {
        if face == 1 && edge < 3 {
            return if edge == 1 { 5 } else { 4 };
        }
        if face == 2 && x >= 12 {
            return if h == 1 { 3 } else { 5 };
        }
    }
    // Group broad planes into a crown swirl, temple marks and a
    // darker nape. Keep the wood grain and chips off the eyes.
    let row = if face == 1 { y } else { h };
    let u = x / 2 + row / 3;
    let band = (u + row / 2 + id as u32) % 4;
    let base = if story {
        [2, 3, 3, 4][band as usize]
    } else {
        [2, 3, 4, 3][band as usize]
    };
    match id {
        4320 => {
            if (row + 2 * x) % 7 < 2 && !story {
                5
            } else {
                base
            }
        }
        4321 => {
            if face == 2 && x == 10 && h == 4 {
                6
            } else {
                base - 1
            }
        }
        4322 => {
            if face != 1 && h < 2 {
                2
            } else {
                base.max(3) + usize::from(face == 1)
            }
        }
        4323 => match (face, x, h) {
            (2, 9..=11, 0..=2) => 4,
            (2, 8..=9, 3) => 3,
            (2, 8, 2) => 6,
            (3, 5..=10, 0) => 3,
            _ => base - 2,
        },
        4324 | 4325 => {
            let dark = id == 4325;
            match (face, x, row) {
                (2, 9..=11, 0..=2) | (3, 6..=9, 1) => 1,
                (1, 6, 4..=6) | (1, 7, 6..=7) | (3, 6, 6..=7) => 2 - usize::from(dark),
                _ => base + usize::from(!dark) - usize::from(dark),
            }
        }
        _ => {
            if matches!((face, x, row), (2, 7..=8, 3) | (3, 6, 2..=3)) {
                7
            } else {
                base
            }
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for id in 4320..=4326 {
        for face in 0..FACES {
            let parent = source(id, face);
            let look = builtin(pack, parent / 3, parent % 3);
            let story = look == Some(Look::Storybook);
            let ramp = inks(id, story);
            let slot = selector(id, face) - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let mut rgb = ramp[mark(id, face, x, y, story)];
                    if look.is_none() {
                        let sample = pack[(16 * (parent % 16) + x, 16 * (parent / 16) + y)];
                        if sample[3] > 0 {
                            rgb = std::array::from_fn(|i| {
                                ((5 * u16::from(rgb[i]) + u16::from(sample[i])) / 6) as u8
                            });
                        }
                    }
                    let [r, g, b] = rgb;
                    sheet[(16 * (slot % 16) + x, 16 * (slot / 16) + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

#[test]
fn trophy_faces_use_distinct_carvings_and_respond_to_pack_changes() {
    let mut pack = super::original();
    let classic = sheet(&pack);
    super::storybook::paint(&mut pack);
    let story = sheet(&pack);
    let mut faces = std::collections::HashSet::new();
    for id in 4320..=4326 {
        for face in 0..5 {
            let slot = selector(id, face) - FIRST;
            let tile = |sheet: &RgbaImage| {
                image::imageops::crop_imm(sheet, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
            };
            let a = tile(&classic);
            let b = tile(&story);
            assert_ne!(a, b);
            for image in [a, b] {
                assert!(image.pixels().all(|p| p[3] == 255));
                if face == 0 {
                    assert!(faces.insert(image.into_raw()));
                }
            }
        }
    }
    assert_eq!(index(FIRST + 35), None);
    let tile = source(4324, 0);
    pack[(tile % 16 * 16 + 7, tile / 16 * 16 + 10)] = Rgba([0, 0, 0, 255]);
    let custom = sheet(&pack);
    assert_ne!(custom, story);
    assert_eq!(custom[(8, 12)], story[(8, 12)]);
}
