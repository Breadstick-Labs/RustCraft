//! Warm seams for leather, dark links for chain and a cool bevel for plate.
use super::*;

fn palette(kind: u16) -> [Rgb; 8] {
    // Dark to light, two trim colors and the buckle.
    match kind {
        6 => [
            [71, 34, 44],
            [146, 66, 48],
            [205, 114, 74],
            [239, 155, 101],
            [255, 217, 165],
            [42, 80, 76],
            [102, 189, 155],
            [255, 194, 110],
        ],
        5 => [
            [37, 29, 42],
            [58, 47, 62],
            NETHERITE,
            [143, 126, 146],
            [221, 199, 198],
            [45, 33, 45],
            [180, 151, 146],
            [240, 164, 93],
        ],
        0 => [
            [68, 31, 30],
            [112, 49, 31],
            [161, 81, 43],
            [197, 114, 60],
            [234, 157, 88],
            [86, 44, 33],
            [236, 185, 116],
            GOLD,
        ],
        1 => [
            [47, 55, 72],
            [76, 93, 112],
            [104, 126, 153],
            [149, 172, 191],
            [193, 214, 219],
            [55, 63, 79],
            [182, 201, 208],
            GOLD,
        ],
        2 => [
            [55, 65, 85],
            [103, 128, 146],
            [164, 187, 198],
            [207, 224, 226],
            [253, 254, 240],
            [80, 92, 110],
            [229, 238, 225],
            GOLD,
        ],
        3 => [
            [24, 64, 89],
            [23, 120, 138],
            [42, 183, 177],
            [89, 229, 202],
            [212, 255, 240],
            [21, 91, 110],
            [144, 250, 219],
            GOLD,
        ],
        _ => [
            [116, 52, 32],
            [179, 92, 26],
            [240, 161, 33],
            [255, 210, 67],
            [255, 249, 173],
            [141, 73, 38],
            [255, 246, 145],
            DIAMOND,
        ],
    }
}

// One link is four texels across. The same pattern repeats on the
// inventory icons and on the swatch used by the explorer.
const LINKS: [&[u8; 16]; 16] = [
    b"3443333321343332",
    b"2331233123233123",
    b"2103210321210321",
    b"3421332132332132",
    b"0312031203031203",
    b"2331233123233123",
    b"2103210321210321",
    b"3421342132121210",
    b"0312031203433332",
    b"2111111110233123",
    b"4433333332210321",
    b"2331233123332132",
    b"2103210321032103",
    b"3421342132121210",
    b"0321032103333332",
    b"2111111110111117",
];

