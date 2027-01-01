//! New poses derive their grain from a pack's existing log and plank faces.
//! The opening belongs to the outward face. Only level five shows a spill.
//! The last three cells lend the pack's glass grain to a translucent amber core.
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1696;
pub(crate) const HONEY: std::ops::Range<u32> = FIRST + 8..FIRST + 11;
pub(crate) const TOP: u32 = super::HEIGHT
    + 64
    + super::timber::HEIGHT
    + super::canopy::HEIGHT
    + super::quarry::HEIGHT
    + 32
    + super::joinery::HEIGHT
    + super::lush::HEIGHT
    + 16
    + super::reef::HEIGHT
    + 32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..HONEY.end).contains(&tile).then(|| tile - FIRST)
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    if block == Block::HoneyBlock {
        return HONEY.start + face.min(2);
    }
    let base = if block.launch_id() == 236 { 0 } else { 4 };
    let side = if face == 0 && block.honey() == Some(5) {
        3
    } else {
        face.min(2)
    };
    FIRST + base + side
}
pub(crate) fn source(block: Block, face: u32) -> u32 {
    let parent = match block {
        Block::HoneyBlock => 20,
        b if b.launch_id() == 236 => 17,
        _ => 5,
    };
    parent * 3 + face.min(2)
}

// Each home has a doorway, lid, wall and dripping doorway. The
// last row holds the three translucent syrup faces and the dry comb.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/apiary.png"), 4, 3);

pub(super) fn comb(x: u32, y: u32) -> [u8; 3] {
    ART.opaque(11, x, y)
}

pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for block in [Block::BeeNest, Block::Beehive] {
        let natural = block == Block::BeeNest;
        for slot in 0..4 {
            let ready = slot == 3;
            let face = if ready { 0 } else { slot };
            let sample = source(block, face);
            let offset = if natural { 0 } else { 4 };
            let original = is_original_face(pack, sample / 3, sample % 3);
            for y in 0..16 {
                for x in 0..16 {
                    let mut rgb = ART.pixel(offset + slot, x, y);
                    if !original {
                        let paint = pack[(sample % 16 * 16 + x, sample / 16 * 16 + y)];
                        let base = super::pixel(sample / 3, sample % 3, x, y);
                        for c in 0..3 {
                            let delta = i32::from(paint[c]) - i32::from(base[c]);
                            rgb[c] = (i32::from(rgb[c]) + delta * i32::from(paint[3]) / (5 * 255))
                                .clamp(0, 255) as u8;
                        }
                    }

                    out.put_pixel((offset + slot) * 16 + x, y, Rgba(rgb));
                }
            }
        }
    }
    for face in 0..3 {
        let tile = source(Block::HoneyBlock, face);
        let look = is_original_face(pack, tile / 3, face);
        for y in 0..16 {
            for x in 0..16 {
                let mut color = ART.pixel(8 + face, x, y);
                if !look {
                    // Respect the artist's glass highlights. Even a completely
                    // clear pack must leave the syrup visible.
                    let p = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    let weight = u16::from(p[3]) / 2;
                    for c in 0..3 {
                        color[c] = ((u16::from(color[c]) * (255 - weight)
                            + u16::from(p[c]) * weight)
                            / 255) as u8;
                    }
                }
                out.put_pixel((8 + face) * 16 + x, y, Rgba(color));
            }
        }
    }
    out
}

