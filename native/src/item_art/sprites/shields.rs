//! Sample the same ordered cloth masks used by the loom. The metal rim,
//! bottom point and dark cutout stay on the original shield sprite.
use super::{Stack, light, origin, shade, sheet};
use crate::{terrain::FLEECE, textures::pennants::masks};

pub(crate) fn painted_shield(stack: Stack) -> Option<image::RgbaImage> {
    let dyes = masks::colors(stack.shield_banner()?);
    let [ox, oy] = origin(stack);
    let source = sheet();
    let mut icon = image::RgbaImage::from_fn(16, 16, |x, y| source[(ox + x, oy + y)]);
    for y in 0..12usize {
        let inset = y.saturating_sub(8);
        for x in inset..10 - inset {
            let u = (16 * x + 8) / 10;
            let v = (32 * y + 16) / 12;
            let cloth = FLEECE[usize::from(dyes[16 * v + u])];
            let [r, g, b] = if x == 9 - inset || y == 11 {
                shade(cloth, 187)
            } else if y == 0 || x == inset {
                light(cloth, 42)
            } else if x >= 6 {
                shade(cloth, 222)
            } else {
                cloth
            };
            icon[(x as u32 + 3, y as u32 + 2)] = image::Rgba([r, g, b, 255]);
        }
    }
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{CraftGrid, life::combat::SHIELD, stations};

    fn shield(flag: Stack) -> Stack {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(SHIELD));
        grid.slots[1] = Some(flag);
        grid.result(false).unwrap()
    }

    #[test]
    fn all_loom_motifs_remain_distinct_inside_the_ordinary_metal_rim() {
        let plain = Stack::one(SHIELD);
        assert!(painted_shield(plain).is_none());
        let [ox, oy] = origin(plain);
        let mut designs = std::collections::BTreeSet::new();
        for pattern in (1u8..=32).chain(35..=44) {
            let stencil = pattern
                .checked_sub(35u8)
                .map(|i| Stack::one(stations::STENCILS[usize::from(i)].0));
            let flag =
                stations::weave([Stack::one(4257), Stack::dye(0).unwrap()], pattern, stencil)
                    .unwrap();
            let painted = shield(flag);
            let icon = painted_shield(painted).unwrap();
            assert_eq!(crate::item_art::painted_armor(painted), Some(icon.clone()));
            for (x, y, pixel) in icon.enumerate_pixels() {
                let original = sheet()[(ox + x, oy + y)];
                assert_eq!(pixel[3], original[3]);
                if !(3..13).contains(&x) || !(2..14).contains(&y) {
                    assert_eq!(*pixel, original);
                }
            }
            assert!(designs.insert(icon.into_raw()), "motif {pattern}");
        }
        assert_eq!(designs.len(), 42);
    }

    #[test]
    fn an_outpost_shield_displays_the_same_dyes_on_the_ground_as_in_the_inventory() {
        let painted = shield(Stack::ominous_banner());
        let portrait = painted_shield(painted).unwrap();
        let mut mesh = Vec::new();
        crate::avatars::miniature(&mut mesh, [0.; 3], 0., painted);
        assert!(!mesh.is_empty() && mesh.len().is_multiple_of(12));
        assert!(mesh.iter().all(|v| v.tile == u32::MAX));
        for [red, green, blue, alpha] in portrait.pixels().map(|p| p.0) {
            if alpha != 0 {
                let rgb = [red, green, blue].map(|n| f32::from(n) / 255.);
                assert!(mesh.iter().any(|v| v.color == rgb));
            }
        }
    }
}
