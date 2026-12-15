//! One extra GPU row for material variants. The PNG pack still has the
//! same 384 faces. Material indices 400–433 select skins.
use super::{Rgba, RgbaImage, grain, pixel};
use rustcraft_voxel::Block::{self, *};

pub(crate) const START: u32 = 384;

pub(crate) fn index(block: Block, face: u32) -> Option<u32> {
    // Crossed plants sample only their side. Cubes have all three faces.
    Some(match block {
        SpruceSapling => 0,
        BirchSapling => 1,
        GrassTuft => 2,
        Fern => 3,
        SpruceLog => 4 + face,
        BirchLog => 7 + face,
        MossyStoneBricks => 10 + face,
        CrackedStoneBricks => 13 + face,
        _ => return None,
    })
}

// Match block_color in voxel.wgsl. The deeper leaf ramp preserves the
// source canopy's contrast while leaving its cutouts untouched.
pub(crate) fn tint(mut rgba: Rgba<u8>, block: Block) -> Rgba<u8> {
    let rgb = crate::terrain::color(block, 1, true);
    let luma = 0.30 * rgba[0] as f32 + 0.59 * rgba[1] as f32 + 0.11 * rgba[2] as f32;
    let intensity = if block.launch_id() == 18 {
        // Even dark and bright custom packs retain their tonal order.
        0.42 * 255. + 0.4 * luma + (2.7 * luma - 0.62 * 255.).clamp(0., 0.68 * 255.)
    } else {
        140. + 0.85 * luma
    };
    for i in 0..3 {
        rgba[i] = (rgb[i] * intensity) as u8;
    }
    rgba
}

pub(crate) fn row(pixels: &RgbaImage) -> RgbaImage {
    let mut row = RgbaImage::new(256, 16);
    for block in [
        SpruceSapling,
        BirchSapling,
        GrassTuft,
        Fern,
        SpruceLog,
        BirchLog,
        MossyStoneBricks,
        CrackedStoneBricks,
    ] {
        let id = u32::from(block.launch_id());
        for face in 0..if crate::terrain::plant(block) { 1 } else { 3 } {
            let slot = index(block, face).unwrap();
            let tile = id * 3 + face;
            let source = |x, y| pixels[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
            let original =
                (0..256).all(|i| source(i % 16, i / 16).0 == pixel(id, face, i % 16, i / 16));
            for y in 0..16 {
                for x in 0..16 {
                    let raw = source(x, y);
                    row[(slot * 16 + x, y)] = if original {
                        Rgba(detail(block, face, x, y, raw.0))
                    } else if id == 6 && raw[0] > raw[1] {
                        raw
                    } else {
                        tint(raw, block)
                    };
                }
            }
        }
    }
    row
}

fn detail(block: Block, face: u32, x: u32, y: u32, base: [u8; 4]) -> [u8; 4] {
    let n = grain(block.state_id() as u32, x, y);
    let color = match block {
        SpruceSapling | BirchSapling | GrassTuft | Fern => {
            let Some(rgb) =
                super::plants::pixel(block.launch_id().into(), block.variant().into(), x, y)
            else {
                return [0; 4];
            };
            rgb
        }
        SpruceLog if face == 0 => {
            let strip = grain(3, x, (y + x % 4) / 7);
            match (strip % 5, n % 9) {
                (0, _) => [65, 44, 35],
                (1, 0..=5) => [134, 91, 58],
                (2, _) => [96, 62, 42],
                _ => [107, 74, 51],
            }
        }
        BirchLog if face == 0 => {
            let offset = (x + 4 * (y / 4)) % 13;
            if (y % 4 == 1 && offset < 5) || (y % 4 == 2 && offset == 2) {
                [68, 62, 53]
            } else if y.is_multiple_of(4) && offset < 4 {
                [170, 157, 131]
            } else if n.is_multiple_of(8) {
                [199, 187, 157]
            } else {
                [229, 219, 186]
            }
        }
        SpruceLog | BirchLog => {
            let ring = x.abs_diff(8).max(y.abs_diff(7));
            let birch = block == BirchLog;
            match (birch, ring) {
                (true, 7..) => [214, 201, 165],
                (true, 2 | 5) => [185, 145, 87],
                (true, _) => [226, 193, 133],
                (false, 7..) => [81, 57, 39],
                (false, 1 | 4) => [122, 76, 45],
                _ => [167, 109, 61],
            }
        }
        MossyStoneBricks => {
            let patch = grain(23 + face, (x + n % 2) / 3, (y + n % 3) / 3);
            let joint = base[0] < 100;
            match (patch % 7, n % 5) {
                (0..=1, 0..=3) if joint => [55, 77, 43],
                (0..=1, 0..=2) => [84, 115, 58],
                (0..=1, _) => [117, 144, 74],
                (2, 0..=3) if joint => [88, 110, 54],
                _ => return base,
            }
        }
        CrackedStoneBricks => {
            let u = (x + face * 6) % 16;
            let crack = [4, 5, 5, 6, 5, 5, 6, 7, 8, 8, 9, 9, 8, 8, 7, 7][y as usize];
            if u == crack || (y <= 7 && u == 14 - y) || (y >= 9 && u == 16 - y) {
                [61, 60, 62]
            } else if u == crack + 1 && base[0] > 100 {
                [164, 158, 149]
            } else {
                return base;
            }
        }
        _ => unreachable!(),
    };
    super::finish(color, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaf_tint_retains_custom_shadows_highlights_and_cutouts() {
        for block in [SpruceLeaves, BirchLeaves] {
            let shades = [0, 32, 68, 125, 200, 255].map(|c| tint(Rgba([c, c, c, 255]), block)[1]);
            assert!(shades.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(shades[3] - shades[2] > 60);
            for alpha in [0, 96, 128, 255] {
                let base = Rgba([84, 119, 152, alpha]);
                assert_eq!(tint(base, block)[3], alpha);
                assert_eq!(tint(base, block), tint(base, block.placed()));
            }
        }
    }

    #[test]
    fn derived_faces_fit_between_pack_and_skins() {
        let mut slots = std::collections::BTreeSet::new();
        for &block in Block::ALL {
            for face in 0..3 {
                if let Some(i) = index(block, face) {
                    if face == 0 || !crate::terrain::plant(block) {
                        assert!(slots.insert(i), "colliding variant {block:?}");
                    }
                    assert_eq!(crate::terrain::face_tile(block, face), START + i);
                }
            }
        }
        assert_eq!(slots, (0..16).collect());
    }

    #[test]
    fn authored_variants_yield_to_custom_pack_faces() {
        let mut art = super::super::original();
        let reference = row(&art);
        let source = 17 * 3;
        let pos = (source % 16 * 16, source / 16 * 16);
        let custom = Rgba([93, 80, 7, 91]);
        art[pos] = custom;
        let changed = row(&art);
        for b in [SpruceLog, BirchLog] {
            let i = index(b, 0).unwrap() * 16;
            assert_eq!(changed[(i, 0)], tint(custom, b));
            assert_ne!(changed[(i, 0)], reference[(i, 0)]);
            assert_eq!(changed[(i + 16, 0)], reference[(i + 16, 0)]);
        }
    }
}
