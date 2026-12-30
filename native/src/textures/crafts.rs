//! A walnut chart cabinet, birch bow bench and cedar handloom.
//! The three inventory slots show the south panel, top and east panel.
//! Slot three adds a hidden face in the world and on carried models.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2825;
pub(crate) const TOP: u32 = 2528;
pub(crate) const HEIGHT: u32 = 32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 15)
}

pub(crate) fn face(block: Block, axis: usize, positive: bool) -> u32 {
    if axis == 1 {
        return if positive {
            1
        } else if block == Block::CartographyTable {
            2
        } else {
            3
        };
    }
    match block {
        // The globe straddles the south-west post. The opposite faces
        // and underside share the same closed walnut boards.
        Block::CartographyTable => match (axis, positive) {
            (0, false) => 3,
            (2, true) => 0,
            _ => 2,
        },
        Block::FletchingTable => {
            if axis == 0 {
                2
            } else {
                0
            }
        }
        _ => {
            let normal = match (axis, positive) {
                (2, false) => 0,
                (0, true) => 1,
                (2, true) => 2,
                _ => 3,
            };
            if block.loom_turn() == Some(normal) {
                0
            } else {
                2
            }
        }
    }
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    FIRST
        + match block {
            Block::CartographyTable => face,
            Block::FletchingTable => 4 + face,
            _ if face == 1 => 11 + u32::from(block.loom_turn().unwrap()),
            _ => [8, 0, 9, 10][face as usize],
        }
}

