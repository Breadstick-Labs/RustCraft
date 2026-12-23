//! Pressed iron, cinnabar crystal, amber glass and redstone torches.
//! The frame and the socket keep their outlines as the signal changes.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2601;
pub(crate) const TOP: u32 = 2304;
pub(crate) const HEIGHT: u32 = 32;

const EDGE: u32 = 12;
const CRYSTAL: u32 = 13;
const LAMP: u32 = 16;
const TORCH: u32 = 22;
const END: u32 = 28;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < END)
}

// Six transforms per broad face. The axis along the hinge is unchanged
// by the swing. The distance from the hinge becomes vertical on the wall.
pub(crate) fn selector(b: Block, face: u32) -> Option<u32> {
    let face = face.min(2);
    let offset = match b.launch_id() {
        4275 => {
            let side = b.hatch_side()?;
            let turn = match side {
                [1, _, _] => 1,
                [_, _, 1] => 2,
                [-1, _, _] => 3,
                _ => 0,
            };
            if b.is_open_trapdoor() {
                if face == 2 {
                    EDGE
                } else {
                    6 * face
                        + match (turn >= 2, b.is_upper_hatch()) {
                            (false, true) => 0,
                            (true, false) => 2,
                            (true, true) => 4,
                            (false, false) => 5,
                        }
                }
            } else if face == 0 {
                EDGE
            } else {
                6 * (face - 1) + turn
            }
        }
        4276 => CRYSTAL + face,
        4277 => LAMP + 3 * u32::from(b == Block::LitRedstoneLamp) + face,
        75 | 76 => TORCH + 3 * u32::from(b.launch_id() == 76) + face,
        _ => return None,
    };
    Some(FIRST + offset)
}

pub(crate) fn source(tile: u32) -> u32 {
    match tile - FIRST {
        i @ 0..=11 => 42 * 3 + 1 + i / 6,
        EDGE => 42 * 3,
        i @ 13..=15 => 73 * 3 + i - CRYSTAL,
        i @ 16..=21 => 89 * 3 + (i - LAMP) % 3,
        i => 75 * 3 + i - TORCH,
    }
}

pub(crate) fn pigment(block: Block) -> [u8; 3] {
    match block {
        Block::RedstoneBlock => [203, 28, 40],
        Block::RedstoneLamp => [103, 63, 47],
        Block::LitRedstoneLamp => [255, 186, 79],
        b if b.launch_id() == 4275 => [178, 190, 199],
        b if b.launch_id() == 76 => [237, 59, 42],
        _ => [113, 45, 39],
    }
}

fn turn(slot: u32, x: u32, y: u32) -> (u32, u32) {
    if slot >= EDGE {
        return (x, y);
    }
    match slot % 6 {
        1 => (y, 15 - x),
        2 => (15 - x, 15 - y),
        3 => (15 - y, x),
        4 => (15 - x, y),
        5 => (x, 15 - y),
        _ => (x, y),
    }
}

// Two pinned hinge barrels, drawn steel lips around four punched holes
// and a flush latch. The underside shows the latch's backing plate.
fn iron(slot: u32, x: u32, y: u32, story: bool) -> Option<u32> {
    let inks = if story {
        [
            0x373548, 0x56516c, 0x7a7c98, 0x929bb7, 0xb4c4db, 0xd7e4ed, 0xfff2d4, 0xe29b53,
        ]
    } else {
        [
            0x303943, 0x505c6a, 0x788592, 0x919fab, 0xb6c3ca, 0xd3dbdf, 0xf8f8ed, 0x9e7855,
        ]
    };
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let shade = if slot == EDGE {
        match u.min(v) {
            0 => 2,
            1 if matches!(u.max(v), 3 | 4) => 1,
            1 => 5,
            _ => 3,
        }
    } else if (3..=6).contains(&u) && (3..=6).contains(&v) {
        return None;
    } else {
        match (u, y) {
            (2..=5, 0..=2) => match (u, y) {
                (3..=4, 0) => 6,
                (3..=4, 1) if story => 7,
                (3..=4, 1) => 3,
                _ => 0,
            },
            (5..=7, 13..=14) if slot >= 6 => {
                if u == 5 {
                    1
                } else {
                    3
                }
            }
            (5..=7, 13..=14) => {
                if u >= 6 && y == 13 {
                    7
                } else {
                    0
                }
            }
            (0, _) | (_, 0 | 15) => 2,
            (1, 1 | 14) => 1,
            (1, _) | (_, 1 | 14) => 5,
            (2..=6, 2 | 9) => 1,
            (3..=6, 7 | 13) => 6,
            (2, _) => 3,
            (7, _) if x == 8 => 2,
            (7, _) => 5,
            _ => 4,
        }
    };
    Some(inks[shade])
}

