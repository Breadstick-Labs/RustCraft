//! Warm seams for leather, dark links for chain and a cool bevel for plate.
use super::*;

fn palette(kind: u16) -> [Rgb; 8] {
    // Keep each material identical across the four icons and worn swatch.
    // Rim, shadow, midtone, light, reflection, piping, trim, clasp.
    const MATERIALS: [[u32; 8]; 7] = [
        [
            0x401f22, 0x713721, 0xa45227, 0xc37336, 0xe9a858, 0x522729, 0xdc9754, 0xffd371,
        ],
        [
            0x2c2a3c, 0x494959, 0x737781, 0x989ea0, 0xcfd5d8, 0x363443, 0x9fabb2, 0xc77e4d,
        ],
        [
            0x2e323d, 0x5b6676, 0xa9b4be, 0xd5d9d6, 0xf8fcf1, 0x424655, 0xe3eae4, 0xe5a448,
        ],
        [
            0x10273a, 0x186579, 0x21b5ac, 0x4bddc5, 0xb1ffe7, 0x0f4556, 0x80efd4, 0xeca75a,
        ],
        [
            0x5e2727, 0xa6521e, 0xeca11a, 0xffd447, 0xfff49a, 0x802d1a, 0xffe66c, 0x32baba,
        ],
        [
            0x18141f, 0x352a39, 0x5d4b5d, 0x826f7c, 0xbba5a8, 0x271e2e, 0xaf8e97, 0xdb8058,
        ],
        [
            0x4a1e23, 0x943d2e, 0xd76d43, 0xf29359, 0xffc687, 0x244949, 0x59bd9a, 0xf8c55c,
        ],
    ];
    MATERIALS[usize::from(kind)].map(|v| {
        let [_, r, g, b] = v.to_be_bytes();
        [r, g, b]
    })
}

// One link is four texels across. The same pattern repeats on the
// inventory icons and on the swatch used by the explorer.
const LINKS: [&[u8; 16]; 16] = [
    b"4333333331333331",
    b"3323223231332231",
    b"2121212121212112",
    b"1423142311311331",
    b"2321232121232232",
    b"3121312131211121",
    b"1332133211233223",
    b"2121212121111211",
    b"3232323231333332",
    b"1111111111121221",
    b"4333333331323321",
    b"2121212121212112",
    b"1323132311332231",
    b"2321232121222121",
    b"3121312131211111",
    b"1111111111111117",
];

