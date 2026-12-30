//! Bags and bedding use one ramp from the turned seam to the fabric highlight.
//! A packed bundle needs only its current weight to choose a profile.
use super::*;

fn cloth(c: &mut Sprite, shape: &[&[u8; 16]; 16], color: Rgb, fittings: [Rgb; 8]) {
    let tone = |target: Rgb, weight: u16| -> Rgb {
        std::array::from_fn(|i| {
            ((u16::from(color[i]) * (255 - weight) + u16::from(target[i]) * weight) / 255) as u8
        })
    };
    let mut ink = [[0; 3]; 16];
    ink[..8].copy_from_slice(&[
        tone([24, 15, 33], 222),
        tone([25, 13, 29], 173),
        tone([27, 21, 41], 117),
        tone([33, 16, 34], 59),
        color,
        light(color, 56),
        light(color, 112),
        light(color, 178),
    ]);
    ink[8..].copy_from_slice(&fittings);
    c.open.fill(u16::MAX);
    c.stamp([0, 0], shape, &ink);
}

const CORD: [Rgb; 8] = [
    [64, 33, 49],
    [126, 63, 34],
    [191, 102, 47],
    [231, 158, 72],
    [255, 214, 120],
    [128, 34, 56],
    [203, 52, 54],
    [255, 244, 217],
];
const RAIL: [Rgb; 8] = [
    [81, 41, 36],
    [126, 70, 44],
    [171, 100, 45],
    [220, 157, 81],
    [112, 105, 117],
    [154, 159, 161],
    [217, 229, 227],
    [255, 255, 238],
];

pub(super) fn bed(c: &mut Sprite, meta: u8) {
    cloth(c, &BED, quilt(meta), RAIL);
}

pub(super) fn cushion(c: &mut Sprite, id: u16) {
    cloth(c, &PILLOW, DYES[usize::from(id - 800)], CORD);
}

pub(super) fn bundle(c: &mut Sprite, id: u16, used: u8) {
    let color = if id == 780 {
        [188, 114, 62]
    } else {
        DYES[usize::from(id - 781)]
    };
    let shape = if used == 0 {
        &FOLDED
    } else {
        [&LIGHT, &HALF, &PACKED, &FULL][level(used)]
    };
    cloth(c, shape, color, CORD);
}

// Preserve every original empty bag. The four filled rows fit between
// the final egg at 603 and the first rail at 680. Never index by ticket.
const LEVELS: [u8; 4] = [16, 32, 63, 64];
fn level(used: u8) -> usize {
    LEVELS.partition_point(|&limit| limit < used)
}
fn slot(id: u16, row: usize) -> u32 {
    604 + 17 * row as u32 + u32::from(id - 780)
}

pub(super) fn tile(s: Stack) -> u32 {
    match s.bundle_weight().unwrap_or_default() {
        0 => 1072 + u32::from(s.id - 780),
        used => slot(s.id, level(used)),
    }
}

pub(super) fn install(sheet: &mut image::RgbaImage) {
    for (row, used) in LEVELS.into_iter().enumerate() {
        for id in 780..=796 {
            let tile = slot(id, row);
            let mut c = Sprite::default();
            bundle(&mut c, id, used);
            super::paint(sheet, [tile % 16 * 16, tile / 16 * 16], &c);
        }
    }
}

