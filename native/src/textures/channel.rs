//! A sea-glass reliquary and a spiral shell. Each inset piece uses the
//! same crop on all six faces, both on the plinth and in the hand.
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 3769;
pub(crate) const TOP: u32 = 3472;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const EYE: u32 = FIRST + 6;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 8)
}

pub(crate) fn selector(id: u16, face: u32) -> u32 {
    FIRST + if id == 4380 { 0 } else { 3 } + face.min(2)
}

// Changes to the pack tint each part independently. Keep the original
// alpha mask so replacing the glass cannot hide the inner lamp.
const SOURCES: [u32; 8] = [60, 171, 147, 72, 73, 74, 72, 72];
pub(crate) fn source(id: u16, face: u32) -> u32 {
    SOURCES[(selector(id, face) - FIRST) as usize]
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4380 {
        [108, 232, 218]
    } else {
        [200, 172, 134]
    }
}

// Glass, core and footing. Three shell projections and the two eye
// states complete the row. Keep their alpha independent of pack tints.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/channel.png"), 8, 1);

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let looks = SOURCES.map(|tile| is_original_face(pack, tile / 3, tile % 3));
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (slot, tile) in SOURCES.into_iter().enumerate() {
        for y in 0..16 {
            for x in 0..16 {
                let mut ink = Rgba(ART.pixel(slot as u32, x, y));

                if !looks[slot] && ink[3] != 0 {
                    let picked = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    let default = super::pixel(tile / 3, tile % 3, x, y);
                    for i in 0..3 {
                        let delta = (i16::from(picked[i]) - i16::from(default[i])) / 4;
                        ink[i] = (i16::from(ink[i]) + delta).clamp(0, 255) as u8;
                    }
                }
                sheet[(slot as u32 * 16 + x, y)] = ink;
            }
        }
    }
    sheet
}
