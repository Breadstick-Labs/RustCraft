//! A drifting sky, a cut iron compass rose and an obsidian charge dial.
//! Keep the first frame of each animation usable as an inventory still.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3833;
pub(crate) const TOP: u32 = 3536;
pub(crate) const HEIGHT: u32 = 48;
const STONE: u32 = 16;
const BASE: u32 = 19;
const DIAL: u32 = 20;
const EMPTY: u32 = 25;
const POOL: u32 = 26;
const FRAMES: u32 = 5;
const END: u32 = POOL + 4 * FRAMES;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < END)
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    FIRST
        + match b {
            Block::EndGateway => 0,
            Block::Lodestone => STONE + face.min(2),
            _ => {
                let charge = u32::from(b.anchor_charges().unwrap());
                match face {
                    1 if charge > 0 => POOL + (charge - 1) * FRAMES,
                    1 => EMPTY,
                    2 => BASE,
                    _ => DIAL + charge,
                }
            }
        }
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = if id == 4383 { 42 } else { 49 };
    parent * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4382 => [23, 64, 78],
        4383 => [160, 167, 175],
        4384 => [71, 42, 100],
        _ => unreachable!(),
    }
}

// Two layers drift at different rates over a diagonal aurora.
fn gateway(x: u32, y: u32, frame: u32, story: bool) -> u32 {
    let colors = if story {
        [
            0x191434, 0x262250, 0x283969, 0x305571, 0x44818e, 0x76ccc1, 0xffdcaa, 0xfffaf3,
        ]
    } else {
        [
            0x04091b, 0x09152a, 0x0a283c, 0x104758, 0x20646f, 0x55cfc6, 0xa2e2fb, 0xf4fff8,
        ]
    };
    let u = (x + frame) % 16;
    let v = (y + 16 - frame) % 16;
    let band = (x + y + frame + [0, 1, 2, 2, 1, 0, 0, 0][x as usize / 2]) % 16;
    let sky = match (u, y) {
        (4, 5) | (11, 13) => 7,
        (3 | 5, 5) | (4, 4 | 6) => 5,
        (10 | 12, 13) | (11, 12 | 14) if story => 4,
        _ => match (x, v) {
            (1, 13) | (9, 2) | (15, 7) => 6,
            (2, 8) | (12, 4) | (7, 10) | (13, 15) | (6, 0) => 4,
            _ => match band {
                0..=3 => 0,
                4..=6 | 14.. => 1,
                7..=8 | 12..=13 => 2,
                9 if story || y < 6 => 4,
                _ => 3,
            },
        },
    };
    colors[sky]
}

// Hammered corner keys bind the inlaid rose to its stone drum.
fn lodestone(x: u32, y: u32, face: u32, story: bool) -> u32 {
    let colors = if story {
        [
            0x393443, 0x545066, 0x6f7184, 0x8b92a3, 0xacb6be, 0xd5d4c7, 0xfff2cf, 0xb47b52,
            0xf6be6e,
        ]
    } else {
        [
            0x272635, 0x404350, 0x616674, 0x878e98, 0xb0b8bf, 0xd5dce2, 0xf7faff, 0x865345,
            0xe59052,
        ]
    };
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let edge = a.min(b);
    let light = x + y < 15;
    let bevel = |base: usize| base + usize::from(light);
    let corner = a.max(b);
    let tone = if corner <= 2 {
        if a == 1 && b == 1 {
            bevel(5)
        } else if corner == 2 {
            1
        } else {
            3
        }
    } else if face == 0 {
        match (b, a) {
            (0, _) => {
                if y == 0 {
                    5
                } else {
                    1
                }
            }
            (1, _) => 4,
            (2, _) => 2,
            (3, _) => 0,
            (4, 6..) | (5, 5) | (6.., 4) => 1,
            (5, 6..) | (6, 5..) | (7, 5..=6) => bevel(4),
            (7, 7) => bevel(7),
            (_, 0 | 3) => 1,
            (_, 1..=2) => bevel(3),
            _ => {
                if story {
                    3
                } else {
                    2
                }
            }
        }
    } else if edge == 0 {
        bevel(2)
    } else if edge == 1 {
        bevel(4)
    } else if edge == 2 {
        1
    } else if face == 2 {
        if edge == 3 || corner == 7 {
            bevel(2)
        } else {
            4
        }
    } else {
        match (a + b, corner) {
            (14, _) => 6,
            (12.., _) => 0,
            (_, 7) if a < b => {
                if x < 8 {
                    7
                } else {
                    8
                }
            }
            (_, 7) => bevel(5),
            (11, _) => bevel(4),
            (10, _) => 1,
            (8..=9, _) if story => 3,
            (8..=9, _) => 2,
            _ => bevel(4),
        }
    };
    colors[tone]
}