#[test]
fn the_closure_changes_with_load_and_ignores_ticket_identity() {
    let atlas = sheet();
    let mut slots = std::collections::HashSet::new();
    for id in 780..=796 {
        let empty = Stack::one(id);
        let mut area = 0;
        for used in [0u64, 1, 17, 33, 64] {
            let mut bag = empty;
            if used != 0 {
                bag.meta = 4 << 6 | (used - 1);
                assert!(bag.valid());
                assert_eq!(
                    origin(bag),
                    origin(Stack {
                        meta: 8 << 6 | (used - 1),
                        ..bag
                    })
                );
                assert_eq!(origin(bag.public_cargo()), origin(empty));
            }
            let [x, y] = origin(bag);
            assert!(slots.insert([x, y]));
            let volume = (0..256)
                .filter(|i| atlas[(x + i % 16, y + i / 16)][3] > 0)
                .count();
            assert!(volume > area, "{id} at {used}");
            area = volume;
        }
    }
    assert_eq!(slots.len(), 85);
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

const FOLDED: [&[u8; 16]; 16] = [
    b"................",
    b"....00.00..00...",
    b"...06505400540..",
    b"...04632133230..",
    b"....034233130...",
    b"....8bbbcba90...",
    b"....0988c988a0..",
    b"....06429a310a0.",
    b"...065529b42100.",
    b"...054439a4320..",
    b"...06443a94320..",
    b"...05453483310..",
    b"...04454433210..",
    b"....043344210...",
    b".....0111110....",
    b"......00000.....",
];

const LIGHT: [&[u8; 16]; 16] = [
    b"................",
    b"....00.00.00....",
    b"...0650450640...",
    b"...0465353320...",
    b"....032321200...",
    b"....8bbbcba90...",
    b"....0888c988a0..",
    b"...0655294310a0.",
    b"...065429b42100.",
    b"..0654439a4320..",
    b"..054443a94320..",
    b"..0544348344210.",
    b"..0445444333210.",
    b"...043334442110.",
    b"....011111110...",
    b".....0000000....",
];

const HALF: [&[u8; 16]; 16] = [
    b"....00..00.00...",
    b"...06500640540..",
    b"...04653532220..",
    b"....032423110...",
    b"....8bbbcba90...",
    b"....0988c988a0..",
    b"...0655394310a0.",
    b"..0655439b42200.",
    b"..0644449a43320.",
    b".0654444a944320.",
    b".05444448444320.",
    b".05434444434320.",
    b".04454443334310.",
    b"..0433344432110.",
    b"...01111111110..",
    b"....00000000....",
];

const PACKED: [&[u8; 16]; 16] = [
    b"....00..00.00...",
    b"...06500540540..",
    b"....065353220...",
    b"....8bbbcbaa0...",
    b"....0988c988a0..",
    b"...0655394310a0.",
    b"..0655439b42200.",
    b"..0644449a43320.",
    b".0654444a944320.",
    b"0644444484443320",
    b"0544444444444320",
    b"0443444443444320",
    b"0445444444543210",
    b".04333344432110.",
    b"..011111111110..",
    b"...0000000000...",
];

const FULL: [&[u8; 16]; 16] = [
    b"....00..00.00...",
    b"...06500540540..",
    b"....065353220...",
    b"....8bbbcbba0...",
    b"...0988ac988a00.",
    b"..0655449a43200.",
    b".0655449b4433310",
    b"0654444ab4444320",
    b"0544444989444320",
    b"05444498ba944320",
    b"0444448cb9844320",
    b"0443448998843320",
    b"0445444334433210",
    b"0433334444322210",
    b".0111111111110..",
    b"..000000000000..",
];

const PILLOW: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b".00.00000000.00.",
    b".06065555556050.",
    b".06665444445550.",
    b"0565544444445540",
    b"0544444334444440",
    b"0454443225444340",
    b"0345544554455420",
    b"0344544444454320",
    b"0123334444333210",
    b"0232242222422320",
    b".01001111110010.",
    b".00..000000..00.",
    b"................",
];

const BED: [&[u8; 16]; 16] = [
    b"................",
    b".........000....",
    b".......00ffe00..",
    b".....00ffeefee00",
    b"....06efeeefddc0",
    b"...06546edddccb0",
    b"..0654446ddcbcc0",
    b".06554444531b90.",
    b"06554444331a90b0",
    b"044444331a910.90",
    b"0344331ba900..00",
    b"0ba311a980......",
    b"098ba9800.......",
    b"0800980.........",
    b"00..0b0.........",
    b"....000.........",
];
