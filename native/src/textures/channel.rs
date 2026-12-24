//! A sea-glass reliquary and a spiral shell. Each inset piece uses the
//! same crop on all six faces, both on the plinth and in the hand.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 3769;
pub(crate) const TOP: u32 = 3472;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const EYE: u32 = FIRST + 6;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 8)
}

pub(crate) fn selector(id: u16, face: u32) -> u32 {
    FIRST + if id == 4380 { 0 } else { 3 } + face.min(2)
}

// Changes to the pack tint each part independently. Keep the original
// alpha mask so replacing the glass cannot hide the inner lamp.
const SOURCES: [u32; 8] = [60, 171, 147, 72, 73, 74, 72, 72];
pub(crate) fn source(id: u16, face: u32) -> u32 {
    SOURCES[(selector(id, face) - FIRST) as usize]
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4380 {
        [108, 232, 218]
    } else {
        [214, 187, 151]
    }
}

fn glass(x: usize, y: usize, story: bool) -> (u32, u8) {
    let [shadow, edge, gleam, white] = if story {
        [0x56859d, 0x89c9d6, 0xd3fff4, 0xfffcec]
    } else {
        [0x509baa, 0xa2dce3, 0xdbfaff, 0xfcffff]
    };
    match (x.min(15 - x), y.min(15 - y)) {
        (0, 0..=1) | (1, 0) => (gleam, 255),
        (0, _) | (_, 0) if y == 15 || x == 15 => (shadow, 236),
        (0, _) | (_, 0) => (edge, 242),
        (1, 1) => (white, 224),
        _ => match (x + y, x) {
            (5, 2..=4) | (24, 11..=13) => (white, 182),
            (7, 2..=3) | (23, 11..=12) => (gleam, 105),
            (6..=9 | 21..=23, _) if story => (edge, 43),
            _ => (edge, 13),
        },
    }
}

fn crystal(x: usize, y: usize, story: bool) -> u32 {
    // A four-point pin of white fire set into the central ten texels.
    let ramp = if story {
        [
            0x156279, 0x20879a, 0x2bb3ae, 0x42d4c8, 0x84eedb, 0xbcffde, 0xfffdd7, 0xffffff,
        ]
    } else {
        [
            0x147080, 0x129caa, 0x1ec5bd, 0x3eddd5, 0x79f7ec, 0xaafff5, 0xe0ffff, 0xffffff,
        ]
    };
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let shade = match (u.min(v), u.max(v)) {
        (0..=2, _) => 0,
        (3, 3) => 1,
        (3, _) if x == 3 || y == 3 => 5,
        (3, _) => 1,
        (4, 7) => 5,
        (4, 4..=5) if story => 1,
        (4, _) => 2,
        (5, 7) => 6,
        (5, _) => 3,
        (6, 6) => 5,
        _ => 7,
    };
    ramp[shade]
}

fn plinth(x: usize, y: usize, story: bool) -> u32 {
    let ramp = if story {
        [0x18132d, 0x2c1e43, 0x49315c, 0x695188, 0x9871a0]
    } else {
        [0x0c0d1d, 0x18162f, 0x2e2450, 0x503b72, 0x6e579a]
    };
    let u = (x + y / 4 * 3) % 8;
    let v = y % 4;
    let shade = match (u, v) {
        (1..=3, 1) | (4..=5, 0) => 3,
        (2, 2) if !story => 4,
        (0, 2) | (2..=5, 2) | (6, 1) => 2,
        (6..=7, 2..=3) | (0, 0) => 0,
        _ => 1,
    };
    ramp[shade]
}

fn shell(slot: usize, x: usize, y: usize, story: bool) -> u32 {
    // Six-pixel spirals with a dark aperture and a broken coral rib.
    const CUTS: [[&[u8; 6]; 6]; 3] = [
        [
            b"457743", b"672246", b"620036", b"430124", b"356653", b"223431",
        ],
        [
            b"566543", b"733464", b"724624", b"626724", b"552233", b"344543",
        ],
        [
            b"443233", b"322452", b"252362", b"263242", b"245321", b"322113",
        ],
    ];
    let ramp = if story {
        [
            0x13233b, 0x523346, 0x874c48, 0xb57558, 0xe4966e, 0xf3bc8a, 0xffdaab, 0xfff2d5,
        ]
    } else {
        [
            0x1f252b, 0x594136, 0x86604a, 0xb58a6b, 0xde9272, 0xdeb990, 0xf5d7ad, 0xffefce,
        ]
    };
    let (u, v) = ((x + 1) % 6, (y + 1) % 6);
    let ink = if story && slot == 3 && matches!((u, v), (1, 1) | (4, 4)) {
        4
    } else {
        CUTS[slot - 3][v][u] - b'0'
    };
    ramp[ink as usize]
}

fn eye(open: bool, x: usize, y: usize, story: bool) -> (u32, u8) {
    let ramp = if story {
        [
            0x19152f, 0x30415c, 0x4d9296, 0xbaedd0, 0xe54d2c, 0xffa836, 0xffea94, 0xffffff,
        ]
    } else {
        [
            0x131722, 0x245056, 0x30a7ad, 0x94fbe6, 0xd4411c, 0xff8622, 0xffd664, 0xffffff,
        ]
    };
    let (u, v) = (7 - x.min(15 - x), 7 - y.min(15 - y));
    let ink = match (u + v, u, v) {
        (9.., _, _) | (_, _, 6..) => return (0, 0),
        (8, _, _) | (_, _, 5) => 0,
        (7, _, _) | (_, _, 4) => 2,
        (_, _, 0) if !open => 0,
        (_, _, 1) if !open && y < 8 => 3,
        _ if !open => 1,
        (_, 1, 1) if x < 8 && y < 8 => 7,
        (_, 0, 0..=2) => 0,
        (0..=2, _, _) => 6,
        (3..=4, _, _) => 5,
        _ => 4,
    };
    (ramp[ink], 255)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let looks = SOURCES.map(|tile| builtin(pack, tile / 3, tile % 3));
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (slot, tile) in SOURCES.into_iter().enumerate() {
        let story = looks[slot] == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let (rgb, a) = match slot {
                    0 => glass(x, y, story),
                    1 => (crystal(x, y, story), 255),
                    2 => (plinth(x, y, story), 255),
                    3..=5 => (shell(slot, x, y, story), 255),
                    _ => eye(slot == 7, x, y, story),
                };
                let [_, r, g, b] = rgb.to_be_bytes();
                let mut ink = Rgba([r, g, b, a]);
                let (x, y) = (x as u32, y as u32);
                if looks[slot].is_none() && a != 0 {
                    let picked = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    let default = super::pixel(tile / 3, tile % 3, x, y);
                    for i in 0..3 {
                        let delta = (i16::from(picked[i]) - i16::from(default[i])) / 4;
                        ink[i] = (i16::from(ink[i]) + delta).clamp(0, 255) as u8;
                    }
                }
                sheet[(slot as u32 * 16 + x, y)] = ink;
            }
        }
    }
    sheet
}