// Worn panels share the exact palette of their four corresponding icons.
// Each tile holds the torso and cap on the left and the leg, shoulder and
// cuff on the right. See avatars::worn for the model-space sampling.
pub(super) fn fabric(sheet: &mut image::RgbaImage) {
    const HIDE: [&[u8; 16]; 16] = [
        b"4333322221433321",
        b"3265555621326521",
        b"3326666221332211",
        b"3622222261362261",
        b"3232221221332221",
        b"3622222261362261",
        b"3223222121321211",
        b"3622222161211110",
        b"2111211111433321",
        b"1555555550365261",
        b"4333222211332221",
        b"3262626261322211",
        b"2211111110262621",
        b"3622221261211110",
        b"2221111211656565",
        b"1555555550111117",
    ];
    const PLATE: [&[u8; 16]; 16] = [
        b"3443322221344332",
        b"4332222221433221",
        b"3322222211332211",
        b"3212222121322211",
        b"3223113221322111",
        b"3222332211222111",
        b"3232222211323111",
        b"3222222111211110",
        b"2222111111344332",
        b"2111111110433221",
        b"3444333221332221",
        b"4333222211322111",
        b"3322222111222111",
        b"3222222111211110",
        b"3222111111633336",
        b"2111111110111117",
    ];
    // A raised chevron around the clasp, two ridges on the pauldrons
    // and a central brow plate on the helmet.
    const BLACKSTEEL: [&[u8; 16]; 16] = [
        b"3333222221333322",
        b"4332222221432221",
        b"3321111121321110",
        b"2332111231333221",
        b"2233223321222221",
        b"2223443221111110",
        b"1212332121333221",
        b"2132112311111110",
        b"2321111231343322",
        b"1111001110322221",
        b"3333443321211110",
        b"4322332221233221",
        b"3221221221322211",
        b"2211221121211110",
        b"3332442331611116",
        b"1111221110111117",
    ];
    // The turtle shell is worn on its own. Entire swatch stays opaque
    // so a texture pack can replace any of the panels.
    const SCUTES: [&[u8; 16]; 16] = [
        b"3324554323544133",
        b"4213443213443214",
        b"2212222112332112",
        b"3342122332122343",
        b"4533234543234533",
        b"4332134432144332",
        b"3322133322123222",
        b"2212122122111211",
        b"1122111211222111",
        b"2222112222112222",
        b"5323455323443223",
        b"4323444323433223",
        b"3222333222332222",
        b"2111222111221112",
        b"1232111232112321",
        b"0111111110111110",
    ];
    // Riveted breastplate with overlapping scales and a patina edge.
    const COPPER: [&[u8; 16]; 16] = [
        b"3342112233432221",
        b"4322662232437321",
        b"3721551231322221",
        b"2322112212111111",
        b"1233223211566655",
        b"1122332111322231",
        b"3311221133321221",
        b"4321111232111111",
        b"2366556623566665",
        b"1155775511432131",
        b"4322222231321221",
        b"3722222221322221",
        b"3221111221122211",
        b"6556666556111111",
        b"5511111155112221",
        b"1122222211123217",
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
    match slot {
        0 => {
            c.stamp(
                [2, 2],
                &[
                    b"...344322...",
                    b"..43332221..",
                    b".4432222231.",
                    b"332222222111",
                    b"322212221211",
                    b"166666666551",
                    b"305555555501",
                    b"26........51",
                    b"21........11",
                    b"11........10",
                    b".0........0.",
                ],
                &ramp,
            );
        }
        1 => {
            c.stamp(
                [1, 2],
                &[
                    b"..43......33..",
                    b".433100001232.",
                    b"43232655622231",
                    b"32222266222111",
                    b"11532122122150",
                    b"56.132662211.5",
                    b"...233222121..",
                    b"...232221211..",
                    b"...222121111..",
                    b"...165577551..",
                    b"...555577510..",
                    b"...222211211..",
                    b"....1111110...",
                ],
                &ramp,
            );
        }
        2 => {
            c.stamp(
                [2, 2],
                &[
                    b".6555775551.",
                    b".1555775550.",
                    b".4322222221.",
                    b".3222222111.",
                    b".3211102221.",
                    b".32210.1221.",
                    b".3221..1221.",
                    b".6650..1651.",
                    b".3221..1221.",
                    b".3321..1321.",
                    b".2211..1221.",
                    b".6555..5551.",
                    b".1100..0110.",
                ],
                &ramp,
            );
        }
        _ => {
            c.stamp(
                [1, 5],
                &[
                    b"..4663..4663..",
                    b"..1555..1555..",
                    b"..3221..3221..",
                    b"..3221..3221..",
                    b"..3211..2221..",
                    b".33221..22321.",
                    b"433221..223321",
                    b"322111..122211",
                    b"655555..555551",
                    b"000000..000000",
                ],
                &ramp,
            );
        }
    }
    if kind == 6 {
        match slot {
            0 => c.stamp(
                [4, 4],
                &[b"3..43..2", b"23.32.21", b".632216.", b"..5775.."],
                &ramp,
            ),
            1 => c.stamp([5, 6], &[b"3....3", b"23..32", b".2635.", b"..71.."], &ramp),
            2 => c.stamp([3, 9], &[b"5775..5775", b"3221..3221"], &ramp),
            _ => c.stamp([3, 7], &[b"3571..3571", b"3211..3211"], &ramp),
        }
    }
    if kind == 5 {
        match id {
            668 => c.stamp(
                [3, 7],
                &[b"3321441233", b"21..32..12", b"1...21...1"],
                &ramp,
            ),
            669 => c.stamp([5, 5], &[b"3....3", b".3..3.", b"..77..", b"..11.."], &ramp),
            670 => c.stamp([3, 9], &[b"3432..3432", b"1221..1221"], &ramp),
            _ => c.stamp([1, 11], &[b".34432..23443.", b"332221..122233"], &ramp),
        }
    }
    if kind <= 1 {
        for (y, row) in c.pixels.iter_mut().enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                // Alternate light and recessed links. Keep trim and rims intact.
                if kind == 1 && (*p == Some(ramp[2]) || *p == Some(ramp[3])) {
                    let link = LINKS[1 + y % 4][x % 4];
                    *p = Some(ramp[usize::from(link - b'0')]);
                } else if kind == 0 && *p == Some(ramp[6]) && x % 2 == 0 {
                    *p = Some(ramp[1]);
                }
            }
        }
    }
}

