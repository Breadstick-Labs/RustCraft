//! A green start face, blue log, red fail and teal accept. Instance
//! readers keep a charcoal field and a continuous band of status lights.
use super::{Rgba, RgbaImage, is_original_face};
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
        [105, 177, 78]
    } else {
        [83, 80, 89]
    }
}

// The four test modes and five reader results have separate wall,
// cover and base rasters in the same order as their selectors.
static PLATES: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/test_blocks.png"), 9, 3);

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..27 {
        let face = slot % 3;
        let tile = source(if slot < 12 { 4399 } else { 4400 }, face);
        let look = is_original_face(pack, tile / 3, face);
        for y in 0..16 {
            for x in 0..16 {
                let mut ink = Rgba(PLATES.pixel(slot, x, y));
                if !look {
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
