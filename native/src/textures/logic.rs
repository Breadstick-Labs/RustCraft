//! Enamel signal boxes, keyed bridge sockets and stencil plates.
//! Each directional plane is drawn looking up the tile, then turned
//! in the terrain shader's UV basis before upload.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, automation::turn, is_original_face};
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

// Each command has an output face, an upward-pointing side and a jack,
// followed by its three gated counterparts. The last row holds the four
// jigsaw faces and five structure stencils. Rotate the paint and any
// pack edit together so conditional contacts always follow the arrow.
static PANELS: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/terminals.png"), 9, 3);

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
        let look = is_original_face(pack, parent / 3, parent % 3);

        let panel = match slot {
            0..=35 => {
                slot / 6 * 3
                    + match slot % 6 {
                        0 => 0,
                        5 => 2,
                        _ => 1,
                    }
            }
            36..=51 => 18 + (slot - 36) / 4,
            _ => 22 + slot - 52,
        };

        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = match rotation {
                    1 => (y, 15 - x),
                    2 => (15 - x, 15 - y),
                    3 => (15 - y, x),
                    _ => (x, y),
                };
                let mut pixel = Rgba(PANELS.pixel(panel, u, v));
                if !look {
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
fn logic_runes_differ_and_guides_follow_world_uvs() {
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
