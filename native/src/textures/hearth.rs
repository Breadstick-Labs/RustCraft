//! Four logs around a bed of broken charcoal. Both cold hearths share
//! the same model. Advance the two fuel and two flame strips in lockstep,
//! restarting at frame zero after twelve frames.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2377;
pub(crate) const TOP: u32 = 2080;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const BARK: u32 = FIRST + 2;
pub(crate) const END: u32 = FIRST + 3;
pub(crate) const ALONG_X: u32 = FIRST + 4;
pub(crate) const ALONG_Z: u32 = FIRST + 5;
pub(crate) const CHAR: u32 = FIRST + 6;
pub(crate) const INNER: u32 = FIRST + 7;
pub(crate) const HOT: u32 = FIRST + 8;
pub(crate) const SOUL_HOT: u32 = FIRST + 9;

use super::flames::{FRAMES, campfire};
pub(crate) const COALS: u32 = FIRST + 16;
pub(crate) const SOUL_COALS: u32 = COALS + FRAMES;
pub(crate) const FLAME: u32 = SOUL_COALS + FRAMES;
pub(crate) const SOUL_FLAME: u32 = FLAME + FRAMES;

pub(crate) fn index(tile: u32) -> Option<u32> {
    ((FIRST..=SOUL_HOT).contains(&tile) || (COALS..SOUL_FLAME + FRAMES).contains(&tile))
        .then(|| tile - FIRST)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    match id {
        4246 => Some(FIRST),
        4247 => Some(FIRST + 1),
        _ => None,
    }
}

const LOG: u32 = 17 * 3;
const CUT: u32 = LOG + 1;
const FIRE: u32 = 51 * 3;

pub(crate) fn source(_id: u16, face: u32) -> u32 {
    LOG + face.min(1)
}

struct Palette {
    wood: [u32; 9],
    ash: [u32; 4],
    fire: [u32; 8],
    soul: [u32; 8],
}

#[rustfmt::skip]
const CLASSIC: Palette = Palette {
    wood: [0x33241a,0x4f3928,0x654b32,0x825f37,0x9c7342,0xb78950,0xcd9b5a,0xe7bd7b,0xf6d599],
    ash: [0x1d1920,0x30292a,0x443936,0x695c55],
    fire: [0x99251d,0xd84218,0xfb6613,0xff9411,0xffb820,0xffd849,0xffee88,0xfffbd1],
    soul: [0x113664,0x096285,0x008d9e,0x00b9c8,0x13dedc,0x5cf6ee,0x98fffa,0xe2ffff],
};

// World side UVs start at row 9 for the upper course, 13 for the lower.
// Two sawn faces at each height, with a nick and an off-center heart.
const CUTS: [&[u8; 16]; 7] = [
    b"0221100000012220",
    b"0376400000047710",
    b"0355200000035420",
    b"0212100000012320",
    b"0243100000023410",
    b"0375200000036520",
    b"0131100000012200",
];
const RIDGES: [&[u8; 16]; 7] = [
    b"3445533344434333",
    b"2323323233344232",
    b"2232123112323243",
    b"1122110111102101",
    b"3333444433434533",
    b"2223322123212322",
    b"1211210111012211",
];

// The upper and lower rails use the same long split, rotated into
// world X or Z. Turn the second rail end to end to break the repeat.
fn grain(mut u: usize, v: usize) -> usize {
    let across = if v >= 8 {
        u = 15 - u;
        15 - v
    } else {
        v
    };
    let top = [
        b"3444333344344543",
        b"4545544343323434",
        b"3322233324322323",
        b"2332233222233322",
    ];
    usize::from(top[across.clamp(1, 4) - 1][u] - b'0')
}

// Preserve the charcoal islands as they cool. Letters are fissures
// which brighten in succession, beginning near the back of the grate.
const BED: [&[u8; 6]; 6] = [
    b"12aa21", b"bb21c2", b"b21cc1", b"21d12e", b"2dd3ee", b"f1221a",
];

