//! Projected shell paintings. Side coordinates are in the full block grid,
//! so a small shell samples just four columns and six or seven rows.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3625;
pub(crate) const TOP: u32 = 3328;
pub(crate) const HEIGHT: u32 = 64;
const SPAWN: u32 = 12;
const SNIFFER: u32 = 13;
const CLUTCH: u32 = 22;
const SINGLE: u32 = 31;
const PORTRAITS: u32 = 40;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < PORTRAITS + 4)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    (4373..=4376)
        .contains(&id)
        .then(|| FIRST + PORTRAITS + u32::from(id - 4373))
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let (start, stage) = if let Some((_, hydration, _)) = block.dried_ghast_state() {
        (0, hydration)
    } else if let Some(hatch) = block.sniffer_hatch() {
        (SNIFFER, hatch)
    } else if let Some((count, hatch)) = block.turtle_eggs() {
        (if count == 1 { SINGLE } else { CLUTCH }, hatch)
    } else {
        debug_assert_eq!(block, Block::Frogspawn);
        return FIRST + SPAWN;
    };
    FIRST + start + u32::from(stage) * 3 + face.min(2)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = match id {
        4373 => 35,  // wool
        4374 => 111, // lily
        4375 => 45,  // brick
        4376 => 12,  // sand
        _ => unreachable!(),
    };
    parent * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4373 => [144, 137, 146],
        4374 => [133, 113, 88],
        4375 => [167, 59, 50],
        4376 => [232, 224, 185],
        _ => unreachable!(),
    }
}

// A charcoal frown opens out to a smile as the ridges soften. The last
// two rows are shared with the folded arms below the cheeks.
fn ghast(stage: usize, face: u32, x: usize, y: usize, story: bool) -> u32 {
    const MOODS: [[&[u8; 8]; 5]; 4] = [
        [
            b".1....1.",
            b".00..00.",
            b"........",
            b"...00...",
            b"..0..0..",
        ],
        [
            b"........",
            b".00..00.",
            b"........",
            b"..1001..",
            b"........",
        ],
        [
            b".11..11.",
            b".00..00.",
            b"........",
            b"..0..0..",
            b"...11...",
        ],
        [
            b".00..00.",
            b".11..11.",
            b"........",
            b".0....0.",
            b"..0000..",
        ],
    ];
    let shades = if story {
        [
            [0x302339, 0x59465e, 0x716076, 0x918094, 0xaa9aaa, 0xbca9b0],
            [0x3c2e47, 0x6b546b, 0x89768b, 0xab9bab, 0xc7b9bd, 0xdecac3],
            [0x413452, 0x74607b, 0xa691a3, 0xc7b5c2, 0xe2d0ce, 0xf1e4dd],
            [0x443857, 0x7c6988, 0xb6a6be, 0xe0d2dd, 0xfff5e9, 0xfffbf8],
        ]
    } else {
        [
            [0x28252b, 0x514750, 0x686269, 0x837b80, 0x9d9495, 0xaaa4a4],
            [0x342f33, 0x64565e, 0x7f777c, 0xa39a9d, 0xb7aeaf, 0xc8c0c0],
            [0x3d3840, 0x70626a, 0x978f95, 0xbeb7bd, 0xd3ced0, 0xe8e2e4],
            [0x423d44, 0x7f757f, 0xb9b4ba, 0xd7d5d9, 0xf0eeef, 0xffffff],
        ]
    };
    let u = x.wrapping_sub(4) % 8;
    let ink = if face == 0 && (9..14).contains(&y) {
        MOODS[stage][y - 9][u]
    } else {
        b'.'
    };
    let tone = match ink {
        b'0' | b'1' => usize::from(ink - b'0'),
        _ if face == 1 => match (u, y) {
            (1..=2, 6..=9) | (5, 5..=8) => 2,
            (3, 7..=10) | (6, 6..=8) => 5,
            _ => 4,
        },
        _ if y >= 14 => {
            if y == 15 {
                2
            } else {
                3
            }
        }
        _ if face == 0 && y >= 10 => {
            if matches!(u, 0 | 7) {
                3
            } else {
                4
            }
        }
        _ => match (u, y) {
            (0 | 7, _) | (3, 6..=8) | (2, 12..=13) => 2,
            (1..=2, 7) | (4..=5, 10) => 5,
            (2..=4, 11..=13) | (5..=6, 7..=9) => 3,
            (1..=2, 8..=9) if story => 5,
            _ => 4,
        },
    };
    shades[stage][tone]
}

