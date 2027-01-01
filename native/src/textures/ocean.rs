//! Five swaying cutouts, a lichen crust, and the faces of a pickle colony.
//! All drawings use the world grid, including the local cuts on short plants.
use super::{Rgba, RgbaImage, is_original_face};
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
const PAINT: [[u32; 6]; 4] = [
    [0x2b4714, 0x53721b, 0x77952c, 0x9dcc38, 0xb8ed49, 0xe4fa81],
    [0x10432f, 0x1d6238, 0x38892c, 0x64cb2e, 0xa2ee38, 0xe5ff63],
    [0x264443, 0x41615e, 0x608473, 0x81a492, 0xa1c7a9, 0xe0ffd2],
    [0x2b361e, 0x45531e, 0x63722a, 0x8a9c34, 0xb2c65b, 0xdfffa2],
];

const FROND: [&[u8; 16]; 16] = [
    b".......31.......",
    b".......32..3554.",
    b"..455..32.454.3.",
    b".34.54.31442....",
    b".2...433331.....",
    b"......232.......",
    b".......32.......",
    b".......42...454.",
    b".......32..452.3",
    b"...45...31.43...",
    b"..34353.3231....",
    b"..2..34432......",
    b"......232.......",
    b".......42.......",
    b".......31.......",
    b".......32.......",
];
const TIP: [&[u8; 16]; 9] = [
    b"........55......",
    b".......453......",
    b"...55..43.......",
    b"..4354.42..4545.",
    b".34..4332.454.3.",
    b".2....343331..2.",
    b"......2321......",
    b".......31.......",
    b".......32.......",
];
const THREADS: [&[u8; 16]; 16] = [
    b"...2.....3......",
    b"..23....543..13.",
    b".341..32..12.3..",
    b"..2..23...12.24.",
    b"53.12.2.4..3.32.",
    b".23312..32.31...",
    b"...21.23.323....",
    b"....233..2.1..25",
    b"..541.12..2112..",
    b"..2..32...3..34.",
    b".31.3.22342..1..",
    b"24.21.2....23...",
    b"..23..13..3.21..",
    b"..3.243..21..2.3",
    b"....12..13...435",
    b".....2....1.....",
];

// Each row moves by at most one texel. The same phase at both ends
// leaves the stalk unbroken through any number of stacked sections.
fn wave(frame: u32, height: i32) -> i32 {
    const BEND: [i32; 10] = [0, 1, 1, 1, 1, 0, -1, -1, -1, -1];
    BEND[(frame as usize + (height.rem_euclid(16) * 10 / 16) as usize) % 10]
}

fn kelp(frame: u32, x: i32, h: i32, tip: bool) -> Option<u8> {
    let row = if tip {
        TIP.get((8 - h) as usize)?
    } else {
        &FROND[(15 - h) as usize]
    };
    let x = x - wave(frame, h);
    let ink = row.get(x as usize)?.checked_sub(b'0')?;
    Some(ink)
}

// Work upward from one set of roots, even when the drawing spans two
// cells. End the back blades first to open pockets between the tips.
fn grass(frame: u32, x: i32, h: i32, tall: bool) -> Option<u8> {
    let mut ink = None;
    // Leave a channel either side of the central blade. The outer
    // blades lean away first. Stagger their tips and motion so the
    // two crossed planes do not converge into a single dark knot.
    for (i, (root, drift, short, long)) in [
        (5, -2, 8, 22),
        (10, 2, 10, 27),
        (8, -1, 12, 30),
        (6, -1, 6, 16),
        (9, 1, 5, 20),
        (4, -2, 4, 10),
        (11, 2, 3, 8),
    ]
    .into_iter()
    .enumerate()
    {
        let len = if tall { long } else { short };
        if h >= len {
            continue;
        }
        let center = |height: i32| {
            let bend = if height < 3 {
                0
            } else {
                wave(frame, height + i as i32 * 2)
            };
            (root + (drift * height).div_euclid(len) + bend).clamp(2, 13)
        };
        let u = center(h);
        let prev = center(h - 1);
        let light: u8 = if h == len - 1 && i < 3 {
            5
        } else if h + 3 >= len || (i == 2 && 2 * h >= len) {
            4
        } else if h < 2 {
            1
        } else if 3 * h >= len || i == 0 {
            3
        } else {
            2
        };
        if x == u {
            ink = Some(light);
        } else if (x == u + 1 && x < 14 && (3 * h < len || (i < 3 && 4 * h < 3 * len)))
            || ((u - prev).abs() == 2 && x == (u + prev) / 2)
        {
            ink.get_or_insert(light.saturating_sub(2));
        }
    }
    ink
}

fn crust(x: i32, y: i32) -> Option<u8> {
    THREADS[y as usize][x as usize].checked_sub(b'0')
}

fn tube(slot: u32, x: i32, y: i32) -> u8 {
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
            (0 | 3, 0 | 3) => 2,
            (0, _) | (_, 0) => 4,
            _ => 3,
        },
        SIPHON => {
            if (x + y) % 2 == 0 {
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
                (0 | 3, 0) => 0,
                (_, 0) | (2, 1) | (1, 3) => 1,
                (1 | 2, _) if h == height as i32 - 1 => 3,
                (1, 1 | 2) | (0, 3) | (2, 2) => 3,
                (3, 1 | 3) | (0, 2) => 1,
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
        let look = is_original_face(pack, tile / 3, 0);

        for slot in range {
            for y in 0..16 {
                for x in 0..16 {
                    let (u, v) = (x as i32, y as i32);
                    let frame = slot % 10;
                    let shade = match slot {
                        0..=19 => kelp(frame, u, 15 - v, slot < 10),
                        20..=49 => grass(
                            frame,
                            u,
                            if slot >= 40 { 31 - v } else { 15 - v },
                            slot >= 30,
                        ),
                        LICHEN => crust(u, v),
                        _ => Some(tube(slot, u, v)),
                    };
                    let Some(shade) = shade else { continue };
                    let [_, r, g, b] = PAINT[material][shade as usize].to_be_bytes();
                    let mut rgb = [r, g, b];
                    if !look {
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
    let [classic, repaint] =
        [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
    for slot in 0..=60 {
        let pixels = |atlas: &RgbaImage| {
            (0..256)
                .map(|n| atlas[(slot % 16 * 16 + n % 16, slot / 16 * 16 + n / 16)])
                .collect::<Vec<_>>()
        };
        let a = pixels(&classic);
        let b = pixels(&repaint);
        assert_ne!(a, b, "{slot}");
        for tile in [&a, &b] {
            let covered = tile.iter().filter(|p| p[3] != 0).count();
            assert!(covered >= 20, "{slot} {covered}");
            assert_eq!(covered == 256, slot > LICHEN);
        }
    }
    for atlas in [classic, repaint] {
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
