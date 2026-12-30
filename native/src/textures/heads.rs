//! Five local projections per carving. Front, crown and temple double as
//! inventory faces. The nape and neck are only exposed on the 3D model.
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 3209;
pub(crate) const TOP: u32 = 2912;
pub(crate) const HEIGHT: u32 = 48;
const FACES: u32 = 5;
type Rgb = [u8; 3];

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 7 * FACES)
}

pub(crate) fn selector(id: u16, face: u32) -> u32 {
    FIRST + u32::from(id - 4320) * FACES + face
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = match id {
        4320 => 18,        // leaves
        4321 | 4325 => 49, // obsidian
        4322 | 4323 => 5,  // wood
        4324 => 24,        // sandstone
        4326 => 48,        // mossy stone
        _ => unreachable!(),
    };
    parent * 3 + face.min(2)
}

// Each row follows the order of the carving's local projections. Keep
// this art in object space for placed, worn and inventory views.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/heads.png"), 5, 7);

pub(crate) fn pigment(id: u16) -> Rgb {
    match id {
        4320 => [108, 162, 75],
        4321 => [32, 27, 41],
        4322 => [214, 136, 105],
        4323 => [158, 94, 73],
        4324 => [196, 195, 187],
        4325 => [52, 49, 53],
        4326 => [90, 125, 60],
        _ => unreachable!(),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for id in 4320..=4326 {
        for face in 0..FACES {
            let parent = source(id, face);
            let look = is_original_face(pack, parent / 3, parent % 3);

            let slot = selector(id, face) - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let mut rgb = ART.opaque(slot, x, y);
                    if !look {
                        let sample = pack[(16 * (parent % 16) + x, 16 * (parent / 16) + y)];
                        if sample[3] > 0 {
                            rgb = std::array::from_fn(|i| {
                                ((5 * u16::from(rgb[i]) + u16::from(sample[i])) / 6) as u8
                            });
                        }
                    }
                    let [r, g, b] = rgb;
                    sheet[(16 * (slot % 16) + x, 16 * (slot / 16) + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

#[test]
fn trophy_faces_use_distinct_carvings_and_respond_to_pack_changes() {
    let mut pack = super::original();
    let classic = sheet(&pack);
    pack = crate::textures::repainted();
    let repaint = sheet(&pack);
    let mut faces = std::collections::HashSet::new();
    for id in 4320..=4326 {
        for face in 0..5 {
            let slot = selector(id, face) - FIRST;
            let tile = |sheet: &RgbaImage| {
                image::imageops::crop_imm(sheet, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
            };
            let a = tile(&classic);
            let b = tile(&repaint);
            assert_ne!(a, b);
            for image in [a, b] {
                assert!(image.pixels().all(|p| p[3] == 255));
                if face == 0 {
                    assert!(faces.insert(image.into_raw()));
                }
            }
        }
    }
    assert_eq!(index(FIRST + 35), None);
    let tile = source(4324, 0);
    pack[(tile % 16 * 16 + 7, tile / 16 * 16 + 10)] = Rgba([0, 0, 0, 255]);
    let custom = sheet(&pack);
    assert_ne!(custom, repaint);
    assert_eq!(custom[(8, 12)], repaint[(8, 12)]);
}
