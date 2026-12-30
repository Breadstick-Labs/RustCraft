//! Charts, instruments and fireworks.
use super::*;

// Four finished instruments, matching blank dials, a survey and the
// sixteen folded explorer charts in landmark order.
static ROUTES: Sheet = Sheet::new(
    include_bytes!("../../../assets/classic/navigation.png"),
    5,
    5,
);
const INSTRUMENTS: [u16; 4] = [345, 692, 819, 347];

fn instrument(id: u16) -> u32 {
    INSTRUMENTS
        .iter()
        .position(|&item| item == id)
        .expect("navigation instrument") as u32
}

pub(super) fn chart(c: &mut Sprite, id: u16) {
    let slot = match id {
        358 => 8,
        820..=835 => 9 + u32::from(id - 820),
        _ => instrument(id),
    };
    c.cutout(&ROUTES, slot);
}

// Use the four free cells between omen V and the armor stand. The
// navigation needle turns smoothly on top of the fixed pixel grid.
pub(in crate::item_art) fn face(id: u16) -> [u32; 2] {
    let tile = 1147 + instrument(id);
    [tile % 16 * 16, tile / 16 * 16]
}

pub(super) fn install_dials(sheet: &mut image::RgbaImage) {
    for id in INSTRUMENTS {
        let mut c = Sprite::default();
        c.cutout(&ROUTES, 4 + instrument(id));
        super::paint(sheet, face(id), &c);
    }
}

#[test]
fn each_live_dial_shares_the_case_but_has_no_fixed_needle() {
    let atlas = sheet();
    let mut outlines = std::collections::HashSet::new();
    for id in INSTRUMENTS {
        let [x, y] = origin(Stack::one(id));
        let [u, v] = face(id);
        let mask = std::array::from_fn::<_, 256, _>(|i| {
            atlas[(x + i as u32 % 16, y + i as u32 / 16)][3] != 0
        });
        assert!(outlines.insert(mask), "case {id}");
        let mut differences = 0;
        for j in 0..16 {
            for i in 0..16 {
                let (a, b) = (atlas[(x + i, y + j)], atlas[(u + i, v + j)]);
                assert_eq!(a[3], b[3]);
                if a != b {
                    assert!((3..13).contains(&i) && (3..13).contains(&j));
                    differences += 1;
                }
            }
        }
        assert!(differences >= 10);
    }
}

#[test]
fn every_explorer_map_has_its_own_landmark() {
    let mut landmarks = std::collections::HashSet::new();
    for id in 820..=835 {
        let [x, y] = origin(Stack::one(id));
        let mark = std::array::from_fn::<_, 25, _>(|i| {
            sheet()[(x + 3 + i as u32 % 5, y + 4 + i as u32 / 5)]
        });
        assert!(landmarks.insert(mark), "{id}");
    }
}

#[test]
fn spyglass_and_experience_bottles_have_distinct_lenses() {
    let [x, y] = origin(Stack::one(840));
    let [u, v] = origin(Stack::one(841));
    assert_ne!([x, y], [u, v]);
    assert_eq!(&sheet()[(x + 11, y + 4)].0[..3], &[218, 248, 254]);
    assert_eq!(&sheet()[(u + 6, v + 8)].0[..3], &[245, 253, 134]);
}

pub(super) fn wings(c: &mut Sprite) {
    c.portrait(
        &[
            b"......0000......",
            b".....054450.....",
            b"....06533560....",
            b"...0543223450...",
            b"..054310013450..",
            b".05432100123450.",
            b".04431100112340.",
            b"0543210000122340",
            b"0433310..0123330",
            b"0432210..0123220",
            b"042320....023220",
            b"032210....012220",
            b"03210......01220",
            b"0310........0120",
            b"010..........010",
            b"0..............0",
        ],
        &[
            0x17152c, 0x322e49, 0x474462, 0x65638a, 0x908ebb, 0xbcc4e0, 0xedebee,
        ],
    );
}

// Dye bits are ordered from black to white. The fabric swatches run the
// other way, just as in the live rocket burst. Mix each selected dye once.
fn mixture(colors: u16) -> Option<Rgb> {
    let count = colors.count_ones();
    if count == 0 {
        return None;
    }
    Some(std::array::from_fn(|channel| {
        let sum: u32 = DYES
            .iter()
            .rev()
            .enumerate()
            .filter(|(i, _)| colors & (1u16 << *i) != 0)
            .map(|(_, rgb)| u32::from(rgb[channel]))
            .sum();
        (sum / count) as u8
    }))
}

