//! Original reef drawings. Inventory and terrain share the same body plan.
//! Each porous rock surface repeats at both edges of its sixteen-pixel tile.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::{Coral, CoralForm};

mod branches;
mod relief;

pub(crate) const FIRST: u32 = 1440;
pub(crate) const HEIGHT: u32 = 48;
const COUNT: u32 = 40;

// In species order, six values for the shadow, body and growing edge.
const PIGMENT: [[u32; 6]; 10] = [
    [0x193174, 0x1e42a3, 0x2956cc, 0x3966e5, 0x608dff, 0x99ceff],
    [0x7e295f, 0xab3b76, 0xd35391, 0xe973a3, 0xfa99c4, 0xffcbdc],
    [0x58125f, 0x75177e, 0x9b1a9f, 0xb52ab8, 0xdd4dd2, 0xf699eb],
    [0x681220, 0x8f1925, 0xb31b27, 0xd72c34, 0xf64a3e, 0xffa168],
    [0x8a5718, 0xb8871b, 0xd4b42e, 0xead545, 0xf8e966, 0xfff7ad],
    [0x4d4c55, 0x65636b, 0x79797f, 0x939299, 0xaba9a9, 0xd7cfc6],
    [0x51494c, 0x685f62, 0x817574, 0x968a86, 0xb3a49e, 0xd7cec2],
    [0x48444d, 0x645f67, 0x78747c, 0x8c8a8b, 0xb2aba7, 0xdbd4c6],
    [0x51494a, 0x655e5d, 0x807470, 0x998c85, 0xb2a89f, 0xded5c9],
    [0x504d46, 0x69655c, 0x827c72, 0x979083, 0xb5ada2, 0xdbd6c5],
];

pub(crate) fn palette(meta: u8) -> [[u8; 3]; 7] {
    let mut ink = [[0; 3]; 7];
    for (i, v) in PIGMENT[usize::from(meta)].iter().enumerate() {
        let [_, r, g, b] = v.to_be_bytes();
        ink[i + 1] = [r, g, b];
    }
    ink
}

pub(crate) fn shape(meta: u8, fan: bool) -> &'static [&'static [u8; 14]] {
    branches::SHAPES[usize::from(meta % 5) + 5 * usize::from(fan)]
}

pub(crate) fn selector(c: Coral) -> u32 {
    let group = match c.form() {
        CoralForm::Plant => 0,
        CoralForm::Cube => 1,
        CoralForm::Fan if c.support() == Some([0, -1, 0]) => 2,
        CoralForm::Fan => 3,
    };
    FIRST + group * 10 + u32::from(c.variant())
}

pub(crate) const fn index(tile: u32) -> Option<u32> {
    if tile >= FIRST && tile < FIRST + COUNT {
        Some(tile - FIRST)
    } else {
        None
    }
}

/// Contributing face for a pack preview. The alpha mask always comes
/// from the new drawing, even if a pack has an entirely opaque shrub.
pub(crate) fn source(tile: u32) -> u32 {
    let i = index(tile).unwrap();
    let dead = i % 10 >= 5;
    3 * match (i / 10, dead) {
        (1, false) => 1,
        (1, true) => 4,
        (_, true) => 32,
        (0, false) => 38,
        _ => 31,
    }
}

fn rank(i: u32, x: u32, y: u32) -> Option<usize> {
    let group = i / 10;
    if group == 1 {
        let value = relief::FACES[(i % 5) as usize][y as usize][x as usize];
        return Some(usize::from(value - b'0'));
    }
    if !(1..=14).contains(&x) {
        return None;
    }
    let mask = shape((i % 10) as u8, group >= 2);
    let row = if group == 0 {
        y.checked_sub(2)?
    } else {
        y * 10 / 16
    };
    let column = if group == 3 { 14 - x } else { x - 1 };
    let key = mask[row as usize][column as usize];
    (b'1'..=b'6')
        .contains(&key)
        .then(|| usize::from(key - b'0'))
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    let mut looks = [None; 384];
    for i in 0..COUNT {
        let src = source(FIRST + i);
        let id = src / 3;
        let look = *looks[src as usize].get_or_insert_with(|| is_original_face(pack, id, 0));
        let variant = (i % 10) as u8;
        let mut shades = palette(variant);
        if i / 10 == 1 {
            // Continuous rock faces need softer relief than the isolated
            // branches. Keep the six ranks, centered on the body pigment.
            let body = shades[if matches!(variant, 2 | 3) { 3 } else { 4 }];
            for shade in &mut shades[1..] {
                for (channel, base) in shade.iter_mut().zip(body) {
                    *channel = channel.midpoint(channel.midpoint(base));
                }
            }
        }
        for y in 0..16 {
            for x in 0..16 {
                let Some(value) = rank(i, x, y) else { continue };
                let [r, g, b] = shades[value];
                let color = [r, g, b, 255];
                let pixel = match look {
                    true => color,
                    false => {
                        let old = pack[(src % 16 * 16 + x, src / 16 * 16 + y)].0;
                        let blend = |base: u8, tint: u8| {
                            ((7 * u16::from(base) + u16::from(tint)) / 8) as u8
                        };
                        [blend(r, old[0]), blend(g, old[1]), blend(b, old[2]), 255]
                    }
                };
                out[(i % 16 * 16 + x, i / 16 * 16 + y)] = Rgba(pixel);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain, textures::Art};
    use rustcraft_voxel::Block;
    use std::collections::BTreeSet;

    #[test]
    fn reef_every_surface_uses_the_runtime_rows_and_keeps_its_mask_across_packs() {
        let mut sheets = BTreeSet::new();
        let mut baseline = None;
        let mut selectors = BTreeSet::new();
        for b in Block::ALL.iter().copied() {
            for face in 0..3 {
                let selected = terrain::tile_index(terrain::face_tile(b, face));
                if let Some(c) = b.coral() {
                    assert_eq!(selected, selector(c));
                    assert_eq!(source(selected), terrain::source_tile(b, face));
                    selectors.insert(selected);
                } else {
                    assert!(index(selected).is_none(), "{b:?}");
                }
            }
        }
        assert_eq!(selectors.len(), 40);
        for art in Look::ALL
            .into_iter()
            .map(Art::builtin)
            .chain([16, 245].map(|level| {
                let mut art = Art::default();
                for px in art.terrain.pixels_mut() {
                    px.0 = [level, level, level, 255];
                }
                art
            }))
        {
            let drawing = sheet(&art.terrain);
            assert_eq!(drawing.dimensions(), (256, 48));
            let mask: Vec<_> = drawing.pixels().map(|p| p[3]).collect();
            assert_eq!(baseline.get_or_insert_with(|| mask.clone()), &mask);
            let mut images = BTreeSet::new();
            for i in 0..40 {
                let mut pixels = Vec::new();
                for y in 0..16 {
                    for x in 0..16 {
                        pixels.push(drawing[(16 * (i % 16) + x, 16 * (i / 16) + y)].0);
                    }
                }
                let solid = pixels.iter().filter(|p| p[3] != 0).count();
                if (10..20).contains(&i) {
                    assert_eq!(solid, 256);
                } else {
                    assert!((35..200).contains(&solid), "{i} {solid}");
                }
                assert!(images.insert(pixels), "duplicate reef tile {i}");
            }
            assert!(sheets.insert(drawing.into_raw()));
        }
        assert_eq!(sheets.len(), Look::ALL.len() + 2);
    }
}
