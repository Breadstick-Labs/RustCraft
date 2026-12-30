//! Brambles, tubers, ribbed cocoa pods and carved winter squash.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2505;
pub(crate) const TOP: u32 = 2208;
pub(crate) const HEIGHT: u32 = 32;
pub(crate) const STEM: u32 = FIRST + 14;
pub(crate) const LEAVES_TILE: u32 = FIRST + 31;
const LAST: u32 = 31;

const BUSH: u16 = 4253;
const POD: u16 = 4254;
const CROP: u16 = 4255;
const CARVED: u16 = 4256;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot <= LAST)
}

pub(crate) fn berry(age: u8) -> u32 {
    debug_assert!(age < 4);
    FIRST + u32::from(age)
}

pub(crate) fn potato(age: u8) -> u32 {
    FIRST + [4, 4, 5, 5, 6, 6, 6, 7][usize::from(age)]
}

pub(crate) fn cocoa(age: u8, face: u32) -> u32 {
    debug_assert!(age < 3);
    FIRST + if face == 0 { 8 } else { 11 } + u32::from(age)
}

// North, east, south, west. Stem tip bends toward the carved face.
pub(crate) fn pumpkin_top(turn: u8) -> u32 {
    FIRST + [16, 24, 25, 26][usize::from(turn)]
}

pub(crate) fn tile(block: rustcraft_voxel::Block, face: u32) -> Option<u32> {
    match block.launch_id() {
        BUSH => Some(berry(block.sweet_berry_age().unwrap())),
        POD if face == 3 => Some(STEM),
        POD => Some(cocoa(block.cocoa_age().unwrap(), face)),
        CROP => Some(potato(block.potato_age().unwrap())),
        CARVED if face == 1 => Some(pumpkin_top(block.plant_turn().unwrap())),
        // Inventory projection stores front, crown and flank. Reserve
        // the fourth selector for the underside of the world model.
        CARVED if face == 2 => selector(CARVED, 3),
        CARVED if face == 3 => selector(CARVED, 2),
        4273 | 4274 => {
            // The X and Z projection axes both increase with world coordinates.
            let positive = matches!(block.plant_turn(), Some(1 | 2));
            Some(FIRST + 27 + 2 * u32::from(block.launch_id() - 4273) + u32::from(positive))
        }
        id => selector(id, face),
    }
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    match id {
        BUSH => Some(berry(3)),
        POD => Some(cocoa(2, face)),
        CROP => Some(potato(7)),
        // Front, stalk, base, then uncut rind for the other three sides.
        CARVED => Some(FIRST + 15 + face.min(3)),
        _ => None,
    }
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    (657..=661)
        .contains(&id)
        .then(|| FIRST + 19 + u32::from(id - 657))
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        BUSH | 657 => 18 * 3,
        POD | 658 => 17 * 3,
        CROP | 659..=661 => 59 * 3,
        CARVED => 86 * 3 + face.min(2),
        4273 => 105 * 3,
        4274 => 104 * 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        BUSH => [56, 106, 58],
        POD => [167, 89, 39],
        CROP => [105, 144, 48],
        CARVED => [205, 101, 24],
        4273 => [142, 154, 53],
        4274 => [189, 133, 39],
        657 => [189, 34, 56],
        658 => [112, 63, 40],
        659 => [209, 149, 68],
        660 => [202, 121, 46],
        661 => [150, 154, 58],
        _ => unreachable!(),
    }
}

type Drawing = &'static [&'static [u8; 16]];

const SAPLING: Drawing = &[
    b".........54.....",
    b"........343.....",
    b"....45.23.......",
    b"....432213.43...",
    b".....211.233....",
    b"...43211022.....",
    b"...32.101.34....",
    b".......00.......",
];

const CANES: Drawing = &[
    b".......54.......",
    b".......32.......",
    b"...45..21..54...",
    b"...434.124332...",
    b"....23.1132.2...",
    b"..4..3211.4.54..",
    b".432..21.22343..",
    b".2333321.212....",
    b"...2110211211.4.",
    b"..4432110101233.",
    b".43..12011.32...",
    b"...32110102.....",
    b"..22.2101223....",
    b".......00.......",
];

const BRAMBLE: Drawing = &[
    b"........54......",
    b"...54..23433....",
    b"...434.1213..45.",
    b"..3223..211..34.",
    b".45.21231213232.",
    b".32332110132..34",
    b"..232130211.222.",
    b"54.3212210223334",
    b".3343121111.2343",
    b".2321121.01211..",
    b"4.321010121.543.",
    b"34321.211023432.",
    b".21233210121.2..",
    b"..2312201021....",
    b".231..1102.231..",
    b"......101.......",
];

