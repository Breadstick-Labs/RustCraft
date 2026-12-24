//! Flow and portal tiles. The material shader scrolls in whole texels, so
//! streaks need to break up along both axes instead of forming long stripes.
use super::{Look, Rgba, RgbaImage, Tile, builtin, grain};
type Rgb = [u8; 3];

pub(super) fn water(x: u32, y: u32) -> Rgb {
    // A few broken lines on the sunward side of each ripple. The low
    // contrast underneath keeps a wide lake from looking like a grid.
    let x = (x + [0, 6, 9, 2][(y / 4) as usize]) % 16;
    match (x, y % 4) {
        (1..=2, 1) | (4..=6, 0) if y < 8 => [87, 163, 196],
        (3..=5, 1) | (7..=8, 0) => [67, 148, 187],
        (3..=6, 2) | (7, 1) | (11..=13, 3) => [42, 111, 162],
        (9..=11, 2) if y > 7 => [79, 155, 189],
        (_, 3) | (0..=2, _) => [48, 125, 174],
        _ => [54, 133, 179],
    }
}

pub(super) fn lava(x: u32, y: u32) -> Rgb {
    // Clusters of cooling crust surrounded by a bright molten rim.
    // Use toroidal distances so a pool can straddle the tile edge.
    let distance = |u: u32, v: u32| u.abs_diff(v).min(16 - u.abs_diff(v));
    let mut edge = 32;
    for (cx, cy, r) in [(1, 2, 4), (9, 5, 5), (14, 11, 4), (5, 13, 4)] {
        let dx = distance(x, cx);
        let dy = distance(y, cy);
        edge = edge.min(2 * dx.max(dy) + dx.min(dy) + 7 - r);
    }
    let fleck = grain(11, x, y);
    match edge + fleck % 2 {
        0..=4 => [173, 51, 22],
        5..=6 => [209, 61, 15],
        7..=8 => [235, 83, 18],
        9 if fleck.is_multiple_of(6) => [255, 219, 95],
        9..=10 => [252, 118, 19],
        11..=12 => [255, 155, 32],
        _ => [255, 197, 66],
    }
}

pub(super) fn portal(end: bool, x: u32, y: u32) -> Rgb {
    let grain = grain(90, x, y);
    let wave = [0, 0, 1, 1, 2, 3, 3, 2, 2, 1, 0, 0, 1, 1, 0, 0][y as usize];
    if end {
        return match (x, y) {
            (4, 6) | (13, 12) => [205, 249, 227],
            (3 | 5, 6) | (4, 5 | 7) => [49, 126, 124],
            _ if grain.is_multiple_of(37) => [116, 168, 169],
            _ if grain.is_multiple_of(19) => [57, 78, 106],
            _ if (x + wave) % 16 < 7 => [22, 24, 50],
            _ => [19, 15, 36],
        };
    }
    match ((x + wave + (x / 8) * 2) % 16, y) {
        (3, 0..=3 | 12..=15) | (10, 4..=11) => [181, 94, 220],
        (4, 2..=5 | 10..=15) | (9, 6..=12) => [152, 71, 205],
        _ if grain.is_multiple_of(39) => [212, 142, 241],
        (3..=5 | 8..=11, _) => [131, 64, 190],
        (1 | 2 | 7 | 12, _) => [103, 53, 169],
        _ => [82, 41, 146],
    }
}

pub(super) fn web(x: u32, y: u32) -> Option<Rgb> {
    // Four bowed strands run between spokes. Open corners break up the
    // outline against a dark tunnel and keep the gaps readable in hand.
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let strand = a.min(b);
    let across = a.max(b);
    Some(match (strand, across) {
        (7, 7) | (4, 4) | (1, 1) => [241, 244, 234],
        _ if x == 7 || y == 8 || x == y || x + y == 15 => [196, 206, 207],
        (2, 3..=4) | (3, 5..=6) | (2, 7) => [179, 193, 201],
        (5, 6..=7) => [217, 226, 222],
        _ => return None,
    })
}

pub(crate) const FIRST: u32 = 2313;
pub(crate) const TOP: u32 = 2016;
pub(crate) const HEIGHT: u32 = 32;

