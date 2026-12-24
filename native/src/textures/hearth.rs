//! Four logs around a bed of broken charcoal. Both cold hearths share
//! the same model. Advance the two fuel and two flame strips in lockstep,
//! restarting at frame zero after twelve frames.
use super::{Look, Rgba, RgbaImage, builtin};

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

const FRAMES: u32 = 12;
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
    wood: [0x261b1b,0x432e22,0x65432b,0x836038,0x9f7642,0xb7894f,0xd9a560,0xebc47f,0xffde93],
    ash: [0x16131b,0x2c2830,0x47434a,0x676065],
    fire: [0x99251d,0xd84218,0xfb6613,0xff9411,0xffb820,0xffd849,0xffee88,0xfffbd1],
    soul: [0x113664,0x096285,0x008d9e,0x00b9c8,0x13dedc,0x5cf6ee,0x98fffa,0xe2ffff],
};

#[rustfmt::skip]
const STORY: Palette = Palette {
    wood: [0x29172c,0x492338,0x74373a,0x99503c,0xb56b41,0xd88b4c,0xf3aa63,0xffcf80,0xffedaf],
    ash: [0x170f21,0x332039,0x55405d,0x786184],
    fire: [0x98263d,0xca3339,0xf45132,0xff8432,0xffae39,0xffd758,0xffef91,0xffffe4],
    soul: [0x202563,0x2853a8,0x167bc6,0x069fd5,0x06d5d7,0x51f2ce,0xa0ffe6,0xf2fff3],
};

// World side UVs start at row 9 for the upper course, 13 for the lower.
// Two sawn faces at each height, with a nick and an off-center heart.
const CUTS: [&[u8; 16]; 7] = [
    b"0122100000012310",
    b"0277500000047820",
    b"0364200000025620",
    b"0112100000013100",
    b"0134100000023210",
    b"0267200000037620",
    b"0121100000012310",
];
const RIDGES: [&[u8; 16]; 7] = [
    b"3455543344455443",
    b"2322234401233332",
    b"1133322113332212",
    b"2111001111100111",
    b"2344332113344432",
    b"3122223333211222",
    b"1011001111000111",
];
const CURLS: [&[u8; 16]; 7] = [
    b"3444554443334554",
    b"2344432234443222",
    b"2122233332112232",
    b"1111110001111111",
    b"2333344444433332",
    b"3222221112233222",
    b"1110001111100111",
];

// The upper and lower rails use the same long split, rotated into
// world X or Z. Turn the second rail end to end to break the repeat.
fn grain(story: bool, mut u: usize, v: usize) -> usize {
    let across = if v >= 8 {
        u = 15 - u;
        15 - v
    } else {
        v
    };
    let top = if story {
        [
            b"3344444333444433",
            b"4555566555443554",
            b"2233444322223443",
            b"2211112221111122",
        ]
    } else {
        [
            b"3244333344443332",
            b"4555444323455554",
            b"3322233344322123",
            b"2111101222110111",
        ]
    };
    usize::from(top[across.clamp(1, 4) - 1][u] - b'0')
}

// Preserve the charcoal islands as they cool. Letters are fissures
// which brighten in succession, beginning near the back of the grate.
const BED: [&[u8; 6]; 6] = [
    b"12aa21", b"1b2132", b"bc21dd", b"32cce1", b"21f132", b"ff1221",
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
    fire[[0, 1, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0][phase as usize]]
}

// A three-quarter view. The far corners catch the light from the bowl.
// Alternate crowns keep the two items distinct even in monochrome.
const BONFIRE: [&[u8; 16]; 10] = [
    b".........c......",
    b"........dc......",
    b"......ccd.......",
    b"....c.ded..b....",
    b"....cdeffb.c....",
    b"...bdefgfecdb...",
    b"....cefgfedc....",
    b"...bdfghgffed...",
    b"..1cdeghhhgec1..",
    b".25bcefggfedb52.",
];
const WISP: [&[u8; 16]; 10] = [
    b"......c.........",
    b"......dc...b....",
    b".......ed..c....",
    b".....b.efc.dc...",
    b"....cd.cfedc....",
    b"....dec.dfec....",
    b"....cefcegfdc...",
    b"...bdfgffhged...",
    b"..1ceghhhggdc1..",
    b".25bdeggfedcb52.",
];
const STACK: [&[u8; 16]; 6] = [
    b"04554bdeeeb45540",
    b"232334cddc433232",
    b"1112112221232111",
    b".26721bccb12572.",
    b".17531100113661.",
    b"..0110....0110..",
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

// Each tongue bows as its tip rises. Roots stay on the coal bed while
// the three crests exchange height. A narrow fork marks the soul fire.
fn flame(x: i32, y: i32, frame: u32, soul: bool, story: bool) -> Option<usize> {
    const WAVE: [i32; 12] = [0, 1, 1, 2, 2, 1, 0, -1, -2, -2, -1, -1];
    let wave = |t: u32| WAVE[(t % FRAMES) as usize];
    let roots: [(i32, i32, u32); 3] = if soul {
        [(4, 5, 2), (8, 2, 6), (11, 4, 10)]
    } else {
        [(4, 5, 8), (8, 2, 0), (11, 6, 4)]
    };
    let mut heat = -1;
    for (root, tip, delay) in roots {
        let t = frame + delay;
        let depth = y - tip + wave(t);
        if depth < 0 {
            continue;
        }
        // Keep the foot narrow. The hottest part of each curling tongue
        // rolls up through the middle before the edges fade to red or blue.
        let phase = t + ((15 - y) / 2) as u32 + u32::from(story);
        let center = match y {
            14.. => root.clamp(6, 9),
            12.. => root.clamp(5, 10),
            8.. => root + wave(phase) / 2,
            _ => (root + wave(phase)).clamp(3, 12),
        };
        let radius = match depth {
            0..=1 => 0,
            2..=4 => 1,
            _ if y >= 14 => 1,
            _ if root == 8 && y >= 10 => 3,
            _ if soul || (root != 8 && y < 10) => 1,
            _ => 2,
        };
        let edge = radius - (center - x).abs();
        if edge >= 0 {
            let core = (depth + 3 * edge + y / 4 + wave(phase + 3)) / 4;
            heat = heat.max(1 + core + i32::from(story && edge > 0));
        }
    }
    (heat >= 0).then(|| heat.min(7) as usize)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for parent in [LOG, CUT, FIRE] {
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let p = if story { &STORY } else { &CLASSIC };
        for y in 0..16usize {
            for x in 0..16usize {
                let (u, v) = (x as u32, y as u32);
                let mut wash = [0; 3];
                if look.is_none() {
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
                    let bark = if story { &CURLS } else { &RIDGES };
                    let ridged = p.wood[usize::from(bark[row][x] - b'0')];
                    put(BARK, ridged);
                    put(ALONG_X, p.wood[grain(story, x, y)]);
                    put(ALONG_Z, p.wood[grain(story, y, x)]);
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
                        if let Some(heat) = flame(x as i32, y as i32, frame, soul, story) {
                            put(start + frame, ramp[heat]);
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
            let story = look == Look::Storybook;
            let art = sheet(&look.terrain());
            let p = if story { &STORY } else { &CLASSIC };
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
                                flame(x as i32, y as i32, frame + FRAMES, soul, story)
                                    .map(|i| ramp[i])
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