const SHOOTS: Drawing = &[
    b"...........44...",
    b".453..4..433.54.",
    b"..32223..23222..",
    b"...11......11...",
];
const LEAVES: Drawing = &[
    b"..45.......54...",
    b"..43.54.43.34...",
    b".34332.34322.54.",
    b"..3323...232233.",
    b"..1213...2121...",
    b"...11......11...",
];
const BUDS: Drawing = &[
    b"....54.......55.",
    b".44.43...543.34.",
    b"5533235..3432334",
    b"43323234..343322",
    b"34332.32.321233.",
    b".221332..211232.",
    b"..2121.43.1211..",
    b"...01433..121...",
    b"...11......11...",
];
const HARVEST: Drawing = &[
    b"..54..4.....54..",
    b".443.45...43.55.",
    b".333432..453333.",
    b"54332332.342233.",
    b".322212..3332213",
    b".31122.4..21233.",
    b"..221234..1211..",
    b"..3101..33201...",
    b".89887....99887.",
    b".878766..888776.",
];

// Fruit-bearing stems have one bent leader and a short perpendicular
// spray. The bend terminates at the fruit wall, ten texels above grade.
const MELON: Drawing = &[
    b"...4543.........",
    b".4432322........",
    b"332..223........",
    b"21.342.32.......",
    b"..3322122.......",
    b"....32212.......",
    b".......21.43....",
    b".......11232....",
    b"....42121.......",
    b".....1121.......",
    b".......10.......",
];
const PUMPKIN: Drawing = &[
    b"....54..........",
    b"..433342........",
    b"2432.243........",
    b"32....32........",
    b"......221.4.....",
    b"....3221133.....",
    b"....21.112......",
    b".....24321......",
    b"......211.......",
    b".......21.......",
    b".......10.......",
];
const TENDRIL: Drawing = &[
    b"..........44....",
    b"....43....32....",
    b"....332.3212....",
    b"......2112......",
    b".....32213......",
    b".......21.......",
    b".......10.......",
];

const CLUSTER: Drawing = &[
    b"................",
    b"...0000...00....",
    b"...05430.030....",
    b"....0433010.000.",
    b".....0112003430.",
    b"....6666101320..",
    b"...6988760066...",
    b"..068877669876..",
    b"..0677766988776.",
    b"..1066666877766.",
    b".010.69876666...",
    b".00.6988776.....",
    b"....6887776.....",
    b"....677776......",
    b".....6666.......",
    b"................",
];

const BEANS: Drawing = &[
    b"......0000......",
    b".....065430.....",
    b"..00.053230.....",
    b".0650041230.....",
    b".054303120.000..",
    b".04320000.06540.",
    b"..0210065044320.",
    b"...000541043210.",
    b"..000043203110..",
    b".065430210000...",
    b".0542300065430..",
    b".043120.053120..",
    b"..0320...0210...",
    b"...00.....00....",
];

const RAW: Drawing = &[
    b".......00000....",
    b".....00566540...",
    b"....0566653350..",
    b"...05554445440..",
    b"..0566344454320.",
    b".05665443344320.",
    b".0455444454320..",
    b".0344344433220..",
    b".023344332210...",
    b"..0122221100....",
    b"...0000000......",
    b"................",
    b"................",
];
const BAKED: Drawing = &[
    b"........0000....",
    b"......0045430...",
    b"....0044321330..",
    b"...05432167520..",
    b"..0432167875100.",
    b"..0326788751230.",
    b".04277875124320.",
    b".03277512443220.",
    b".0215124433210..",
    b"..01343322100...",
    b"...01111100.....",
    b"....00000.......",
    b"................",
    b"................",
];
const BLIGHT: Drawing = &[
    b"............00..",
    b"...........0970.",
    b".00....0000870..",
    b".097000566770...",
    b"..087955554470..",
    b"...08774444540..",
    b"..0566887444320.",
    b".05665987443320.",
    b".0455477444320..",
    b".0734344788220..",
    b".087744389710...",
    b"..0772227700....",
    b"...0000000......",
    b"................",
    b"................",
];

