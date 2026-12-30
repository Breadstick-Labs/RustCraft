//! Wax is only two texels across. Keep the lip at the top of each
//! projected crop, even on a short stub or a candle raised onto a cake.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2185;
pub(crate) const TOP: u32 = 1888;
pub(crate) const HEIGHT: u32 = 96;
const CANDLE: u16 = 4200;
const STRIDE: u32 = 5;
pub(crate) const WICK: u32 = FIRST + STRIDE * WAX.len() as u32;
pub(crate) const FLAME: u32 = WICK + 1;
pub(crate) const FLAME_CUTOUT: u32 = FLAME + 1;

type Ramp = [u32; 6];

// Edge, foot, shadow, body, drip and rim. Keep cream beeswax warmer
// than white wax. The darkest sticks still catch light along the lip.
#[rustfmt::skip]
const WAX: [Ramp; 17] = [
    [0x87583a, 0xb98756, 0xd9ac70, 0xeccb8b, 0xf6d89b, 0xffe9b7], // undyed
    [0x69655e, 0xa1a3a2, 0xc9cbc7, 0xe9eae6, 0xf5f6ef, 0xfffff8], // white
    [0x903807, 0xb74b0a, 0xd4600a, 0xef7713, 0xf68920, 0xffa83b], // orange
    [0x692154, 0x8b246e, 0xa82b90, 0xcf40ac, 0xdd52bc, 0xe76ed3], // magenta
    [0x195174, 0x1f7295, 0x2387b0, 0x40b5dc, 0x56bfe5, 0x82d5f0], // light blue
    [0x935918, 0xb47c1c, 0xd69f1c, 0xf0c532, 0xf6d348, 0xffe177], // yellow
    [0x416318, 0x55811b, 0x6fa41d, 0x88c62a, 0x9dd441, 0xb0e460], // lime
    [0x873956, 0xac4d70, 0xd87698, 0xf394b4, 0xfba7bf, 0xffbfd1], // pink
    [0x292e31, 0x353d40, 0x454c50, 0x596165, 0x666f73, 0x828a8b], // gray
    [0x504f4a, 0x6f6f68, 0x8b8c83, 0xa6a69e, 0xb2b4ab, 0xc5c6be], // light gray
    [0x0e4046, 0x13585c, 0x117676, 0x119090, 0x22a4a4, 0x44beb9], // cyan
    [0x431e5b, 0x552479, 0x702798, 0x893cb7, 0x974bc5, 0xab65cf], // purple
    [0x1a285c, 0x213378, 0x2f4498, 0x4051b7, 0x5066c6, 0x6a7ed6], // blue
    [0x3f2319, 0x583320, 0x744727, 0x945f39, 0xa06c47, 0xb88459], // brown
    [0x303c18, 0x3c521b, 0x49631b, 0x5b8026, 0x6d9233, 0x87a848], // green
    [0x631d21, 0x881f24, 0xaa2727, 0xc7332d, 0xd33b33, 0xe4503e], // red
    [0x11121b, 0x191b27, 0x202231, 0x282839, 0x343645, 0x545765], // black
];

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..=FLAME_CUTOUT).contains(&tile).then(|| tile - FIRST)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    let dye = id.checked_sub(CANDLE)?;
    WAX.get(usize::from(dye))?;
    Some(FIRST + STRIDE * u32::from(dye))
}

pub(crate) fn selector(id: u16, face: u32, height: u8) -> Option<u32> {
    let offset = match height {
        3 => 1,
        5 => 2,
        6 => 3,
        _ => return None,
    };
    Some(icon(id)? + if face == 0 { offset } else { 4 })
}

pub(crate) fn source(_id: u16, face: u32) -> u32 {
    50 * 3 + face.min(1)
}

fn rgb(color: u32) -> [u8; 3] {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b]
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    rgb(WAX[usize::from(id - CANDLE)][3])
}

