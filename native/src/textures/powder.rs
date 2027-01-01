//! Loose snow. A few shallow, blue-shadowed pits and short glints break
//! up the white surface. The same drift fills a cauldron below its rim.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face};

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
    b"4444345555545434",
    b"2543345554543443",
    b"4545443455544521",
    b"5542314444444210",
    b"5453212434344444",
    b"5444225444444444",
    b"5554444554445445",
    b"5544343554445544",
    b"5545444554344454",
    b"5544554555443455",
    b"5544544455433355",
    b"3445543554543444",
    b"3343445454434333",
    b"4344233555533333",
    b"4443344555442333",
    b"4444345555554434",
];

const CREST: [&[u8; 16]; 16] = [
    b"5544543343455435",
    b"5455533344444434",
    b"5555434444433334",
    b"5555444444443344",
    b"4454444445542334",
    b"4445444331423444",
    b"4554433442115544",
    b"4554442444045554",
    b"5554545344555554",
    b"5422455434455545",
    b"5215455433444445",
    b"4444444433344333",
    b"4343444334343433",
    b"3323334433333433",
    b"5333443443344344",
    b"5334444333444435",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for (face, rows) in [&SIDE, &CREST].into_iter().enumerate() {
        let face = face as u32;
        let parent = source(face);
        let look = is_original_face(pack, 80, face);
        let colors = &[0xbedaef, 0xd3e7f1, 0xdfeef8, 0xecf5fa, 0xf5fafc, 0xfdffff];
        let tile = Tile { colors, rows };
        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = tile.solid(x, y);
                if !look {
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
    fn powder_keeps_a_light_opaque_surface_and_a_distinct_crest() {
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