fn cutout(slot: u32, x: u32, y: u32) -> Option<usize> {
    // A berry grows at the elbow of a cane. A pale upper-left facet
    // keeps the fruit visible even in the shade of a second plane.
    if matches!(slot, 2 | 3) {
        let elbows = [(3, 4), (10, 9), (9, 1), (12, 5), (1, 9), (6, 7), (6, 11)];
        for (u, v) in elbows.into_iter().take(if slot == 2 { 2 } else { 7 }) {
            if (u..u + 3).contains(&x) && (v..v + 3).contains(&y) {
                let mark = match (x - u, y - v) {
                    (0 | 2, 2) | (2, 0) => 6,
                    (0, 0) => 9,
                    (1, 0 | 1) | (0, 1) => 8,
                    _ => 7,
                };
                return Some(mark);
            }
        }
    }
    let rows = match slot {
        0 => SAPLING,
        1 => CANES,
        2 | 3 => BRAMBLE,
        4 => SHOOTS,
        5 => LEAVES,
        6 => BUDS,
        7 => HARVEST,
        19 => CLUSTER,
        20 => BEANS,
        21 => RAW,
        22 => BAKED,
        23 => BLIGHT,
        27 | 28 => MELON,
        29 | 30 => PUMPKIN,
        31 => TENDRIL,
        _ => unreachable!(),
    };
    let row = (y as usize).checked_sub(16 - rows.len())?;
    let mark = rows[row][x as usize];
    (mark != b'.').then(|| usize::from(mark - b'0'))
}

// A side can project onto X or Z, from either end of the cell. Repeat
// the ribs across both axes, fitting even the youngest four-pixel pod.
// All three shoulders begin four pixels down from the top of the log.
fn pod(slot: u32, x: u32, y: u32) -> usize {
    if slot == 14 {
        return match y {
            0 | 1 => 3,
            2 => 2,
            _ => 1,
        };
    }

    if slot >= 11 {
        let u = x.min(15 - x);
        let v = y.min(15 - y);
        return match (u.min(v), u.max(v)) {
            (1, _) | (_, 4) => 2,
            (3, 6) | (5, 7) => 5,
            (2, _) | (5, 5) | (7, 7) => 3,
            _ => 4,
        };
    }
    // A narrow glint on alternating shoulders turns into longer ribs
    // on the older pods. Round off the ends toward the umber base.
    let base = 8 + 2 * (slot - 8);
    let rib = [1, 2, 4, 3, 2, 4, 1, 3][x.min(15 - x) as usize];
    match y {
        4 => 1 + rib / 2,
        5..=6 if rib == 4 => 5,
        5..=6 => rib + 1,
        _ if y >= base => usize::from(rib == 4),
        _ if y == base - 1 => rib / 2,
        _ => rib,
    }
}

// The lower lip of each cut catches a narrow band of light. Mirror the
// teeth so the grin reads the same from either horizontal UV direction.
fn squash(slot: u32, x: u32, y: u32) -> usize {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if slot == 15 {
        match (u, y) {
            (3, 3)
            | (3..=4, 4)
            | (2..=5, 5..=6)
            | (2, 9)
            | (2..=4 | 6..=7, 10)
            | (3..=7, 11)
            | (4..=5 | 7, 12) => return 0,
            (2..=5, 7) | (6, 12) | (4..=5 | 7, 13) | (2, 11) => return 6,
            _ => {}
        }
    }
    if matches!(slot, 16 | 17 | 24..=26) {
        if slot != 17 {
            match (x, y) {
                (7..=9, 4) | (7, 5..=6) => return 9,
                (6, 5..=7) | (10, 4..=5) | (6..=9, 9) => return 1,
                (8..=9, 5..=6) | (7..=9, 7) | (7..=8, 8) => return 8,
                (5 | 10, 7) | (5 | 6 | 9 | 10, 8) => return 7,
                _ => {}
            }
        }
        // Each octant folds back into the stalk in short, offset ribs.
        const END: [&[u8; 8]; 8] = [
            b"23432443",
            b".2345454",
            b"..235445",
            b"...24444",
            b"....2434",
            b".....523",
            b"......22",
            b".......2",
        ];
        return usize::from(END[v.min(u) as usize][u.max(v) as usize] - b'0');
    }
    let rind = match (u, y) {
        (0 | 4, _) => 3,
        (1, 3..=8) | (5, 5..=11) => 6,
        (1 | 5, _) | (2, 5..=9) => 5,
        (3, 10..=14) | (7, 2..=6) => 3,
        _ => 4,
    };
    rind - usize::from(v < 2) - usize::from(v == 0)
}