// Water, sixteen magma frames, soil, wet sponge and twelve flame frames.
// Each surface uses the same editable launch tile on all its faces.
const PARENTS: [u32; 5] = [9, 11, 88, 19, 51];
const MAGMA: u32 = 1;
const SOIL: u32 = 17;
const WET: u32 = 18;
const FIRE: u32 = 19;
const START: [u32; 5] = [0, MAGMA, SOIL, WET, FIRE];
const COUNT: u32 = FIRE + 12;

fn material(id: u16) -> Option<usize> {
    id.checked_sub(4229)
        .map(usize::from)
        .filter(|&i| i < START.len())
}

pub(crate) fn selector(id: u16, _face: u32) -> Option<u32> {
    material(id).map(|i| FIRST + START[i])
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < COUNT)
}

pub(crate) fn source(id: u16, _face: u32) -> u32 {
    PARENTS[material(id).unwrap()] * 3
}

// Mean RGB of the visible Classic texels in the first frame.
pub(crate) fn pigment(id: u16) -> Rgb {
    [
        [53, 130, 176],
        [121, 51, 31],
        [75, 56, 48],
        [158, 155, 63],
        [47, 195, 202],
    ][material(id).unwrap()]
}

// Scalloped ridges in compact soil. Each trough tapers before the next
// one starts. Leave the paired pits to the loose sand.
const LOAM: [Tile; 2] = [
    Tile {
        rows: &[
            b"3455543233321122",
            b"2334432101233343",
            b"1122322212345553",
            b"4333211234555433",
            b"5543210144433224",
            b"3432221233321234",
            b"2322334443210123",
            b"3234543332101222",
            b"3454432112333343",
            b"3433321123455544",
            b"2322223344433223",
            b"1123455433221111",
            b"2334554322233322",
            b"3234433223454333",
            b"3443321123455432",
            b"4332333212344323",
        ],
        colors: &[0x2e2122, 0x392925, 0x43312c, 0x4c3831, 0x594337, 0x684f40],
    },
    Tile {
        rows: &[
            b"3555543233221122",
            b"2334432100123443",
            b"1122322212345553",
            b"3333211235554433",
            b"5543210044432224",
            b"4532221233321234",
            b"3322345443210123",
            b"3234543332101222",
            b"3454432102333343",
            b"3433321123455544",
            b"2322223344433223",
            b"1123555433221011",
            b"2334543322233322",
            b"3234433223555333",
            b"3443321123455432",
            b"4432333212344323",
        ],
        colors: &[0x30212d, 0x3e2b31, 0x483238, 0x50383a, 0x62473d, 0x795847],
    },
];

// Wide dark wells with a broken crescent of reflected light just
// inside the lower lip. Several holes straddle the tile edges.
const SPONGE: [Tile; 2] = [
    Tile {
        rows: &[
            b"4433455433345523",
            b"3211234310144344",
            b"3100135425343323",
            b"4266244533421103",
            b"5443441123442644",
            b"4332540013554345",
            b"1233425634324431",
            b"6544334442101332",
            b"3341102343062344",
            b"4532653554423433",
            b"3434344323433211",
            b"5101343102444300",
            b"4265443263444426",
            b"4443324433113434",
            b"3320143554254433",
            b"5436444323433214",
        ],
        colors: &[
            0x5a501e, 0x767027, 0x8b8734, 0x9c9a3d, 0xafad46, 0xc2c255, 0xe2df7b,
        ],
    },
    Tile {
        rows: &[
            b"4333455433345523",
            b"3200134310144344",
            b"3100035426543323",
            b"4266644533421103",
            b"5443441123442604",
            b"4332540013554645",
            b"0233426634324431",
            b"6544334442100332",
            b"3341102343066344",
            b"4532663554423433",
            b"3434344323433211",
            b"5001343100444300",
            b"4266443266444426",
            b"4443324433113434",
            b"3320143554254433",
            b"5436644323433214",
        ],
        colors: &[
            0x554921, 0x69612f, 0x87803a, 0xa29842, 0xb1b146, 0xd1cd56, 0xedf197,
        ],
    },
];

