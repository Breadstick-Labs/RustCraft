//! Village fittings. Brass, split cedar and the manuscript are painted
//! on the same sixteen-unit grid as the supports and sloping book rest.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2761;
pub(crate) const TOP: u32 = 2464;
pub(crate) const HEIGHT: u32 = 64;
const COUNT: u32 = 18;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n < COUNT)
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    FIRST
        + match b.launch_id() {
            4288 => face.min(2),
            4289 => match face {
                0 => 3,
                1 => 4,
                _ => match b.compost_level().unwrap() {
                    0 => 5,
                    8 => 7,
                    _ => 6,
                },
            },
            4290 => match face {
                0 => 8,
                1 => {
                    let (turn, book, _) = b.lectern_state().unwrap();
                    10 + u32::from(turn) + u32::from(book) * 4
                }
                _ => 9,
            },
            _ => unreachable!(),
        }
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match (id, face) {
        (4288, 0) => 41 * 3,
        (4288, 1) => 3,
        _ => 15 + face.min(2),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4288 => [234, 172, 46],
        4289 => [153, 91, 50],
        _ => [194, 133, 67],
    }
}

fn brass(x: u32, y: u32, story: bool) -> u32 {
    let gold = if story {
        [0x773e24, 0xb56727, 0xe69c36, 0xfac455, 0xffe49a, 0xfff4c2]
    } else {
        [0x703716, 0xb6600b, 0xe79712, 0xffc721, 0xffe45a, 0xffffba]
    };
    // Narrow flash left of centre, chased band and a square boss.
    let shine = match (x, y) {
        (7 | 8, 13..) => 0,
        (_, 0..=3 | 9 | 11) => 1,
        (7 | 8, 6 | 7) => 5,
        (6 | 9, 6 | 7) | (7 | 8, 5 | 8) => 2,
        (5 | 6, 4 | 10) => 5,
        (_, 4 | 10) => 4,
        (6, _) => 5,
        (7, _) if story => 4,
        (5 | 10, _) => 2,
        _ => 3,
    };
    gold[shine]
}

fn ashlar(x: u32, y: u32, story: bool) -> u32 {
    let stone = if story {
        [0x514852, 0x776b6b, 0x988e84, 0xb4ac9b, 0xd3cdb9]
    } else {
        [0x44434a, 0x605e65, 0x81838b, 0xa4a3a3, 0xcac6bc]
    };
    let nick = (x + y / 4 * 3) % 8;
    stone[match (y % 4, nick) {
        (3, _) => 0,
        (0, 1..=5) => 4,
        (_, 0) | (2, 1 | 2) => 1,
        (1, 4..=6) => 3,
        _ => 2,
    }]
}

fn timber(x: u32, y: u32, story: bool) -> u32 {
    let wood = if story {
        [0x502b2b, 0x783e2e, 0x9d5638, 0xb97644, 0xd8975b, 0xf0bb78]
    } else {
        [0x482616, 0x683717, 0x915125, 0xb97133, 0xe0994a, 0xffc56d]
    };
    let knot = (x + 5 * (y / 4)) % 16;
    wood[match (y % 4, knot) {
        (3, _) => 0,
        (0, 0..=2) => 4,
        (0, _) => 5,
        (1, 4..=6) | (2, 3..=7) => 2,
        (2, _) if story => 3,
        (2, _) => 2,
        (1, 8..=13) => 4,
        _ => 3,
    }]
}

fn surface(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let edge = x.min(15 - x).min(y.min(15 - y));
    match slot {
        0 => brass(x, y, story),
        1 => ashlar(x, y, story),
        2 => timber(x, y + 3, story),
        // Pegged end boards read continuously across the seams between
        // wall and floor even as the fill level changes.
        3 => match (x, y) {
            (1 | 14, 1 | 13) => 0x493235,
            (1 | 14, 2 | 14) => 0xe2a361,
            _ => timber(x, y, story),
        },
        4 => match edge {
            0 => {
                if story {
                    0xfac785
                } else {
                    0xf6b358
                }
            }
            1 => {
                if x == y || x + y == 15 {
                    0x66402c
                } else {
                    0xb57741
                }
            }
            _ => timber(x, y, story),
        },
        5 => timber(y, x, story),
        6 | 7 => {
            let soil = if story {
                [0x502f31, 0x70402c, 0x945736, 0xad7646]
            } else {
                [0x452514, 0x673719, 0x884e2d, 0xad6c36]
            };
            let patch = ((x + y / 3) / 3 + (y + x / 5) / 2 * 3) % 4;
            match (x, y) {
                (3..=4, 5) | (5, 4) | (9..=10, 11) | (11, 10) | (8..=9, 3) | (5..=6, 9)
                    if slot == 7 =>
                {
                    0xfff4ce
                }
                (3..=4, 6) | (11, 11) | (7..=8, 4) | (5, 10) if slot == 7 => 0xcfbfa0,
                (5..=6, 6) | (7, 5) | (10..=11, 8) | (9, 9) => {
                    if story {
                        0xb5b75f
                    } else {
                        0x94a63d
                    }
                }
                (6..=7, 7) | (10..=11, 9) => 0x595f25,
                _ => soil[patch as usize],
            }
        }
        8 => match (x, y) {
            // Bound volumes recessed under the reading desk.
            (5..=10, 7..=12) => {
                let cover = [0x792f2d, 0xb7523b, 0x25464a, 0x398279, 0x714838, 0xa87140];
                if y == 8 || y == 11 && x < 9 {
                    0xf9c369
                } else {
                    cover[(x - 5) as usize]
                }
            }
            (4 | 11, 6..=13) => 0xe4ad65,
            _ => timber(x, y + 1, story),
        },
        9 => timber(x, y, story),
        _ => {
            // Invert the stand's world turn. The reader is at local -Z.
            let (x, y) = match (slot - 10) % 4 {
                0 => (x, y),
                1 => (y, 15 - x),
                2 => (15 - x, 15 - y),
                _ => (15 - y, x),
            };
            if slot >= 14 && (1..=14).contains(&x) && (3..=12).contains(&y) {
                let u = x.min(15 - x);
                return match (u, y) {
                    (1, _) | (_, 3 | 12) => 0x8b3025,
                    (7, _) => 0xce975b,
                    (2..=4, 6 | 10) | (3..=5, 8) => 0x836051,
                    (5, 10) if x > 7 => 0xb45333,
                    (_, 4) => 0xe6c28c,
                    _ if story => 0xffecbb,
                    _ => 0xfff6d2,
                };
            }
            match (x, y) {
                (2 | 13, 1 | 14) => 0xffdc70,
                (_, 0 | 15) => 0x854427,
                (_, 1) => 0xf0b25e,
                _ => timber(x, y + 2, story),
            }
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..COUNT {
        let (id, face) = match slot {
            0..=2 => (4288, slot),
            3 | 4 => (4289, slot - 3),
            5..=7 => (4289, 2),
            8 => (4290, 0),
            9 => (4290, 2),
            _ => (4290, 1),
        };
        let parent = source(id, face);
        let look = builtin(pack, parent / 3, parent % 3);
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = surface(slot, x, y, look == Some(Look::Storybook)).to_be_bytes();
                let mut color = Rgba([r, g, b, 255]);
                if look.is_none() {
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(parent / 3, parent % 3, x, y);
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(base[c]);
                        color[c] = (i32::from(color[c]) + delta * i32::from(wash[3]) / 1020)
                            .clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = color;
            }
        }
    }
    art
}