// A loose raft of dark embryos with a glint on each jelly ring.
// Leave the last row clear so portable wafer edges disappear too.
fn spawn(x: usize, y: usize, story: bool) -> Option<u32> {
    let palette = if story {
        [0x331b2c, 0x59343a, 0x906153, 0xc28e6a, 0xf4c68c, 0xffedbb]
    } else {
        [0x21151b, 0x3d2828, 0x70574a, 0x98816b, 0xbcaa8c, 0xe8d6b1]
    };
    for (cx, cy) in [
        (6, 2),
        (10, 2),
        (2, 5),
        (7, 6),
        (12, 6),
        (4, 9),
        (9, 10),
        (13, 10),
        (6, 13),
    ] {
        let (dx, dy) = (x as i32 - cx, y as i32 - cy);
        let tone = match (dx, dy) {
            (0, 0) => 0,
            (1, 0) => 1,
            (0, -1) => 5,
            (-1, -1) if !story => 3,
            (-1..=1, -1) | (-1, 0) => 4,
            (-1..=1, 1) => 2,
            (2, -1..=0) => 3,
            _ => continue,
        };
        return Some(palette[tone]);
    }
    None
}

// Verde inclusions in a kiln-red shell. Grow two connected branches
// from the crown to the equator without moving the inclusions.
fn sniffer(stage: u32, face: u32, x: usize, y: usize, story: bool) -> u32 {
    const FLECKS: [&[u8; 16]; 16] = [
        b"5554333223344522",
        b"5555432233445543",
        b"3544222445544332",
        b"2332244554332211",
        b"2233444322111223",
        b"3444332211233444",
        b"4332211233445544",
        b"2111233455554433",
        b"1233445554433221",
        b"3445544433221122",
        b"5544332211223344",
        b"4332211223344555",
        b"3221122344555444",
        b"1122344554443332",
        b"2234455443322211",
        b"3445333221112333",
    ];
    let palette = if story {
        [
            0x36112b, 0x7e2033, 0xac2f39, 0xcc4039, 0xe4563e, 0xff8557, 0x154048, 0x175b4f,
            0x208163, 0x35a977, 0x71d681, 0xffad72,
        ]
    } else {
        [
            0x280f1b, 0x651d22, 0x8e2822, 0xac382c, 0xc44835, 0xdd5c46, 0x113b32, 0x17533c,
            0x23714c, 0x31995f, 0x58b76e, 0xf78b61,
        ]
    };
    // The crown has its own moss pattern and a sunlit centre. Keep
    // fractures in block coordinates, independent of the shell painting.
    let (u, v) = match face {
        1 => (y, 15 - x),
        2 => (15 - y, x),
        _ => (x, y),
    };
    let island = [
        (3, 3, 3, 2),
        (12, 5, 3, 3),
        (6, 11, 3, 3),
        (14, 15, 2, 2),
        (0, 12, 2, 3),
        (9, 0, 2, 1),
    ]
    .into_iter()
    .any(|(cx, cy, rx, ry)| {
        u.abs_diff(cx) * ry + v.abs_diff(cy) * rx <= rx * ry + usize::from(story)
    });
    let mut depth = usize::from(FLECKS[v][u] - b'0');
    if face == 1 && x.abs_diff(7) + y.abs_diff(7) <= 6 {
        depth = (depth + 1).min(5);
    }
    let shade = if island { 5 + depth } else { depth };
    let crack = match face {
        0 => [7, 7, 8, 8, 9, 8, 7, 7, 6, 5, 6, 6, 7, 7, 6, 6][y],
        1 => [7, 7, 7, 6, 5, 6, 6, 7, 7, 8, 9, 9, 8, 7, 7, 7][y],
        _ => [6, 6, 6, 7, 8, 8, 9, 9, 8, 7, 6, 6, 5, 6, 6, 6][y],
    };
    let primary = stage > 0 && (face == 1 || face == 0 && y < 5 || stage == 2);
    // The top spans x=1..14 and z=2..13. Its four fissures meet
    // the same column on each wall, even on the first cracked shell.
    let branch = match face {
        1 => stage > 0 && y == [7, 7, 8, 7, 7, 6, 6, 7, 7, 8, 8, 9, 8, 8, 7, 7][x],
        _ => stage == 2 && y == [9, 9, 8, 7, 7, 6, 6, 7, 7, 8, 8, 9, 8, 8, 7, 7][x],
    };
    let tone = if branch || primary && (x == crack || stage == 2 && x + 1 == crack && y % 5 < 3) {
        0
    } else if primary && x == crack + 1 {
        11
    } else {
        shade
    };
    palette[tone]
}

