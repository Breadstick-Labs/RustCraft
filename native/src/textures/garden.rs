//! Carrot fronds share the pack's wheat face. Slime shares its glass
//! highlights, keeping a visible green core even inside a clear pane.
use super::{Look, Rgba, RgbaImage, grain, storybook};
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
    b"....4.........5.",
    b"..3.3..4...4.32.",
    b"..221.31...121..",
    b"....10......10..",
];
const SHOOTS: &[&[u8; 16]] = &[
    b".....5.......4..",
    b"..44.3...5.4.35.",
    b".3.22..4.33.321.",
    b".22.13.3..312.3.",
    b"...2111....211..",
    b"....00......00..",
];
const LEAVES: &[&[u8; 16]] = &[
    b".....4...4......",
    b"..5.43..53...54.",
    b".42..3...24.434.",
    b".331.2.54.3.2.3.",
    b"4.2231.23.21121.",
    b"22.11231.3210.32",
    b"..12121..11212..",
    b"...101....0211..",
    b"...rr......rr...",
];
const RIPE: &[&[u8; 16]] = &[
    b".....54..4..5...",
    b".5..43..43..34..",
    b"43.4.3.4.24.31.4",
    b".332.1313.3.2213",
    b".12241.23.2111.2",
    b"3.21123.341031..",
    b".21121...12112.1",
    b"..0110....21102.",
    b"..8987....8987..",
    b".787767..788676.",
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
    let rim = x.min(15 - x).min(y.min(15 - y));
    // A soft, cloudy core seen through a clearer edge. Scattered
    // pockets catch the light without outlining a second square.
    let base = match (x, y, rim) {
        (2..=5, 0, _) | (0, 2..=3, _) => [154, 221, 132, 178],
        (_, 15, _) | (15, _, _) => [71, 148, 60, 151],
        (_, _, 0) => [106, 193, 91, 158],
        (3..=4, 2, _) | (2, 3, _) => [164, 227, 133, 152],
        (4, 3, _) | (5, 4, _) | (11, 10, _) => [142, 210, 114, 191],
        (2..=5, 11..=12, _) | (10..=12, 4, _) => [82, 157, 74, 147],
        (_, _, 1) => [90, 182, 80, 105],
        (_, _, 2) => [86, 171, 75, 126],
        (_, _, 3) => [96, 180, 82, 173],
        (4..=8, 4..=5, _) | (4, 6..=7, _) => [121, 197, 93, 194],
        (6..=11, 10..=11, _) | (10..=11, 7..=9, _) => [82, 164, 70, 189],
        _ => [103, 188, 81, 206],
    };
    let mut rgba = base;
    let cloud = grain(181 + face, x / 2, y / 2) % 23;
    let shift = cloud as i16 - 11 + (grain(181, x, y) % 7) as i16 - 3;
    for c in &mut rgba[..3] {
        *c = (*c as i16 + shift).clamp(0, 255) as u8;
    }
    rgba
}
pub(crate) fn row(pixels: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for index in 0..7 {
        let tile = source(FIRST + index);
        let face = tile % 3;
        let channel = tile / 3;
        let raw = |x, y| pixels[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
        let builtin = Look::ALL.into_iter().find(|look| {
            (0..256).all(|n| {
                let (x, y) = (n % 16, n / 16);
                let pixel = super::pixel(channel, face, x, y);
                raw(x, y)
                    == match look {
                        Look::Classic => pixel,
                        Look::Storybook => storybook::pixel(channel, face, x, y, pixel),
                    }
            })
        });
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
                match builtin {
                    Some(Look::Classic) => {}
                    Some(Look::Storybook) => color = storybook::pixel(channel, face, x, y, color),
                    None => {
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
    let [classic, story] = Look::ALL.map(|look| row(&look.terrain()));
    let cut = |sheet: &RgbaImage, i| image::imageops::crop_imm(sheet, 16 * i, 0, 16, 16).to_image();
    let mut last = 0;
    for i in 0..7u32 {
        let a = cut(&classic, i);
        let b = cut(&story, i);
        assert_ne!(a, b, "tile {i}");
        assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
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
