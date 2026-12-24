//! Loose snow. A few shallow, blue-shadowed pits and short glints break
//! up the white surface. The same drift fills a cauldron below its rim.
use super::{Look, Rgba, RgbaImage, Tile, builtin};

pub(crate) const FIRST: u32 = 2105;
pub(crate) const TOP: u32 = 1808;
pub(crate) const HEIGHT: u32 = 16;
pub(crate) const PIGMENT: [u8; 3] = [228, 239, 248];

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    (id == 4178).then_some(FIRST + u32::from(face == 1))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < 2)
}

pub(crate) fn source(face: u32) -> u32 {
    3 * 80 + u32::from(face == 1)
}

const SIDE: [&[u8; 16]; 16] = [
    b"4455443444445544",
    b"4544433445554444",
    b"4433344454433334",
    b"4332434443332444",
    b"3445443332334543",
    b"4444333213344334",
    b"4433444455444344",
    b"3334544444433343",
    b"4434444323334444",
    b"4443223444444544",
    b"3321034445544443",
    b"3444544334443333",
    b"4454443344321344",
    b"4443344544445444",
    b"3334444443334433",
    b"3444433344443334",
];

const CREST: [&[u8; 16]; 16] = [
    b"4443334445544344",
    b"3444544444343344",
    b"4344443443344443",
    b"4433344432345434",
    b"4421344445444344",
    b"3445443344434444",
    b"4344432443444443",
    b"4443444544443344",
    b"4445544443432244",
    b"3434444334345443",
    b"3344334444444443",
    b"4444233444554344",
    b"4543444544443344",
    b"4443444443210443",
    b"3434444334455444",
    b"4444433444443444",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for (face, rows) in [&SIDE, &CREST].into_iter().enumerate() {
        let face = face as u32;
        let parent = source(face);
        let look = builtin(pack, 80, face);
        let colors = if look == Some(Look::Storybook) {
            &[0x929ac5, 0xabbbdb, 0xc6d6e7, 0xe0e8ed, 0xf5f6ee, 0xfffdea]
        } else {
            &[0xa2c2de, 0xb3d1e7, 0xc8e0ee, 0xdcedf7, 0xeaf5fc, 0xfcffff]
        };
        let tile = Tile { colors, rows };
        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = tile.solid(x, y);
                if look.is_none() {
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(80, face, x, y);
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(base[c]);
                        rgb[c] = (i32::from(rgb[c]) + delta * i32::from(wash[3]) / (4 * 255))
                            .clamp(0, 255) as u8;
                    }
                }
                let [r, g, b] = rgb;
                art[(face * 16 + x, y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powder_keeps_a_light_opaque_surface_and_a_distinct_crest_in_both_packs() {
        assert_eq!(selector(80, 0), None);
        assert_eq!(selector(4178, 2), Some(FIRST));
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 2), None);
        let mut faces = std::collections::HashSet::new();
        for look in Look::ALL {
            let pack = look.terrain();
            let art = sheet(&pack);
            for side in 0..2 {
                let colors = (0..256)
                    .map(|i| art[(16 * side + i % 16, i / 16)].0)
                    .collect::<Vec<_>>();
                assert_eq!(
                    colors
                        .iter()
                        .collect::<std::collections::HashSet<_>>()
                        .len(),
                    6
                );
                assert!(colors.iter().all(|c| c[3] == 255));
                assert!(colors.iter().filter(|c| c[1] >= 225).count() > 222);
                assert!(faces.insert(colors));
                let mut custom = pack.clone();
                let parent = source(side);
                custom[(parent % 16 * 16, parent / 16 * 16)] = Rgba([10, 91, 90, 255]);
                let tinted = sheet(&custom);
                assert_ne!(tinted[(16 * side, 0)], art[(16 * side, 0)]);
                assert_eq!(tinted[(16 * (1 - side), 0)], art[(16 * (1 - side), 0)]);
            }
        }
    }
}