// Worn panels share the exact palette of their four corresponding icons.
// Each tile holds the torso and cap on the left and the leg, shoulder and
// cuff on the right. See avatars::worn for the model-space sampling.
pub(super) fn fabric(sheet: &mut image::RgbaImage) {
    const HIDE: [&[u8; 16]; 16] = [
        b"3221661221332221",
        b"2360110631322211",
        b"2232662321222221",
        b"3222112221362261",
        b"3622222261222221",
        b"3212222211221221",
        b"3622222261262261",
        b"3222222221211111",
        b"3212222121311111",
        b"5111111111322221",
        b"3333222221222121",
        b"3222221221322221",
        b"3222222221222221",
        b"3212222121211111",
        b"2222222221111111",
        b"1616161616111117",
    ];

    const PLATE: [&[u8; 16]; 16] = [
        b"4333222234343221",
        b"3443111233433221",
        b"3423333321432211",
        b"4333222221332221",
        b"4322222231332221",
        b"3322212221233311",
        b"3222122221211111",
        b"3222222211122221",
        b"2333222221433321",
        b"1211111111422221",
        b"4433333221332221",
        b"4333222221322221",
        b"3322221221232221",
        b"3222122221211111",
        b"3333322221111111",
        b"1111111111111117",
    ];

    // A raised chevron around the clasp, two ridges on the pauldrons
    // and a central brow plate on the helmet.
    const BLACKSTEEL: [&[u8; 16]; 16] = [
        b"3422212234333321",
        b"2432111233333221",
        b"1243113421322221",
        b"2124433111322221",
        b"2222442221211121",
        b"2231112221344332",
        b"1322222231211111",
        b"2122222211111111",
        b"3211111121433321",
        b"1122222211322211",
        b"3333322231322211",
        b"4322222221221111",
        b"3222221221332221",
        b"2322112321211111",
        b"1112331111111111",
        b"3221111223111117",
    ];

    // The turtle shell is worn on its own. Entire swatch stays opaque
    // so a texture pack can replace any of the panels.
    const SCUTES: [&[u8; 16]; 16] = [
        b"3433423333344412",
        b"4133252432543321",
        b"5211322132452311",
        b"3445134442134342",
        b"2524414353112321",
        b"1353122331431122",
        b"3132445114323233",
        b"4423553431344431",
        b"4431213311345543",
        b"2112221133233332",
        b"3444432443332321",
        b"4323321432424421",
        b"3523341443433221",
        b"2333423222323222",
        b"3222134321144112",
        b"1111111111111112",
    ];

    // Riveted breastplate with overlapping scales and a patina edge.
    const COPPER: [&[u8; 16]; 16] = [
        b"4333222334334432",
        b"4322112233433221",
        b"3623322361332221",
        b"3253223521322221",
        b"3225665221262261",
        b"3222222221155551",
        b"2322222231122221",
        b"2222222211111111",
        b"3321222121333331",
        b"1122112211122111",
        b"3443333221322221",
        b"4332222221225221",
        b"3262222621256621",
        b"3221222121211111",
        b"6556556556111111",
        b"1111111111111117",
    ];

    let shell = armor_tile(rustcraft_survival::alchemy::SHELL).unwrap();
    for (y, row) in SCUTES.iter().enumerate() {
        for (x, &digit) in row.iter().enumerate() {
            let [r, g, b] = super::elixirs::SHELL[usize::from(digit - b'0')];
            sheet[(shell % 16 * 16 + x as u32, shell / 16 * 16 + y as u32)] =
                image::Rgba([r, g, b, 255]);
        }
    }
    for (kind, id) in [298, 302, 306, 310, 314, 668, 725].into_iter().enumerate() {
        let kind = kind as u16;
        let tile = armor_tile(id).unwrap();
        let ramp = palette(kind);
        let swatch = match kind {
            0 => &HIDE,
            1 => &LINKS,
            5 => &BLACKSTEEL,
            6 => &COPPER,
            _ => &PLATE,
        };
        for (y, row) in swatch.iter().enumerate() {
            for (x, &digit) in row.iter().enumerate() {
                let [r, g, b] = ramp[usize::from(digit - b'0')];
                sheet[(tile % 16 * 16 + x as u32, tile / 16 * 16 + y as u32)] =
                    image::Rgba([r, g, b, 255]);
            }
        }
    }
}

const CAP: [&[u8; 16]; 16] = [
    b"................",
    b"....00000000....",
    b"...0433332210...",
    b"..043332222210..",
    b".04332221122310.",
    b".03322222212210.",
    b".03222212221210.",
    b".06333332222210.",
    b".02111111111110.",
    b".03100000000120.",
    b".0310......0120.",
    b".0210......0110.",
    b".0210......0110.",
    b"..010......010..",
    b"...0........0...",
    b"................",
];
const COAT: [&[u8; 16]; 16] = [
    b"................",
    b"...00......00...",
    b"..0460....0630..",
    b".04331000012320.",
    b"0433331661222220",
    b"0333322332222220",
    b"0322222222222210",
    b"0122232221122110",
    b"0003221111112000",
    b"...0333222220...",
    b"...0322222110...",
    b"...0222111210...",
    b"...0566776650...",
    b"...0122222110...",
    b"....01111110....",
    b".....000000.....",
];
const LEGS: [&[u8; 16]; 16] = [
    b"................",
    b"..000000000000..",
    b"..063337733350..",
    b"..052117711150..",
    b"..032222222210..",
    b"..033222212210..",
    b"..032211111210..",
    b"..032100001210..",
    b"..03210..01210..",
    b"..04310..01320..",
    b"..03210..01210..",
    b"..03210..01210..",
    b"..03110..01210..",
    b"..06110..01610..",
    b"..00000..00000..",
    b"................",
];
const BOOTS: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b"..00000..00000..",
    b"..05210..01250..",
    b"..04330..03340..",
    b"..03220..02230..",
    b"..03220..02220..",
    b"..03210..01220..",
    b".043210..022230.",
    b"0433220..0222230",
    b"0322110..0122220",
    b"0121110..0111110",
    b"0555550..0555550",
    b"0000000..0000000",
    b"................",
];

