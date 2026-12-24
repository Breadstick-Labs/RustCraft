//! Enamel signal boxes, keyed bridge sockets and stencil plates.
//! Each directional plane is drawn looking up the tile, then turned
//! in the terrain shader's UV basis before upload.
use super::{Look, Rgba, RgbaImage, automation::turn, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3977;
pub(crate) const TOP: u32 = 3680;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const BLANK: u32 = FIRST + 56;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n <= 56)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4394 => [225, 133, 69],
        4395 => [74, 183, 139],
        4396 => [143, 101, 215],
        4397 => [101, 90, 115],
        4398 => [135, 108, 151],
        _ => unreachable!(),
    }
}

// Pack edits tint the chassis. Arrows rotate across the sides
// and lid. Stencils share a single obsidian texture on all planes.
pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        4398 => 147,
        4397 => 147 + face.min(2),
        _ => 126 + if face == 0 { 0 } else { 2 },
    }
}

pub(crate) fn face(b: Block, axis: usize, positive: bool) -> u32 {
    let sign = if positive { 1 } else { -1 };
    let front = if let Some((v, _)) = b.command() {
        v
    } else if let Some((v, top)) = b.jigsaw() {
        // On a vertical placement the stripe follows the selected roll,
        // even when the connector itself is hidden by the next piece.
        if top[axis] == sign {
            return 1;
        }
        v
    } else {
        return 0;
    };
    match front[axis] * sign {
        1 => 0,
        -1 => 3,
        _ if axis == 1 => 1,
        _ => 2,
    }
}

// 0..36 six controls with a terminal, four arrows and a return jack.
// 36..52 four turns each of connector, stripe, guide and tail.
// 52..57 four stencils and a blank unplaced item.
pub(crate) fn selector(b: Block, face: u32) -> u32 {
    let slot = if let Some((front, conditional)) = b.command() {
        let panel = match face {
            0 => 0,
            3 => 5,
            _ => 1 + turn(front, face == 1 && front[1] == 0),
        };
        12 * u32::from(b.launch_id() - 4394) + 6 * u32::from(conditional) + panel
    } else if let Some((front, top)) = b.jigsaw() {
        let vertical = front[1] != 0;
        let rotation = if matches!(face, 0 | 3) {
            turn(top, vertical)
        } else {
            turn(front, face == 1 && !vertical)
        };
        36 + 4 * face + rotation
    } else {
        52 + u32::from(b.structure_mode().unwrap())
    };
    FIRST + slot
}

pub(crate) fn back(block: Block) -> usize {
    match selector(block, 3) - FIRST {
        n @ 0..=35 => (n / 6) as usize,
        n @ 48..=51 => (n - 48 + 6) as usize,
        _ => unreachable!(),
    }
}

// Ink, low and high steps in the cast shell, chamfer, porcelain,
// signal, and key. The key is gold only on gated terminals.
const CLASSIC: [[u32; 8]; 5] = [
    [
        0x301d20, 0x6c3726, 0x9b4d27, 0xcf702f, 0xee9851, 0xffc175, 0xfff0cc, 0xf74528,
    ],
    [
        0x112930, 0x1b524a, 0x24745c, 0x339871, 0x6fc693, 0xabe4b3, 0xecffe5, 0x42f0f1,
    ],
    [
        0x211937, 0x442967, 0x644298, 0x8860bf, 0xa68ade, 0xd4b3fa, 0xffefff, 0xf857b9,
    ],
    [
        0x130f20, 0x252137, 0x373049, 0x50435c, 0x756788, 0xb39bbd, 0xffedfa, 0x77e6eb,
    ],
    [
        0x170e1f, 0x2d2039, 0x40324e, 0x624970, 0x87668d, 0xcb93ca, 0xffe5ef, 0xefacea,
    ],
];
const STORY: [[u32; 8]; 5] = [
    [
        0x412032, 0x78303a, 0xae4c37, 0xd87040, 0xffa95b, 0xffda88, 0xfffac8, 0xff5660,
    ],
    [
        0x15273b, 0x224559, 0x236d70, 0x329984, 0x62cba2, 0xbceeb4, 0xffffd9, 0x48f6e0,
    ],
    [
        0x301740, 0x552960, 0x694599, 0x8454c8, 0xb085eb, 0xe7aff6, 0xfff7f1, 0xff6b9d,
    ],
    [
        0x1c142a, 0x302345, 0x463458, 0x5a536e, 0x807899, 0xc6aed5, 0xfff7e6, 0x6df9dd,
    ],
    [
        0x21122f, 0x381e48, 0x54335a, 0x674477, 0x935e91, 0xe2a2c2, 0xfff1d9, 0xffbdc5,
    ],
];

