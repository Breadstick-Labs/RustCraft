//! Ancient flowers and beetroot. The pitcher has a buried pod while growing,
//! a leafy foot after replanting and a separate, whole-plant portrait.
use super::{Rgba, RgbaImage, is_original_face};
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
type Palette = [u32; 16];

// Two plants per row. Broad red shoulders emerge below the final leaf fan.
const BEETS: [Drawing; 4] = [
    &[
        b".54.45...43.54..",
        b"..3282....1723..",
        b"....7......6....",
    ],
    &[
        b"..54.45..544....",
        b".53283..23.4....",
        b"..318...421832..",
        b"....7......6....",
        b"....6......6....",
    ],
    &[
        b"....54.......54.",
        b".4333.4.45..33..",
        b".3432.53.34.72..",
        b".282174..28.2.45",
        b"..7283....17273.",
        b"...771....67....",
        b"..9876....a876..",
    ],
    &[
        b"....54.......54.",
        b".54343..443.43..",
        b"343873.5.334322.",
        b"23182342..32472.",
        b".327283...273324",
        b".3673.24.328732.",
        b"...1861...17831.",
        b"..ba987..9ba876.",
        b".a99876..998876.",
    ],
];
const GREENS: Palette = [
    0x18341b, 0x28501e, 0x397022, 0x54972a, 0x80be35, 0xb1da55, 0x661734, 0x912038, 0xba2136,
    0xde343b, 0xf35646, 0xff9171, 0, 0, 0, 0,
];

// A jade rosette, then a pale spear. The open flower has three tiers of
// petals and violet tips on the recurved outer leaves.
const FIRE: Palette = [
    0x0d3931, 0x115244, 0x1a7660, 0x299575, 0x52b488, 0x93d792, 0x542c64, 0x80448a, 0xb54220,
    0xe3501c, 0xfa7920, 0xffa129, 0xffca3d, 0xffe766, 0xfff3a0, 0xfffde0,
];
const TORCH: [Drawing; 3] = [
    &[
        b"........4.......",
        b".......43.......",
        b"...43..32.......",
        b"....32131.34....",
        b".....212232.....",
        b"......111.......",
        b".......0........",
    ],
    &[
        b"........5.......",
        b".......54.......",
        b".......d4.......",
        b".......c32......",
        b".......421.43...",
        b"....32.21.32....",
        b"..432212132.....",
        b"..2..1112.......",
        b".....32103......",
        b"......2101......",
        b".......00.......",
    ],
    &[
        b".........e......",
        b"........ef......",
        b"......dddc......",
        b"......cebcc.....",
        b".....bbbaac.....",
        b".....aab9a9.....",
        b".....99889.3....",
        b"...4..808..247..",
        b"6723..12.231..7.",
        b".6.1212211..4346",
        b".....2021.432...",
        b"..732211121.....",
        b".61.21100237....",
        b".....1001.26....",
        b".......01.......",
    ],
];

// The pot panels run from x=3 to 13 and y=5 to 15 in the cell. The
// planting line therefore samples row ten, not the bottom of the tile.
const IN_POT: Drawing = &[
    b"........e.......",
    b".......fd.......",
    b"......cdbc......",
    b"......ba9a......",
    b"......a899......",
    b"....43.12..47...",
    b"...722112231....",
    b"...6.21112.76...",
    b".....310022.....",
    b".......01.......",
];
const LILY: Palette = [
    0x273e28, 0x415832, 0x5c7935, 0x849c38, 0xb8c351, 0xe2db77, 0x382646, 0x66375d, 0x403870,
    0x61539d, 0x8971cc, 0xbea0f4, 0x34708f, 0x43a6b1, 0x74dbcb, 0xb8f6da,
];
const SPROUT: Drawing = &[
    b"......5.........",
    b"......43........",
    b"......32........",
    b"......23.54.....",
    b"....43.2233.....",
    b"...532.212......",
    b"....23121.43....",
    b".....122123.....",
    b".....21.12......",
    b".......01.......",
    b".......01.......",
];
const CURL: Drawing = &[
    b".........4......",
    b"........43......",
    b".......331......",
    b"......431.......",
    b"......342.......",
    b"....54.21.......",
    b"....33121.......",
    b".....2231.43....",
    b"...4..12323.....",
    b"...42.1211......",
    b"....22101.......",
    b".....2101.......",
    b".......00.......",
];
const CLOSED: Drawing = &[
    b"........4.......",
    b".......349......",
    b"......34aa9.....",
    b".....23a9b88....",
    b".....289bb98....",
    b".....39aa986....",
    b".....2349881....",
    b".....3dea821....",
    b".....3edd821....",
    b".....2ddc832....",
    b"......1cca2.....",
    b"......12331.....",
    b".......21.......",
    b".......21..543..",
    b".......21.432...",
    b"..543..2122.....",
    b"....32.211...4..",
    b"....23221..343..",
    b".....2121.432...",
    b".442..21123.....",
    b"...3212012......",
    b".....21011......",
    b"......110.......",
    b".......10.......",
];
// A single stalk from hood to root. Split below the widest part of
// the bell so the highlights meet across the cell boundary.

