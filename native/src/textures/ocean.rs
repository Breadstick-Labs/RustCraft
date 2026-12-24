//! Five swaying cutouts, a lichen crust, and the faces of a pickle colony.
//! All drawings use the world grid, including the local cuts on short plants.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2633;
pub(crate) const TOP: u32 = 2336;
pub(crate) const HEIGHT: u32 = 64;
const LICHEN: u32 = 50;
const RIM: u32 = 55;
pub(crate) const SIPHON: u32 = 56;
const ROOT: u32 = 57;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot <= 60)
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    FIRST
        + match block {
            Block::KelpPlant => 10,
            Block::Seagrass => 20,
            Block::TallSeagrass => 30,
            Block::TallSeagrassUpper => 40,
            b if b.kelp_age().is_some() => 0,
            b if b.lichen_faces().is_some() => LICHEN,
            b => match face {
                1 if b.is_waterlogged() => SIPHON,
                1 => RIM,
                2 => ROOT,
                _ => 53,
            },
        }
}

// The double grows one texel closer to the middle than the four. Its
// ribs and rings must follow the offset on both X and Z.
pub(crate) fn pickle(height: u8, pair: bool, face: u32) -> u32 {
    FIRST
        + match face {
            1 if pair => 60,
            1 => RIM,
            2 => ROOT,
            _ if pair => 58 + u32::from(height - 4),
            _ => 51 + u32::from(height - 3),
        }
}

pub(crate) fn source(id: u16) -> u32 {
    (match id {
        4278 => 106,
        4279 | 4280 => 83,
        4281 => 81,
        4282 | 4283 => 31,
        _ => unreachable!(),
    }) * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4278 => [119, 176, 148],
        4279 | 4280 => [113, 148, 51],
        4281 => [133, 157, 58],
        4282 | 4283 => [53, 145, 87],
        _ => unreachable!(),
    }
}

// Dark attachment, ribs, folded blade, vein, light edge, new growth.
const PAINT: [[[u32; 6]; 2]; 4] = [
    [
        [0x23442c, 0x385e28, 0x59862e, 0x81a536, 0xabca4d, 0xdaea76],
        [0x183f40, 0x316044, 0x548744, 0x85b04b, 0xb9d55c, 0xf6eb8f],
    ],
    [
        [0x12463d, 0x19664c, 0x288d59, 0x47ac5b, 0x7ecf62, 0xbbea81],
        [0x154056, 0x176960, 0x249674, 0x55b975, 0x92d872, 0xe3f98b],
    ],
    [
        [0x305450, 0x46786c, 0x62957b, 0x8db599, 0xb2ddaf, 0xe2ffd0],
        [0x224855, 0x397572, 0x57a08c, 0x86c6a1, 0xc0ecae, 0xfff9ca],
    ],
    [
        [0x2f4127, 0x475b21, 0x72882b, 0xa1b33c, 0xc4d961, 0xd9ffa3],
        [0x263634, 0x435e34, 0x769037, 0xacb942, 0xe3dd70, 0xeaffb6],
    ],
];

const FROND: [&[u8; 16]; 16] = [
    b".......31.......",
    b"..34...21.......",
    b"..243..32.......",
    b"...342.31...45..",
    b"....32131..453..",
    b"......232.343...",
    b".......42332....",
    b".......431......",
    b"......231...34..",
    b"...43.32...343..",
    b"...34231..332...",
    b"....3421.332....",
    b".....34232......",
    b"......342.......",
    b".......31.......",
    b".......31.......",
];
const TIP: [&[u8; 16]; 9] = [
    b".......5........",
    b"......54...45...",
    b"...4..43..453...",
    b"..453.32.342....",
    b"...4423232......",
    b"....34331...43..",
    b".....2312.343...",
    b".......3232.....",
    b".......31.......",
];

