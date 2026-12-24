//! A walnut chart cabinet, birch bow bench and cedar handloom.
//! The three inventory slots show the south panel, top and east panel.
//! Slot three adds a hidden face in the world and on carried models.
use super::{Look, Rgba, RgbaImage, builtin};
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

fn boards(wood: &Wood, x: u32, y: u32, story: bool) -> u32 {
    let run = (x + 3 * (y / 4)) % 16;
    let curl = match (run, y % 4) {
        (_, 3) => 1,
        (0..=7, 0) => 5,
        (4..=8, 2) | (11..=12, 1) if !story => 3,
        (8..=13, 1) if story => 5,
        _ => 4,
    };
    wood[curl]
}

// Map desk. A brass meridian surrounds the blue-green coast. Two
// pigeonholes below the globe store charts sealed with red wax.
fn cabinet(face: u32, x: u32, y: u32, story: bool) -> u32 {
    let walnut = if story {
        [
            0x271a26, 0x402330, 0x572f32, 0x714132, 0x865339, 0x9f6841, 0xd39451,
        ]
    } else {
        [
            0x21181a, 0x33211c, 0x472b21, 0x593725, 0x71492b, 0x87583a, 0xaf7944,
        ]
    };
    let paper = if story { 0xffe8a9 } else { 0xf1dfb5 };
    if face == 1 {
        // Inset compass rose and a folded island survey.
        let r = x.abs_diff(4) + y.abs_diff(5);
        return match (x, y) {
            (5, 4) | (6, 3) => 0xe34835,
            (4, 5) => 0xffc95b,
            (3, 6) => 0x88dfde,
            _ if r <= 2 => 0x283446,
            _ if r == 3 => 0xeac378,
            _ if r == 4 => walnut[0],
            (9..=14, 12) | (8, 6..=11) => walnut[1],
            (10..=11, 5..=6) | (11..=13, 7) | (12, 8) => 0x719857,
            (13, 10) | (12, 9) => 0xb23b2a,
            (9..=10, 9..=10) | (10, 8) => 0x63a4b2,
            (9..=14, 4) | (9..=14, 11) => 0xfff6cc,
            (9..=14, 5..=10) => paper,
            _ => boards(&walnut, x, y, story),
        };
    }
    if face == 2 {
        return boards(&walnut, y, x, story);
    }
    let u = if face == 3 { 15 - x } else { x };
    match (u, y) {
        (0..=2, 2) | (0, 3..=4) | (3, 5..=6) | (4, 5) => 0x71ac52,
        (2, 3) => 0x9cdeea,
        (0..=3, 1..=6) | (4, 2..=5) => {
            if story {
                0x2f91c4
            } else {
                0x255baf
            }
        }
        (0..=4, 7) | (5, 2..=6) | (4, 1) | (2, 8) => 0xe4a545,
        (0..=5, 8) | (6, 1..=7) => walnut[0],
        (3..=12, 10..=13) if face == 3 => match (u, y) {
            (4..=5 | 9..=10, 11) => 0xb84935,
            (3..=6 | 8..=11, 11..=12) => paper,
            _ => walnut[0],
        },
        (0 | 15, _) | (_, 0 | 9 | 15) => walnut[1],
        (1 | 14, _) | (_, 1 | 10) => walnut[5],
        (7..=8, 12) => walnut[6],
        _ => walnut[if (y + u / 4) % 8 < 3 { 3 } else { 2 }],
    }
}

