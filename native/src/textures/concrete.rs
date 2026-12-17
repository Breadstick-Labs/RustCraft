//! Two grayscale masks share one pigment table across all sixteen colors.
//! The original terrain sheet, player packs and both built-in looks stay 256×384.
use super::{Rgba, RgbaImage, grain};

pub(crate) fn pigment(id: u16, color: u8) -> [u8; 3] {
    let base = rustcraft_voxel::maps::CONCRETE[usize::from(color & 15)];
    if id == 252 {
        // Dry, chalky grains reflect more light than a cured surface.
        base.map(|v| v + (255 - v) / 10)
    } else {
        base
    }
}

pub(super) fn pixel(tile: u32, x: u32, y: u32, storybook: bool) -> [u8; 4] {
    let fine = grain(251, x, y);
    let luma = if (x, y) == (0, 0) {
        // A neutral registration texel lets packs opt into each mask separately.
        132 + tile as u8 * 2
    } else if tile == 1 {
        // Smooth trowel strokes. Sparse shallow pinholes sit in the paste.
        let run = grain(55, (x + y % 2) / 5, y) % 6;
        if fine.is_multiple_of(41) {
            if storybook { 100 } else { 117 }
        } else {
            let strength = if storybook { 3 } else { 1 };
            135 + (run as u8 * strength) + (fine % 7) as u8 - 3 * strength
        }
    } else {
        // Broken aggregate. Stagger two-pixel clusters between the single
        // grains, with a light edge above and a shadow under each pebble.
        let pebble = grain(252, (x + y / 2) % 16 / 2, y / 2);
        match (pebble % 8, y % 2) {
            (0 | 1, 0) => {
                if storybook {
                    223
                } else {
                    200
                }
            }
            (0 | 1, _) => {
                if storybook {
                    54
                } else {
                    72
                }
            }
            _ if fine.is_multiple_of(13) => 216,
            _ => 89 + (fine % 90) as u8,
        }
    };
    [luma, luma, luma, 255]
}

pub(super) fn restore_masks(sheet: &mut RgbaImage) {
    for tile in [1, 2] {
        let offset = tile * 16;
        let enabled = sheet[(offset, 0)].0 == pixel(tile, 0, 0, false)
            && (0..256).all(|i| {
                let [r, g, b, a] = sheet[(offset + i % 16, i / 16)].0;
                a == 255 && r == g && g == b
            });
        if !enabled {
            for i in 0..256 {
                sheet[(offset + i % 16, i / 16)] = Rgba(pixel(tile, i % 16, i / 16, false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Look, load_png};
    use super::*;
    use rustcraft_survival::life::{Body, Life};
    use rustcraft_voxel::Block;

    #[test]
    fn legacy_air_slots_cannot_hide_materials_or_recolor_custom_non_air_faces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("atlas.png");
        let mut expected = Look::Classic.terrain();
        expected[(62, 2)] = Rgba([22, 11, 56, 255]);
        for filler in [[0; 4], [255, 0, 217, 255], [10, 10, 10, 255]] {
            let mut old = expected.clone();
            for x in 16..48 {
                for y in 0..16 {
                    old[(x, y)] = Rgba(filler);
                }
            }
            old.save(&path).unwrap();
            assert_eq!(load_png(&path).unwrap(), expected);
        }
        let mut custom = Look::Storybook.terrain();
        custom[(27, 5)] = Rgba([80, 80, 80, 255]);
        custom.save(&path).unwrap();
        assert_eq!(load_png(&path).unwrap(), custom);
        custom[(33, 3)] = Rgba([77, 77, 77, 0]);
        custom.save(&path).unwrap();
        let restored = load_png(&path).unwrap();
        assert_eq!(restored[(27, 5)], custom[(27, 5)]);
        assert_eq!(restored[(33, 3)], expected[(33, 3)]);
    }

    #[test]
    fn falling_powder_uses_the_same_color_and_tile_as_placed_powder() {
        for fleece in 0..16 {
            let mut world = rustcraft_voxel::World::new(47);
            let mut life = Life::default();
            let feet = [0.5, 116., 0.5];
            let block = Block::from_item(252, fleece).unwrap();
            life.change(&mut world, [2, 121, 2], block);
            for _ in 0..4 {
                life.tick(&mut world, &[feet]);
            }
            let e = life
                .visible(feet)
                .into_iter()
                .find(|e| matches!(e.body, Body::FallingBlock { id: 252, .. }))
                .unwrap();
            let mut vertices = Vec::new();
            crate::avatars::append_entity(&mut vertices, &e, false);
            let top = crate::terrain::color(block, 1, true);
            assert_eq!(vertices.len(), 36);
            assert!(vertices.iter().any(|v| v.color == top));
            assert!(
                vertices
                    .iter()
                    .all(|v| v.tile & (511 | crate::terrain::VARIANT_TINT)
                        == crate::terrain::face_tile(block, 0))
            );
        }
    }
}
