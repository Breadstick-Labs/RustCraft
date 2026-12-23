//! Ancient flowers and beetroot. The pitcher has a buried pod while growing,
//! a leafy foot after replanting and a separate, whole-plant portrait.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3561;
pub(crate) const TOP: u32 = 3264;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const POTTED: u32 = FIRST + 15;
pub(crate) const POD: u32 = FIRST + 18;
pub(crate) const ROOT: u32 = FIRST + 21;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&n| n < 24)
}

pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    let slot = match block.launch_id() {
        4367 => u32::from(block.beetroot_age()?),
        4371 => 4 + u32::from(block.torchflower_age()?),
        4370 => 6,
        4368 => match block.pitcher_age()? {
            0 => return Some(POD + face.min(2)),
            1 => 7,
            2 => 8,
            age => 9 + 2 * u32::from(age - 3) + u32::from(block.meadow_half()?),
        },
        4369 => 13 + u32::from(block.meadow_half()?),
        _ => return None,
    };
    Some(FIRST + slot)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    match id {
        4369 => Some(FIRST + 16),
        4370 => Some(FIRST + 17),
        _ => None,
    }
}

pub(crate) fn source(id: u16) -> u32 {
    match id {
        4367 => 59 * 3,
        4368 | 4369 => 37 * 3,
        4370 | 4371 => 38 * 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4367 => [111, 155, 47],
        4368 | 4369 => [76, 175, 174],
        4370 | 4371 => [238, 138, 40],
        _ => unreachable!(),
    }
}

type Drawing = &'static [&'static [u8; 16]];
type Palette = [[u32; 16]; 2];

// Two plants per row. Broad red shoulders emerge below the final leaf fan.
const BEETS: [Drawing; 4] = [
    &[
        b"..43..5...54....",
        b"...223.....32.4.",
        b"....1.......11..",
    ],
    &[
        b"....54....45....",
        b".43.43....34.54.",
        b".2232.4....2322.",
        b"...122....421...",
        b"....6......6....",
    ],
    &[
        b"...45.....54....",
        b"4..34.54..43.45.",
        b"34.32.43..32.34.",
        b".231332.432123..",
        b"..1612...21614..",
        b"...761....176...",
        b"..8766....6876..",
    ],
    &[
        b"...54......45...",
        b"45.43.4....34.54",
        b"33.32.54.4323.43",
        b"23.72.43.3217.32",
        b".277232...21722.",
        b".167613..431761.",
        b"..7861....1786..",
        b".9ba987..9ba987.",
        b".a99876..a98876.",
    ],
];
const GREENS: Palette = [
    [
        0x18341b, 0x28501e, 0x397022, 0x54972a, 0x80be35, 0xb1da55, 0x661734, 0x912038, 0xba2136,
        0xde343b, 0xf35646, 0xff9171, 0, 0, 0, 0,
    ],
    [
        0x18363b, 0x24523a, 0x327845, 0x61a23e, 0x9fc955, 0xd8df75, 0x58243e, 0x852242, 0xbd2852,
        0xe24754, 0xff755c, 0xffbc7d, 0, 0, 0, 0,
    ],
];

// A jade rosette, then a pale spear. The open flower has three tiers of
// petals and violet tips on the recurved outer leaves.
const FIRE: Palette = [
    [
        0x0d3931, 0x115244, 0x1a7660, 0x299575, 0x52b488, 0x93d792, 0x542c64, 0x80448a, 0xb54220,
        0xe3501c, 0xfa7920, 0xffa129, 0xffca3d, 0xffe766, 0xfff3a0, 0xfffde0,
    ],
    [
        0x183146, 0x1a5055, 0x21766a, 0x3aa087, 0x6dc49a, 0xbadc91, 0x502d6c, 0xaa5796, 0xad3040,
        0xee4836, 0xff7440, 0xffa43a, 0xffcf5b, 0xffea8c, 0xfff6ba, 0xfff8dc,
    ],
];
const TORCH: [Drawing; 3] = [
    &[
        b".........4......",
        b"....43..43......",
        b"....232.32......",
        b".....2121.43....",
        b"....4311232.....",
        b"...32.101..2....",
        b".......00.......",
    ],
    &[
        b"........e.......",
        b"......5dc.......",
        b"....3.4db3.43...",
        b"...432.41.32....",
        b"....3212112.....",
        b".....21212......",
        b"...43112134.....",
        b"..32.3101.23....",
        b"....21.01..2....",
        b"...1...10.......",
        b".......00.......",
    ],
    &[
        b".......ed.......",
        b"......efc.......",
        b"......decb......",
        b".....cdcbba.....",
        b"...7.bdbaca.7...",
        b"..63.abaa99.37..",
        b"...32.9a98.23...",
        b"....21.88.12....",
        b"..743112112347..",
        b".6...21212...6..",
        b"...43.101.34....",
        b"..72.310132.7...",
        b".6..21.01.12.6..",
        b"...71..10..17...",
        b".......00.......",
    ],
];