// Each row moves by at most one texel. The same phase at both ends
// leaves the stalk unbroken through any number of stacked sections.
fn wave(frame: u32, height: i32) -> i32 {
    const BEND: [i32; 10] = [0, 1, 1, 1, 1, 0, -1, -1, -1, -1];
    BEND[(frame as usize + (height.rem_euclid(16) * 10 / 16) as usize) % 10]
}

fn kelp(frame: u32, x: i32, h: i32, tip: bool, story: bool) -> Option<u8> {
    let row = if tip {
        TIP.get((8 - h) as usize)?
    } else {
        &FROND[(15 - h) as usize]
    };
    let x = x - wave(frame, h);
    let ink = row.get(x as usize)?.checked_sub(b'0')?;
    Some(if story && ink == 3 && x < 7 { 4 } else { ink })
}

// Work upward from one set of roots, even when the drawing spans two
// cells. End the back blades first to open pockets between the tips.
fn grass(frame: u32, x: i32, h: i32, tall: bool, story: bool) -> Option<u8> {
    let mut ink = None;
    for (i, (root, drift, short, long)) in [
        (5, -3, 8, 23),
        (10, 2, 9, 28),
        (8, -1, 12, 30),
        (5, 0, 11, 26),
        (9, -2, 6, 19),
        (7, 3, 8, 24),
        (6, -3, 5, 14),
    ]
    .into_iter()
    .enumerate()
    {
        let len = if tall { long } else { short };
        if h >= len {
            continue;
        }
        let bend = if h < 2 {
            0
        } else {
            wave(frame, h + i as i32 * 3)
        };
        let u = x - (root + drift * h / len + bend).clamp(2, 12);
        let tip = h + 2 >= len;
        let shade = if h < 2 {
            0
        } else if tip {
            3
        } else if h * 2 >= len || i % 3 == 0 {
            2
        } else {
            1
        };
        if u == 0 {
            ink = Some(shade + 1);
        }
        if u == 1 && !tip {
            ink = Some(shade);
        }
        if story && u == -1 && h * 3 > len && h * 3 < 2 * len && i % 2 == 0 {
            ink = Some(shade + 2);
        }
    }
    ink
}

// Lines of overlapping cups with a broken crescent of pale spores.
fn crust(x: i32, y: i32, story: bool) -> Option<u8> {
    let mut ink = None;
    for (cx, cy, r) in [
        (1, 9, 2),
        (4, 7, 2),
        (6, 4, 2),
        (9, 3, 1),
        (11, 1, 1),
        (7, 9, 2),
        (10, 10, 2),
        (13, 8, 2),
        (15, 5, 1),
        (10, 13, 1),
        (4, 13, 2),
        (2, 15, 1),
        (2, 2, 1),
    ] {
        let (u, v) = (x - cx, y - cy);
        let d = u.abs() + v.abs();
        if d > r + i32::from(story && r == 2 && v.abs() == 1) {
            continue;
        }
        ink = Some(match (u, v) {
            (0, 0) if r == 2 => 1,
            (0, -1) | (1, 0) => 5,
            (_, 1..) => 2,
            _ if d == r => 3,
            _ => 4,
        });
    }
    ink
}