// Unequal facets meet at a broad, offset crystal. The small facets run
// right to the cut edge, avoiding a black grid in a bank of power blocks.
const FACETS: [&[u8; 16]; 16] = [
    b"1122601311222211",
    b"1566555433455651",
    b"2543333226014452",
    b"2532211231113342",
    b"2431223443222342",
    b"2422355664321231",
    b"1323467545531221",
    b"1134565434432212",
    b"2234554322323443",
    b"2423443221233443",
    b"2532332112232232",
    b"2432111123343221",
    b"1343222344432321",
    b"1534444455323442",
    b"1455444332601442",
    b"1122211126012211",
];

fn crystal(x: u32, y: u32, story: bool) -> u32 {
    let inks = if story {
        [
            0x5a1734, 0x801435, 0xa91739, 0xc92a42, 0xe93441, 0xff5448, 0xff8a61, 0xffcb94,
        ]
    } else {
        [
            0x580a17, 0x720d19, 0x98101b, 0xbf1820, 0xe22126, 0xfa3934, 0xff6952, 0xffaea0,
        ]
    };
    let k = match (story, x, y) {
        (true, 6..=7, 5 | 6) => 6,
        (true, 5, 6 | 7) => 7,
        (true, 8..=10, 9 | 10) => 2,
        (_, 4 | 5, 11) | (_, 9..=10, 3) => 0,
        _ => usize::from(FACETS[y as usize][x as usize] - b'0'),
    };
    inks[k]
}

// A leaded rosette with a small central lens. The bronze clips stay
// dark when the amber panes turn bright.
fn lamp(x: u32, y: u32, on: bool, story: bool) -> u32 {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let (a, b) = (u.min(v), u.max(v));
    let frame = if story {
        [0x321f33, 0x5f3846, 0xac6040, 0xe6a651]
    } else {
        [0x291d20, 0x513128, 0x895237, 0xb67b49]
    };
    let glass = match (story, on) {
        (false, false) => [0x4c3028, 0x693d2a, 0x854e32, 0xa86841, 0xc58c57],
        (false, true) => [0xb55c23, 0xe48929, 0xffba40, 0xffdb76, 0xfff6b7],
        (true, false) => [0x4f293e, 0x743747, 0x944751, 0xb76251, 0xee985a],
        (true, true) => [0xc75436, 0xf98437, 0xffb348, 0xffdf84, 0xfffbc9],
    };
    let step = match (a, b) {
        (0, _) => return frame[0],
        (1, 1 | 7) => return frame[3],
        (1, _) => return frame[1],
        (2, 2) => return frame[2],
        (2, 3) | (3, 3) | (6, 6) | (6, 7) => return frame[0],
        (7, 7) => 4,
        (2, _) => 0,
        (3, 4) | (4, 4) | (5, 5) if story => return frame[2],
        (4, 4) | (5, 5) => return frame[1],
        (3, _) | (4, 5) => 1,
        (4, 6) | (5, 7) => 3,
        (5, 6) if on => 4,
        _ => 2,
    };
    glass[step]
}

