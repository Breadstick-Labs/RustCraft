//! Carrot fronds share the pack's wheat face. Slime shares its glass
//! highlights, keeping a visible green core even inside a clear pane.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, grain};
use rustcraft_voxel::Block;

const FIRST: u32 = 864;
pub(crate) const GEL: std::ops::RangeInclusive<u32> = 868..=870;

// Eight simulation ages share four drawings. Keep the plane at the
// height of the selected drawing even as the interaction box grows.
const STAGES: [usize; 8] = [0, 0, 1, 1, 2, 2, 2, 3];
const FRONDS: [&[&[u8; 16]]; 4] = [YOUNG, SHOOTS, LEAVES, RIPE];

pub(crate) fn carrot_top(age: u8) -> f32 {
    let rows = FRONDS[STAGES[usize::from(age)]];
    (rows.len() - 1) as f32 / 16.
}

pub(crate) fn selector(b: Block, face: u32) -> Option<u32> {
    if b == Block::SlimeBlock {
        return Some(FIRST + 4 + face);
    }
    Some(FIRST + STAGES[usize::from(b.carrot_age()?)] as u32)
}
pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..=870).contains(&tile).then(|| tile - FIRST)
}
pub(crate) fn source(tile: u32) -> u32 {
    if tile < FIRST + 4 {
        59 * 3
    } else {
        20 * 3 + tile - FIRST - 4
    }
}

const YOUNG: &[&[u8; 16]] = &[
    b"....4........5..",
    b"..4.3.4....343..",
    b"..32332...321...",
    b"...11......01...",
];
const SHOOTS: &[&[u8; 16]] = &[
    b".....5......5...",
    b"..45.32...4.3.4.",
    b".33.24.5.323233.",
    b"..2211.3..23113.",
    b"...11212..1221..",
    b"...10......01...",
];
const LEAVES: &[&[u8; 16]] = &[
    b"..4..4......5...",
    b".33.43.4.5..3.43",
    b"..2432.3.34.343.",
    b"4.131.33.3.221.4",
    b"23.22.31.2231.23",
    b".322223.3.21221.",
    b"..1121..32111...",
    b"...11....2111...",
    b"...rr......rr...",
];
const RIPE: &[&[u8; 16]] = &[
    b"..5..4.....5..4.",
    b".43.324...43.34.",
    b"423.433..4.3434.",
    b"3.2232.5.33222..",
    b".33121.4..222.43",
    b"..212.231.31333.",
    b".231123.222113..",
    b"..2211...12212..",
    b".89876....98776.",
    b".877766..887766.",
];
const GREEN: [u32; 10] = [
    0x193d1b, 0x345e1f, 0x45822c, 0x67a537, 0x8bc34d, 0xafdf5f, 0xbc521b, 0xdd6d17, 0xf89425,
    0xffb941,
];

fn leaves(stage: usize, x: u32, y: u32) -> [u8; 4] {
    let rows = FRONDS[stage];
    let Some(row) = (y as usize)
        .checked_sub(16 - rows.len())
        .and_then(|n| rows.get(n))
    else {
        return [0; 4];
    };
    let key = row[x as usize];
    if key == b'.' {
        return [0; 4];
    }
    // The first shoulders are still mostly buried. Reserve the bright
    // orange two-row band for a fully mature crop.
    if key == b'r' {
        return [131, 70, 32, 255];
    }
    let [_, r, g, b] = GREEN[usize::from(key - b'0')].to_be_bytes();
    [r, g, b, 255]
}
fn slime(face: u32, x: u32, y: u32) -> [u8; 4] {
    // A translucent skin with a few trapped bubbles. Leave enough
    // contrast in the middle to suggest depth on a flat inventory icon.
    let edge = x.min(15 - x).min(y.min(15 - y));
    let cloud = grain(181 + face, x / 3, y / 2) % 7;
    let mut pigment = match (x, y, edge) {
        (2..=4, 1, _) | (1, 2..=4, _) => [174, 235, 147, 171],
        (5, 2, _) | (2, 5, _) | (11, 9, _) => [165, 224, 134, 145],
        (3..=4, 11, _) | (10, 3, _) | (11..=12, 5, _) => [97, 178, 83, 151],
        (_, _, 0) if x == 15 || y == 15 => [98, 177, 84, 141],
        (_, _, 0) => [126, 203, 108, 151],
        (_, _, 1 | 2) => [126, 205, 108, 126],
        (_, _, 3) if cloud < 3 => [116, 202, 91, 142],
        (4..=7, 3..=5, _) | (3..=4, 6..=8, _) => [114, 196, 87, 164],
        (8..=12, 10..=12, _) | (10..=12, 6..=9, _) => [94, 180, 75, 173],
        _ => [106, 193, 84, 162],
    };
    let change = cloud as i16 * 3 - 9 + (grain(218 + face, x, y) % 5) as i16 - 2;
    for c in &mut pigment[..3] {
        *c = (i16::from(*c) + change) as u8;
    }
    pigment
}

