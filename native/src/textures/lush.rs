//! Derive the undergrowth atlas once per pack, using the same indices
//! for terrain, held meshes and all inventory projections.
use super::{Look, Rgba, RgbaImage, grain, storybook};
use rustcraft_voxel::Block;

mod brush;

const FIRST: u32 = 896;
pub(crate) const HEIGHT: u32 = 64;
const COUNT: u32 = 64;
pub(crate) const FRINGE: u32 = FIRST + 9;
pub(crate) const ROOT: u32 = FIRST + 17;
pub(crate) const PETALS: u32 = FIRST + 21;
pub(crate) const CALYX: u32 = FIRST + 22;
pub(crate) const SHOOT: u32 = FIRST + 47;
pub(crate) const PAD: u32 = FIRST + 48;
pub(crate) const SMALL: u32 = FIRST + 52;
pub(crate) const RIM: u32 = FIRST + 56;
pub(crate) const BRACT: u32 = FIRST + 60;
pub(crate) const SPORE: u32 = FIRST + 61;

pub(crate) const fn index(tile: u32) -> Option<u32> {
    if tile >= FIRST && tile < FIRST + COUNT {
        Some(tile - FIRST)
    } else {
        None
    }
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    use Block::*;
    let n = face.min(2) as usize;
    let turn = || u32::from(b.plant_turn().unwrap());
    FIRST
        + match b.garden().unwrap().base {
            RootedDirt => 0,
            CoarseDirt => 1,
            Podzol => [2, 3, 6][n],
            DirtPath => [4, 5, 6][n],
            MossBlock | MossCarpet => 7,
            PaleMossBlock => 8,
            PaleMossCarpet if b == PaleMossFringe => 10,
            PaleMossCarpet => 8,
            PaleHangingMoss => 11 + u32::from(b == PaleHangingMossPlant),
            Azalea => [13, 14, 17][n],
            FloweringAzalea => [15, 16, 17][n],
            AzaleaLeaves => 18,
            FloweringAzaleaLeaves => 19,
            HangingRoots => 20,
            SporeBlossom => [21, 22, 22][n],
            Bush => 23,
            LeafLitter => 24 + 4 * u32::from(b.litter_count().unwrap() - 1) + turn(),
            CaveVines => 40 + u32::from(b.cave_age().is_none()) + 2 * u32::from(b.berries()),
            SmallDripleaf => [45 + u32::from(b.small_upper()), 52 + turn(), 52 + turn()][n],
            BigDripleaf if matches!(b.tilt(), Some(rustcraft_voxel::Tilt::Stem)) => 44,
            BigDripleaf => [60, 48 + turn(), 48 + turn()][n],
            _ => unreachable!(),
        }
}

// The source is the editable face that contributes the palette. Keep
// the cutout geometry even for packs that supply opaque replacements.
pub(crate) fn source(tile: u32) -> u32 {
    match index(tile).unwrap() {
        0..=2 | 4 | 6 => 3 * 3,
        3 | 5 | 7..=10 | 24..=39 => 2 * 3 + 1,
        17 | 20 => 17 * 3,
        21 | 61..=63 => 38 * 3,
        13..=19 | 22 | 48..=55 => 18 * 3,
        11 | 12 | 40..=43 => 106 * 3,
        _ => 31 * 3,
    }
}

pub(crate) fn sheet(pixels: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    // Many masks share a source. Compare each pack tile at most once.
    let mut looks = [None; 384];
    for i in 0..COUNT {
        let tile = source(i + FIRST);
        let (id, face) = (tile / 3, tile % 3);
        let raw = |x, y| pixels[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
        let look = *looks[tile as usize].get_or_insert_with(|| {
            Look::ALL.into_iter().find(|look| {
                (0..256).all(|n| {
                    let (x, y) = (n % 16, n / 16);
                    let pixel = super::pixel(id, face, x, y);
                    raw(x, y)
                        == match look {
                            Look::Classic => pixel,
                            Look::Storybook => storybook::pixel(id, face, x, y, pixel),
                        }
                })
            })
        });
        for y in 0..16 {
            for x in 0..16 {
                let Some(rgb) = brush::paint(i, x, y) else {
                    continue;
                };
                let [_, r, g, b] = rgb.to_be_bytes();
                let mut ink = [r, g, b, 255];
                match look {
                    Some(Look::Classic) => {}
                    Some(Look::Storybook) => ink = storybook::pixel(id, face, x, y, ink),
                    None => {
                        let p = raw(x, y);
                        let a = u16::from(p[3]) / 2;
                        for k in 0..3 {
                            ink[k] =
                                ((u16::from(ink[k]) * (255 - a) + u16::from(p[k]) * a) / 255) as u8;
                        }
                    }
                }
                out.put_pixel((i % 16) * 16 + x, (i / 16) * 16 + y, Rgba(ink));
            }
        }
    }
    out
}
