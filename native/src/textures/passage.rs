//! A drifting sky, a cut stone compass rose and an obsidian charge dial.
//! Keep the first frame of each animation usable as an inventory still.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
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
        let look = is_original_face(pack, parent / 3, parent % 3);

        for y in 0..16 {
            for x in 0..16 {
                let [r, g, b] = super::PASSAGE.opaque(8 + slot, x, y);

                let mut pixel = Rgba([r, g, b, 255]);
                if !look {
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
    fn passage_dial_has_one_lit_window_per_charge() {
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