pub(crate) fn row(pixels: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for index in 0..7 {
        let tile = source(FIRST + index);
        let face = tile % 3;
        let channel = tile / 3;
        let raw = |x, y| pixels[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
        let original = super::is_original_face(pixels, channel, face);
        for y in 0..16 {
            for x in 0..16 {
                let mut color = if index < 4 {
                    leaves(index as usize, x, y)
                } else {
                    slime(face, x, y)
                };
                if color[3] == 0 {
                    continue;
                }
                if !original {
                    // A pack may clear most of a field or pane. Preserve
                    // the growth masks and core, then mix the painted
                    // pigment according to the local coverage.
                    let p = raw(x, y);
                    let weight = u16::from(p[3]) / 2;
                    for k in 0..3 {
                        color[k] = ((u16::from(color[k]) * (255 - weight)
                            + u16::from(p[k]) * weight)
                            / 255) as u8;
                    }
                    if index >= 4 {
                        color[3] = color[3].max(p[3]);
                    }
                }
                out[(index * 16 + x, y)] = Rgba(color);
            }
        }
    }
    out
}

#[test]
fn growth_masks_and_slime_layers_follow_each_pack_face() {
    use crate::terrain::{face_tile, source_tile, tile_index};
    let [classic, repaint] =
        [crate::textures::original(), crate::textures::repainted()].map(|pack| row(&pack));
    let cut = |sheet: &RgbaImage, i| image::imageops::crop_imm(sheet, 16 * i, 0, 16, 16).to_image();
    let mut last = 0;
    for i in 0..7u32 {
        let a = cut(&classic, i);
        let b = cut(&repaint, i);
        assert_ne!(a, b, "tile {i}");
        // Painted glass may strengthen the slime surface. Carrots keep their silhouette.
        for (p, q) in a.pixels().zip(b.pixels()) {
            assert_eq!(p[3] > 0, q[3] > 0);
            if i < 4 {
                assert_eq!(p[3], q[3]);
            } else {
                assert!(q[3] >= p[3]);
            }
        }
        let coverage = a.pixels().filter(|p| p[3] > 0).count();
        if i < 4 {
            assert!(coverage > last && coverage < 16 * 10);
            last = coverage;
            let roots = a.pixels().any(|p| p[0] > p[1] && p[0] > 170);
            assert_eq!(roots, i == 3);
            let shoulders = a.pixels().filter(|p| p.0 == [131, 70, 32, 255]).count();
            assert_eq!(shoulders, if i == 2 { 4 } else { 0 });
        } else {
            assert_eq!(coverage, 256);
            assert!(a[(6, 6)][3] > a[(1, 5)][3]);
            assert!(a.pixels().all(|p| p[3] < 255));
        }
    }
    for (age, stage) in [0, 0, 1, 1, 2, 2, 2, 3].into_iter().enumerate() {
        let b = Block::carrots(age as u8);
        assert_eq!(tile_index(face_tile(b, 0)), FIRST + stage);
        assert_eq!(source_tile(b, 0), 177);
    }
    for face in 0..3 {
        assert_eq!(tile_index(face_tile(Block::SlimeBlock, face)), 868 + face);
        assert_eq!(source_tile(Block::SlimeBlock, face), 60 + face);
    }
    for tile in [177, 60, 61, 62] {
        let mut p = Look::Classic.terrain();
        for y in 0..16 {
            for x in 0..16 {
                p[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([211, 12, 236, 255]);
            }
        }
        let changed = row(&p);
        for i in 0..7 {
            assert_eq!(
                cut(&classic, i) != cut(&changed, i),
                tile == source(FIRST + i)
            );
        }
    }
}
