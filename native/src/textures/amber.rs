//! Resin masonry, fractured stone, froglights and smoke glass.
use super::{Look, Rgba, RgbaImage, brick_mortar, builtin};

pub(crate) const FIRST: u32 = 2281;
pub(crate) const TOP: u32 = 1984;
pub(crate) const HEIGHT: u32 = 32;

// Side, end and underside for each finish. Three transposed light faces
// follow the regular tiles and track edits to the corresponding side.
const PARENTS: [u32; 9] = [45, 89, 45, 49, 89, 89, 89, 1, 20];
const HORIZONTAL: u32 = 3 * PARENTS.len() as u32;
pub(crate) const TINTED: std::ops::Range<u32> = FIRST + 24..FIRST + 27;

fn finish(id: u16) -> Option<usize> {
    Some(match id {
        4217 => 0,
        4218 => 1,
        4219..=4222 => 2,
        4223 => 3,
        4224 => 4,
        4225 => 5,
        4228 => 6,
        4226 => 7,
        4227 => 8,
        _ => return None,
    })
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST)
        .filter(|&slot| slot < HORIZONTAL + 3)
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    let kind = finish(id)? as u32;
    let slot = if (4..=6).contains(&kind) && face >= 3 {
        HORIZONTAL + kind - 4
    } else {
        3 * kind + face.min(2)
    };
    Some(FIRST + slot)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let kind = finish(id).unwrap();
    let face = if (4..=6).contains(&kind) && face >= 3 {
        0
    } else {
        face.min(2)
    };
    PARENTS[kind] * 3 + face
}

// Mean side color in Classic.
pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [
        [194, 89, 24],
        [220, 112, 31],
        [193, 92, 26],
        [56, 31, 87],
        [246, 213, 130],
        [230, 195, 224],
        [168, 224, 171],
        [88, 94, 91],
        [48, 43, 59],
    ][finish(id).unwrap()]
}

fn palette(kind: usize, story: bool) -> [u32; 8] {
    match (kind, story) {
        (0..=2, false) => [
            0x742a12, 0x9a3814, 0xb94b13, 0xd45b13, 0xe9731c, 0xf48b25, 0xffa73c, 0xffcb64,
        ],
        (0..=2, true) => [
            0x692033, 0x912d26, 0xb84022, 0xcf5220, 0xe86a21, 0xfb8930, 0xffaf48, 0xffde89,
        ],
        (3, false) => [
            0x100d20, 0x1b142f, 0x281c42, 0x392553, 0x57258a, 0x8f39dc, 0xc260ff, 0xe694ff,
        ],
        (3, true) => [
            0x100d24, 0x201436, 0x301d4c, 0x452866, 0x6c2ba8, 0x9d38df, 0xe061ff, 0xffb1f4,
        ],
        (4, false) => [
            0xcb852d, 0xe6a53f, 0xf5c957, 0xffdf79, 0xffeb98, 0xfff2b8, 0xffface, 0xfffeea,
        ],
        (4, true) => [
            0xbf6124, 0xea8c30, 0xf8b944, 0xffd766, 0xffe88c, 0xfff4b0, 0xfffbcd, 0xffffed,
        ],
        (5, false) => [
            0x9969a1, 0xbb8cbd, 0xdaa6d3, 0xe7c0e4, 0xf6d6ed, 0xffe4f2, 0xffeff9, 0xfffaff,
        ],
        (5, true) => [
            0x8258ab, 0xb182ca, 0xd195db, 0xe9afe5, 0xffc9e9, 0xffddf0, 0xffedf2, 0xfffcf8,
        ],
        (6, false) => [
            0x3c9160, 0x64b675, 0x8ed790, 0xa5e9aa, 0xbff2bc, 0xd6f9cf, 0xe4ffde, 0xf5ffef,
        ],
        (6, true) => [
            0x1b7968, 0x48af87, 0x66d993, 0x8fe9aa, 0xaff8b6, 0xcffdc8, 0xe5ffda, 0xf8fff1,
        ],
        (7, false) => [
            0x191b26, 0x2a2c37, 0x3b3e48, 0x50535a, 0x255352, 0x797e69, 0xadb098, 0xdad8b8,
        ],
        (7, true) => [
            0x161526, 0x2d293e, 0x433e55, 0x575570, 0x20706f, 0x77857a, 0xbdc2a5, 0xf9e7bb,
        ],
        (_, false) => [0x201c2a, 0x312c3e, 0x494056, 0x62576f, 0x968aa3, 0, 0, 0],
        (_, true) => [0x231931, 0x362643, 0x514064, 0x79628e, 0xb599c4, 0, 0, 0],
    }
}