fn torch(face: u32, x: u32, y: u32, on: bool, story: bool) -> u32 {
    // Projection centers are 2, 8 and 14 for both wall axes and floor.
    let core = matches!(x % 6, 1 | 2);
    match face {
        0 => {
            let wood = if story {
                [0x472b37, 0x945049, 0xec9d52]
            } else {
                [0x482722, 0x83412d, 0xce8340]
            };
            wood[if y % 4 == 1 { 0 } else { 1 + x as usize % 2 }]
        }
        1 => {
            let glass = match (on, story) {
                (true, true) => [0xc82d58, 0xf2364c, 0xff6454, 0xffd38a],
                (true, false) => [0xb91525, 0xef202c, 0xff5134, 0xffad60],
                (false, true) => [0x351e35, 0x542741, 0x7e3956, 0xad4560],
                (false, false) => [0x300f1a, 0x531421, 0x771e29, 0x9f3237],
            };
            glass[2 * usize::from(core) + usize::from(matches!(y % 4, 1 | 2))]
        }
        _ if !core => 0x362938,
        _ if story => 0xeea046,
        _ => 0xb97a49,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..END {
        let parent = source(FIRST + slot);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        for v in 0..16 {
            for u in 0..16 {
                let (x, y) = turn(slot, u, v);
                let color = match slot {
                    0..=EDGE => iron(slot, x, y, story),
                    13..=15 => Some(crystal(x, y, story)),
                    16..=21 => Some(lamp(x, y, slot >= LAMP + 3, story)),
                    _ => Some(torch((slot - TORCH) % 3, x, y, slot >= TORCH + 3, story)),
                };
                let Some(color) = color else { continue };
                let [_, r, g, b] = color.to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if look.is_none() {
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(parent / 3, parent % 3, x, y);
                    for c in 0..3 {
                        let shift = (i32::from(wash[c]) - i32::from(base[c])) * i32::from(wash[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + shift).clamp(0, 255) as u8;
                    }
                }
                out[(slot % 16 * 16 + u, slot / 16 * 16 + v)] = Rgba(pixel);
            }
        }
    }
    out
}

#[test]
fn power_hatch_both_faces_follow_the_hinge_even_with_custom_pixels() {
    use rustcraft_voxel::shape;
    let mut custom = super::original();
    for tile in [127, 128] {
        for y in 0..16 {
            for x in 0..16 {
                custom[(tile % 16 * 16 + x, tile / 16 * 16 + y)] =
                    Rgba([(x * 16) as u8, (y * 16) as u8, 0, 255]);
            }
        }
    }
    let packs = Look::ALL.map(Look::terrain);
    for pack in packs.iter().chain([&custom]) {
        let atlas = sheet(pack);
        let pixel = |b, face, x: u32, y: u32| {
            let slot = index(selector(b, face).unwrap()).unwrap();
            atlas[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
        };
        for &b in Block::ALL
            .iter()
            .filter(|b| b.launch_id() == 4275 && b.is_open_trapdoor())
        {
            let upper = b.is_upper_hatch();
            let closed = b.mining_state();
            let side = b.hatch_side().unwrap();
            let axis = if side[0] == 0 { 2 } else { 0 };
            let part = shape::at(b, [Block::Air; 4], false).parts()[0];
            for top in [true, false] {
                let positive = (side[axis] > 0) ^ upper ^ !top;
                let vertical = crate::terrain::part_face(b, &part, axis, positive);
                let horizontal = if top { 1 } else { 2 };
                let mut holes = 0;
                for along in 0..16 {
                    for distance in 0..16 {
                        let depth = if side[axis] < 0 {
                            distance
                        } else {
                            15 - distance
                        };
                        let (x, z) = if axis == 0 {
                            (depth, along)
                        } else {
                            (along, depth)
                        };
                        let height = if upper { distance } else { 15 - distance };
                        let opened = pixel(b, vertical, along, height);
                        assert_eq!(pixel(closed, horizontal, x, z), opened, "{b:?} {x} {z}");
                        holes += u32::from(opened[3] == 0);
                    }
                }
                assert_eq!(holes, 64);
            }
        }
    }
}