// The pot panels run from x=3 to 13 and y=5 to 15 in the cell. The
// planting line therefore samples row ten, not the bottom of the tile.
const IN_POT: Drawing = &[
    b".......ed.......",
    b"......dec.......",
    b"......cdbb......",
    b"....7.bba9.7....",
    b"....32.98.23....",
    b".....211112.....",
    b"...732101237....",
    b".....31013......",
    b"....71.01.17....",
    b".......10.......",
];
const LILY: Palette = [
    [
        0x273e28, 0x415832, 0x5c7935, 0x849c38, 0xb8c351, 0xe2db77, 0x382646, 0x66375d, 0x403870,
        0x61539d, 0x8971cc, 0xbea0f4, 0x34708f, 0x43a6b1, 0x74dbcb, 0xb8f6da,
    ],
    [
        0x1e3939, 0x365842, 0x59834c, 0x90af53, 0xc7d361, 0xffdf91, 0x392144, 0x923e69, 0x483573,
        0x6455a3, 0x9974cb, 0xe3acff, 0x306883, 0x40a2b2, 0x8ce2d1, 0xd6ffe0,
    ],
];
const SPROUT: Drawing = &[
    b"........54......",
    b".......543......",
    b".....4.432......",
    b".....34232......",
    b".....2312.4.....",
    b"......21232.....",
    b"......1212......",
    b".......21.......",
    b".......11.......",
    b".......10.......",
    b".......00.......",
];
const CURL: Drawing = &[
    b"......554.......",
    b".....54333......",
    b".....4.672......",
    b"........32......",
    b".....4..32......",
    b"....43.321......",
    b"....32121.34....",
    b".....212132.....",
    b"......1212......",
    b"...32.121.23....",
    b"....2110112.....",
    b".....11011......",
    b".......00.......",
];
const CLOSED: Drawing = &[
    b"......5544......",
    b".....443332.....",
    b".....3.221......",
    b"......7777......",
    b".....de66ed.....",
    b".....feddde.....",
    b"....4efeddd3....",
    b"....3deedcc3....",
    b"....43ddcc23....",
    b".....432123.....",
    b".....343232.....",
    b"......3221......",
    b"....4.3212......",
    b"....342112..4...",
    b".....23121.43...",
    b"...3.1212132....",
    b"...23101112.....",
    b"....211011..3...",
    b".....11011.32...",
    b"...32.10112.....",
    b"....211011......",
    b".....11011......",
    b"......1001......",
    b".......00.......",
];
// Paint a single continuous stalk. The renderer cuts the drawing between
// the lip and the lance-shaped bracts, leaving the veins aligned.
const PITCHER: Drawing = &[
    b".......baaa.....",
    b"......baa99a....",
    b".....aa98889....",
    b".....98.........",
    b"....bbaaaa9.....",
    b"....a9777769....",
    b".....876668.....",
    b".....d8668c.....",
    b"....efd88cde....",
    b"....feedcdee....",
    b"...deffeddec....",
    b"...deeededcc....",
    b"...dedddddcc....",
    b"....ddcdccc.....",
    b"..4.dcc9cc9.4...",
    b"..34.c8998.43...",
    b"...32.899.32....",
    b"...43234323.....",
    b"....323432.4....",
    b".....2232143....",
    b"..32.121232.....",
    b"...3211212..3...",
    b"....211011.32...",
    b".....1101121....",
    b"...2311011......",
    b"..32..101123....",
    b"....211011.23...",
    b"...21.1011......",
    b".....11011......",
];
const LEAF_FOOT: Drawing = &[
    b"...321101123....",
    b"..32..1011.23...",
    b"......1001......",
];
const PORTRAIT: Drawing = &[
    b"......baa9......",
    b".....aa8899.....",
    b".....9..........",
    b"....bbaaa99.....",
    b"....a977769.....",
    b"....de8668d.....",
    b"....feddcee.....",
    b"....efedded.....",
    b"....deddcdc.....",
    b"..43.dc9cc.34...",
    b"...321898132....",
    b"....2234321.....",
    b"...321121123....",
    b"..32.11011.23...",
    b"......101.......",
    b".......00.......",
];