// Three amber notches sunk into a forked bough. The lip catches light
// along the cut, leaving a dark channel around the inlay.
const BOUGH: [&[u8; 16]; 16] = [
    b"2222222222222222",
    b"2555555444555552",
    b"2511111111111452",
    b"2513443113443152",
    b"2513512332153152",
    b"2413000110003142",
    b"2413066106603142",
    b"2413211001123142",
    b"2513410660143152",
    b"2513531001343152",
    b"2513345115433152",
    b"2513335115333152",
    b"2413344114433142",
    b"2411111111111142",
    b"2444444555444442",
    b"2222222222222222",
];

// Irregular pools of hardened sap with a light rim inside each pocket.
const SAP: [&[u8; 16]; 16] = [
    b"4332112444331124",
    b"5224555543225555",
    b"5225766542257654",
    b"4225544322245533",
    b"3254433215533322",
    b"3255432577652244",
    b"3223224555443356",
    b"2555223444322576",
    b"5775422223222544",
    b"4444325566255433",
    b"3322325775465432",
    b"2255524544343245",
    b"2576533433222236",
    b"4544333222555544",
    b"4332255532576543",
    b"5442256542444355",
];

// A split follows the dark planes of the rock and beads up in two places.
const RIFT: [&[u8; 16]; 16] = [
    b"1122211100115421",
    b"2211100012314511",
    b"3110332233100412",
    b"1001233555422233",
    b"0144456434543311",
    b"4554412201455444",
    b"4215511000112245",
    b"2116722331121101",
    b"1014211100244001",
    b"3110011034456432",
    b"3321122443216511",
    b"1123445211104510",
    b"0422651100334621",
    b"5544511232212724",
    b"3420111222111413",
    b"1100332110004511",
];

fn relief(kind: usize, face: u32, x: u32, y: u32, story: bool) -> usize {
    if kind == 2 {
        let u = x + 4 * (y / 4);
        let brick = ((u / 8) % 2 + y / 4 + face) % 3;
        if brick_mortar(x, y) {
            return usize::from((u + 3 * face) % 8 > 1);
        }
        let glaze = (u + brick * 2) % 8 < if story { 5 } else { 3 };
        return match (u % 8, y % 4) {
            (1, 1..=2) | (_, 1) => 5 + usize::from(glaze),
            (7, _) | (_, 3) => 2 + usize::from(brick == 0),
            _ => 3 + usize::from(brick != 1) + usize::from(glaze),
        };
    }
    let shade = if kind == 0 {
        BOUGH[y as usize][x as usize]
    } else {
        let tile = if kind == 1 { SAP } else { RIFT };
        tile[((y + 5 * face) % 16) as usize][((x + 7 * face) % 16) as usize]
    } - b'0';
    let lifted = match kind {
        0 => (3..=6).contains(&shade) && (x + y + 4 * face) % 9 < if story { 5 } else { 2 },
        _ => story && (4..=6).contains(&shade),
    };
    usize::from(shade) + usize::from(lifted)
}