pub(super) fn striker(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"....4431......",
            b"..433321..5...",
            b".4321100.565..",
            b".321......5...",
            b"4321........3.",
            b"321.......3421",
            b"321......21221",
            b"221.....121021",
            b"331....1210011",
            b".321..1210001.",
            b".23210110001..",
            b"..233210001...",
            b"....221011....",
            b".....100......",
        ],
        &[
            INK,
            [70, 84, 98],
            [117, 139, 151],
            STEEL,
            [235, 246, 245],
            [242, 131, 27],
            [255, 238, 122],
        ],
    );
}

pub(super) fn shears(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".....4......4.",
            b".....32....43.",
            b".....321..43..",
            b".....331.421..",
            b"......32421...",
            b"......1431....",
            b".555..2731....",
            b"56655111221...",
            b"56.151..122...",
            b"56.51....1515.",
            b".551....156655",
            b".........56.15",
            b".........56.15",
            b"..........551.",
        ],
        &[
            INK,
            [81, 72, 77],
            [113, 135, 147],
            STEEL,
            [240, 248, 239],
            [155, 56, 46],
            [225, 100, 57],
            GOLD,
        ],
    );
}

pub(super) fn crossbow(c: &mut Sprite, loaded: bool) {
    // Curved steel limbs, brass lock, and a split walnut stock.
    let palette = [
        [62, 36, 32],
        [118, 64, 39],
        [175, 101, 56],
        [222, 151, 75],
        [49, 58, 72],
        [86, 104, 117],
        [167, 196, 203],
        [241, 231, 189],
        [217, 159, 58],
        [255, 215, 94],
        [117, 38, 33],
    ];
    c.stamp(
        [0, 0],
        &[
            b"................",
            b"....56..........",
            b"....456.........",
            b"....4.66........",
            b"....7..56..43...",
            b"...._...569320..",
            b"....7....8321...",
            b"...._...23195...",
            b"....7..2314.65..",
            b"...._.8910...66.",
            b"....72190.....65",
            b"....317_7_7_7_44",
            b"...320..........",
            b"..821...........",
            b".891............",
            b".80.............",
        ],
        &palette,
    );
    if loaded {
        c.stamp(
            [4, 1],
            &[
                b"6..........",
                b"5..........",
                b".7......666",
                b"._......67.",
                b".7.....76..",
                b"._....7....",
                b".7...7.....",
                b"._..7......",
                b".7.7.......",
                b".A7A.._....",
                b".7A7_7_7_74",
            ],
            &palette,
        );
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
    let [shadow, face, edge] = spear_head(id);
    c.stamp(
        [0, 0],
        &[
            b"..............22",
            b"...........22110",
            b".........222110.",
            b".........211100.",
            b".........11000..",
            b"........5600....",
            b".......456......",
            b"......43........",
            b".....43.........",
            b"....43..........",
            b"...65...........",
            b"..56............",
            b".43.............",
            b"43..............",
            b"5...............",
            b"................",
        ],
        &[
            shadow,
            face,
            edge,
            [96, 54, 30],
            [191, 128, 71],
            [87, 37, 28],
            [244, 190, 113],
        ],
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

pub(super) fn trident(c: &mut Sprite) {
    // Sea-green tines, a bronze collar and a wrapped grip.
    c.stamp(
        [0, 0],
        &[
            b".........4....4.",
            b"........43.._43.",
            b".......32.._43..",
            b"......32.._43..4",
            b".....32.._43..43",
            b".....23.342..32.",
            b"......3251..32..",
            b"......2532232...",
            b"......10222.....",
            b".....53.........",
            b"....41..........",
            b"...31...........",
            b"..21............",
            b".51.............",
            b"16..............",
            b"0...............",
        ],
        &[
            [26, 56, 75],
            [25, 94, 99],
            [31, 138, 132],
            [76, 207, 179],
            [202, 255, 236],
            [239, 176, 88],
            [124, 73, 53],
        ],
    );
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

// The grip sits between two narrow bindings. Preserve a clear opening
// between the recurve limbs and the string at one texel per icon pixel.
pub(super) fn bow(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"...........321",
            b".......3443320",
            b".....4A8211_7.",
            b"....5B8____6..",
            b"...C59____6...",
            b"..A68____7....",
            b"..A8____6.....",
            b".42____6......",
            b".31___7.......",
            b".31__6........",
            b".20_6.........",
            b"43_7..........",
            b"217...........",
            b"10............",
        ],
        &[
            [68, 42, 25],
            [101, 58, 29],
            [134, 86, 46],
            [172, 116, 61],
            [216, 160, 86],
            [178, 162, 133],
            [128, 127, 124],
            [213, 202, 184],
            [81, 73, 24],
            [121, 105, 87],
            [155, 137, 44],
            [144, 116, 73],
            [211, 199, 170],
        ],
    );
}

// A fired red tablet with a recessed blue-green inlay.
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
