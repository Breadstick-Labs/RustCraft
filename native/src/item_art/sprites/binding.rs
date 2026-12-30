//! A cover stamp for each spell. Gold studs follow the bevel of the
//! binding to show the rank. Mixed books use two interlocked leaves.
use super::{Sprite, Stack};
use rustcraft_survival::enchant::{
    FLAME, FROST_WALKER, INFINITY, LUCK_OF_THE_SEA, LUNGE, LURE, POWER, PUNCH, SOUL_SPEED,
};

type Seal = [&'static [u8; 5]; 5];

#[rustfmt::skip]
const SIGILS: [(u8, Seal); 26] = [
    (FROST_WALKER, [b"1.1.1", b".121.", b"11211", b".121.", b"1.1.1"]),
    (LUCK_OF_THE_SEA, [b".1.1.", b"11111", b".121.", b"11111", b"..1.."]),
    (LURE, [b"...21", b"...1.", b"...1.", b"1..1.", b".11.."]),
    (SOUL_SPEED, [b"1.1..", b".1.1.", b"1.1.1", b".1.1.", b"1.1.."]),
    (0, [b".111.", b"11211", b"11111", b".111.", b"..1.."]), // guard
    (1, [b".121.", b"11.11", b".121.", b"11211", b".111."]), // heat
    (2, [b"...11", b"..211", b".12.1", b".111.", b"1...."]), // feather
    (3, [b"1...1", b".1.1.", b"..2..", b".1.1.", b"1...1"]), // blast
    (4, [b"11...", b"11.11", b"..2.1", b".1.1.", b".11.1"]), // arrow
    (5, [b".11..", b"1..1.", b".11.1", b"...1.", b".11.."]), // air
    (6, [b".1..1", b"1.11.", b".....", b".1..1", b"1.11."]), // wave
    (16, [b"....1", b"...1.", b"1.2..", b".1...", b"1.1.."]), // sword
    (17, [b".111.", b"11111", b"1.1.1", b".111.", b".1.1."]), // undead
    (18, [b"1.1.1", b".111.", b"11211", b".111.", b"1...1"]), // spider
    (19, [b".1...", b"..1..", b"11121", b"..1..", b".1..."]), // push
    (20, [b"...1.", b".1.1.", b".1111", b"11.21", b".111."]), // blaze
    (21, [b"..1..", b".121.", b"12.21", b".121.", b"..1.."]), // prize
    (32, [b".111.", b"....1", b"..1.1", b".1..1", b"1...."]), // pick
    (33, [b".1.1.", b"11111", b".1.1.", b"11111", b".1.1."]), // silk
    (34, [b"..11.", b".1..1", b"1.11.", b"1..1.", b".11.."]), // link
    (35, [b".111.", b"12.21", b"11111", b".1.1.", b"..1.."]), // gem
    (LUNGE, [b"....1", b"...11", b"..111", b".1...", b"1...."]),
    (POWER, [b".11..", b".1.1.", b"12111", b".1.1.", b".11.."]),
    (PUNCH, [b".111.", b"11111", b"1211.", b"1111.", b".11.."]),
    (FLAME, [b"..1..", b".11.1", b"11211", b"11.11", b".111."]),
    (INFINITY, [b".....", b".1.1.", b"1.2.1", b".1.1.", b"....."]),
];

const MIXED: Seal = [b".11..", b"1.21.", b"1...1", b".12.1", b"..11."];

// Reuse the space after the four torch mounts. Keep the original Frost
// Walker I address. Five columns per spell, except the last two which
// only have rank I. Ignore prior anvil work when choosing a cover.
const FIRST: u32 = 792;
const FROST: u32 = 1009;
const BOUND: u32 = FIRST;

fn seal(s: Stack) -> Option<(usize, u8)> {
    let marks = s.spells();
    let mut entries = SIGILS
        .iter()
        .enumerate()
        .filter_map(|(index, &(spell, _))| {
            let rank = marks.level(spell);
            (rank > 0).then_some((index, rank))
        });
    let first = entries.next()?;
    entries.next().is_none().then_some(first)
}

pub(super) fn tile(s: Stack) -> u32 {
    match seal(s) {
        Some((0, 1)) => FROST,
        Some((25, 1)) => FIRST + 121,
        Some((index, rank)) => FIRST + (index as u32) * 5 + u32::from(rank) - 1,
        None => BOUND,
    }
}

pub(super) fn draw(c: &mut Sprite, stack: Stack) {
    match stack.id {
        339 => c.portrait(&PAPER, &PARCHMENT),
        421 => c.portrait(&TAG, &PARCHMENT),
        403 => enchanted(c, seal(stack)),
        846 => {
            c.portrait(&BOOK, &EMERALD);
            c.portrait(&KNOW, &EMERALD);
        }

        _ => {
            c.portrait(&BOOK, &LEATHER);
            match stack.id {
                340 => c.portrait(&PLAIN, &LEATHER),
                386 => {
                    c.portrait(
                        &QUILL,
                        &[
                            0x16172a, 0x303449, 0x435b79, 0x638ba3, 0x78aabd, 0xa6d0dc, 0xd9faf3,
                            0xfffff2,
                        ],
                    );
                }
                845 => {
                    c.portrait(
                        &WAX,
                        &[
                            0x251631, 0x451835, 0x743572, 0xad5782, 0x8e1629, 0xd22432, 0xfa4b33,
                            0xffa567,
                        ],
                    );
                }
                _ => unreachable!("binding {}", stack.id),
            }
        }
    }
}

// This tile has no single Creative entry. Only looted or merged books
// can contain more than one spell.
pub(super) fn mixed(sheet: &mut image::RgbaImage) {
    let mut c = Sprite::default();
    enchanted(&mut c, None);
    super::paint(sheet, [BOUND % 16 * 16, BOUND / 16 * 16], &c);
}

fn enchanted(c: &mut Sprite, binding: Option<(usize, u8)>) {
    c.portrait(
        &BOOK,
        &[
            0x201326, 0x42173a, 0x6c2447, 0x88265a, 0xae376b, 0xdb5091, 0xf377af, 0xfcbaca,
            0xa49078, 0xcdbaa1, 0xf9e4ac, 0xfff6cd, 0xb0642e, 0xdf9d39, 0xffe289, 0xfffef2,
        ],
    );
    let (seal, tint, rank) = if let Some((index, rank)) = binding {
        let (id, sigil) = SIGILS[index];
        let tint = match id {
            FROST_WALKER | 2 | 5 | 6 => [92, 209, 255],
            LURE | LUCK_OF_THE_SEA | 21 | 35 => [110, 248, 186],
            SOUL_SPEED | 0 | 3 | 4 => [207, 175, 255],
            1 | 20 | FLAME => [255, 164, 48],
            16..=19 | LUNGE => [255, 215, 117],
            32..=34 => [91, 247, 232],
            _ => [255, 181, 219],
        };
        (sigil, tint, rank)
    } else {
        (MIXED, [255, 219, 129], 0)
    };
    c.stamp([5, 3], &seal, &[[44, 26, 55], tint, [255, 255, 241]]);
    c.stamp([13, 1], &[b".0.", b"010", b".0."], &[tint, [255, 255, 241]]);
    for i in 0..usize::from(rank) {
        c.stamp(
            [4 + 2 * i, 11 - i],
            &[b"10"],
            &[[72, 30, 59], [255, 233, 134]],
        );
    }
}

const PARCHMENT: [u32; 16] = [
    0x292130, 0x5b393f, 0x967764, 0xb6a790, 0xd7ccb6, 0xf0e9cd, 0xfffff1, 0xfffae4, 0x473749,
    0x784f50, 0xb17445, 0xe2a966, 0xfcca76, 0xfff09e, 0xb43832, 0xfd6940,
];
const EMERALD: [u32; 16] = [
    0x122334, 0x113b44, 0x175758, 0x14775e, 0x24926a, 0x49ba75, 0x7ae5ac, 0x97f9c4, 0xa49078,
    0xcdbaa1, 0xf9e4ac, 0xfff6cd, 0xb0642e, 0xdf9d39, 0xffe289, 0xfffef2,
];
const LEATHER: [u32; 16] = [
    0x221825, 0x401927, 0x662521, 0x923d22, 0xb8562b, 0xd47432, 0xf29949, 0xffc876, 0xa49078,
    0xcdbaa1, 0xf9e4ac, 0xfff6cd, 0xb0642e, 0xdf9d39, 0xffe289, 0xfffef2,
];

const PAPER: [&[u8; 16]; 16] = [
    b"................",
    b"......0000000...",
    b"...0006666600...",
    b"..065555555430..",
    b"..0555533332210.",
    b"..0654455665550.",
    b"..0653333455650.",
    b"..0555655555640.",
    b"..0553333335540.",
    b"..0455555556540.",
    b"..0453433355540.",
    b"..0455555555540.",
    b".0355644444430..",
    b".0344322222220..",
    b"..000000000000..",
    b"................",
];

const TAG: [&[u8; 16]; 16] = [
    b"..........00000.",
    b".........0fffe00",
    b"........0f000.e0",
    b".......0f00..0e0",
    b"......00dbe..e0.",
    b".....0dda0eeee0.",
    b"....0dddddbe0...",
    b"...0dd71ddb0....",
    b"..0dd71ddb0.....",
    b".0dd71ddb0......",
    b"0dd7d1db0.......",
    b"0d71ddb0........",
    b"0dddba0.........",
    b".0dba0..........",
    b"..0a0...........",
    b"...0............",
];

const BOOK: [&[u8; 16]; 16] = [
    b"........0000....",
    b"......0067640...",
    b"....006544340...",
    b"..00654443340...",
    b".0754444443310..",
    b"064444444433210.",
    b"0544444444333c10",
    b"03444444433321b0",
    b"0143444433321ba0",
    b".0243433321bba0.",
    b".01233321bba010.",
    b"..012321bba010..",
    b"...0111bba010...",
    b"....01bba010....",
    b".....08010......",
    b"......000.......",
];

const QUILL: [&[u8; 16]; 16] = [
    b".............000",
    b"...........00770",
    b"..........07660.",
    b".........077560.",
    b"........0762570.",
    b".......0762450..",
    b".......0624510..",
    b".......025510...",
    b"......03510.....",
    b".....0310.......",
    b"....031.........",
    b"...01...........",
    b"................",
    b"................",
    b"................",
    b"................",
];

const WAX: [&[u8; 16]; 16] = [
    b"..........00....",
    b".........0320...",
    b"........03210...",
    b".......03210....",
    b"......03110.....",
    b".....044440.....",
    b"....04766640....",
    b"....04665540....",
    b"....04555540....",
    b".....044440.....",
    b".....03210......",
    b"....03210.......",
    b"....03210.......",
    b"....0210........",
    b"....010.........",
    b"................",
];

const PLAIN: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b"......11111.....",
    b".....1ceded1....",
    b"....1cc333c1....",
    b"....1d33c3d1....",
    b".....1d333c1....",
    b"......1ddc11....",
    b".......111......",
    b"................",
    b"................",
    b"................",
    b"................",
    b"................",
    b"................",
];