// A continuous network of fissures around stationary plates. A wrinkled
// cooling rim (3) separates the black crust from molten rock (+ and *).
const CRUST: [&[u8; 16]; 16] = [
    b"123+321123+32201",
    b"23+3210013*+3211",
    b"3*+311113+32++33",
    b"+32++233+32133++",
    b"32113+*+321013+3",
    b"210013+3211023*+",
    b"111123+31123++33",
    b"3223+*+323+*3212",
    b"+++3213+++321011",
    b"3+321013+3211102",
    b"3*321013+3112223",
    b"+33+3223*+33+++*",
    b"2103+*++32+32113",
    b"10123+32113+3112",
    b"1123+3210123+321",
    b"123*321112+33210",
];

fn color(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b]
}

fn magma(x: u32, y: u32, frame: u32, story: bool) -> Rgb {
    let ramp = if story {
        [
            0x231426, 0x36192f, 0x532134, 0x8b3035, 0xd74423, 0xf66719, 0xff9125, 0xffc347,
            0xffe285,
        ]
    } else {
        [
            0x251519, 0x391c20, 0x512326, 0x7c2c22, 0xc23b13, 0xe74f12, 0xff771a, 0xff9d22,
            0xffc647,
        ]
    };
    let mark = CRUST[y as usize][x as usize];
    let level = match mark {
        b'+' | b'*' => {
            // The wave returns at both tile boundaries and after two seconds.
            const HEAT: [usize; 16] = [0, 0, 1, 1, 2, 2, 2, 3, 3, 2, 2, 1, 1, 1, 0, 0];
            let phase = (frame + if story { 2 * x + y } else { x + 2 * y }) % 16;
            4 + HEAT[phase as usize] + usize::from(mark == b'*')
        }
        _ => usize::from(mark - b'0'),
    };
    color(ramp[level])
}