fn light(x: u32, y: u32, face: u32, kind: usize, story: bool) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if face != 0 {
        // Rounded ends with an uneven pearl ring around the hot center.
        let radius = (7 - u) * (7 - u) + (7 - v) * (7 - v);
        let lip = (x + 2 * y + 4 * face + kind as u32) % 13;
        return match radius {
            0..=13 => 7,
            14..=29 => 5 + usize::from(lip < if story { 9 } else { 5 }),
            30..=42 => 6,
            43..=57 => 3 + usize::from(lip < 6),
            58..=74 => 2,
            _ => 1,
        };
    }
    // Tapered streaks run parallel to the long axis. A distinct sequence
    // in each color keeps adjacent lamps from repeating the same highlights.
    let tip = [0, 2, 4, 3, 1, 5, 3, 2, 4, 4, 1, 2, 5, 3, 1, 0][(x as usize + kind * 3) % 16];
    let depth = v + tip;
    let band = match depth {
        0..=2 => 1,
        3..=4 => 2,
        5..=6 => 4,
        7..=9 => 5,
        _ => 6,
    };
    match u {
        0 => usize::from(v > 2),
        1 => band.min(3),
        _ => band + usize::from(if story { tip >= 3 } else { tip == 5 }),
    }
}

fn braces(x: u32, y: u32, face: u32, story: bool) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let slate = 1 + usize::from(!(x / 4 + y / 2 + face).is_multiple_of(3));
    if face != 0 {
        return match (u, v) {
            (0..=2, 0..=2) => {
                if u == 1 && v == 1 {
                    7
                } else {
                    5
                }
            }
            (3, 0..=2) | (0..=2, 3) => 4,
            _ => match u.min(v) {
                3 => 0,
                4 => 3,
                _ => slate,
            },
        };
    }
    match (u, v) {
        (0..=1, _) | (2..=3, 2..=4) | (4, 3) => match (u, v) {
            (_, 3) if story => 7,
            (0, _) | (_, 4) => 5,
            (_, 2) | (1, 0) => 7,
            _ => 6,
        },
        (2..=4, 5) | (2, 6..=7) => 4,
        (3, 6..=7) | (_, 0) => 0,
        (_, 1) | (_, 6) if u >= 4 => 3,
        _ => slate,
    }
}