// Both horizontal axes sample the same four-column painting. For a
// clutch the two staggered rows share the central three columns.
fn turtle(single: bool, stage: u32, face: u32, x: usize, y: usize, story: bool) -> u32 {
    let palette = if story {
        [
            0x382038, 0x795154, 0xae866b, 0xd2b089, 0xf5d9a4, 0xffefc7, 0xfffbe0, 0x15606a,
            0x179482, 0x60dbad,
        ]
    } else {
        [
            0x30222c, 0x655046, 0xa19478, 0xc3b998, 0xe0d9b8, 0xf3ebcb, 0xfffae6, 0x16574d,
            0x238369, 0x53b899,
        ]
    };
    let center = |n| {
        if single {
            8
        } else if n < 8 {
            4
        } else {
            11
        }
    };
    let ridge = center(x);
    let depth = if face == 0 {
        y
    } else {
        y.abs_diff(center(y)) + 9
    };
    let spot = matches!(
        (x + 16 - ridge, depth),
        (15, 10) | (17, 12) | (16, 13) | (14, 14)
    );
    let crack = ridge - usize::from(depth == 10 || depth == 13);
    let tone = if (stage > 0 && x == crack && (depth <= 11 || stage == 2))
        || (stage == 2 && depth == 12 && x < ridge)
    {
        0
    } else if stage == 2 && x == crack + 1 && depth < 14 {
        2
    } else if spot {
        if x < ridge { 8 } else { 7 }
    } else if depth == 15 || face == 2 {
        3
    } else if depth == 14 || x > ridge {
        4
    } else if depth == 9 || story && x < ridge {
        6
    } else {
        5
    };
    palette[tone]
}