fn tube(slot: u32, x: i32, y: i32, story: bool) -> u8 {
    let local = |n: i32| {
        if slot >= 58 {
            if n < 8 { n - 3 } else { n - 9 }
        } else {
            (n + 2) % 4
        }
    };
    let u = local(x);
    match slot {
        RIM | 60 => match (u, local(y)) {
            (1..=2, 1..=2) => 0,
            (0, _) | (_, 0) => 4,
            _ => 3,
        },
        SIPHON => {
            if (x + y) % 2 == 0 || story {
                5
            } else {
                4
            }
        }
        ROOT => 1,
        _ => {
            let height = if slot >= 58 {
                slot - 58 + 4
            } else {
                slot - 51 + 3
            };
            let h = 15 - y;
            match (u, h) {
                (_, 0) => 1,
                (1, _) if h == height as i32 - 1 => 4,
                (0, 2) | (2, 1) => 1,
                (1, _) => 3,
                (2, _) if story => 3,
                (3, _) => 1,
                _ => 2,
            }
        }
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for (range, id, material) in [
        (0..20, 4279, 0),
        (20..50, 4282, 1),
        (50..51, 4278, 2),
        (51..61, 4281, 3),
    ] {
        let tile = source(id);
        let look = builtin(pack, tile / 3, 0);
        let story = look == Some(Look::Storybook);
        for slot in range {
            for y in 0..16 {
                for x in 0..16 {
                    let (u, v) = (x as i32, y as i32);
                    let frame = slot % 10;
                    let shade = match slot {
                        0..=19 => kelp(frame, u, 15 - v, slot < 10, story),
                        20..=49 => grass(
                            frame,
                            u,
                            if slot >= 40 { 31 - v } else { 15 - v },
                            slot >= 30,
                            story,
                        ),
                        LICHEN => crust(u, v, story),
                        _ => Some(tube(slot, u, v, story)),
                    };
                    let Some(shade) = shade else { continue };
                    let [_, r, g, b] =
                        PAINT[material][story as usize][shade as usize].to_be_bytes();
                    let mut rgb = [r, g, b];
                    if look.is_none() {
                        let edited = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        let default = super::pixel(tile / 3, 0, x, y);
                        for c in 0..3 {
                            let delta = i32::from(edited[c]) - i32::from(default[c]);
                            rgb[c] = (i32::from(rgb[c]) + delta * i32::from(edited[3]) / 1020)
                                .clamp(0, 255) as u8;
                        }
                    }
                    let [r, g, b] = rgb;
                    out[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    out
}

#[test]
fn ocean_frames_have_distinct_masks_and_join_across_the_waterline() {
    use crate::terrain::{face_tile, tile_index};
    let [classic, story] = Look::ALL.map(|look| sheet(&look.terrain()));
    for slot in 0..=60 {
        let pixels = |atlas: &RgbaImage| {
            (0..256)
                .map(|n| atlas[(slot % 16 * 16 + n % 16, slot / 16 * 16 + n / 16)])
                .collect::<Vec<_>>()
        };
        let a = pixels(&classic);
        let b = pixels(&story);
        assert_ne!(a, b, "{slot}");
        for tile in [&a, &b] {
            let covered = tile.iter().filter(|p| p[3] != 0).count();
            assert!(covered >= 20, "{slot} {covered}");
            assert_eq!(covered == 256, slot > LICHEN);
        }
    }
    for atlas in [classic, story] {
        let painted =
            |slot: u32, x: u32, y: u32| atlas[(slot % 16 * 16 + x, slot / 16 * 16 + y)][3] != 0;
        for (base, top) in [(10, 0), (10, 10), (30, 40)] {
            for frame in 0..10 {
                assert!(
                    (0..16).any(|x| painted(base + frame, x, 0) && painted(top + frame, x, 15)),
                    "{base} {frame}"
                );
            }
        }
        for (b, base, height) in [
            (Block::Kelp, 0, 9),
            (Block::KelpPlant, 10, 16),
            (Block::Seagrass, 20, 12),
            (Block::TallSeagrass, 30, 16),
            (Block::TallSeagrassUpper, 40, 14),
        ] {
            assert_eq!(tile_index(face_tile(b, 0)), FIRST + base);
            let mut frames = std::collections::HashSet::new();
            for slot in base..base + 10 {
                let mut mask = Vec::new();
                for y in 0..16 {
                    for x in 0..16 {
                        let visible = painted(slot, x, y);
                        assert!(!visible || y >= 16 - height);
                        mask.push(visible);
                    }
                }
                frames.insert(mask);
            }
            assert!(frames.len() >= 6, "{b:?} {}", frames.len());
        }
    }
}
