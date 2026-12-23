//! Split cane, paired cord wraps and a basket weave. Mirrored edge marks
//! meet across a run of decks. Both planes have the same sight holes.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 3753;
pub(crate) const TOP: u32 = 3456;
pub(crate) const HEIGHT: u32 = 16;
pub(crate) const PIGMENT: [u8; 3] = [214, 175, 82];

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n < 4)
}

pub(crate) fn source(face: u32) -> u32 {
    5 * 3 + face.min(2)
}

pub(crate) fn selector(bottom: bool, face: u32) -> u32 {
    FIRST + if face == 0 && bottom { 3 } else { face.min(2) }
}

// Outer and inner halves of a double hitch. The knot turns down over
// the rim, so every brown notch on the deck continues onto the edge.
fn rim(along: u32, depth: u32, story: bool) -> usize {
    match (along.min(15 - along), depth) {
        (0, 0) => 4,
        (0, _) => 5,
        (1, 0) => 5,
        (1, _) => 2,
        (3 | 6, 0) => 7,
        (3, _) => 0,
        (6, _) => 6,
        (4, 1) if story => 7,
        (2 | 5, 0) if !story => 3,
        (7, 1) => 3,
        (_, 0) => 5,
        _ => 4,
    }
}

fn pattern(slot: u32, x: u32, y: u32, story: bool) -> Option<usize> {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if slot == 0 || slot == 3 {
        if y < 2 || slot == 3 && y >= 14 {
            return Some(rim(x, v, story));
        }
        if u >= 2 {
            return None;
        }
        // Joint rings and a short split highlight along each post.
        return Some(match (y, u) {
            (2, _) => 1,
            (3, 0) | (8, 0) => 5,
            (7, _) => 1,
            (8, _) => 3,
            (4..=6, 0) | (11..=12, 0) if !story => 5,
            (9..=11, 1) if story => 3,
            (15, _) => 2,
            (_, 0) => 4,
            _ => 2,
        });
    }
    if u.min(v) < 2 {
        return Some(if u < v {
            rim(y, u, story)
        } else {
            rim(x, v, story)
        });
    }
    // Paired cane strips cross between two-pixel openings. Switch which
    // strip passes over at each joint, and reverse it on the underside.
    let gap = |t: u32| matches!(t % 4, 0 | 3);
    if gap(x) && gap(y) {
        return None;
    }
    let across = gap(x) || (!gap(y) && ((x / 4 + y / 4).is_multiple_of(2) ^ (slot == 2)));
    let (along, across) = if across { (x, y) } else { (y, x) };
    Some(match (across % 4, along % 4) {
        (1, 1 | 2) if story => 11,
        (1, 1 | 2) => 10,
        (1, 3) if !story => 11,
        (1, _) => 10,
        (2, 0) => 8,
        _ => 9,
    })
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..4 {
        let face = if slot == 3 { 0 } else { slot };
        let look = builtin(pack, 5, face);
        let story = look == Some(Look::Storybook);
        let palette: [u32; 12] = if story {
            [
                0x563022, 0x91512b, 0xbc7937, 0xde9f43, 0xf6c855, 0xffed9c, 0x65303a, 0xa9513d,
                0x854631, 0xae5e3d, 0xd98250, 0xf5b773,
            ]
        } else {
            [
                0x513521, 0x755127, 0x997535, 0xc29b43, 0xe2bf57, 0xffe88b, 0x522e24, 0x84482b,
                0x854828, 0xa46538, 0xc7894c, 0xe0a968,
            ]
        };
        for y in 0..16 {
            for x in 0..16 {
                let Some(code) = pattern(slot, x, y, story) else {
                    continue;
                };
                let [_, r, g, b] = palette[code].to_be_bytes();
                let mut rgb = [r, g, b];
                if look.is_none() {
                    let tile = source(face);
                    let px = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    for c in 0..3 {
                        rgb[c] = ((2 * u16::from(rgb[c]) + u16::from(px[c])) / 3) as u8;
                    }
                }
                let [r, g, b] = rgb;
                out[(slot * 16 + x, y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{avatars, item_art, terrain};
    use rustcraft_survival::Stack;
    use rustcraft_voxel::{Block, shape};

    #[test]
    fn scaffold_knots_continue_around_both_mats_and_the_openings_line_up() {
        for look in Look::ALL {
            let mut pack = look.terrain();
            let art = sheet(&pack);
            for y in 0..16 {
                for x in 0..16 {
                    let hole = |t| matches!(t, 3 | 4 | 7 | 8 | 11 | 12);
                    for slot in [1, 2] {
                        assert_eq!(art[(16 * slot + x, y)][3] == 0, hole(x) && hole(y));
                    }
                    if y < 2 {
                        assert_eq!(art[(x, y)], art[(16 + x, y)]);
                        assert_eq!(art[(x, y)], art[(48 + x, 15 - y)]);
                    }
                }
            }
            let tile = source(1);
            pack[(tile % 16 * 16, tile / 16 * 16)] = Rgba([0, 0, 0, 255]);
            let edited = sheet(&pack);
            assert_ne!(art[(16, 0)], edited[(16, 0)]);
            assert_eq!(art[(0, 0)], edited[(0, 0)]);
            assert_eq!(edited[(19, 3)][3], 0);
        }
    }

    #[test]
    fn scaffold_items_keep_the_open_frame_and_sample_the_same_faces_as_the_world() {
        let stack = Stack::one(4379);
        for &b in Block::ALL.iter().filter(|b| b.scaffolding().is_some()) {
            let (_, bottom, _) = b.scaffolding().unwrap();
            assert_eq!(item_art::material_stack(b), stack);
            let shape = shape::item(b);
            let parts = terrain::portable_parts(b, &shape);
            assert_eq!(parts.len(), 5 + usize::from(bottom));
            assert_eq!(parts.last().unwrap().min, [0, 14, 0]);
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(b, face));
                assert_eq!(tile, selector(bottom, face));
            }
        }
        let mut mesh = vec![];
        avatars::miniature(&mut mesh, [0.; 3], 0.33, stack);
        assert_eq!(mesh.len(), 5 * 36);
        for slot in 0..3 {
            assert!(
                mesh.iter()
                    .any(|v| terrain::tile_index(v.tile) == FIRST + slot)
            );
        }
    }
}