// Four separated windows fill clockwise, starting at the upper right.
// Repeat the windows on the lip so overhead inspection keeps the count.
fn anchor(x: u32, y: u32, slot: u32, story: bool) -> u32 {
    let colors = if story {
        [
            0x191221, 0x322036, 0x4b3052, 0x654173, 0x92619a, 0xba88c7, 0x96552c, 0xe79136,
            0xffda63, 0xfffaaa, 0x812fc2, 0xb949ec, 0xf785f1, 0xffddff,
        ]
    } else {
        [
            0x0b0817, 0x1c142e, 0x322450, 0x49366c, 0x71528c, 0x977eb4, 0x9c4921, 0xef8018,
            0xffc442, 0xfff296, 0x5b10ad, 0x9322ed, 0xce51fb, 0xffbcff,
        ]
    };
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let edge = a.min(b);
    let d = a + b;
    let light = usize::from(x + y < 15);
    let quarter = match (x >= 8, y >= 8) {
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
        (false, false) => 4,
    };
    let side = (DIAL..EMPTY).contains(&slot);
    let charges = if side {
        slot - DIAL
    } else if slot < POOL {
        0
    } else {
        1 + (slot - POOL) / FRAMES
    };
    let mut tone = match (a, b) {
        (_, 0) => {
            if y == 0 {
                4
            } else {
                0
            }
        }
        (0, _) => 1,
        (1..=2, 1..=2) => 3 + light,
        (_, 1) | (1, _) => 2,
        _ if d % 5 < 2 && (!story || a < 5) => 1,
        _ => 2,
    };
    if side {
        // Octagonal gilt bezel, divided by a two-pixel cross.
        tone = match (edge, d) {
            (7, _) => 5,
            (..=1, _) => tone,
            (_, ..=5) => tone,
            (2, _) | (_, 6) => 0,
            (3, _) | (_, 7) => 3 + light,
            (_, _) if a == 7 || b == 7 => 0,
            (_, _) if quarter <= charges => match d {
                8 => 7,
                9..=10 => 9,
                _ => 8,
            },
            _ => 1,
        };
    } else if slot == BASE {
        if edge == 3 || d == 9 {
            tone = 0;
        }
        if edge > 3 && d >= 10 {
            tone = 2 + light;
        }
    } else if edge >= 1 && d >= 5 {
        tone = if edge == 1 || d == 5 {
            0
        } else if edge == 2 || d == 6 {
            if a == 7 || b == 7 {
                0
            } else if quarter <= charges {
                8 + light
            } else {
                3 + light
            }
        } else if edge == 3 || d == 7 {
            1
        } else if charges == 0 {
            if edge >= 6 { 1 } else { 0 }
        } else {
            let phase = (slot - POOL) % FRAMES;
            let twist = (a + 2 * b + quarter + phase) % 5;
            match twist {
                0 if d > 9 => 13,
                0 | 1 => 12,
                2 => 11,
                3 if story => 11,
                _ => 10,
            }
        };
    }
    colors[tone]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..END {
        let (id, face) = match slot {
            0..STONE => (4382, 0),
            STONE..BASE => (4383, slot - STONE),
            BASE => (4384, 2),
            DIAL..EMPTY => (4384, 0),
            _ => (4384, 1),
        };
        let parent = source(id, face);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let color = match id {
                    4382 => gateway(x, y, slot, story),
                    4383 => lodestone(x, y, face, story),
                    _ => anchor(x, y, slot, story),
                };
                let [_, r, g, b] = color.to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if look.is_none() {
                    let edit = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let original = super::pixel(parent / 3, parent % 3, x, y);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(original[c]))
                            * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                out[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_tile, tile_index};
    use std::collections::HashSet;

    #[test]
    fn passage_dial_has_one_lit_window_per_charge_in_both_looks() {
        let mut tiles = HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let crop = |n| {
                image::imageops::crop_imm(&art, 16 * (n % 16), 16 * (n / 16), 16, 16).to_image()
            };
            for n in 0..END {
                let frame = crop(n);
                assert!(frame.pixels().all(|p| p[3] == 255));
                assert!(tiles.insert(frame.into_raw()), "{look:?} frame {n}");
            }
            for charges in 0..=4 {
                let b = Block::respawn_anchor(charges).unwrap();
                let face = |f| index(tile_index(face_tile(b, f))).unwrap();
                assert_eq!(face(2), BASE);
                for f in [0, 1] {
                    let frame = crop(face(f));
                    let mut lit = HashSet::new();
                    for (x, y, p) in frame.enumerate_pixels() {
                        if p[0] > 220 && p[1] > 140 && p[2] < 180 {
                            lit.insert((x >= 8, y >= 8));
                        }
                    }
                    assert_eq!(lit.len(), charges as usize, "{look:?} {b:?} face {f}");
                }
            }
            for face in 0..3 {
                assert_eq!(tile_index(face_tile(Block::EndGateway, face)), FIRST);
                assert_eq!(
                    tile_index(face_tile(Block::Lodestone, face)),
                    FIRST + STONE + face
                );
            }
        }
    }
}