// Knife and loose feather on top, a strung bow and arrow in the
// leather tool loop, a square straw target on each end.
fn bench(face: u32, x: u32, y: u32, story: bool) -> u32 {
    let birch = if story {
        [
            0x47282c, 0x775039, 0x9e6740, 0xc68f52, 0xe2b96a, 0xf9d889, 0xffecad,
        ]
    } else {
        [
            0x432a22, 0x87623d, 0x9e794c, 0xbe995e, 0xd6b679, 0xe5c98d, 0xf9e2a3,
        ]
    };
    let white = if story { 0xfffae4 } else { 0xf9f2d7 };
    let red = if story { 0xd04231 } else { 0xae3126 };
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if face == 3 {
        return boards(&birch, x, y, story);
    }
    if face == 1 {
        return match (x, y) {
            (2..=6, 4) | (3, 5) => birch[0],
            (6, 3..=5) => 0xcb7732,
            (7..=13, 4) | (7..=12, 3) => 0x768696,
            (7..=12, 5) => white,
            (3..=13, 6) => birch[2],
            (2..=12, 8..=13) if x + y == 15 => 0x61422e,
            (5..=11, 8..=12) if (13..=17).contains(&(x + y)) => white,
            (6..=12, 8..=13) if x + y == 18 => 0xb88e56,
            _ => boards(&birch, x, y, story),
        };
    }
    if face == 2 && u.min(v) >= 3 {
        return match u.min(v) {
            3 => birch[0],
            4 | 7 => red,
            _ => white,
        };
    }
    match (x, y) {
        (_, 8) => birch[0],
        (_, 7) => 0x92512b,
        (5..=6, 3 | 12) | (4, 4 | 11) | (3, 5..=10) if face == 0 => 0x743b23,
        (6, 4..=11) if face == 0 => white,
        (10..=12, 3 | 4 | 11) if face == 0 => white,
        (11, 5..=10) if face == 0 => birch[0],
        (11, 12) if face == 0 => 0x556477,
        (_, 0 | 14) => birch[5],
        (_, 1 | 15) => birch[2],
        _ => boards(&birch, y, x, story),
    }
}

fn loom(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let cedar = if story {
        [
            0x321e28, 0x58302f, 0x844032, 0x9e4b32, 0xb96339, 0xe0944c, 0xffc977,
        ]
    } else {
        [
            0x301e1b, 0x523327, 0x70412e, 0x844b33, 0xa35f3c, 0xc6894b, 0xe3b269,
        ]
    };
    let thread = if story { 0xffeaba } else { 0xe6d6b7 };
    // Work in local coordinates with the cloth beam at the south lip.
    let (x, y) = match slot {
        11 => (15 - x, 15 - y),
        12 => (15 - y, x),
        14 => (y, 15 - x),
        _ => (x, y),
    };
    let u = x.min(15 - x);
    let warp = matches!(u, 2 | 4 | 6);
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
            (_, 10..=12) => cedar[0],
            (_, 13) => cedar[3],
            _ => cedar[1],
        },
        9 => match (u, y) {
            (0, _) | (_, 0 | 7 | 14) => cedar[5],
            (1, _) | (_, 1 | 8 | 15) => cedar[1],
            (3 | 4, 3 | 10) => cedar[2],
            _ => cedar[if (x + y / 3) % 9 < 4 { 3 } else { 4 }],
        },
        10 => boards(&cedar, x, y, story),
        _ => match (u, y) {
            (0, _) | (_, 0 | 8) => cedar[5],
            (1, _) | (_, 1 | 9) => cedar[2],
            (_, 7 | 14) if warp => 0xccaf8a,
            _ if warp => thread,
            (_, 2 | 13) => cedar[4],
            _ => cedar[0],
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
            let look = builtin(pack, parent / 3, parent % 3);
            let story = look == Some(Look::Storybook);
            for y in 0..16 {
                for x in 0..16 {
                    let ink = match block {
                        Block::CartographyTable => cabinet(face, x, y, story),
                        Block::FletchingTable => bench(face, x, y, story),
                        _ => loom(slot, x, y, story),
                    };
                    let [_, r, g, b] = ink.to_be_bytes();
                    let mut rgb = [r, g, b];
                    if look.is_none() {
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
    let story = sheet(&Look::Storybook.terrain());
    for slot in 0..15 {
        assert_eq!(index(FIRST + slot), Some(slot));
        let tile =
            |image: &RgbaImage| image::imageops::crop_imm(image, slot * 16, 0, 16, 16).to_image();
        assert_ne!(tile(&classic), tile(&story), "{slot}");
        for pack in [&classic, &story] {
            assert!(tile(pack).pixels().all(|p| p[3] == 255));
        }
    }
    for pack in [&classic, &story] {
        let top = |turn| image::imageops::crop_imm(pack, (11u32 + turn) * 16, 0, 16, 16).to_image();
        for turn in 0..4u32 {
            assert_eq!(image::imageops::rotate90(&top(turn)), top((turn + 1) % 4));
        }
        for x in [2, 4, 6, 9, 11, 13] {
            assert_eq!(pack[(8 * 16 + x, 0)], pack[(13 * 16 + x, 15)]);
        }
    }
}
