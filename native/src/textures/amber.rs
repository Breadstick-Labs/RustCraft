//! Resin masonry, fractured stone, froglights and smoke glass.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, brick_mortar, is_original_face};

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

fn palette(kind: usize) -> [u32; 8] {
    match kind {
        0..=2 => [
            0x803110, 0x9b3710, 0xb94e14, 0xcb5615, 0xe36b1a, 0xf58622, 0xff9e30, 0xffc04a,
        ],

        3 => [
            0x070510, 0x100a1b, 0x1b1230, 0x311755, 0x4c1987, 0x741fce, 0xa32dfe, 0xc45fff,
        ],

        4 => [
            0xcb852d, 0xe6a53f, 0xf5c957, 0xffdf79, 0xffeb98, 0xfff2b8, 0xffface, 0xfffeea,
        ],

        5 => [
            0x9969a1, 0xbb8cbd, 0xdaa6d3, 0xe7c0e4, 0xf6d6ed, 0xffe4f2, 0xffeff9, 0xfffaff,
        ],

        6 => [
            0x3c9160, 0x64b675, 0x8ed790, 0xa5e9aa, 0xbff2bc, 0xd6f9cf, 0xe4ffde, 0xf5ffef,
        ],

        7 => [
            0x1e1e23, 0x303034, 0x403f42, 0x535257, 0x344e4d, 0x858875, 0xb2b59e, 0xd2d4bb,
        ],

        _ => [0x201c2a, 0x312c3e, 0x494056, 0x62576f, 0x968aa3, 0, 0, 0],
    }
}

// Three amber notches sunk into a forked bough. The lip catches light
// along the cut, leaving a dark channel around the inlay.
const BOUGH: [&[u8; 16]; 16] = [
    b"3333222233322233",
    b"3656555556656562",
    b"3501112211113152",
    b"3513566555432152",
    b"3516211111254152",
    b"3512101220213152",
    b"3514577635764152",
    b"3513546435442152",
    b"3512165446253152",
    b"3511353446212152",
    b"3516615442164152",
    b"3512565336542152",
    b"3512234553213152",
    b"3511111221111152",
    b"3556666555655542",
    b"2222222222222222",
];

// Irregular pools of hardened sap with a light rim inside each pocket.
const SAP: [&[u8; 16]; 16] = [
    b"4654444554463355",
    b"4421435444552154",
    b"4453544421521444",
    b"3745344532436435",
    b"5452154635542144",
    b"3215555525543633",
    b"5445553214547624",
    b"6244665345455333",
    b"3444743325542134",
    b"4454621345424445",
    b"5632414555543445",
    b"5551443467654455",
    b"4424543575445434",
    b"3447624453155343",
    b"4554535221421443",
    b"3552414444344333",
];

// A split follows the dark planes of the rock and beads up in two places.
const RIFT: [&[u8; 16]; 16] = [
    b"0111221100011211",
    b"3021211043012234",
    b"2311100345100112",
    b"0451001574101010",
    b"1172113411101230",
    b"0032345212002353",
    b"0001542100112442",
    b"1100711101000101",
    b"2342312234411022",
    b"0100200146253111",
    b"1101411025134100",
    b"0145621002014110",
    b"0224510222203212",
    b"3001411235101454",
    b"1002110562110124",
    b"0102234311000011",
];

fn relief(kind: usize, face: u32, x: u32, y: u32) -> usize {
    if kind == 2 {
        let u = x + 4 * (y / 4);
        let brick = ((u / 8) % 2 + y / 4 + face) % 3;
        if brick_mortar(x, y) {
            return usize::from((u + 3 * face) % 8 > 1);
        }
        let resin = SAP[y as usize][((x + 2 * face) % 16) as usize] - b'0';
        return match (u % 8, y % 4) {
            (1, 1..=2) | (_, 1) => 5 + usize::from(resin >= 6),
            (7, _) | (_, 3) => 2 + usize::from(resin >= 4),
            _ if resin == 7 => 7,
            _ => 3 + usize::from(brick != 1) + usize::from(resin > 4),
        };
    }

    let shade = if kind == 0 {
        BOUGH[y as usize][x as usize]
    } else {
        let tile = if kind == 1 { SAP } else { RIFT };
        tile[((y + 5 * face) % 16) as usize][((x + 7 * face) % 16) as usize]
    } - b'0';
    let lifted = match kind {
        0 => (3..=6).contains(&shade) && (x + y + 4 * face) % 9 < 2,
        _ => false,
    };
    usize::from(shade) + usize::from(lifted)
}

fn light(x: u32, y: u32, face: u32, kind: usize) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if face != 0 {
        // Rounded ends with an uneven pearl ring around the hot center.
        let radius = (7 - u) * (7 - u) + (7 - v) * (7 - v);
        let lip = (x + 2 * y + 4 * face + kind as u32) % 13;
        return match radius {
            0..=13 => 7,
            14..=29 => 5 + usize::from(lip < 5),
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
        _ => band + usize::from(tip == 5),
    }
}

fn braces(x: u32, y: u32, face: u32) -> usize {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let slate = match super::quarry::slate(face, x, y)[0] {
        0..=48 => 1,
        49..=69 => 2,
        _ => 3,
    };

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
        // A fitted bone socket interrupted by two dark bindings.
        (0..=2, 0..=2) if (x + 2 * y) % 5 == 1 && u == 2 => 5,
        (0..=2, 0..=2) => {
            if u == 1 || v == 0 {
                7
            } else {
                6
            }
        }
        (3, 0..=2) | (0..=2, 3) | (3, 4) => 5,
        (0..=2, 4) => 4,
        (0, 5..=7) => 5,
        (1, 5..=7) => {
            if (x + y).is_multiple_of(5) {
                5
            } else {
                6
            }
        }
        (2, 5) => 5,
        (2, 6..=7) | (_, 0) => 0,
        (_, 1) if u >= 4 => 3,
        _ => slate,
    }
}

fn glass(x: u32, y: u32, face: u32) -> (usize, u8) {
    let border = x.min(15 - x).min(y.min(15 - y));
    let sum = x + y;
    let reflection = 7 + face;
    match border {
        0 => (1 + usize::from((x + y + face) % 11 < 4), 215),
        1 if (x + y + face) % 12 < 4 => (3, 165),
        2.. if sum == reflection || sum == reflection + 14 => (4, 164),
        3.. if sum == reflection + 2 => (3, 142),
        _ => (0, 104),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (kind, parent) in PARENTS.into_iter().enumerate() {
        for face in 0..3 {
            let slot = 3 * kind as u32 + face;
            let look = is_original_face(pack, parent, face);

            let colors = palette(kind);
            for y in 0..16 {
                for x in 0..16 {
                    let (shade, alpha) = match kind {
                        0..=3 => (relief(kind, face, x, y), 255),
                        4..=6 => (light(x, y, face, kind), 255),
                        7 => (braces(x, y, face), 255),
                        _ => glass(x, y, face),
                    };
                    let [_, r, g, b] = colors[shade].to_be_bytes();
                    let mut pixel = Rgba([r, g, b, alpha]);
                    if !look {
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
    fn classic_keeps_joints_translucent_interiors_and_luminous_grain() {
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