pub(super) fn armor(c: &mut Sprite, id: u16) {
    draw_armor(c, id, None);
}

pub(super) fn draw_armor(c: &mut Sprite, id: u16, dye: Option<Rgb>) {
    let (kind, slot) = match id {
        725..=728 => (6, id - 725),
        668..=671 => (5, id - 668),
        _ => ((id - 298) / 4, (id - 298) % 4),
    };
    let mut ramp = palette(kind);
    if let Some(rgb) = dye {
        // Preserve the seams, fasteners and silhouette. Tone the hide
        // around the exact center swatch with a little light on the folds.
        ramp[0] = rgb.map(|v| v / 4);
        ramp[1] = rgb.map(|v| v - v / 3);
        ramp[2] = rgb;
        ramp[3] = rgb.map(|v| v + (255 - v) / 5);
        ramp[4] = rgb.map(|v| v + (255 - v) / 3);
    }
    let icon = match slot {
        0 => &CAP,
        1 => &COAT,
        2 => &LEGS,
        _ => &BOOTS,
    };
    c.open.fill(u16::MAX);
    c.stamp([0, 0], icon, &ramp);

    // The plate seams follow the folded edges, so none of the trim
    // joins the two boots or shortens the opening under the visor.
    if kind == 6 {
        match slot {
            0 => c.stamp(
                [2, 6],
                &[b".6........6.", b"655677665556", b"5...77.....5"],
                &ramp,
            ),
            1 => c.stamp(
                [4, 5],
                &[b"6......6", b".5....5.", b"..5665..", b"...77..."],
                &ramp,
            ),
            2 => c.stamp([3, 9], &[b"675....576", b"551....155"], &ramp),
            _ => c.stamp([3, 7], &[b"675....576", b"351....152"], &ramp),
        }
    }
    if kind == 5 {
        match slot {
            0 => c.stamp(
                [2, 7],
                &[b"332144441233", b"21...33...12", b"1..........1"],
                &ramp,
            ),
            1 => c.stamp([5, 5], &[b"3....3", b".4..4.", b"..66..", b"..77.."], &ramp),
            2 => c.stamp([3, 9], &[b"343....343", b"121....121"], &ramp),
            _ => c.stamp([1, 10], &[b".3443....3443.", b"33221....12233"], &ramp),
        }
    }
    if kind == 0 {
        match slot {
            0 => c.stamp([2, 7], &[b"363636263626", b".1...11...1."], &ramp),
            1 => c.stamp(
                [5, 5],
                &[b".6..6.", b"..66..", b".6..6.", b"..66..", b".6..6."],
                &ramp,
            ),
            2 => c.stamp([4, 5], &[b"6......6", b"1......1", b"6......6"], &ramp),
            _ => c.stamp([3, 6], &[b"666....666", b".5......5."], &ramp),
        }
    }

    if kind == 1 {
        for (y, row) in c.pixels.iter_mut().enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                // Alternate light and recessed links. Keep trim and rims intact.
                if *p == Some(ramp[2]) || *p == Some(ramp[3]) {
                    let link = LINKS[1 + y % 4][x % 4];
                    *p = Some(ramp[usize::from(link - b'0')]);
                }
            }
        }
    }
}

#[test]
fn crossbow_string_and_arrow_survive_wear_in_separate_tiles() {
    for mut s in [Stack::one(532), Stack::charged_crossbow()] {
        let loaded = s.loaded_arrow().is_some();
        let [x, y] = origin(s);
        assert_eq!(y + x / 16, 282 + u32::from(loaded));
        s.meta += 464;
        assert_eq!(origin(s), [x, y]);
        assert_eq!(sheet()[(x + 14, y + 3)][3] != 0, loaded);
        assert!(
            rustcraft_survival::creative::search("").all(|(_, item, _)| item.id == 532
                || !sprite_item(item.id)
                || origin(item) != [x, y])
        );
    }
}

