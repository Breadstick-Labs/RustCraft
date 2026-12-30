//! Full-height flower cutouts double as slot sprites. Draw their smaller
//! counterparts separately to preserve narrow stems and gaps between petals.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 1826;
pub(crate) const TOP: u32 = super::pots::TOP + super::pots::HEIGHT;
pub(crate) const HEIGHT: u32 = 32;
const COUNT: u32 = 13;
static FLOWERS: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/flowers.png"), COUNT, 2);

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 2 * COUNT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn selector(meta: u8, potted: bool) -> u32 {
    FIRST + u32::from(meta) + if potted { COUNT } else { 0 }
}

pub(crate) fn source(meta: u8) -> u32 {
    // Follow the existing rose for warm blooms and the wither rose,
    // and the yellow flower for the rest.
    match meta {
        6 | 8..=10 | 12 => 38 * 3,
        _ => 37 * 3,
    }
}

pub(crate) fn pigment(meta: u8) -> [u8; 3] {
    // Launch 250 in variant order. Use the same blossoms for particles
    // and for the flat-color path when the icon page is unavailable.
    const BLOOMS: [u32; COUNT as usize] = [
        0xc283e7, 0xe8eee1, 0x25a4ed, 0x4a7bf5, 0xffc524, 0xe6f1da, 0xf88f1d, 0xe1ebe5, 0xf49cbc,
        0xe32924, 0xe7292c, 0xedf3ef, 0x3f3335,
    ];
    let [_, r, g, b] = BLOOMS[usize::from(meta)].to_be_bytes();
    [r, g, b]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for i in 0..COUNT {
        let tile = source(i as u8);
        let look = is_original_face(pack, tile / 3, tile % 3);
        for potted in [false, true] {
            let slot = selector(i as u8, potted) - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let mut pixel = FLOWERS.pixel(slot, x, y);
                    if pixel[3] == 0 {
                        continue;
                    }

                    if !look {
                        let tint = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(tint[3]) / (5 * 255))
                                as u8;
                        }
                    }
                    sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn crop(sheet: &RgbaImage, meta: u8, potted: bool) -> RgbaImage {
        let slot = index(selector(meta, potted)).unwrap();
        image::imageops::crop_imm(sheet, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
    }

    #[test]
    fn each_bloom_has_its_own_connected_silhouette() {
        assert_eq!(TOP, 1504);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 26), None);
        let [classic, repaint] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        assert_eq!(classic.dimensions(), (256, 32));
        for potted in [false, true] {
            let mut shapes = HashSet::new();
            for meta in 0..13 {
                let a = crop(&classic, meta, potted);
                let b = crop(&repaint, meta, potted);
                assert_ne!(a, b);
                assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
                let mask: Vec<_> = a.pixels().map(|p| p[3]).collect();
                assert!(shapes.insert(mask), "{meta} {potted}");
                let mut opaque = HashSet::new();
                let bottom = if potted { 10 } else { 15 };
                for (x, y, p) in a.enumerate_pixels() {
                    if p[3] == 0 {
                        continue;
                    }
                    assert_eq!(p[3], 255);
                    if potted {
                        assert!((3..13).contains(&x) && (1..11).contains(&y));
                        assert!(y < bottom || (6..10).contains(&x));
                    }
                    opaque.insert((x, y));
                }
                let mut pending = vec![(7, bottom)];
                assert!(opaque.contains(&pending[0]));
                while let Some((x, y)) = pending.pop() {
                    if opaque.remove(&(x, y)) {
                        pending.extend([
                            (x.saturating_sub(1), y),
                            (x + 1, y),
                            (x, y.saturating_sub(1)),
                            (x, y + 1),
                        ]);
                    }
                }
                assert!(opaque.is_empty(), "{meta} {potted} detached {opaque:?}");
            }
        }
    }

    #[test]
    fn custom_rose_tints_the_poppy_without_replacing_its_silhouette() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let tile = 38 * 3;
        for y in 0..16 {
            for x in 0..16 {
                pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([40, 150, 230, 255]);
            }
        }
        let after = sheet(&pack);
        for potted in [false, true] {
            let a = crop(&before, 9, potted);
            let b = crop(&after, 9, potted);
            assert_ne!(a, b);
            assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
            assert_eq!(crop(&before, 5, potted), crop(&after, 5, potted));
        }
    }
}