// Enlarge the motifs for a readable contour at slot size. Every stage
// and cluster picks the same single, fresh stack.
fn portrait(id: u16, x: usize, y: usize, story: bool) -> Option<u32> {
    if id == 4373 {
        return match (x, y) {
            (3..=12, 2..=12) => Some(ghast(
                0,
                0,
                4 + (x - 3) * 8 / 10,
                6 + (y - 2) * 9 / 11,
                story,
            )),
            (1..=4 | 6..=9 | 11..=14, 13..=14) => Some(ghast(0, 2, x, y + 1, story)),
            _ => None,
        };
    }
    if id == 4374 {
        return spawn(x, y, story);
    }
    let inset = [8, 6, 5, 4, 3, 3, 2, 2, 2, 2, 2, 2, 3, 4, 6, 8][y];
    if !(inset..16 - inset).contains(&x) {
        return None;
    }
    if id == 4375 {
        return Some(sniffer(0, 0, x, y, story));
    }
    let (u, v) = match (x, y) {
        (5..=6, 4..=5) | (10..=11, 9..=10) | (4, 10) => (7, 10),
        (7..=8, 11) | (5, 6) | (11, 8) | (8, 3) => (9, 12),
        _ if y >= 13 || x == 15 - inset => (9, 15),
        _ if x >= 10 || y >= 11 => (9, 11),
        _ if (4..=6).contains(&x) && y < 9 => (8, 9),
        _ => (8, 11),
    };
    Some(turtle(true, 0, 0, u, v, story))
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..PORTRAITS + 4 {
        let (id, base) = match slot {
            0..SPAWN => (4373, 0),
            SPAWN => (4374, SPAWN),
            SNIFFER..CLUTCH => (4375, SNIFFER),
            CLUTCH..SINGLE => (4376, CLUTCH),
            SINGLE..PORTRAITS => (4376, SINGLE),
            _ => (4373 + (slot - PORTRAITS) as u16, slot),
        };
        let stage = (slot - base) / 3;
        let face = (slot - base) % 3;
        let parent = source(id, face);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let color = match slot {
                    0..SPAWN => Some(ghast(stage as usize, face, x, y, story)),
                    SPAWN => spawn(x, y, story),
                    SNIFFER..CLUTCH => Some(sniffer(stage, face, x, y, story)),
                    CLUTCH..PORTRAITS => Some(turtle(slot >= SINGLE, stage, face, x, y, story)),
                    _ => portrait(id, x, y, story),
                };
                let Some(color) = color else { continue };
                let [_, r, g, b] = color.to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                let (u, v) = (x as u32, y as u32);
                if look.is_none() {
                    let edit = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    let original = super::pixel(parent / 3, parent % 3, u, v);
                    for c in 0..3 {
                        let shift = (i32::from(edit[c]) - i32::from(original[c]))
                            * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + shift).clamp(0, 255) as u8;
                    }
                }
                out[(slot % 16 * 16 + u, slot / 16 * 16 + v)] = pixel;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_look_brightens_the_face_and_extends_visible_shell_cracks() {
        let mut all = HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let crop = |b, face, x, y, w, h| {
                let n = index(selector(b, face)).unwrap();
                image::imageops::crop_imm(&art, 16 * (n % 16) + x, 16 * (n / 16) + y, w, h)
                    .to_image()
                    .into_raw()
            };
            let mut previous = 0;
            for i in 0..4 {
                let face = crop(Block::dried_ghast(0, i, false), 0, 4, 6, 8, 9);
                let brightness = face.iter().map(|&v| u32::from(v)).sum::<u32>();
                assert!(brightness > previous);
                previous = brightness;
                assert_eq!(face, crop(Block::dried_ghast(3, i, true), 0, 4, 6, 8, 9));
                assert!(all.insert(face));
            }
            for i in 0..3 {
                let egg = Block::sniffer_egg(i);
                assert!(all.insert(crop(egg, 0, 1, 0, 14, 16)));
                assert!(all.insert(crop(egg, 1, 1, 2, 14, 12)));
                assert_ne!(crop(egg, 0, 1, 2, 14, 12), crop(egg, 1, 1, 2, 14, 12));
                if i > 0 {
                    let side = crop(egg, 0, 7, 0, 1, 1);
                    for (x, z) in [(1, 7), (14, 7), (7, 2), (7, 13)] {
                        assert_eq!(crop(egg, 1, x, z, 1, 1), side);
                    }
                }
            }
            for count in 1..=4 {
                let mut sides = HashSet::new();
                let mut tops = HashSet::new();
                for i in 0..3 {
                    let b = Block::turtle_egg(count, i);
                    for part in crate::terrain::visual_parts(b, &rustcraft_voxel::shape::item(b)) {
                        let [x, _, z] = part.min.map(u32::from);
                        let h = u32::from(part.max[1]);
                        assert!(sides.insert((x, z, crop(b, 0, x, 16 - h, 4, h))));
                        assert!(tops.insert((x, z, crop(b, 1, x, z, 4, 4))));
                    }
                }
            }
            let membrane = crop(Block::Frogspawn, 1, 0, 0, 16, 16);
            assert!(
                membrane
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] == 0)
                    .count()
                    > 100
            );
            assert!(all.insert(membrane));
        }
    }
}