fn palette(slot: u32) -> &'static [u32] {
    match slot {
        0..=3 | 19 => &[
            0x182e22, 0x204733, 0x266344, 0x398055, 0x60a765, 0x98c969, 0x73122b, 0xb61931,
            0xe93346, 0xff9180,
        ],

        4..=7 => &[
            0x2d4518, 0x44671e, 0x5d8622, 0x7baa2e, 0xa2c648, 0xc4db69, 0x844a21, 0xbd7e32,
            0xe7a94a, 0xffdb72,
        ],

        8 | 11 | 14 => &[0x28361c, 0x405322, 0x68772a, 0x849434, 0x9fab3c, 0xbfc952],

        9 | 12 => &[0x573624, 0x7e562a, 0xa07237, 0xc59c4c, 0xdbb468, 0xfbe692],

        10 | 13 => &[0x552416, 0x81391a, 0xaa5227, 0xc9712b, 0xe19045, 0xfac47a],

        27 | 28 | 31 => &[0x344126, 0x526428, 0x889a31, 0xb6be49, 0xdeda62, 0xfbec92],

        29 | 30 => &[0x653b1b, 0x895321, 0xbb7e29, 0xde9c38, 0xf9c54d, 0xffe596],

        20 => &[
            0x301b17, 0x48241c, 0x683424, 0x834c31, 0xa86b45, 0xc88a59, 0xe9af77,
        ],

        21 | 23 => &[
            0x58361b, 0x825022, 0xac6e2d, 0xcb893b, 0xe0a64c, 0xf1c56a, 0xffdf87, 0x57662b,
            0x93aa34, 0xd2de55,
        ],

        22 => &[
            0x441e16, 0x743318, 0x93471e, 0xc0692a, 0xe19439, 0xcf8734, 0xefbc52, 0xffdb72,
            0xfff2ad,
        ],

        _ => &[
            0x28161a, 0x562519, 0x873618, 0xb44f1b, 0xda701d, 0xed8b26, 0xffb64b, 0x643a21,
            0x948433, 0xd1ba51,
        ],
    }
}

// Like other harvested items, the shared sprite sheet is pack independent.
pub(crate) fn portrait(tile: u32, x: u32, y: u32) -> Rgba<u8> {
    let slot = tile - FIRST;
    let Some(i) = cutout(slot, x, y) else {
        return Rgba([0; 4]);
    };
    let [_, r, g, b] = palette(slot)[i].to_be_bytes();
    Rgba([r, g, b, 255])
}