pub(super) fn spear(c: &mut Sprite, id: u16) {
    // The same leaf-shaped head, raised spine and two brass bindings
    // are visible on the shaft in the player's hand.
    let [shadow, face, edge] = spear_head(id);
    let palette = [
        shade(shadow, 134),
        shadow,
        shade(face, 202),
        face,
        edge,
        light(edge, 130),
        [49, 26, 30],
        [93, 45, 29],
        [159, 82, 37],
        [201, 127, 59],
        [247, 184, 85],
        [255, 223, 152],
    ];
    c.open.fill(u16::MAX);
    c.stamp(
        [0, 0],
        &[
            b".............000",
            b"...........00540",
            b"..........053410",
            b".........0543210",
            b"........0543210.",
            b"........043210..",
            b".......69b0.....",
            b"......6a76......",
            b".....6876.......",
            b"....6876........",
            b"...6876.........",
            b"..6a86..........",
            b".6976...........",
            b"6876............",
            b"676.............",
            b"66..............",
        ],
        &palette,
    );
}

#[test]
fn spear_points_each_keep_their_color_and_distinct_slot_after_wear() {
    let mut colors = std::collections::HashSet::new();
    for id in 533..=539 {
        let mut held = Stack::one(id);
        let tile = origin(held);
        held.meta = 12;
        assert_eq!(origin(held), tile);
        let [x, y] = tile;
        assert!(colors.insert(sheet()[(x + 13, y + 1)]));
        assert!(
            rustcraft_survival::creative::search("")
                .all(|(_, s, _)| s.id == id || !sprite_item(s.id) || origin(s) != tile)
        );
    }
}

#[test]
fn trident_has_a_unique_tile_and_wear_preserves_all_three_tines() {
    let mut s = Stack::one(531);
    let [x, y] = origin(s);
    assert_eq!(y + x / 16, 281);
    let stacks = rustcraft_survival::creative::search("")
        .filter(|(_, item, _)| sprite_item(item.id) && origin(*item) == [x, y])
        .map(|(_, item, _)| item)
        .collect::<Vec<_>>();
    assert_eq!(stacks, [s]);
    s.meta = 249;
    assert_eq!(origin(s), [x, y]);
    for (u, v) in [(9, 0), (14, 0), (15, 3), (0, 15)] {
        assert_ne!(sheet()[(x + u, y + v)][3], 0);
    }
}

pub(super) fn upgrade(c: &mut Sprite) {
    c.stamp(
        [2, 1],
        &[
            b"..43334433..",
            b".4322222221.",
            b"432221122211",
            b"322217712121",
            b"322178671221",
            b"321786667121",
            b"217766666511",
            b"221115651121",
            b"321215651221",
            b"432215651211",
            b"232211112211",
            b".2223212110.",
            b".1111111100.",
            b"..00000000..",
        ],
        &[
            [68, 26, 36],
            [106, 38, 41],
            [158, 57, 51],
            [192, 81, 65],
            [236, 134, 100],
            [28, 120, 133],
            [59, 203, 194],
            [117, 237, 212],
            [224, 255, 231],
        ],
    );
}

#[test]
fn copper_plate_icons_and_worn_swatch_survive_the_full_atlas() {
    use rustcraft_survival::{ITEMS, creative};
    for s in ITEMS
        .iter()
        .map(|d| Stack::one(d.id))
        .chain(creative::search("").map(|(_, s, _)| s))
    {
        if sprite_item(s.id) && !(725..=728).contains(&s.id) {
            let [x, y] = origin(s);
            assert!(!matches!(y + x / 16, 685..=688 | 690), "{s:?}");
        }
    }
    let mut reference = image::RgbaImage::new(SPRITE_SIZE[0], SPRITE_SIZE[1]);
    fabric(&mut reference);
    for id in 725..=728 {
        let piece = Stack::one(id);
        let [x, y] = origin(piece);
        assert_eq!(y + x / 16, 685 + u32::from(id - 725));
        assert_eq!(armor_tile(id), Some(690));
        rasterize(&mut reference, piece);
    }
    for tile in (685..=688).chain([690]) {
        let mut filled = 0;
        for y in 0..16 {
            for x in 0..16 {
                let pixel = (tile % 16 * 16 + x, tile / 16 * 16 + y);
                assert_eq!(reference[pixel], sheet()[pixel], "tile {tile}");
                filled += usize::from(reference[pixel][3] != 0);
            }
        }
        assert!(filled >= if tile == 690 { 256 } else { 60 });
    }
}