const HUSK: Palette = [
    [
        0x4b3028, 0x63402e, 0x815139, 0x9e6c45, 0xb38450, 0xd19e60, 0xe8bc72, 0xffd079, 0x747135,
        0x9c9544, 0xb5ae50, 0xd1c461, 0, 0, 0, 0,
    ],
    [
        0x462637, 0x633843, 0x874f47, 0xb06e50, 0xc78552, 0xe7a55e, 0xf8c978, 0xffe59c, 0x646342,
        0x89994a, 0xb8bf60, 0xecdb79, 0, 0, 0, 0,
    ],
];
const WALL: Drawing = &[
    b"...6676556766...",
    b"...5445354544...",
    b"...4323234323...",
    b"...3212213212...",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    let mut paint = |slot: u32, id, palette: Palette, top: u32, rows: Drawing| {
        let parent = source(id);
        let look = builtin(pack, parent / 3, 0);
        let colors = palette[usize::from(look == Some(Look::Storybook))];
        for (j, row) in rows.iter().enumerate() {
            for (i, &mark) in row.iter().enumerate() {
                if mark == b'.' {
                    continue;
                }
                let (x, y) = (i as u32, (top + j as u32) % 16);
                let ink = char::from(mark).to_digit(16).unwrap() as usize;
                let [_, r, g, b] = colors[ink].to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if look.is_none() {
                    let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    for c in 0..3 {
                        let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                        pixel[c] = (i32::from(pixel[c]) + delta * i32::from(tint[3]) / 1275) as u8;
                    }
                }
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
            }
        }
    };
    for (slot, rows) in BEETS.iter().enumerate() {
        paint(slot as u32, 4367, GREENS, 16 - rows.len() as u32, rows);
    }
    for (i, rows) in TORCH.iter().enumerate() {
        paint(4 + i as u32, 4370, FIRE, 16 - rows.len() as u32, rows);
    }
    // The growing crop begins on the pod at y=3. Only the replanted
    // flower needs leaves all the way down to ground level.
    paint(7, 4368, LILY, 2, SPROUT);
    paint(8, 4368, LILY, 0, CURL);
    for (slot, rows) in [(9, CLOSED), (11, PITCHER), (13, PITCHER)] {
        let (upper, lower) = rows.split_at(rows.len() - 13);
        paint(slot, 4368, LILY, 0, lower);
        paint(slot + 1, 4368, LILY, 16 - upper.len() as u32, upper);
    }
    paint(13, 4369, LILY, 13, LEAF_FOOT);
    paint(15, 4370, FIRE, 1, IN_POT);
    paint(16, 4369, LILY, 0, PORTRAIT);
    paint(17, 4370, FIRE, 1, TORCH[2]);

    // The bottom side row wraps across y=0 to meet the farmland below.
    for slot in [18, 21] {
        paint(slot, 4368, HUSK, 13, WALL);
    }
    paint(
        19,
        4368,
        HUSK,
        5,
        &[
            b".....566665.....",
            b".....6baa96.....",
            b".....6a8895.....",
            b".....598895.....",
            b".....598894.....",
            b".....455544.....",
        ],
    );
    paint(
        22,
        4368,
        HUSK,
        3,
        &[
            b"...5666666555...",
            b"...6777776655...",
            b"...6766666554...",
            b"...676baa9654...",
            b"...665a889654...",
            b"...5659889554...",
            b"...5559889554...",
            b"...5555555544...",
            b"...4555555444...",
            b"...4444444433...",
        ],
    );
    for slot in [20, 23] {
        paint(
            slot,
            4368,
            HUSK,
            3,
            &[
                b"...1121111111...",
                b"...1222322111...",
                b"...1211111211...",
                b"...1212221121...",
                b"...2312001121...",
                b"...2211001121...",
                b"...1211111211...",
                b"...1211111211...",
                b"...1122222111...",
                b"...1111111100...",
            ],
        );
    }
    sheet
}

#[test]
fn ancient_atlas_has_two_palettes_and_unbroken_pitcher_stems() {
    let sheets = Look::ALL.map(|look| sheet(&look.terrain()));
    for slot in 0..24 {
        let [a, b] = sheets.each_ref().map(|art| {
            image::imageops::crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
        });
        assert_ne!(a, b, "slot {slot}");
        assert!(a.pixels().any(|p| p[3] != 0));
        assert_eq!(
            a.pixels().map(|p| p[3]).collect::<Vec<_>>(),
            b.pixels().map(|p| p[3]).collect::<Vec<_>>()
        );
    }
    assert_eq!(FIRST - 1929, TOP - 1632);
    for art in sheets {
        for slot in [9, 11, 13] {
            assert!(
                (0..16).any(|x| art[(slot * 16 + x, 0)][3] == 255
                    && art[((slot + 1) * 16 + x, 15)][3] == 255)
            );
        }
        for x in [7, 8] {
            assert_eq!(art[(15 * 16 + x, 10)][3], 255);
        }
        assert_ne!(art[(11 * 16 + 7, 15)][3], art[(13 * 16 + 7, 15)][3]);
    }
}
