//! Pressed iron, cinnabar crystal, amber glass and redstone torches.
//! The frame and the socket keep their outlines as the signal changes.
use super::{Rgba, RgbaImage, is_original_face};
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

// The hinge barrels use the same iron as the tall door. The rear of
// the pull is a small backing plate, visible when the hatch folds up.
fn iron(slot: u32, x: u32, y: u32) -> Option<u32> {
    let [r, g, b, a] = if slot == EDGE {
        super::joinery::edge(13, x, y)
    } else {
        super::joinery::panel(13, true, true, x, y)
    };
    if a == 0 {
        return None;
    }
    if (6..EDGE).contains(&slot) && (6..=9).contains(&x) && (13..=14).contains(&y) {
        return Some(if y == 13 { 0x929292 } else { 0xbebfbc });
    }
    Some(u32::from_be_bytes([0, r, g, b]))
}

// Unequal facets meet at a broad, offset crystal. The small facets run
// right to the cut edge, avoiding a black grid in a bank of power blocks.
const FACETS: [&[u8; 16]; 16] = [
    b"5555555555555564",
    b"5444444444444434",
    b"6442233221122134",
    b"5442121221111134",
    b"5401011123233234",
    b"5400121211231334",
    b"5411221200111234",
    b"5421223311111234",
    b"6442322221114334",
    b"5442321121123334",
    b"5422332430112234",
    b"5411222322111134",
    b"5432121232111134",
    b"5443222444243134",
    b"5333333333333334",
    b"4444444444444444",
];

fn crystal(x: u32, y: u32) -> u32 {
    let inks = [
        0x5b0608, 0x760905, 0x900d08, 0xb2130c, 0xd42411, 0xec3216, 0xfc4c20,
    ];
    inks[usize::from(FACETS[y as usize][x as usize] - b'0')]
}

// Four amber panes with clipped inside corners. Leave the two diagonal
// braces and the thin outer solder dark as the power changes.
fn lamp(x: u32, y: u32, on: bool) -> u32 {
    const LEAD: [&[u8; 16]; 16] = [
        b"0000000000000000",
        b"0134321001323430",
        b"0324543002455540",
        b"0456654103456650",
        b"0356765404567540",
        b"0245653213456430",
        b"0134530101034320",
        b"0001421000124100",
        b"0001421000124100",
        b"0134530101034320",
        b"0245653213456430",
        b"0356765404567540",
        b"0456654103456650",
        b"0324543002455540",
        b"0134321001323430",
        b"0000000000000000",
    ];
    let glass = if on {
        [
            0x39211a, 0x63301b, 0xa85622, 0xe18b36, 0xf6b752, 0xffd576, 0xffefab, 0xfffadd,
        ]
    } else {
        [
            0x281912, 0x41231a, 0x533121, 0x643c27, 0x75452c, 0x834f32, 0x925b39, 0xac7143,
        ]
    };
    glass[usize::from(LEAD[y as usize][x as usize] - b'0')]
}

pub(super) fn torch(face: u32, x: u32, y: u32, on: bool) -> u32 {
    let u = x % 6;
    match face {
        0 if matches!(y, 5 | 9) && on => {
            if u == 1 {
                0xd08040
            } else {
                0x914026
            }
        }
        0 => match (u, y % 4) {
            (1, 0 | 3) => 0xa4693a,
            (1, _) => 0x8a5437,
            (_, 2) => 0x77472c,
            _ => 0x60392a,
        },
        1 => {
            let cuts = if on {
                [0xb20d25, 0xf51b32, 0xff3042, 0xff6c6e, 0xffcdac]
            } else {
                [0x260e18, 0x410f19, 0x5a1821, 0x751d24, 0x882d33]
            };
            cuts[match (u, y % 4) {
                (1, 2) if on => 4,
                (1, 2) => 1,

                (2, 2) | (1, 1) => 3,
                (1..=2, 3) | (2, 1) => 2,
                (_, 3) => 0,
                _ => 1,
            }]
        }
        _ if u == 1 && on => 0xff4844,
        _ if on => 0x9a1324,
        _ if u == 1 => 0x601826,
        _ => 0x39101b,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..END {
        let parent = source(FIRST + slot);
        let look = is_original_face(pack, parent / 3, parent % 3);

        for v in 0..16 {
            for u in 0..16 {
                let (x, y) = turn(slot, u, v);
                let color = match slot {
                    0..=EDGE => iron(slot, x, y),
                    13..=15 => Some(crystal(x, y)),
                    16..=21 => Some(lamp(x, y, slot >= LAMP + 3)),
                    _ => Some(torch((slot - TORCH) % 3, x, y, slot >= TORCH + 3)),
                };
                let Some(color) = color else { continue };
                let [_, r, g, b] = color.to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if !look {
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
    let packs = [crate::textures::original(), crate::textures::repainted()];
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