fn parent(slot: u32) -> u32 {
    match slot {
        0..=3 | 19 => source(BUSH, 0),
        4..=7 | 21..=23 => source(CROP, 0),
        8..=14 | 20 => source(POD, 0),
        27 | 28 | 31 => source(4273, 0),
        29 | 30 => source(4274, 0),
        15 => source(CARVED, 0),
        17 | 18 => source(CARVED, 2),
        _ => source(CARVED, 1),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..=LAST {
        let tile = parent(slot);
        let look = is_original_face(pack, tile / 3, tile % 3);

        let colors = palette(slot);
        for x in 0..16 {
            for y in 0..16 {
                let (u, v) = match slot {
                    28 | 30 => (15 - x, y),
                    24 => (y, 15 - x),
                    25 => (15 - x, 15 - y),
                    26 => (15 - y, x),
                    _ => (x, y),
                };
                let shade = match slot {
                    8..=14 => pod(slot, u, v),
                    15..=18 | 24..=26 => squash(slot, u, v),
                    _ => match cutout(slot, u, v) {
                        Some(i) => i,
                        None => continue,
                    },
                };

                let [_, r, g, b] = colors[shade].to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if !look {
                    let edit = pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)];
                    let base = super::pixel(tile / 3, tile % 3, u, v);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(slot: u32, x: u32, y: u32) -> (u32, u32) {
        (slot % 16 * 16 + x, slot / 16 * 16 + y)
    }

    #[test]
    fn atlas_reserves_distinct_tiles_for_each_drawing_and_pack() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 32), None);
        for id in [656, 662, 4252, 4257] {
            assert_eq!(selector(id, 0), None);
            assert_eq!(icon(id), None);
        }
        for (id, offset) in [(4253, 3), (4254, 10), (4255, 7), (4256, 15)] {
            assert_eq!(selector(id, 0).and_then(index), Some(offset));
            assert_eq!(icon(id), None);
        }
        for id in 657..=661 {
            assert_eq!(selector(id, 0), None);
            assert_eq!(icon(id).and_then(index), Some(19 + u32::from(id - 657)));
        }
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            for slot in 0..32 {
                let tile: Vec<_> = (0..256).map(|i| art[at(slot, i % 16, i / 16)]).collect();
                assert!(tile.iter().all(|p| p[3] == 255 || p.0 == [0; 4]));
                let count = tile.iter().filter(|p| p[3] != 0).count();
                match slot {
                    0..=7 | 27..=31 => assert!((1..256).contains(&count)),
                    19..=23 => assert!((65..180).contains(&count)),
                    _ => assert_eq!(count, 256),
                }
                assert!(seen.insert(tile), "{look:?} duplicate {slot}");
            }
        }
    }

    #[test]
    fn fruit_load_and_tuber_shoulders_signal_maturity() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let height = |slot| {
                16 - (0..16)
                    .find(|&y| (0..16).any(|x| art[at(slot, x, y)][3] != 0))
                    .unwrap()
            };
            for age in 0..4 {
                let slot = index(berry(age)).unwrap();
                assert_eq!(height(slot), [8, 14, 16, 16][age as usize]);
                assert_eq!(art[at(slot, 7, 15)][3], 255);
                let red = (0..256)
                    .filter(|i| {
                        let p = art[at(slot, i % 16, i / 16)];
                        p[0] > 90 && p[0] > p[1]
                    })
                    .count();
                assert_eq!(red, [0, 0, 18, 63][age as usize]);
            }
            for age in 0..8 {
                let slot = index(potato(age)).unwrap();
                assert_eq!(height(slot), [4, 4, 6, 6, 9, 9, 9, 10][age as usize]);
                for x in [4, 11] {
                    let shoulder = art[at(slot, x, 15)];
                    assert_eq!(shoulder[3], 255);
                    assert_eq!(shoulder[0] > shoulder[1], age == 7);
                }
            }
        }
    }

    #[test]
    fn the_five_harvests_are_recognizable_at_icon_scale() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let pixels = |id| {
                let slot = icon(id).and_then(index).unwrap();
                (0..256)
                    .map(move |i| at(slot, i % 16, i / 16))
                    .map(|xy| art[xy])
            };
            let sprouts = |id| pixels(id).filter(|p| p[1] > p[0]).count();
            assert!(pixels(657).filter(|p| p[0] > 140 && p[1] < 90).count() > 24);
            assert!(
                pixels(658)
                    .filter(|p| p[3] != 0)
                    .all(|p| p[0] > p[1] && p[1] < 210)
            );
            assert_eq!(sprouts(659), 0);
            assert_eq!(sprouts(660), 0);
            assert!(sprouts(661) > 12);
            let split = |id| pixels(id).filter(|p| p[1] >= 240).count();
            assert_eq!(split(659), 0);
            assert!(split(660) >= 4);
        }
    }

    #[test]
    fn cocoa_ribs_fit_each_wall_crop() {
        assert_eq!(index(STEM), Some(14));
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for age in 0..3 {
                let slot = index(cocoa(age, 0)).unwrap();
                assert_eq!(index(cocoa(age, 1)), Some(slot + 3));
                assert_eq!(cocoa(age, 1), cocoa(age, 2));
                let a = u32::from(age);
                let bottom = 8 + 2 * a;
                for start in [1, 6 - a, 11 - 2 * a] {
                    let mut low = 255;
                    let mut high = 0;
                    for x in start..start + 4 + 2 * a {
                        let p = art[at(slot, x, 5)];
                        low = low.min(p[1]);
                        high = high.max(p[1]);
                        assert!(p[1] > art[at(slot, x, bottom)][1]);
                        assert_eq!(p[0] > p[1], age != 0);
                    }
                    assert!(high - low >= 32);
                }
            }
        }
    }

    #[test]
    fn carved_grin_stays_on_one_face_and_the_stalk_turns_with_it() {
        assert_eq!(selector(4256, 1), Some(pumpkin_top(0)));
        assert_eq!(selector(4256, 2), Some(FIRST + 17));
        assert_eq!(selector(4256, 3), Some(FIRST + 18));
        for look in Look::ALL {
            let mut pack = look.terrain();
            let art = sheet(&pack);
            for (x, y) in [(3, 5), (12, 5), (7, 11)] {
                assert!(art[at(15, x, y)][0] < 60);
                assert!(art[at(18, x, y)][0] > 140);
            }
            pack[at(86 * 3 + 1, 7, 4)] = Rgba([0, 0, 0, 255]);
            let altered = sheet(&pack);
            let mut expected = art.clone();
            for (turn, (x, y)) in [(7, 4), (11, 7), (8, 11), (4, 8)].into_iter().enumerate() {
                let slot = index(pumpkin_top(turn as u8)).unwrap();
                let tip = at(slot, x, y);
                assert_eq!(art[tip], art[at(16, 7, 4)]);
                assert!(altered[tip][0] < art[tip][0]);
                expected[tip] = altered[tip];
            }
            assert_eq!(expected, altered);
        }
    }
}
