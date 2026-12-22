//! Original reef drawings. Inventory and terrain share the same body plan.
//! Each porous rock surface repeats at both edges of its sixteen-pixel tile.
use super::{Look, Rgba, RgbaImage, builtin, grain, storybook};
use rustcraft_voxel::{Coral, CoralForm};

mod branches;

pub(crate) const FIRST: u32 = 1440;
pub(crate) const HEIGHT: u32 = 48;
const COUNT: u32 = 40;

// In species order, six values for the shadow, body and growing edge.
const PIGMENT: [[u32; 6]; 10] = [
    [0x12245f, 0x1f378e, 0x274cb8, 0x385fe5, 0x5687ff, 0x93c7ff],
    [0x671e54, 0x943069, 0xbb4386, 0xdf5e9f, 0xf78fc1, 0xffc5da],
    [0x4b104f, 0x701576, 0x901b94, 0xb327b7, 0xd849d5, 0xf38fe7],
    [0x580f25, 0x89152c, 0xb31f33, 0xd83138, 0xf75048, 0xff9273],
    [0x754519, 0xa77619, 0xcfa521, 0xe3ca3c, 0xf8e761, 0xfff3a0],
    [0x39373c, 0x514f57, 0x6c6970, 0x858389, 0xa6a5aa, 0xcac9c9],
    [0x413b3d, 0x595152, 0x74696a, 0x908383, 0xb1a4a1, 0xd3c7c2],
    [0x3b353e, 0x544f55, 0x70696f, 0x8b8387, 0xaba5a6, 0xd4cdce],
    [0x403736, 0x5a504d, 0x746865, 0x90857e, 0xafa49f, 0xd7c9c1],
    [0x413d35, 0x5b564f, 0x736f64, 0x8f897e, 0xafa99d, 0xd6d0c2],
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

// The tubes have sockets, the brain a winding ridge, and the bubble
// a chain of rounded lobes. Fire and horn form channels and scales.
fn relief(species: u32, x: u32, y: u32) -> usize {
    let noise = grain(0x133 + species, x, y);
    let columns = (x + 4 * (y / 4 % 2)) % 8;
    let wave = [0, 1, 1, 2, 2, 1, 1, 0, 0, -1, -2, -2, -1, -1, -1, 0];
    let row = y as i32;
    let ridge = (x as i32 + wave[y as usize]).rem_euclid(8);
    let level = match species {
        0 => {
            let a = columns % 4;
            let b = (y + 2 * (columns / 4)) % 4;
            match (a, b) {
                (1 | 2, 1 | 2) => 1 + i32::from(noise & 3 != 0),
                (1 | 2, 0) | (0, 1) => 5,
                (3, _) | (_, 3) => 3,
                _ => 4,
            }
        }
        1 => {
            let winding = (row + wave[x as usize] + if x / 8 == 0 { 1 } else { -1 }).rem_euclid(8);
            match winding {
                0 | 1 => 2,
                2 => 3,
                3 | 4 => 5,
                5 => 4,
                _ => 3,
            }
        }
        2 => {
            let dx = (2 * columns as i32 - 7).abs();
            let dy = (2 * (row % 8) - 7).abs();
            let d = dx * dx + dy * dy;
            if d <= 10 && columns < 4 {
                6
            } else if d <= 28 {
                4
            } else if d <= 50 {
                3
            } else {
                2
            }
        }
        3 => {
            let side = (ridge + row).rem_euclid(5);
            match (ridge, side) {
                (2 | 6, _) => 5,
                (3 | 7, _) => 2,
                (_, 1) => 4,
                _ => 3,
            }
        }
        _ => {
            let lip = (row + (columns as i32 - 3).abs() / 2).rem_euclid(4);
            [5, 4, 3, 2][lip as usize]
        }
    };
    let grain = match noise % 10 {
        0..=1 => -1,
        2..=3 => 1,
        _ => 0,
    };
    (level + grain).clamp(1, 6) as usize
}

fn rank(i: u32, x: u32, y: u32) -> Option<usize> {
    let group = i / 10;
    if group == 1 {
        return Some(relief(i % 5, x, y));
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
        let look = *looks[src as usize].get_or_insert_with(|| builtin(pack, id, 0));
        let variant = (i % 10) as u8;
        let mut shades = palette(variant);
        if i / 10 == 1 {
            // Continuous rock faces need softer relief than the isolated
            // branches. Keep the six ranks, centered on the body pigment.
            let body = shades[if matches!(variant, 2 | 3) { 3 } else { 4 }];
            for shade in &mut shades[1..] {
                for (channel, base) in shade.iter_mut().zip(body) {
                    *channel = channel.midpoint(base);
                }
            }
        }
        for y in 0..16 {
            for x in 0..16 {
                let Some(value) = rank(i, x, y) else { continue };
                let [r, g, b] = shades[value];
                let color = [r, g, b, 255];
                let pixel = match look {
                    Some(Look::Classic) => color,
                    Some(Look::Storybook) => storybook::pixel(id, 0, x, y, color),
                    None => {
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
        assert_eq!(sheets.len(), 4);
    }
}
