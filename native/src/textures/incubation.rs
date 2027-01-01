//! Projected shell paintings. Side coordinates are in the full block grid,
//! so a small shell samples just four columns and six or seven rows.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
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
        4373 => [217, 211, 211],
        4374 => [133, 113, 88],
        4375 => [167, 59, 50],
        4376 => [232, 224, 185],
        _ => unreachable!(),
    }
}

// Each stage occupies three consecutive projections. The final four
// tiles are enlarged portraits, always dry or unhatched in a slot.
static SHELLS: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/hatch.png"), 11, 4);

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
        let face = (slot - base) % 3;
        let parent = source(id, face);
        let look = is_original_face(pack, parent / 3, parent % 3);

        for y in 0..16 {
            for x in 0..16 {
                let Some([r, g, b]) = SHELLS.cutout(slot, x, y) else {
                    continue;
                };
                let mut pixel = Rgba([r, g, b, 255]);
                if !look {
                    let edit = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let original = super::pixel(parent / 3, parent % 3, x, y);
                    for c in 0..3 {
                        let shift = (i32::from(edit[c]) - i32::from(original[c]))
                            * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + shift).clamp(0, 255) as u8;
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
    use std::collections::HashSet;

    #[test]
    fn classic_brightens_the_face_and_extends_visible_shell_cracks() {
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
