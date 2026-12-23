//! Wax is only two texels across. Keep the lip at the top of each
//! projected crop, even on a short stub or a candle raised onto a cake.
use super::{Look, Rgba, RgbaImage, builtin};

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
    [0x75432a, 0xb06f38, 0xd89a51, 0xf1c278, 0xffe1a2, 0xfff5cf], // undyed
    [0x666578, 0x9795a8, 0xbabcca, 0xe1e5eb, 0xf5f5f9, 0xffffff], // white
    [0x772e24, 0xaa4023, 0xd75c1f, 0xf48222, 0xffae45, 0xffdb88], // orange
    [0x631e5e, 0x902078, 0xb6339e, 0xd851bd, 0xf47dda, 0xffb0ec], // magenta
    [0x234564, 0x2e6a91, 0x3199c4, 0x4cbde8, 0x85dcf6, 0xbaf5ff], // light blue
    [0x804124, 0xbc6c16, 0xe09c0c, 0xfbc82b, 0xffe759, 0xfff6ac], // yellow
    [0x395423, 0x54791e, 0x73a521, 0x91ce32, 0xb6e952, 0xe1ff99], // lime
    [0x873753, 0xb04d71, 0xdc7296, 0xf89aba, 0xffbfd2, 0xffe1e8], // pink
    [0x212531, 0x343842, 0x444d5a, 0x596474, 0x768493, 0x9da9b4], // gray
    [0x49444c, 0x6b6367, 0x8c8586, 0xadaaa5, 0xcaccc6, 0xe8e9df], // light gray
    [0x14314c, 0x145064, 0x126d7b, 0x159393, 0x3cbbbb, 0x86e4d5], // cyan
    [0x321951, 0x4e2375, 0x6c30a1, 0x924bc5, 0xb06ddd, 0xd99cfa], // purple
    [0x15204a, 0x242e6c, 0x2c4198, 0x405cc1, 0x6284ea, 0x9ab8ff], // blue
    [0x391f24, 0x532d27, 0x70402b, 0x915c38, 0xb17c4b, 0xd8a66e], // brown
    [0x223623, 0x314922, 0x456326, 0x59822e, 0x7da044, 0xaaca6e], // green
    [0x59192a, 0x841d29, 0xad262a, 0xd53a32, 0xf15c46, 0xff9077], // red
    [0x0d0b17, 0x191723, 0x242233, 0x363448, 0x525370, 0x807d93], // black
];

#[rustfmt::skip]
const STORYBOOK: [Ramp; 17] = [
    [0x753f44, 0xaf6650, 0xd78e60, 0xf2bb7b, 0xffd99b, 0xffefc7],
    [0x685778, 0x988caa, 0xbab5d0, 0xe1deef, 0xf9f0ef, 0xfffcec],
    [0x822540, 0xb53837, 0xde5032, 0xff7b35, 0xffa956, 0xffda98],
    [0x521e60, 0x831f80, 0xbd3298, 0xe44ab0, 0xfb7ecb, 0xffbada],
    [0x32417d, 0x3c68a4, 0x409ad3, 0x54c7ed, 0x92e6f8, 0xc6fff2],
    [0x8d3543, 0xbe5328, 0xed9223, 0xffc62c, 0xffe760, 0xfff6b2],
    [0x2d4639, 0x427538, 0x68a732, 0x99d532, 0xcbeb60, 0xebff9b],
    [0x82345e, 0xaf4476, 0xe06c99, 0xff96b2, 0xffbcc4, 0xffe2d9],
    [0x292238, 0x3b344e, 0x4f4965, 0x605f7d, 0x83819c, 0xada9c1],
    [0x50405a, 0x716078, 0x928398, 0xb2a8b2, 0xd7c9c6, 0xf0e5d6],
    [0x24294f, 0x234969, 0x176e89, 0x129e9d, 0x47ccbc, 0x9eefd7],
    [0x331748, 0x54207c, 0x7c32ab, 0x9d4ecc, 0xbd77e5, 0xe9a5f3],
    [0x211947, 0x302465, 0x393b9e, 0x4659c7, 0x6d83ed, 0xa4baff],
    [0x3c1f32, 0x5c2b36, 0x803f32, 0xa35d3e, 0xbf8051, 0xe4ac70],
    [0x223139, 0x284534, 0x366537, 0x588d3a, 0x84af4d, 0xbdd377],
    [0x5c1638, 0x861a38, 0xb82039, 0xe53639, 0xfc634a, 0xff9e70],
    [0x100919, 0x1d1228, 0x291e39, 0x3e3252, 0x5c5178, 0x8b809d],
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
    b"....wa..",
    b"...wa...",
    b".45ww43.",
    b"05412430",
    b"04555420",
    b"03443530",
    b"02432520",
    b"03433220",
    b"03433220",
    b"03433220",
    b"03333220",
    b"02333210",
    b"01222110",
    b".001100.",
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

fn side(x: u32, y: u32, height: u32, story: bool) -> usize {
    // Every two adjacent columns get both a highlight and a half-tone.
    // Repeating the body eight rows higher keeps cake and floor UVs in sync.
    let high = x % 2 == 1;
    let depth = height.saturating_sub(8 - y % 8);
    match (depth, high) {
        (_, _) if y % 8 == 7 => 1 + usize::from(high),
        (0, true) => 5,
        (0, false) => 4,
        (1, true) => 4,
        (2, true) if story || x % 4 == 3 => 4,
        (_, true) => 3,
        (1, false) if story => 3,
        _ => 2,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for face in 0..=1 {
        let parent = source(CANDLE, face);
        let look = builtin(pack, parent / 3, face);
        let story = look == Some(Look::Storybook);
        let colors = if story { &STORYBOOK } else { &WAX };
        let wick = if story { 0x301538 } else { 0x28181e };
        let fire = if story {
            [0xeb4243, 0xff8243, 0xffd45b, 0xfffbd5]
        } else {
            [0xe4541f, 0xff9821, 0xffd640, 0xfff7ac]
        };
        for y in 0..16 {
            for x in 0..16 {
                // Custom torch edits affect the corresponding face of every dye.
                let mut adjust = [0; 3];
                if look.is_none() {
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
                        put(
                            selector(id, 0, h).unwrap(),
                            wax[side(x, y, u32::from(h), story)],
                        );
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
    fn each_projected_crop_keeps_its_drip_and_foot_in_both_looks() {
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
                if look == Look::Classic {
                    assert_eq!(&sample(7, 10).0[..3], &pigment(id));
                }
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
