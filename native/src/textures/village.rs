//! Village fittings. Brass, split cedar and the manuscript are painted
//! on the same sixteen-unit grid as the supports and sloping book rest.
use super::{Rgba, RgbaImage, is_original_face};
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

fn brass(x: u32, y: u32) -> u32 {
    let gold = [0x804315, 0xbb7e1e, 0xe6ad26, 0xf9d449, 0xffed78, 0xfff5b4];
    gold[match (x, y) {
        (7 | 8, 12..) => 0,
        (_, 3 | 9) => 2,
        (5..=7, 4 | 10) => 5,
        (_, 4 | 10) => 4,
        (6, 5..=8) | (5, 11) => 4,
        (10, 5..=8) | (11, 11) => 2,
        (_, 11) => 3,
        (_, 0..=2) => 1,
        _ => 3,
    }]
}

fn ashlar(x: u32, y: u32) -> u32 {
    let stone = [0x69666a, 0x777578, 0x828084, 0x929091, 0x9c9a99];
    stone[match super::grain(4288, (x + y / 6) / 2, y / 3) % 11 {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 3,
        5 => 4,
        _ => 2,
    }]
}

fn timber(x: u32, y: u32) -> u32 {
    let wood = [0x54341f, 0x714528, 0x88532f, 0x9a6136, 0xb57948, 0xc28550];
    let end = (x + 5 * (y / 4)) % 16;
    wood[match (y % 4, end) {
        (3, 0..=5) => 0,
        (3, _) | (1..=2, 0) => 1,
        (0, 2..=5 | 11..=13) => 5,
        (0, _) => 4,
        (1, 2..=7) | (2, 8..=12) => 2,
        _ => 3,
    }]
}

fn oak(x: u32, y: u32) -> u32 {
    let [r, g, b] = super::workshop::plank(x, y % 16);
    u32::from_be_bytes([0, r, g, b])
}

// Rust-colored scraps settle into dark soil. The same bed stays in
// place while three small clusters of bone meal appear on the surface.
fn compost(ready: bool, x: u32, y: u32) -> u32 {
    if ready {
        match (x, y) {
            (3..=4, 5) | (5, 4) | (4, 6) | (11..=12, 7) | (10, 8) | (7, 11) | (6, 12) => {
                return 0xfff4d7;
            }
            (3, 6) | (5, 5) | (10, 9) | (11..=12, 8) | (7..=8, 12) | (6, 13) => return 0xd5bd95,
            _ => {}
        }
    }
    let clods = [
        b"1000111110100011",
        b"0121211232223210",
        b"0123321102112321",
        b"0112232211121210",
        b"0122111223320110",
        b"0221332101221110",
        b"0112222131212320",
        b"0122110232211231",
        b"0112232211012221",
        b"0212231233210110",
        b"0122111222223210",
        b"0112320111233210",
        b"0122223132011120",
        b"0121102122112321",
        b"0012121101122110",
        b"1100101100101010",
    ];
    match (x, y) {
        (7..=8, 4) | (9, 3) | (4, 10) => 0xa3a551,
        (9, 4) | (7, 5) | (4..=5, 11) => 0x6b752f,
        (3, 8) | (9..=10, 10) | (12, 5) => 0xb47b41,
        _ => [0x382114, 0x512e1d, 0x6f4126, 0x915732]
            [usize::from(clods[y as usize][x as usize] - b'0')],
    }
}

fn surface(slot: u32, x: u32, y: u32) -> u32 {
    let edge = x.min(15 - x).min(y.min(15 - y));
    match slot {
        0 => brass(x, y),
        1 => ashlar(x, y),

        2 => match (x / 3, y) {
            (_, 2) => 0x442815,
            (0 | 2 | 3, _) => 0x57331b,
            _ => 0x693f20,
        },
        3 => timber(x, y),
        4 => match edge {
            0 => {
                if (x + y) % 6 < 4 {
                    0xb17646
                } else {
                    0xa46a3c
                }
            }
            1 => 0x88532f,
            _ => timber(x, y),
        },
        5 => {
            if y.is_multiple_of(4) {
                0x3f281c
            } else {
                0x5a3622
            }
        }

        6 | 7 => compost(slot == 7, x, y),

        8 => match (x, y) {
            (5..=10, 6..=12) => {
                let cover = [0x8e2c28, 0x5c221f, 0x90732c, 0x1c5553, 0x326b61, 0x672c27];
                match (x, y) {
                    (5 | 6 | 9 | 10, 7) | (7 | 9, 8) | (5 | 6, 11) => 0xb88246,
                    (_, 6 | 12) | (7, 7) | (10, 7..=9) => 0x432b20,
                    _ => cover[(x - 5) as usize],
                }
            }
            (4 | 11, 6..=13) => 0x8a6035,
            (_, 2 | 5 | 13) => 0x84562e,
            (_, 3 | 14) => 0xb8864c,
            (_, 4 | 15) => 0x9c6d3c,
            _ => oak(x, y),
        },
        9 => oak(x, y),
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

                    _ => 0xfff6d2,
                };
            }
            match (x, y) {
                (_, 0) => 0x82532c,
                (_, 1) => 0xc39057,
                (_, 2 | 15) | (0 | 15, _) => 0x916134,
                (1 | 14, _) => 0xb3854b,
                _ => oak(x, y + 1),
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
        let look = is_original_face(pack, parent / 3, parent % 3);
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = surface(slot, x, y).to_be_bytes();
                let mut color = Rgba([r, g, b, 255]);
                if !look {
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

#[test]
fn compost_rises_as_one_bed_and_only_shows_bone_meal_when_ready() {
    let tile = |level| selector(Block::composter(level), 2);
    let fill = tile(1);
    assert_ne!(tile(0), fill);
    for level in 2..=7 {
        assert_eq!(tile(level), fill)
    }
    assert_ne!(tile(8), fill);
    let image = sheet(&crate::textures::original());
    let count = |level| {
        let n = index(tile(level)).unwrap();
        // The rim hides two pixels around the filled bed.
        (2..14)
            .flat_map(|x| (2..14).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                let [r, g, b, _] = image[(n % 16 * 16 + x, n / 16 * 16 + y)].0;
                r > 200 && g > 174 && b > 128
            })
            .count()
    };
    assert_eq!(count(7), 0);
    assert!(count(8) >= 12);
}