const PITCHER: Drawing = &[
    b"........b.......",
    b"......bbaaa.....",
    b".....abbaaa9....",
    b"....a9999888....",
    b".....96.666.....",
    b".....8..67......",
    b"....aa977788....",
    b"...ab96666689...",
    b"...998677668c...",
    b"....ca99988c....",
    b"...dfeddcdcce...",
    b"..ceffeeddeedc..",
    b"..defffeedddec..",
    b"..cdfffeddeedc..",
    b"...deeeddadc....",
    b"...cdddddccc....",
    b"....cdcccca.....",
    b".....89a898.....",
    b"......989c......",
    b".......31.......",
    b"..45...31..454..",
    b"...32..21.332...",
    b"....32.21222....",
    b".4...3221...54..",
    b".43..2111..432..",
    b"..321.2101232...",
    b"...32111121.....",
    b".....21101......",
    b"......1101......",
];
const LEAF_FOOT: Drawing = &[
    b"......2101......",
    b"......1101......",
    b".......01.......",
];
const PORTRAIT: Drawing = &[
    b".......ba.......",
    b".....bbbaaa.....",
    b"....99988898....",
    b".....86.67......",
    b"....b9998989....",
    b"...a96666668....",
    b"....ca9889ac....",
    b"...deedcddec....",
    b"...dfeeddeec....",
    b"...ceeedddcc....",
    b"....ddcdcc9.....",
    b".....caaa99.....",
    b"...54.982..43...",
    b"....32.31223....",
    b"....232112......",
    b".....21101......",
];

const HUSK: Palette = [
    0x4b3028, 0x63402e, 0x815139, 0x9e6c45, 0xb38450, 0xd19e60, 0xe8bc72, 0xffd079, 0x747135,
    0x9c9544, 0xb5ae50, 0xd1c461, 0, 0, 0, 0,
];
const WALL: Drawing = &[
    b"...5655666565...",
    b"...4534454534...",
    b"...2343223322...",
    b"...1222122111...",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    let mut paint = |slot: u32, id, palette: Palette, top: u32, rows: Drawing| {
        let parent = source(id);
        let look = is_original_face(pack, parent / 3, 0);
        let colors = palette;
        for (j, row) in rows.iter().enumerate() {
            for (i, &mark) in row.iter().enumerate() {
                if mark == b'.' {
                    continue;
                }
                let (x, y) = (i as u32, (top + j as u32) % 16);
                let ink = char::from(mark).to_digit(16).unwrap() as usize;
                let [_, r, g, b] = colors[ink].to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if !look {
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
            b".....6ba655.....",
            b".....559ba6.....",
            b".....658895.....",
            b".....564555.....",
            b".....445544.....",
        ],
    );
    paint(
        22,
        4368,
        HUSK,
        3,
        &[
            b"...5576666545...",
            b"...6566656655...",
            b"...6656576765...",
            b"...565ba95554...",
            b"...665aa8ab54...",
            b"...556489aa54...",
            b"...4555489655...",
            b"...4556555544...",
            b"...4545544454...",
            b"...3444443433...",
        ],
    );
    for slot in [20, 23] {
        paint(
            slot,
            4368,
            HUSK,
            3,
            &[
                b"...1221212210...",
                b"...2322211121...",
                b"...2133221211...",
                b"...1222112221...",
                b"...2321011210...",
                b"...1210011311...",
                b"...1221112221...",
                b"...2122111211...",
                b"...1112221100...",
                b"...0111100110...",
            ],
        );
    }
    sheet
}

#[test]
fn the_first_leaf_is_visible_at_every_farmland_height() {
    // The bottom row sits in the one-texel recess in tilled ground.
    let art = sheet(&crate::textures::original());
    for (slot, height) in [3, 5, 7, 9, 7, 11, 15].into_iter().enumerate() {
        let visible = |y| (0..16).any(|x| art[(slot as u32 * 16 + x, y)][3] != 0);
        assert_eq!((0..16).find(|&y| visible(y)), Some(16 - height));
        assert!((16 - height..16).all(visible));
    }
}

#[test]
fn ancient_atlas_has_two_palettes_and_unbroken_pitcher_stems() {
    let sheets =
        [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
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