fn fuel(p: &Palette, heat: Option<(&[u32; 8], u32)>, x: usize, y: usize) -> u32 {
    let mark = BED[(y + 1) % 6][(x + 1) % 6];
    if mark.is_ascii_digit() {
        return p.ash[usize::from(mark - b'0')];
    }
    let Some((fire, frame)) = heat else {
        return p.ash[0];
    };
    let phase = (frame + 2 * u32::from(mark - b'a')) % FRAMES;
    fire[[0, 1, 2, 3, 3, 5, 6, 4, 3, 2, 1, 0][phase as usize]]
}

// A three-quarter view. The far corners catch the light from the bowl.
// Alternate crowns keep the two items distinct even in monochrome.
const BONFIRE: [&[u8; 16]; 10] = [
    b".......b........",
    b".......bc.......",
    b".....a..cb......",
    b".....b..dc..b...",
    b"....cd.ccc.bb...",
    b"....cfcdef.b....",
    b"...beffegfecc...",
    b"...cbffgheded...",
    b"..2ceghhggeec2..",
    b".24bdfghhgedb42.",
];
const WISP: [&[u8; 16]; 10] = [
    b"..........a.....",
    b".........bb.....",
    b"....b....c......",
    b"...bb...cc......",
    b"....c..dde..a...",
    b"....cd.efeb.b...",
    b"...cdecffebdc...",
    b"...cdefgffedc...",
    b"..2deggghgfec2..",
    b".24cefhhgffeb42.",
];
const STACK: [&[u8; 16]; 6] = [
    b"13443cdefec34431",
    b"233344aba3443332",
    b"112221bcdb122211",
    b".26731c12e13662.",
    b".16521011012471.",
    b"..121......121..",
];