const KNOW: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b".......e........",
    b"......1f1.......",
    b"......dfd.......",
    b".....1dfd1......",
    b"...1defffeed1...",
    b".....1ded1......",
    b"......ded.......",
    b".......d........",
    b".......d........",
    b"................",
    b"................",
    b"................",
    b"................",
    b"................",
];

#[test]
fn each_rank_has_a_cover_and_anvil_work_does_not_change_the_ink() {
    use super::{origin, sheet};
    let mut addresses = std::collections::HashSet::new();
    let mut covers = std::collections::HashSet::new();
    for s in rustcraft_survival::creative::variants().filter(|s| s.id == 403) {
        let [x, y] = origin(s);
        let slot = tile(s);
        assert!(slot == FROST || (FIRST + 1..916).contains(&slot));
        assert!(addresses.insert(slot), "{s:?}");
        let pixels =
            std::array::from_fn::<_, 256, _>(|i| sheet()[(x + i as u32 % 16, y + i as u32 / 16)]);
        assert!(pixels.iter().any(|p| p[3] != 0));
        assert!(covers.insert(pixels), "{s:?}");
        // The three-bit sentinel separates prior work from enchantment data.
        for prior in 1..8 {
            let worked = Stack {
                meta: s.meta | ((7 | prior << 3) << 13),
                ..s
            };
            assert!(worked.valid());
            assert_eq!(origin(worked), [x, y]);
        }
    }
    assert_eq!(addresses.len(), 81);
    let mixed = Stack {
        meta: 256 | 1 | 4,
        ..Stack::one(403)
    };
    assert!(mixed.valid());
    assert_eq!(mixed.spells().names().count(), 2);
    assert!(addresses.insert(tile(mixed)));
    let [x, y] = origin(mixed);
    assert_eq!(sheet()[(x + 6, y + 3)].0, [255, 219, 129, 255]);
}