// A bent thread, a shallow pool and two uneven trails of cooled wax.
const PORTRAIT: [&[u8; 8]; 16] = [
    b"........",
    b"....a...",
    b"...w....",
    b"..5w543.",
    b".4533540",
    b"04555430",
    b"03434520",
    b"03433520",
    b"03433220",
    b"03333320",
    b"03333220",
    b"02333220",
    b"02332220",
    b"01222210",
    b".011110.",
    b"........",
];

const SPARK: [&[u8; 10]; 16] = [
    b"......0...",
    b".....10...",
    b".....10...",
    b"....210...",
    b"....210...",
    b"...2210...",
    b"...22110..",
    b"..122210..",
    b"..1222210.",
    b".12232210.",
    b".122332210",
    b"0122333210",
    b"0123333210",
    b".12333321.",
    b"..123321..",
    b"...1001...",
];

fn side(x: u32, y: u32, height: u32) -> usize {
    // Every two adjacent columns get both a highlight and a half-tone.
    // Repeating the body eight rows higher keeps cake and floor UVs in sync.
    let high = x % 2 == 1;
    let depth = height.saturating_sub(8 - y % 8);
    match (depth, high) {
        (_, _) if y % 8 == 7 => 2,
        (0, true) => 5,
        (0, false) => 4,
        (1, true) => 4,
        (2, true) if x % 4 == 3 => 4,
        (_, true) | (1, false) => 3,
        _ => 2,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for face in 0..=1 {
        let parent = source(CANDLE, face);
        let look = is_original_face(pack, parent / 3, face);

        let colors = &WAX;
        let wick = 0x302731;
        let fire = [0xe96816, 0xffa11a, 0xffdf59, 0xfff5a1];
        for y in 0..16 {
            for x in 0..16 {
                // Custom torch edits affect the corresponding face of every dye.
                let mut adjust = [0; 3];
                if !look {
                    let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(parent / 3, face, x, y);
                    for c in 0..3 {
                        adjust[c] = (i32::from(tint[c]) - i32::from(base[c])) * i32::from(tint[3])
                            / (5 * 255);
                    }
                }
                let mut put = |tile: u32, color: u32| {
                    let slot = tile - FIRST;
                    let mut ink = rgb(color);
                    for c in 0..3 {
                        ink[c] = (i32::from(ink[c]) + adjust[c]).clamp(0, 255) as u8;
                    }
                    let [r, g, b] = ink;
                    art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                };
                if face == 0 {
                    put(WICK, wick);
                } else {
                    put(FLAME, fire[2 + ((x + y) % 2) as usize]);
                    if (3..13).contains(&x) {
                        let mark = SPARK[y as usize][x as usize - 3];
                        if mark != b'.' {
                            put(FLAME_CUTOUT, fire[usize::from(mark - b'0')]);
                        }
                    }
                }
                for (i, wax) in colors.iter().enumerate() {
                    let id = CANDLE + i as u16;
                    if face == 1 {
                        let shine = match (x % 2, y % 2) {
                            (1, 1) => 5,
                            (0, 0) => 3,
                            _ => 4,
                        };
                        put(selector(id, 1, 6).unwrap(), wax[shine]);
                        continue;
                    }
                    for h in [3, 5, 6] {
                        put(selector(id, 0, h).unwrap(), wax[side(x, y, u32::from(h))]);
                    }
                    if (4..12).contains(&x) {
                        let ink = match PORTRAIT[y as usize][x as usize - 4] {
                            b'.' => continue,
                            b'w' => wick,
                            b'a' => 0xa47254,
                            mark => wax[usize::from(mark - b'0')],
                        };
                        put(icon(id).unwrap(), ink);
                    }
                }
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn at(art: &RgbaImage, tile: u32, x: u32, y: u32) -> Rgba<u8> {
        let slot = index(tile).unwrap();
        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
    }

    #[test]
    fn wax_has_three_lengths_one_cap_and_a_portable_icon() {
        for id in [92, 4199, 4217, u16::MAX] {
            assert_eq!(selector(id, 0, 6), None);
            assert_eq!(icon(id), None);
        }
        assert_eq!(selector(CANDLE, 0, 4), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FLAME_CUTOUT + 1), None);
        let mut slots = HashSet::from([WICK, FLAME, FLAME_CUTOUT]);
        for id in 4200..=4216 {
            assert!(slots.insert(icon(id).unwrap()));
            let cap = selector(id, 1, 6).unwrap();
            assert!(slots.insert(cap));
            for h in [3, 5, 6] {
                assert!(slots.insert(selector(id, 0, h).unwrap()));
                assert_eq!(selector(id, 1, h), Some(cap));
                assert_eq!(selector(id, 2, h), Some(cap));
            }
        }
        assert_eq!(slots.len(), 88);
        assert!(slots.iter().all(|&t| index(t).unwrap() < HEIGHT));
    }

    #[test]
    fn each_projected_crop_keeps_its_drip_and_foot() {
        // Broad color targets in launch order, independent of either palette.
        let dyes = [
            0xeec47c, 0xe6e6e6, 0xf57e21, 0xe04aba, 0x55c4e6, 0xffc926, 0x97d136, 0xfb9ab8,
            0x5f6073, 0xb0aba8, 0x139799, 0x944cc5, 0x455ac8, 0x9b583d, 0x588535, 0xdd3733,
            0x38324b,
        ];
        let mut portraits = HashSet::new();
        let mut bodies = HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, HEIGHT));
            for id in 4200..=4216 {
                let icon = icon(id).unwrap();
                let sample = |x, y| at(&art, icon, x, y);
                assert_eq!(sample(7, 3), at(&art, WICK, 7, 3));
                assert_eq!(sample(8, 0)[3], 0);
                assert_eq!(sample(12, 8)[3], 0);
                let body = sample(7, 10);
                assert!(portraits.insert(body));
                for (channel, expected) in rgb(dyes[usize::from(id - 4200)]).into_iter().enumerate()
                {
                    assert!(
                        body[channel].abs_diff(expected) < 24,
                        "{look:?} candle {id}"
                    );
                }
                assert_eq!(&sample(7, 10).0[..3], &pigment(id));
                for h in [3, 5, 6] {
                    let tile = selector(id, 0, h).unwrap();
                    let top = 16 - u32::from(h);
                    assert_eq!(at(&art, tile, 7, top), sample(6, 3));
                    assert_eq!(at(&art, tile, 7, top + 1), sample(5, 5));
                    for x in 5..=10 {
                        let px = |y| at(&art, tile, x, y);
                        assert!(px(top)[0] > px(15)[0]);
                        assert_eq!(px(top)[3], 255);
                        if h == 6 {
                            for y in top..16 {
                                assert_eq!(px(y), px(y - 8));
                            }
                        }
                    }
                    assert!(bodies.insert((h, at(&art, tile, 7, top), at(&art, tile, 8, top))));
                }
            }
            assert_eq!(at(&art, FLAME_CUTOUT, 0, 15)[3], 0);
            assert!(at(&art, FLAME_CUTOUT, 8, 13)[1] > 235);
            assert!(at(&art, FLAME, 8, 9)[1] > 200);
        }
    }

    #[test]
    fn custom_torch_top_tints_only_the_cap_and_flame() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let parent = source(CANDLE, 1);
        let pos = (parent % 16 * 16 + 7, parent / 16 * 16 + 7);
        pack[pos] = Rgba([0, 0, 255, 255]);
        let after = sheet(&pack);
        let changed = |t| at(&after, t, 7, 7) != at(&before, t, 7, 7);
        for id in 4200..=4216 {
            assert!(changed(selector(id, 1, 6).unwrap()));
            assert!(!changed(selector(id, 0, 6).unwrap()));
            assert!(!changed(icon(id).unwrap()));
        }
        assert!(!changed(WICK));
        assert!(changed(FLAME));
        assert!(changed(FLAME_CUTOUT));
        pack[pos][3] = 0;
        assert_eq!(sheet(&pack), before);
    }
}
