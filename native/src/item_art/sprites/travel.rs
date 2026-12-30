//! Folded leather, a gathered neck and a brass bead on the drawstring.
use super::*;

pub(super) fn bundle(c: &mut Sprite, id: u16) {
    let cloth = if id == 780 {
        [179, 110, 65]
    } else {
        DYES[usize::from(id - 781)]
    };
    c.stamp(
        [1, 1],
        &[
            b"...01.10.01...",
            b"...13213221...",
            b"....021121....",
            b"...55566555...",
            b"....114641.5..",
            b"...23214421.4.",
            b"..2332141321..",
            b".233221412221.",
            b".332221122221.",
            b"13222215122210",
            b"12222224222110",
            b"01222122221110",
            b".011111111100.",
            b"..0000000000..",
        ],
        &[
            shade(cloth, 90),
            shade(cloth, 169),
            cloth,
            light(cloth, 88),
            [87, 46, 26],
            [214, 153, 73],
            [255, 227, 151],
        ],
    );
}

#[test]
fn bundles_keep_their_dye_under_the_drawstring() {
    let mut tiles = std::collections::HashSet::new();
    for id in 780..=796 {
        let [x, y] = origin(Stack::one(id));
        assert!(tiles.insert([x, y]));
        if id > 780 {
            assert_eq!(
                &sheet()[(x + 5, y + 10)].0[..3],
                &DYES[usize::from(id - 781)]
            );
        }
    }
    for (_, s, _) in rustcraft_survival::creative::search("") {
        if sprite_item(s.id) && !s.is_bundle() {
            assert!(!tiles.contains(&origin(s)), "{s:?}");
        }
    }
}

// Irregular edges interrupt the grooves on this piece of a record.
pub(super) fn fragment(c: &mut Sprite) {
    c.stamp(
        [2, 2],
        &[
            b"....33332...",
            b"..33211112..",
            b".3211000112.",
            b"321003330111",
            b"210131113101",
            b"10131444130.",
            b"101245661...",
            b"1022560.....",
            b"10120.......",
            b"202.........",
            b".0..........",
        ],
        &[
            [15, 22, 34],
            [35, 48, 59],
            [61, 78, 89],
            [107, 127, 143],
            [19, 106, 114],
            [65, 224, 204],
            [190, 255, 245],
        ],
    );
}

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
    let palette = if let Some(base) = mixture(burst.colors) {
        // Leave the powder in the primary color and use the small sparks
        // for the optional second dyeing step.
        [
            shade(base, 73),
            shade(base, 164),
            base,
            light(base, 87),
            mixture(burst.fade).unwrap_or_else(|| light(base, 199)),
        ]
    } else {
        [
            [47, 32, 40],
            [110, 72, 69],
            [192, 91, 52],
            [241, 171, 72],
            [255, 241, 178],
        ]
    };
    c.stamp(
        [1, 1],
        &[
            b"......3.......",
            b"..4..313..4...",
            b"....31013.....",
            b"...2102112....",
            b".32100412123..",
            b"3201424301123.",
            b".31033343103..",
            b"..213343412...",
            b"...1243411...4",
            b"..310102013...",
            b".32012210123..",
            b".3113..31113..",
            b".33...4...33..",
            b"..............",
        ],
        &palette,
    );
}

pub(super) fn rocket(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".........11110",
            b"........124210",
            b".......0122210",
            b"......03211110",
            b".....03432000.",
            b"....0234430...",
            b"...0122330....",
            b"011312220.....",
            b".12341111.....",
            b"..113012......",
            b".5.1..1.......",
            b"56..5.........",
            b"6.5...........",
            b"..............",
        ],
        &[
            [64, 33, 40],
            [147, 44, 52],
            [232, 77, 58],
            [201, 170, 137],
            [255, 240, 199],
            [248, 136, 40],
            [255, 219, 116],
        ],
    );
}
