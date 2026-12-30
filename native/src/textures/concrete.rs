//! Two grayscale masks share one pigment table across all sixteen colors.
//! The Classic terrain sheet and player packs stay 256×384.
use super::{Rgba, RgbaImage};

// In wool order. Keep the map ink independent of direct sunlight and face shading.
const SET: [[u8; 3]; 16] = [
    [203, 209, 208],
    [222, 91, 8],
    [167, 47, 160],
    [33, 142, 199],
    [231, 171, 31],
    [103, 165, 30],
    [207, 102, 141],
    [65, 68, 71],
    [136, 136, 128],
    [22, 120, 135],
    [102, 40, 160],
    [48, 51, 138],
    [98, 63, 39],
    [81, 95, 38],
    [157, 39, 37],
    [12, 13, 19],
];
const DRY: [[u8; 3]; 16] = [
    [218, 222, 218],
    [235, 129, 26],
    [201, 82, 188],
    [69, 157, 201],
    [237, 204, 61],
    [136, 185, 49],
    [222, 141, 167],
    [80, 85, 86],
    [154, 155, 146],
    [33, 151, 162],
    [131, 62, 181],
    [66, 68, 153],
    [128, 96, 68],
    [97, 115, 44],
    [172, 55, 44],
    [29, 31, 36],
];

pub(crate) fn pigment(id: u16, color: u8) -> [u8; 3] {
    let palette = if id == 252 { &DRY } else { &SET };
    palette[usize::from(color & 15)]
}

// Leave (0, 0) at 134 and 136, respectively. Pack authors use those
// registration pixels to opt into each sheet independently.
const PASTE: [&[u8; 16]; 16] = [
    b"3343444434533311",
    b"2444545435543423",
    b"5454455656664433",
    b"5544555556765345",
    b"3355655572253444",
    b"3423543631254442",
    b"4342243523243113",
    b"4422343354442313",
    b"3343244346535444",
    b"4443445466555543",
    b"3454344556656664",
    b"5442444553466575",
    b"5432244242446586",
    b"5532324444455765",
    b"5354124435444566",
    b"4324443344334344",
];

const GRIT: [&[u8; 16]; 16] = [
    b"4624534443215575",
    b"4660525674245574",
    b"5431183183513756",
    b"4366332562693476",
    b"3623365442524542",
    b"7272296371662654",
    b"7782256342052426",
    b"7634114562163516",
    b"7565425368343686",
    b"6445666266333454",
    b"6554725542693336",
    b"2736805253750332",
    b"8134433444562520",
    b"7385463245342144",
    b"6423668315523445",
    b"4552654133113855",
];

pub(super) fn pixel(tile: u32, x: u32, y: u32) -> [u8; 4] {
    let (mask, levels): (_, &[u8]) = if tile == 1 {
        (&PASTE, &[128, 130, 132, 134, 136, 137, 139, 141, 143])
    } else {
        (&GRIT, &[82, 99, 112, 128, 136, 143, 153, 165, 180, 195])
    };
    let luma = levels[usize::from(mask[y as usize][x as usize] - b'0')];
    [luma, luma, luma, 255]
}

pub(super) fn restore_masks(sheet: &mut RgbaImage) {
    for tile in [1, 2] {
        let offset = tile * 16;
        let enabled = sheet[(offset, 0)].0 == pixel(tile, 0, 0)
            && (0..256).all(|i| {
                let [r, g, b, a] = sheet[(offset + i % 16, i / 16)].0;
                a == 255 && r == g && g == b
            });
        if !enabled {
            for i in 0..256 {
                sheet[(offset + i % 16, i / 16)] = Rgba(pixel(tile, i % 16, i / 16));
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
    fn concrete_is_smooth_and_powder_has_fine_grain_without_stripes() {
        assert_eq!(pixel(1, 0, 0), [134, 134, 134, 255]);
        assert_eq!(pixel(2, 0, 0), [136, 136, 136, 255]);
        {
            let mut rows = [0i32; 2];
            let mut grains = 0;
            let mut specks = 0;
            for y in 0..16 {
                for x in 0..16 {
                    let cured = pixel(1, x, y)[0];
                    let dry = pixel(2, x, y)[0];
                    assert!(cured.abs_diff(136) <= 8, "deep pit at {x},{y}");
                    assert!(dry.abs_diff(136) <= 60, "coarse grain at {x},{y}");
                    rows[y as usize % 2] += i32::from(dry);
                    grains += usize::from(dry.abs_diff(136) > 8);
                    specks += usize::from(dry > 165);
                }
            }
            // The old paired highlights and shadows shifted alternating
            // scanlines by over 25 levels, visible even from a distance.
            assert!(rows[0].abs_diff(rows[1]) <= 4 * 128);
            assert!((48..192).contains(&grains));
            assert!((2..24).contains(&specks));
        }
    }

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
        let mut custom = expected.clone();
        custom[(80, 8)] = Rgba([231, 72, 118, 255]);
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
            crate::avatars::append_entity(&mut vertices, &e);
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