#[test]
fn apiary_every_side_faces_the_opening_only_once_and_only_five_spills() {
    use crate::terrain::{face_index, face_tile, source_tile, tile_index};
    let mut seen = std::collections::BTreeSet::new();
    let mut cells = 0;
    for &b in Block::ALL {
        for axis in 0..3 {
            for positive in [false, true] {
                let face = face_index(b, axis, positive);
                let id = tile_index(face_tile(b, face));
                if let Some(normal) = b.hive_face() {
                    let front = normal[axis] == if positive { 1 } else { -1 };
                    assert_eq!(face == 0, front);
                    assert_eq!(face == 1, axis == 1 && positive);
                    let slot = if b.launch_id() == 236 { 0 } else { 4 };
                    let wet = b.honey() == Some(5) && front;
                    assert_eq!(index(id), Some(slot + if wet { 3 } else { face }));
                    assert_eq!(
                        source_tile(b, face),
                        (if b.launch_id() == 236 { 51 } else { 15 }) + face
                    );
                    seen.insert(id);
                    cells += 1;
                } else if b == Block::HoneyBlock {
                    assert_eq!(index(id), Some(8 + face));
                    assert_eq!(source_tile(b, face), 60 + face);
                } else {
                    assert!(index(id).is_none(), "{b:?}");
                }
            }
        }
    }
    assert_eq!(cells, 48 * 6);
    assert!(seen.into_iter().eq(FIRST..FIRST + 8));
    assert_eq!(TOP, 1296);
    let code = include_str!("../voxel.wgsl");
    assert!(code.contains(&format!("i32(tile - {FIRST}u) * 16, {TOP})")));
}

#[test]
fn apiary_grain_follows_the_pack_and_preserves_the_ready_signal() {
    let dark = RgbaImage::from_pixel(256, 384, Rgba([2, 5, 7, 255]));
    let light = RgbaImage::from_pixel(256, 384, Rgba([240, 232, 225, 255]));
    let packs = [
        super::Look::Classic.terrain(),
        crate::textures::repainted(),
        dark,
        light,
    ];
    let mut distinct = std::collections::BTreeSet::new();
    for art in packs {
        let sheet = row(&art);
        assert_eq!(sheet.dimensions(), (256, 16));
        for slot in 0..8 {
            let pixels = image::imageops::crop_imm(&sheet, slot * 16, 0, 16, 16).to_image();
            assert!(pixels.pixels().all(|pixel| pixel[3] == 255));
            assert!(distinct.insert(pixels.into_raw()));
        }
        for (base, lip) in [(0, 6), (4, 4)] {
            let dark = sheet[(base * 16 + 7, lip)][0];
            let sap = sheet[((base + 3) * 16 + 7, lip)][0];
            assert!(sap > dark + 95);
            assert_eq!(sheet[(base * 16 + 3, 1)], sheet[((base + 3) * 16 + 3, 1)]);
        }
    }
}

#[test]
fn honey_uses_three_glass_faces_with_a_visible_translucent_core() {
    let [classic, repaint] =
        [crate::textures::original(), crate::textures::repainted()].map(|pack| row(&pack));
    let mut pack = RgbaImage::new(256, 384);
    let clear = row(&pack);
    let code = include_str!("../voxel.wgsl");
    assert!(code.contains(&format!(
        "tile >= {}u && tile <= {}u",
        HONEY.start,
        HONEY.end - 1
    )));
    for face in 0..3 {
        let crop = |image: &RgbaImage| {
            image::imageops::crop_imm(image, 16 * (8 + face), 0, 16, 16).to_image()
        };
        let a = crop(&classic);
        let b = crop(&repaint);
        assert_ne!(a, b);
        assert_eq!(a, crop(&clear));
        assert!(
            a.pixels()
                .all(|p| p[0] > p[1] && p[1] > p[2] && (1..255).contains(&p[3]))
        );
        assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
        assert!(a[(7, 7)][3] > a[(1, 7)][3]);
        let src = 60 + face;
        pack[(src % 16 * 16 + 5, src / 16 * 16 + 4)] = Rgba([16, 24, 242, 255]);
        let painted = crop(&row(&pack));
        assert_ne!(a[(5, 4)], painted[(5, 4)]);
        assert_eq!(a[(5, 4)][3], painted[(5, 4)][3]);
        assert_eq!(a[(4, 5)], painted[(4, 5)]);
    }
}