fn paint(slot: u32, x: u32, y: u32, story: bool) -> usize {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let edge = u.min(v);
    let corner = u + v;
    let gated = slot < 36 && slot % 12 >= 6;
    // Mitered edges, diagonally banded corner catches and gold locks.
    if edge == 0 {
        return if corner <= 3 { 1 } else { 2 };
    }
    if corner <= 5 {
        return match (edge, corner) {
            (2, 4) => 0,
            (_, 5) if gated => 7,
            (_, 5) => 2,
            (1, 2) => 5,
            _ if story => 4,
            _ => 3,
        };
    }
    if edge == 1 {
        return if gated {
            7
        } else if story || (u.max(v) == 7) {
            4
        } else {
            5
        };
    }
    if (40..44).contains(&slot) && u >= 6 && (2..=3).contains(&y) {
        return 7;
    }
    if edge == 2 || corner == 6 {
        return if story { 2 } else { 3 };
    }
    if edge == 3 || corner == 7 {
        return 0;
    }
    if slot < 36 {
        let kind = slot / 12;
        let panel = slot % 6;
        // Single pulse, split rail, and three beats on the output face.
        return match panel {
            0 => match (kind, x, y) {
                (0, 6..=9, 6..=9) | (1, 5..=6 | 9..=10, 6..=9) | (2, 5..=10, 5 | 7..=8 | 10) => 6,
                (_, _, 4 | 11) if u == 7 => 7,
                _ if edge == 4 => 3,
                _ => 1,
            },
            // Recessed return jack. The number of contacts repeats the output.
            5 => match edge {
                4 => 4,
                _ if match kind {
                    0 => edge == 7,
                    1 => u == 6 && v == 7,
                    _ => u >= 6 && matches!(y, 5 | 7..=8 | 10),
                } =>
                {
                    if gated {
                        7
                    } else {
                        4
                    }
                }
                _ => 0,
            },
            // Arrow has a split foot for a conditional chain. The shell's
            // gold binding carries the same cue onto the two end faces.
            _ => match (u, y) {
                (7, 4..=7) | (6, 5..=7) | (5, 6..=7) | (4, 7) => 6,
                (7, 8..=10) if !gated => 5,
                (6, 9..=10) if gated => 7,
                (7, 8) if gated => 6,
                _ if story => 1,
                _ => 0,
            },
        };
    }
    if slot < 52 {
        // Offset socket, double-lipped key, guides and keyed tail.
        return match ((slot - 36) / 4, u, y) {
            (0, 6.., 4..=5) | (0, 5.., 6..=8) | (0, 7, 9..=11) => 6,
            (1, 7, 4..=10) | (1, 6, 4..=6) => 6,
            (2, 7, 4..=9) | (2, 6, 5..=6) | (2, 5, 6..=7) => 6,
            (3, 7, 4..=5) => 7,
            (3, _, _) if edge == 5 => 5,
            (1 | 2, 7, 11) => 7,
            _ => 1,
        };
    }
    // Data matrix, save into tray, load from tray, opposing corners,
    // or a blank shutter on a carried, unconfigured structure block.
    match (slot, x, y) {
        (52, 5..=6 | 9..=10, 5..=6 | 9..=10) => 6,
        (53, 7..=8, 4..=8) | (53, 6..=9, 7) | (53, 5..=10, 6) => 6,
        (54, 7..=8, 4..=8) | (54, 6..=9, 5) | (54, 5..=10, 6) => 6,
        (53 | 54, 5..=10, 10..=11) => 7,
        (55, 4..=5, 4..=8) | (55, 4..=8, 4..=5) | (55, 10..=11, 7..=11) | (55, 7..=11, 10..=11) => {
            6
        }
        (56, _, _) if edge == 4 => 5,
        _ => 1,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..=56 {
        let (kind, face, rotation) = match slot {
            0..=35 => match slot % 6 {
                0 => (slot / 12, 0, 0),
                5 => (slot / 12, 2, 0),
                n => (slot / 12, 2, n - 1),
            },
            36..=51 => (3, (slot - 36) / 4, slot % 4),
            _ => (4, 0, 0),
        };
        let parent = source(4394 + kind as u16, face);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let mut ramp = (if story { STORY } else { CLASSIC })[kind as usize];
        if slot < 36 && slot % 12 >= 6 {
            ramp[7] = if story { 0xffed84 } else { 0xffcf43 }
        }
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = match rotation {
                    1 => (y, 15 - x),
                    2 => (15 - x, 15 - y),
                    3 => (15 - y, x),
                    _ => (x, y),
                };
                let [_, r, g, b] = ramp[paint(slot, u, v, story)].to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if look.is_none() {
                    let edit = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    let base = super::pixel(parent / 3, parent % 3, u, v);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    art
}

#[test]
fn logic_runes_differ_and_guides_follow_world_uvs_in_both_looks() {
    use crate::terrain::{face_index, face_tile, tile_index};
    let mut designs = std::collections::HashSet::new();
    for look in Look::ALL {
        let atlas = sheet(&look.terrain());
        let sample = |slot: u32, x, y| atlas[(slot % 16 * 16 + x, slot / 16 * 16 + y)];
        for slot in 0..=56 {
            let pixels = (0..256)
                .map(|i| sample(slot, i % 16, i / 16))
                .collect::<Vec<_>>();
            assert!(pixels.iter().all(|p| p[3] == 255));
            assert!(designs.insert(pixels), "{look:?} {slot}");
        }
        for &block in Block::ALL {
            let Some((front, top)) = block
                .jigsaw()
                .or_else(|| block.command().map(|(v, _)| (v, [0; 3])))
            else {
                continue;
            };
            for axis in 0..3 {
                for positive in [false, true] {
                    let face = face_index(block, axis, positive);
                    let slot = index(tile_index(face_tile(block, face))).unwrap();
                    let sign = if positive { 1 } else { -1 };
                    let end = front[axis] * sign;
                    let tangent = if end == 0 {
                        front
                    } else if block.jigsaw().is_some() {
                        top
                    } else {
                        continue;
                    };
                    let [x, y, z] = tangent;
                    let [du, dv] = match axis {
                        0 => [z, -y],
                        1 => [x, z],
                        _ => [x, -y],
                    };
                    let coord = |d: i32| (7 + d + i32::from(d > 0)) as u32;
                    // The plug is wider at the keyed edge. Sample one pixel
                    // off center so flipping the roll also fails this test.
                    let offset = i32::from(end == 1);
                    let bright = |p: i32| {
                        let u = coord(du * p + dv.abs() * offset);
                        let v = coord(dv * p + du.abs() * offset);
                        let [r, g, b, _] = sample(slot, u, v).0;
                        u32::from(r) + u32::from(g) + u32::from(b)
                    };
                    assert!(bright(3) > bright(-3), "{block:?} {axis} {positive} {slot}");
                }
            }
        }
    }
}

#[test]
fn logic_parent_edits_follow_only_the_assigned_panels() {
    let original = Look::Classic.terrain();
    let reference = sheet(&original);
    for parent in [126, 128, 147, 148, 149] {
        let mut pack = original.clone();
        for i in 0..256 {
            pack[(parent % 16 * 16 + i % 16, parent / 16 * 16 + i / 16)] = Rgba([255, 0, 0, 255]);
        }
        let edited = sheet(&pack);
        for slot in 0..=56 {
            let expected = match slot {
                0..=35 if slot % 6 == 0 => 126,
                0..=35 => 128,
                40..=43 => 148,
                44..=51 => 149,
                _ => 147,
            };
            let changed = (0..256).any(|i| {
                let pos = (slot % 16 * 16 + i % 16, slot / 16 * 16 + i / 16);
                reference[pos] != edited[pos]
            });
            assert_eq!(changed, parent == expected, "panel {slot} source {parent}");
        }
    }
}
