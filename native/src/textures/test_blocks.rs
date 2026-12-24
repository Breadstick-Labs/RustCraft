//! Enamel test markers. A punched metal border surrounds a porcelain
//! inlay. Instance readers have a charcoal case with a status light.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 4041;
pub(crate) const TOP: u32 = 3744;
pub(crate) const HEIGHT: u32 = 32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 27)
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let pose = block
        .test_mode()
        .unwrap_or_else(|| 4 + block.test_status().unwrap());
    FIRST + u32::from(pose) * 3 + face.min(2)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    // Gold and iron plates supply pack tint for marker and reader.
    (if id == 4399 { 123 } else { 126 }) + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4399 {
        [177, 117, 50]
    } else {
        [83, 80, 89]
    }
}

// Ten rows per mark, the low ten bits read left to right from bit nine.
// The faceplate is readable from either side of a mirrored world UV.
const MARKS: [[u16; 10]; 9] = [
    // Start: register corners and a lozenge.
    [
        0b1110000111,
        0b1100000011,
        0b1000110001,
        0b0001111000,
        0b0011111100,
        0b0011111100,
        0b0001111000,
        0b1000110001,
        0b1100000011,
        0b1110000111,
    ],
    // Log: three cutouts and a folded tail.
    [
        0b0111111110,
        0b1111111111,
        0b1111111111,
        0b1011001101,
        0b1011001101,
        0b1111111111,
        0b1111111111,
        0b0111111110,
        0b0011100000,
        0b0011000000,
    ],
    // Fail, accept.
    [
        0,
        0b0111001110,
        0b0111001110,
        0,
        0,
        0b0001111000,
        0b0111111110,
        0b1110000111,
        0b1100000011,
        0,
    ],
    [
        0,
        0b0111001110,
        0b0111001110,
        0,
        0,
        0b1100000011,
        0b1110000111,
        0b0111111110,
        0b0001111000,
        0,
    ],
    // Idle: a fork with a floating contact.
    [
        0b1100110011,
        0b1100110011,
        0b1100110011,
        0b1100000011,
        0b1110000111,
        0b0111111110,
        0b0011111100,
        0b0000110000,
        0b0000110000,
        0b0001111000,
    ],
    // Running: hourglass.
    [
        0b0111111110,
        0b0111111110,
        0b0110000110,
        0b0011001100,
        0b0001111000,
        0b0001111000,
        0b0011001100,
        0b0110110110,
        0b0111111110,
        0b0111111110,
    ],
    // Passed: trophy.
    [
        0b0011111100,
        0b1111111111,
        0b1011111101,
        0b1011111101,
        0b1111111111,
        0b0011111100,
        0b0001111000,
        0b0000110000,
        0b0000110000,
        0b0111111110,
    ],
    // Required failure: cross. Optional failure: warning.
    [
        0b1100000011,
        0b1110000111,
        0b0111001110,
        0b0011111100,
        0b0001111000,
        0b0001111000,
        0b0011111100,
        0b0111001110,
        0b1110000111,
        0b1100000011,
    ],
    [
        0b0001111000,
        0b0001111000,
        0b0001111000,
        0b0001111000,
        0b0000110000,
        0b0000110000,
        0,
        0,
        0b0001111000,
        0b0001111000,
    ],
];

// Recess, shadow, field, rail, bevel, glint.
const CLASSIC: [[u32; 6]; 5] = [
    [0x46271d, 0x6d3e22, 0x925925, 0xc4883b, 0xe7b258, 0xffdc91],
    [0x192d50, 0x21456f, 0x2d6399, 0x4387c1, 0x69b3ec, 0xacdfff],
    [0x291b48, 0x413166, 0x614688, 0x8664b8, 0xaa93df, 0xdcc9ff],
    [0x193b2f, 0x255134, 0x39733c, 0x60a749, 0x8dd059, 0xbfe887],
    [0x201e28, 0x332e3a, 0x494451, 0x655d68, 0x89828a, 0xc0bcc1],
];
const STORY: [[u32; 6]; 5] = [
    [0x512e2b, 0x724034, 0x935530, 0xbb7940, 0xda9c58, 0xf3c27c],
    [0x203154, 0x344773, 0x416596, 0x538ac0, 0x7eaecf, 0xa5dae4],
    [0x352348, 0x513263, 0x704781, 0x9368a1, 0xb686c2, 0xe2bbdd],
    [0x193f3a, 0x275343, 0x417241, 0x689847, 0x97bc58, 0xd0db7d],
    [0x241e30, 0x392f42, 0x504353, 0x69606b, 0x92838a, 0xc8b7a9],
];

fn enamel(pose: usize, face: usize, x: usize, y: usize, story: bool) -> u32 {
    let ramp = if story { &STORY } else { &CLASSIC };
    let metal = ramp[pose.min(4)];
    let light = match pose {
        5 => [0x757887, 0xb8bfce, 0xf2f6ff],
        6 => [0x348d54, 0x5ce77d, 0xc3ffaf],
        7 => [0xb02b43, 0xff5651, 0xffc3a1],
        8 => [0xce6423, 0xffac39, 0xffe6a3],
        _ if story => [0xbd9982, 0xffe5b6, 0xfff8dd],
        _ => [0xb3afbe, 0xe9e7ec, 0xffffff],
    };
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let (edge, along) = (u.min(v), u.max(v));
    let lit = if u < v { x < 8 } else { y < 8 };
    // Interrupt the rim at the four cardinal points. The top and
    // underside have broader catches than the upright panel.
    let latch = along >= [7, 6, 5][face];
    let punched = |x: usize, y: usize| {
        (3..13).contains(&x) && (3..13).contains(&y) && MARKS[pose][y - 3] & (1 << (12 - x)) != 0
    };
    if punched(x, y) {
        if !punched(x, y - 1) {
            return light[2];
        }
        if !punched(x, y + 1) {
            return light[0];
        }
        return light[1];
    }
    if y > 0 && punched(x, y - 1) {
        return metal[0];
    }
    if edge == 1 && latch && pose >= 5 {
        return light[1];
    }
    let shade = match (edge, along) {
        (0, 0) => 0,
        (0, _) if latch => 2,
        (0, _) if lit => {
            if story {
                4
            } else {
                5
            }
        }
        (0, _) => 1,
        (1, 1) => 5,
        (1, 2) | (2, 2) if story => 4,
        (1, _) if latch => 4,
        (1, _) if !lit => 2,
        (1, _) => 3,
        (2, 2) => 3,
        (2, _) if latch => 1,
        (2, _) if lit => 0,
        (2, _) => 3,
        _ if y == 3 || face == 2 && edge == 3 => 1,
        _ if story && x + y >= 18 => 1,
        _ => 2,
    };
    metal[shade]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..27 {
        let face = slot % 3;
        let tile = source(if slot < 12 { 4399 } else { 4400 }, face);
        let look = builtin(pack, tile / 3, face);
        for y in 0..16 {
            for x in 0..16 {
                let rgb = enamel(
                    slot as usize / 3,
                    face as usize,
                    x as usize,
                    y as usize,
                    look == Some(Look::Storybook),
                );
                let [_, r, g, b] = rgb.to_be_bytes();
                let mut ink = Rgba([r, g, b, 255]);
                if look.is_none() {
                    let picked = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    let original = super::pixel(tile / 3, face, x, y);
                    for i in 0..3 {
                        let delta = (i16::from(picked[i]) - i16::from(original[i])) / 4;
                        ink[i] = (i16::from(ink[i]) + delta).clamp(0, 255) as u8;
                    }
                }
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = ink;
            }
        }
    }
    sheet
}