pub(super) fn star(c: &mut Sprite, burst: rustcraft_survival::fireworks::Burst) {
    use rustcraft_survival::fireworks::Shape;
    let dye = mixture(burst.colors).unwrap_or([240, 111, 38]);
    let fuse = mixture(burst.fade).unwrap_or_else(|| light(dye, 138));
    let palette = [
        [22, 18, 35],
        [33, 34, 56],
        [48, 48, 73],
        [69, 70, 98],
        [101, 101, 129],
        [132, 137, 162],
        [160, 176, 179],
        [255, 239, 174],
        shade(dye, 105),
        shade(dye, 187),
        dye,
        light(dye, 121),
        light(dye, 180),
        shade(fuse, 184),
        fuse,
        light(fuse, 176),
    ];
    c.open.fill(u16::MAX);
    c.stamp([0, 0], &STAR, &palette);
    // Press the selected shape into the center of the powder. Changing
    // the effects keeps the cutout and the transparent gaps intact.
    let mark: &[&[u8; 5]] = match burst.shapes().next().unwrap_or(Shape::Ball) {
        Shape::Ball => &[b"88888", b"88a88", b"8aba8", b"88a88", b"88888"],
        Shape::Large => &[b"8bbb8", b"b888b", b"b8a8b", b"b888b", b"8bbb8"],
        Shape::Star => &[b"88c88", b"bbabb", b"8bab8", b"8bab8", b"b888b"],
        Shape::Face => &[b"bb8bb", b"bb8bb", b"88a88", b"8bbb8", b"8b8b8"],
        Shape::Burst => &[b"b888b", b"8b8b8", b"88a88", b"8b8b8", b"b888b"],
    };
    c.stamp([5, 6], mark, &palette);

    if burst.trail {
        c.stamp([3, 11], &[b"..1", b".10", b"0.."], &[fuse, light(fuse, 84)]);
    }
    if burst.twinkle {
        c.stamp([8, 1], &[b".1.", b"101", b".1."], &[fuse, [255, 254, 232]]);
    }
}

pub(super) fn rocket(c: &mut Sprite, rocket: rustcraft_survival::fireworks::Rocket) {
    let paint = mixture(rocket.burst.colors);
    let dye = paint.unwrap_or([230, 63, 49]);
    let fade = mixture(rocket.burst.fade).unwrap_or([255, 197, 65]);
    c.open.fill(u16::MAX);
    c.stamp(
        [0, 0],
        &ROCKET,
        &[
            [50, 25, 39],
            [86, 19, 33],
            [142, 31, 46],
            [187, 37, 52],
            [220, 59, 59],
            [244, 92, 71],
            [255, 139, 89],
            [255, 226, 164],
            [66, 55, 67],
            [116, 92, 93],
            [163, 147, 131],
            [210, 198, 175],
            [247, 240, 216],
            [255, 252, 237],
            fade,
            light(fade, 133),
        ],
    );
    // One wrap per charge. Only star-bearing rockets have a colored
    // seal on their nose, even if the chosen dye happens to be red.
    for i in 0..usize::from(rocket.flight) {
        c.stamp(
            [8 - 2 * i, 5 + 2 * i],
            &[b"2..", b"31.", b".10"],
            &[shade(dye, 146), dye, light(dye, 35), light(dye, 74)],
        );
    }
    if let Some(color) = paint {
        c.stamp(
            [10, 1],
            &[b"..22.", b".2003", b".1003", b"..33."],
            &[color, light(color, 100), [255, 240, 142], [78, 27, 36]],
        );
    }
}
const ROCKET: [&[u8; 16]; 16] = [
    b"...........00000",
    b".........0055530",
    b"........06676420",
    b".......065443220",
    b".......017643220",
    b".......0dccb1220",
    b"......0dccba120.",
    b".....0dccba00...",
    b"..000dccba0.....",
    b".065dccba0......",
    b"..044cba0.......",
    b"...0122210......",
    b"..0f0.0340......",
    b".0e0..030.......",
    b"0d0....0........",
    b"00..............",
];
const STAR: [&[u8; 16]; 16] = [
    b"................",
    b"...0.....0......",
    b"..0e0...0e0.0...",
    b"...0.00000.0f0..",
    b"....034fed210.0.",
    b".0.03679b3210...",
    b"0e002689bbc310..",
    b".0025a8889b310..",
    b"..046888a983210.",
    b"..03598aaa89110.",
    b"..024568893210..",
    b"...02334332100..",
    b"....01122310.0e0",
    b"...0.00000...0..",
    b"..0f0...........",
    b"...0............",
];

#[test]
fn flight_bands_are_cached_and_star_pigments_stay_on_the_wrapper() {
    use rustcraft_survival::{CraftGrid, fireworks::ROCKET};
    let mut wraps = std::collections::HashSet::new();
    for powder in 1..=3 {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(339));
        grid.slots[1..=powder].fill(Some(Stack::one(289)));
        let plain = grid.result(true).unwrap();
        assert_eq!(plain.id, ROCKET);
        assert!(painted_item(plain).is_none());
        let [x, y] = origin(plain);
        let tile = image::imageops::crop_imm(sheet(), x, y, 16, 16).to_image();
        assert!(wraps.insert(tile.as_raw().clone()));
        let mut star = CraftGrid::default();
        star.slots[0] = Stack::dye(4);
        star.slots[1] = Some(Stack::one(289));
        grid.slots[4] = star.result(false);
        let loaded = grid.result(true).unwrap();
        let art = painted_item(loaded).unwrap();
        assert_eq!(origin(loaded), [x, y]);
        assert!(art.pixels().any(|p| p.0[..3] == DYES[11]));
        assert!(art.pixels().zip(tile.pixels()).all(|(p, q)| p[3] == q[3]));
    }
}