pub(crate) fn source(block: Block, face: u32) -> u32 {
    // Custom packs lend each station the matching plank face.
    15 + match face {
        1 => 1,
        3 if block != Block::CartographyTable => 2,
        _ => 0,
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [[96, 60, 41], [209, 177, 121], [158, 99, 63]][usize::from(id - 4291)]
}

type Wood = [u32; 7];

fn boards(wood: &Wood, x: u32, y: u32) -> u32 {
    let run = (x + 3 * (y / 4)) % 16;
    let curl = match (run, y % 4) {
        (_, 3) => 2,
        (0..=7, 0) => 5,
        (4..=8, 2) | (11..=12, 1) => 3,

        _ => 4,
    };
    wood[curl]
}

// Map desk. A brass meridian surrounds the blue-green coast. Two
// pigeonholes below the globe store charts sealed with red wax.
fn cabinet(face: u32, x: u32, y: u32) -> u32 {
    let walnut = [
        0x291b17, 0x342219, 0x40291c, 0x4e3221, 0x5f3e29, 0x6b472a, 0x9a6939,
    ];
    let paper = 0xf1dfb5;
    if face == 1 {
        // Two offset sheets, compass with a red needle, graticule
        // and a single creek crossing a charted island.
        return match (x, y) {
            (3, 2) | (2, 3) => 0xbe372c,
            (2, 4) => 0xa3c7c7,
            (1..=4, 2..=4) => 0x37333b,
            (1..=4, 1 | 5) | (0 | 5, 2..=4) => 0x9d8b76,
            (10..=11, 4)
            | (11, 5..=6)
            | (9..=10, 5..=7)
            | (7..=8, 7)
            | (8, 8..=9)
            | (12..=13, 8) => 0x789250,
            (10, 8) | (9, 9..=10) | (10, 11..=12) => 0x72a9b3,
            (12, 10) | (13, 11) => 0xb44c30,
            (7, 4 | 6 | 10) | (9 | 12, 12) => 0xa9875b,
            (6..=14, 3 | 13) | (6, 4..=12) => 0xfff5d3,
            (6..=14, 4..=12) => paper,
            (7..=13, 2) | (5, 5..=13) | (6..=12, 14) => 0xceac7b,
            (1..=4, 10) | (1, 8..=13) => 0xc89048,
            (2 | 4, 11) => 0x38261d,
            _ => boards(&walnut, x, y),
        };
    }

    if face == 2 {
        return boards(&walnut, y, x);
    }
    let u = if face == 3 { 15 - x } else { x };
    match (u, y) {
        (0..=2, 1) | (0, 2..=3) | (1..=2, 4) | (2..=3, 5) | (3, 2) => 0x548e3b,
        (3, 3) | (0, 5) | (1, 6) => 0x9ac6b6,
        (0..=3, 0..=6) | (4, 1..=5) => 0x315b9b,
        (0..=3, 7) | (4, 6) | (5, 1..=5) => 0x946239,
        (4..=11, 10..=13) if face == 3 => match (u, y) {
            (5 | 9, 11) => 0xb84935,
            (4..=6 | 8..=10, 11..=12) => paper,
            _ => walnut[0],
        },
        (_, 8 | 15) | (0 | 15, _) => walnut[1],
        (_, 9) | (1 | 14, _) => walnut[4],
        _ => boards(&walnut, y, u),
    }
}

// Loose arrow and feather on top, a strung bow and arrow in the
// leather tool loop, a square straw target on each end.
fn bench(face: u32, x: u32, y: u32) -> u32 {
    let birch = [
        0x543221, 0x947344, 0xb49965, 0xc7af78, 0xd6bf87, 0xe3ce99, 0xf0dbab,
    ];
    let white = 0xf9f2d7;
    let red = 0xae3126;
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if face == 3 {
        return boards(&birch, x, y);
    }
    if face == 1 {
        return match (x, y) {
            (2..=12, 4) => 0x694226,
            (3..=5, 3 | 5) | (4, 2 | 6) => white,
            (12, 3 | 5) | (13..=14, 4) => 0x596272,
            (7..=13, 10) | (9..=11, 9) => 0xeee6d2,
            (8..=11, 11) => white,
            (3, 12) => 0x744726,
            (4..=9, 10..=12) if x + y == 16 => 0x644027,
            (4..=6, 11..=13) if x + y == 17 => 0x8d7655,
            _ => boards(&birch, x, y),
        };
    }
    if face == 2 && u.min(v) >= 3 {
        return match u.min(v) {
            3 => 0xaa8756,
            4 | 7 => red,
            _ => white,
        };
    }
    match (x, y) {
        (5..=6, 3 | 12) | (4, 4 | 11) | (3, 5..=10) if face == 0 => 0x6b4026,
        (6, 4..=11) if face == 0 => white,
        (10..=12, 3 | 4 | 11) if face == 0 => white,
        (11, 5..=10) if face == 0 => birch[0],
        (11, 12) if face == 0 => 0x556477,
        (_, 8) => 0x69402a,
        (_, 7) => 0x895532,
        (_, 0 | 14) => birch[5],
        (_, 1 | 15) => birch[2],
        _ => boards(&birch, y, x),
    }
}

fn loom(slot: u32, x: u32, y: u32) -> u32 {
    let cedar = [
        0x493021, 0x68462e, 0x875936, 0x98643c, 0xa46e46, 0xbe905b, 0xd6a76b,
    ];
    // Work in local coordinates with the cloth beam at the south lip.
    let (x, y) = match slot {
        11 => (15 - x, 15 - y),
        12 => (15 - y, x),
        14 => (y, 15 - x),
        _ => (x, y),
    };
    let u = x.min(15 - x);
    let warp = matches!(u, 2 | 4 | 6);
    let thread = if u == 4 { 0xc2a889 } else { 0xe3d4b9 };
    match slot {
        8 => match (u, y) {
            (_, 0..=7) if warp => {
                if y < 6 {
                    thread
                } else {
                    0xb89877
                }
            }

            (0, _) | (_, 8 | 14) => cedar[5],
            (1, _) | (_, 9 | 15) => cedar[2],
            (_, 6 | 7) => cedar[4],
            (4..=7, 11) | (3, 12) => 0xca9552,
            (5..=7, 12) => 0x90452d,
            (_, 10..=12) => cedar[0],
            (_, 13) => cedar[3],
            _ => cedar[1],
        },

        9 => match (u, y) {
            (0, _) | (_, 0 | 7 | 14) => cedar[5],
            (1, _) | (_, 1 | 8 | 15) => cedar[2],
            (3 | 4, 3 | 10) => cedar[2],
            _ => cedar[if (x + y / 3) % 9 < 4 { 3 } else { 4 }],
        },
        10 => boards(&cedar, x, y),
        _ => match (u, y) {
            (0, _) | (_, 0 | 8) => cedar[5],
            (1, _) | (_, 1 | 9) => cedar[2],
            (_, 7 | 14) if warp => 0xccaf8a,
            _ if warp => thread,
            (_, 2 | 13) => cedar[4],
            _ => cedar[1],
        },
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for block in [
        Block::CartographyTable,
        Block::FletchingTable,
        Block::Loom,
        Block::LoomEast,
        Block::LoomSouth,
        Block::LoomWest,
    ] {
        for face in 0..4 {
            if block.loom_turn().is_some_and(|t| t != 0) && face != 1 {
                continue;
            }
            let slot = selector(block, face) - FIRST;
            let parent = source(block, face);
            let look = is_original_face(pack, parent / 3, parent % 3);

            for y in 0..16 {
                for x in 0..16 {
                    let ink = match block {
                        Block::CartographyTable => cabinet(face, x, y),
                        Block::FletchingTable => bench(face, x, y),
                        _ => loom(slot, x, y),
                    };
                    let [_, r, g, b] = ink.to_be_bytes();
                    let mut rgb = [r, g, b];
                    if !look {
                        let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        let base = super::pixel(parent / 3, parent % 3, x, y);
                        for c in 0..3 {
                            let shift = (i32::from(tint[c]) - i32::from(base[c]))
                                * i32::from(tint[3])
                                / (4 * 255);
                            rgb[c] = (i32::from(rgb[c]) + shift).clamp(0, 255) as u8;
                        }
                    }
                    let [r, g, b] = rgb;
                    out[(slot * 16 + x, y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    out
}

#[test]
fn craft_station_art_is_opaque_and_warp_turns_with_the_beam() {
    let classic = sheet(&Look::Classic.terrain());
    // The station borrows a tint from each plank face. Apply the same shift
    // to all three faces so the threads must meet across the beam.
    let mut painted = crate::textures::original();
    for slot in 15..=17 {
        for i in 0..256 {
            let px = &mut painted[(slot % 16 * 16 + i % 16, slot / 16 * 16 + i / 16)];
            px[1] = px[1].checked_add(16).unwrap();
        }
    }
    let repaint = sheet(&painted);
    for slot in 0..15 {
        assert_eq!(index(FIRST + slot), Some(slot));
        let tile =
            |image: &RgbaImage| image::imageops::crop_imm(image, slot * 16, 0, 16, 16).to_image();
        assert_ne!(tile(&classic), tile(&repaint), "{slot}");
        for pack in [&classic, &repaint] {
            assert!(tile(pack).pixels().all(|p| p[3] == 255));
        }
    }
    for pack in [&classic, &repaint] {
        let top = |turn| image::imageops::crop_imm(pack, (11u32 + turn) * 16, 0, 16, 16).to_image();
        for turn in 0..4u32 {
            assert_eq!(image::imageops::rotate90(&top(turn)), top((turn + 1) % 4));
        }
        for x in [2, 4, 6, 9, 11, 13] {
            assert_eq!(pack[(8 * 16 + x, 0)], pack[(13 * 16 + x, 15)]);
        }
    }
}