// Tips rise and fall out of phase. Crests move up the twisting spine of
// each flame. Measure across the horizontal seam like a continuous fire.
fn flame(x: u32, y: u32, frame: u32, story: bool) -> Option<Rgb> {
    const SWAY: [i32; 12] = [0, 1, 1, 2, 1, 1, 0, -1, -1, -2, -1, 0];
    let wave = |t: u32| SWAY[(t % 12) as usize];
    let mut heat = -1;
    for (root, tip, delay) in [(2, 4, 0), (7, 2, 4), (12, 4, 8), (15, 8, 2)] {
        let t = frame + delay;
        let depth = y as i32 - tip + wave(t);
        if depth < 0 {
            continue;
        }
        let bend = wave(frame + y / 2 + delay / 3 + u32::from(story));
        let center = root + if y < 8 { bend } else { bend / 2 };
        let dx = center.abs_diff(x as i32) as i32;
        let edge = dx.min(16 - dx);
        let inside = depth + 1 - 3 * edge;
        if inside >= 0 {
            let core = (y as i32 + inside - 2) / 4;
            heat = heat.max(core + i32::from(inside > 0 && edge == 0));
        }
    }
    let base = y as i32 - 9 + wave(frame + x * 3 / 2);
    if base >= 0 {
        heat = heat.max((base + 1).min(7));
    }
    let ramp = if story {
        [
            0x224581, 0x1065a6, 0x0086be, 0x00b6db, 0x28dada, 0x60f8d9, 0xa7ffed, 0xdffff1,
            0xffffee,
        ]
    } else {
        [
            0x095c72, 0x007d8c, 0x009ca5, 0x00bac2, 0x1ad6d9, 0x3ee9ee, 0x75f7ff, 0xb1fdff,
            0xe7ffff,
        ]
    };
    (heat >= 0).then(|| color(ramp[heat.min(8) as usize]))
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, id) in PARENTS.into_iter().enumerate() {
        let range = START[i]..START.get(i + 1).copied().unwrap_or(COUNT);
        let parent = id * 3;
        let look = builtin(pack, id, 0);
        let story = look == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let pixel = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                if id == 9 {
                    // Only the moving bubbles distinguish a column from still water.
                    sheet[(x, y)] = pixel;
                    continue;
                }
                let mut wash = [0; 3];
                if look.is_none() {
                    let base = super::pixel(id, 0, x, y);
                    for c in 0..3 {
                        wash[c] = (i32::from(pixel[c]) - i32::from(base[c])) * i32::from(pixel[3])
                            / (4 * 255);
                    }
                }
                for slot in range.clone() {
                    let mut rgb = match slot {
                        SOIL => LOAM[story as usize].solid(x, y),
                        WET => SPONGE[story as usize].solid(x, y),
                        FIRE.. => {
                            let Some(rgb) = flame(x, y, slot - FIRE, story) else {
                                continue;
                            };
                            rgb
                        }
                        _ => magma(x, y, slot - MAGMA, story),
                    };
                    for c in 0..3 {
                        rgb[c] = (i32::from(rgb[c]) + wash[c]).clamp(0, 255) as u8;
                    }
                    let [r, g, b] = rgb;
                    sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(sheet: &RgbaImage, slot: u32) -> RgbaImage {
        image::imageops::crop_imm(sheet, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
    }

    #[test]
    fn each_material_uses_one_parent_and_the_first_frame_on_every_face() {
        assert_eq!(selector(4228, 0), None);
        assert_eq!(selector(4234, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 31), None);
        for (id, slot, parent) in [
            (4229, 0, 9),
            (4230, 1, 11),
            (4231, 17, 88),
            (4232, 18, 19),
            (4233, 19, 51),
        ] {
            for face in 0..3 {
                assert_eq!(selector(id, face).and_then(index), Some(slot));
                assert_eq!(source(id, face), 3 * parent);
            }
        }
    }

    #[test]
    fn water_matches_its_neighbors_and_only_molten_seams_and_flames_move() {
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let pack = look.terrain();
            let art = sheet(&pack);
            assert_eq!(art.dimensions(), (256, 32));
            assert_eq!(tile(&art, 0), tile(&pack, 9 * 3));
            let green = |image: RgbaImage| image.pixels().map(|p| u32::from(p[1])).sum::<u32>();
            let soil = green(tile(&art, SOIL));
            let wet = green(tile(&art, WET));
            assert!(soil < green(tile(&pack, 88 * 3)));
            assert!(soil < wet && wet < green(tile(&pack, 19 * 3)));
            assert!(tile(&art, COUNT).pixels().all(|p| p.0 == [0; 4]));
            for slot in 0..COUNT {
                let face = tile(&art, slot);
                if slot < FIRE {
                    assert!(face.pixels().all(|p| p[3] == 255));
                } else {
                    assert!(face.pixels().any(|p| p[3] == 0));
                    for (x, y, pixel) in face.enumerate_pixels() {
                        assert!(pixel.0 == [0; 4] || pixel[3] == 255);
                        let [r, g, b, alpha] = pixel.0;
                        assert_eq!(
                            (alpha != 0).then_some([r, g, b]),
                            flame(x, y, slot - FIRE + 12, look == Look::Storybook)
                        );
                        if y == 15 {
                            assert_eq!(pixel[3], 255);
                        }
                    }
                }
                if (MAGMA..SOIL).contains(&slot) {
                    for (x, y, pixel) in face.enumerate_pixels() {
                        let expected = magma(x, y, slot - MAGMA + 16, look == Look::Storybook);
                        assert_eq!(pixel.0[..3], expected);
                        let mark = CRUST[y as usize][x as usize];
                        if !matches!(mark, b'+' | b'*') {
                            assert_eq!(*pixel, art[(16 + x, y)]);
                        }
                    }
                }
                assert!(
                    seen.insert(face.into_raw()),
                    "{look:?} slot {slot} repeated"
                );
            }
        }
    }

    #[test]
    fn parent_edits_stay_local_and_reach_all_frames() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        for (id, slots) in [
            (4229, 0..1),
            (4230, 1..17),
            (4231, 17..18),
            (4232, 18..19),
            (4233, 19..31),
        ] {
            let parent = source(id, 0);
            let pos = (parent % 16 * 16 + 4, parent / 16 * 16 + 15);
            let old = pack[pos];
            pack[pos] = Rgba([255, 0, 255, 255]);
            let after = sheet(&pack);
            for (x, y, pixel) in after.enumerate_pixels() {
                assert_eq!(
                    *pixel != before[(x, y)],
                    slots.contains(&(x / 16 + y / 16 * 16)) && x % 16 == 4 && y % 16 == 15
                );
            }
            pack[pos] = old;
        }
    }
}