fn glass(x: u32, y: u32, face: u32, story: bool) -> (usize, u8) {
    let border = x.min(15 - x).min(y.min(15 - y));
    let sum = x + y;
    let reflection = 7 + face;
    match border {
        0 => (1 + usize::from((x + y + face) % 11 < 4), 215),
        1 if (x + y + face) % 12 < 4 => (3, 165),
        2.. if sum == reflection || sum == reflection + 14 => (4, 164),
        3.. if sum == reflection + 2 || (story && sum == reflection + 12) => (3, 142),
        _ => (0, 104),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (kind, parent) in PARENTS.into_iter().enumerate() {
        for face in 0..3 {
            let slot = 3 * kind as u32 + face;
            let look = builtin(pack, parent, face);
            let story = look == Some(Look::Storybook);
            let colors = palette(kind, story);
            for y in 0..16 {
                for x in 0..16 {
                    let (shade, alpha) = match kind {
                        0..=3 => (relief(kind, face, x, y, story), 255),
                        4..=6 => (light(x, y, face, kind, story), 255),
                        7 => (braces(x, y, face, story), 255),
                        _ => glass(x, y, face, story),
                    };
                    let [_, r, g, b] = colors[shade].to_be_bytes();
                    let mut pixel = Rgba([r, g, b, alpha]);
                    if look.is_none() {
                        let tile = parent * 3 + face;
                        let chip = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        let base = super::pixel(parent, face, x, y);
                        for c in 0..3 {
                            let delta = (i32::from(chip[c]) - i32::from(base[c]))
                                * i32::from(chip[3])
                                / (4 * 255);
                            pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                        }
                    }
                    sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
                    if (4..=6).contains(&kind) && face == 0 {
                        let horizontal = HORIZONTAL + kind as u32 - 4;
                        sheet[(horizontal % 16 * 16 + y, horizontal / 16 * 16 + x)] = pixel;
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

    fn texel(art: &RgbaImage, slot: u32, x: u32, y: u32) -> Rgba<u8> {
        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
    }

    #[test]
    fn only_resin_profiles_share_slots() {
        assert_eq!(selector(4216, 0), None);
        assert_eq!(selector(4229, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 30), None);
        for (id, start, parent) in [
            (4217, 0, 45),
            (4218, 3, 89),
            (4219, 6, 45),
            (4220, 6, 45),
            (4221, 6, 45),
            (4222, 6, 45),
            (4223, 9, 49),
            (4224, 12, 89),
            (4225, 15, 89),
            (4226, 21, 1),
            (4227, 24, 20),
            (4228, 18, 89),
        ] {
            for face in 0..3 {
                assert_eq!(selector(id, face).and_then(index), Some(start + face));
                assert_eq!(source(id, face), 3 * parent + face);
            }
            if start == 6 {
                assert_eq!(pigment(id), pigment(4222));
            }
        }
        for (id, slot) in [(4224, 27), (4225, 28), (4228, 29)] {
            for face in 3..=4 {
                assert_eq!(selector(id, face).and_then(index), Some(slot));
                assert_eq!(source(id, face), source(id, 0));
            }
        }
    }

    #[test]
    fn both_looks_keep_joints_translucent_interiors_and_luminous_grain() {
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            for slot in 0..32 {
                let mut tile = Vec::new();
                for y in 0..16 {
                    for x in 0..16 {
                        let p = texel(&art, slot, x, y);
                        match slot {
                            24..=26 => {
                                if x == 0 || y == 0 || x == 15 || y == 15 {
                                    assert!((180..255).contains(&p[3]));
                                } else {
                                    assert!((1..180).contains(&p[3]));
                                }
                            }
                            30.. => assert_eq!(p.0, [0; 4]),
                            _ => assert_eq!(p[3], 255),
                        }
                        match slot {
                            6..=8 => assert_eq!(p[1] < 60, brick_mortar(x, y)),
                            27..=29 => assert_eq!(p, texel(&art, 12 + 3 * (slot - 27), y, x)),
                            _ => {}
                        }
                        tile.push(p);
                    }
                }
                if slot < 30 {
                    assert!(seen.insert(tile), "{look:?} duplicate slot {slot}");
                }
            }
            for face in 0..3 {
                let p = |base: u32, x, y| texel(&art, base + face, x, y);
                assert!(p(0, 5, 6)[1] > p(0, 5, 5)[1] + 100);
                assert!(p(24, 8, 8)[3] < 128);
            }
            assert!(texel(&art, 9, 4, 7)[2] > 220);
            assert!(texel(&art, 21, 1, 2)[1] > texel(&art, 21, 8, 2)[1] + 100);
            for side in [12, 15, 18] {
                for end in [side + 1, side + 2] {
                    let hot = texel(&art, end, 7, 7);
                    assert!(hot.0.into_iter().all(|c| c > 225));
                    assert!(hot[1] > texel(&art, end, 0, 0)[1] + 40);
                }
            }
            let [gold, pink, mint] = [12, 15, 18].map(|s| texel(&art, s, 0, 0));
            assert!(gold[0] > gold[1] && gold[1] > gold[2]);
            assert!(pink[0] > pink[1] && pink[2] > pink[1]);
            assert!(mint[1] > mint[0] && mint[1] > mint[2]);
        }
    }

    #[test]
    fn edited_light_tracks_side_on_both_axes_and_preserves_the_ends() {
        let mut pack = Look::Classic.terrain();
        let original = sheet(&pack);
        assert_eq!(
            sheet(&RgbaImage::from_pixel(256, 384, Rgba([255, 0, 255, 0]))),
            original
        );
        let parent = source(4224, 0);
        pack[(parent % 16 * 16 + 2, parent / 16 * 16 + 6)] = Rgba([0, 0, 0, 128]);
        let edited = sheet(&pack);
        for (side, horizontal) in [(12, 27), (15, 28), (18, 29)] {
            let p = texel(&edited, side, 2, 6);
            assert!(p[0] < texel(&original, side, 2, 6)[0]);
            assert_eq!(p, texel(&edited, horizontal, 6, 2));
            assert_eq!(p[3], 255);
            for end in [side + 1, side + 2] {
                assert_eq!(texel(&original, end, 2, 6), texel(&edited, end, 2, 6));
            }
        }
    }
}