fn portrait(x: usize, y: usize, soul: bool) -> u8 {
    if y >= 10 {
        STACK[y - 10][x]
    } else if soul {
        WISP[y][x]
    } else {
        BONFIRE[y][x]
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for parent in [LOG, CUT, FIRE] {
        let look = is_original_face(pack, parent / 3, parent % 3);

        let p = &CLASSIC;
        for y in 0..16usize {
            for x in 0..16usize {
                let (u, v) = (x as u32, y as u32);
                let mut wash = [0; 3];
                if !look {
                    let shade = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    let base = super::pixel(parent / 3, parent % 3, u, v);
                    for c in 0..3 {
                        wash[c] = (i32::from(shade[c]) - i32::from(base[c])) * i32::from(shade[3])
                            / (5 * 255);
                    }
                }
                let mut put = |tile: u32, color: u32| {
                    let slot = tile - FIRST;
                    let [_, r, g, b] = color.to_be_bytes();
                    let mut rgba = [r, g, b, 255];
                    for c in 0..3 {
                        rgba[c] = (i32::from(rgba[c]) + wash[c]).clamp(0, 255) as u8;
                    }
                    sheet[(slot % 16 * 16 + u, slot / 16 * 16 + v)] = Rgba(rgba);
                };
                let row = y.saturating_sub(9);
                if parent == CUT {
                    put(END, p.wood[usize::from(CUTS[row][x] - b'0')]);
                    continue;
                }
                if parent == LOG {
                    let bark = &RIDGES;
                    let ridged = p.wood[usize::from(bark[row][x] - b'0')];
                    put(BARK, ridged);
                    put(ALONG_X, p.wood[grain(x, y)]);
                    put(ALONG_Z, p.wood[grain(y, x)]);
                    put(CHAR, fuel(p, None, x, y));
                    let scorched = (5..11).contains(&x);
                    let inner = if scorched {
                        fuel(p, None, x, y)
                    } else {
                        ridged
                    };
                    put(INNER, inner);
                    for (tile, ramp) in [(HOT, &p.fire), (SOUL_HOT, &p.soul)] {
                        let ember = if scorched {
                            fuel(p, Some((ramp, 1)), x, y)
                        } else {
                            ridged
                        };
                        put(tile, ember);
                    }
                }
                for (soul, ramp, start, base) in [
                    (false, &p.fire, FLAME, COALS),
                    (true, &p.soul, SOUL_FLAME, SOUL_COALS),
                ] {
                    let mark = portrait(x, y, soul);
                    let tile = FIRST + u32::from(soul);
                    if parent == LOG {
                        if mark.is_ascii_digit() {
                            put(tile, p.wood[usize::from(mark - b'0')]);
                        }
                        continue;
                    }
                    if mark.is_ascii_lowercase() {
                        put(tile, ramp[usize::from(mark - b'a')]);
                    }
                    for frame in 0..FRAMES {
                        put(base + frame, fuel(p, Some((ramp, frame)), x, y));
                        if let Some(color) = campfire(u, v, frame, soul) {
                            put(start + frame, color);
                        }
                    }
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(sheet: &RgbaImage, tile: u32, x: u32, y: u32) -> [u8; 4] {
        let slot = index(tile).unwrap();
        sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0
    }

    #[test]
    fn world_crops_keep_pale_ends_and_charred_centers() {
        assert_eq!(icon(4245), None);
        assert_eq!(icon(4246), Some(FIRST));
        assert_eq!(icon(4247), Some(FIRST + 1));
        assert_eq!(icon(4248), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(SOUL_HOT + 1), None);
        assert_eq!(index(FIRST + HEIGHT), None);
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, HEIGHT));
            for start in [1, 11] {
                for v in [10, 14] {
                    let heart = sample(&art, END, start + 1, v);
                    assert!(heart[0] > 200 && heart[1] > 145);
                    assert!(sample(&art, END, start, v)[0] < heart[0]);
                }
            }
            for x in 0..16 {
                for y in 9..16 {
                    assert_eq!(sample(&art, ALONG_X, x, y), sample(&art, ALONG_Z, y, x));
                    let cold = if (5..11).contains(&x) { CHAR } else { BARK };
                    assert_eq!(sample(&art, INNER, x, y), sample(&art, cold, x, y));
                }
            }
            for tile in [FIRST, FIRST + 1] {
                let [r, _, b, a] = sample(&art, tile, 8, 7);
                assert_eq!(a, 255);
                assert_eq!(r > b, tile == FIRST);
                assert_eq!(sample(&art, tile, 0, 0), [0; 4]);
            }
        }
    }

    #[test]
    fn a_pack_can_stain_the_bark_without_recoloring_the_flame() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let parent = source(4247, 0);
        let (x, y) = (7, 11);
        pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)] = Rgba([0, 255, 255, 255]);
        let after = sheet(&pack);
        assert_ne!(sample(&before, BARK, x, y), sample(&after, BARK, x, y));
        for tile in [END, COALS, SOUL_COALS, FLAME, SOUL_FLAME] {
            assert_eq!(sample(&before, tile, x, y), sample(&after, tile, x, y));
        }
    }

    #[test]
    fn fire_returns_to_the_first_frame_and_stays_on_the_coals() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let p = &CLASSIC;
            let mut seen = std::collections::HashSet::new();
            for start in [FLAME, SOUL_FLAME, COALS, SOUL_COALS] {
                let soul = matches!(start, SOUL_COALS | SOUL_FLAME);
                let ramp = if soul { &p.soul } else { &p.fire };
                for frame in 0..FRAMES {
                    let mut pixels = Vec::new();
                    for y in 0..16 {
                        for x in 0..16 {
                            let rgba = sample(&art, start + frame, x, y);
                            let reset = if start >= FLAME {
                                if y == 15 {
                                    assert_eq!(rgba[3] > 0, (5..11).contains(&x));
                                }
                                campfire(x, y, frame + FRAMES, soul)
                            } else {
                                Some(fuel(
                                    p,
                                    Some((ramp, frame + FRAMES)),
                                    x as usize,
                                    y as usize,
                                ))
                            };
                            let expected = reset.map_or([0; 4], |color| {
                                let [_, r, g, b] = color.to_be_bytes();
                                [r, g, b, 255]
                            });
                            assert_eq!(rgba, expected);
                            pixels.push(rgba);
                        }
                    }
                    assert!(
                        seen.insert(pixels),
                        "{look:?} repeated frame {frame} at {start}"
                    );
                }
            }
        }
    }
}
