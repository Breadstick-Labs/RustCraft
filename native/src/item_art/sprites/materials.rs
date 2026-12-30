//! Individual deposits and processed materials, kept on the same pixel grid
//! as the other item icons. Light comes from the upper left.
use super::*;

pub(super) fn fire_charge(c: &mut Sprite) {
    // A glowing seam winds between flakes of dark volcanic crust.
    c.stamp(
        [1, 1],
        &[
            b".....3110.....",
            b"...322014531..",
            b"..32543045721.",
            b".247765555401.",
            b".365566431220.",
            b"25522176300110",
            b"13010157543310",
            b"12001467765410",
            b"03134654126540",
            b".054551001353.",
            b".043200100141.",
            b"..1100345310..",
            b"...00345410...",
            b".....0000.....",
        ],
        &[
            [34, 29, 37],
            [62, 50, 56],
            [94, 80, 82],
            [162, 58, 36],
            [226, 74, 19],
            [255, 147, 26],
            [255, 210, 60],
            [255, 247, 170],
        ],
    );
}

pub(super) fn lead(c: &mut Sprite) {
    c.portrait(
        &[
            b"....000000......",
            b"..0045443300....",
            b".044300002430...",
            b"04320....02320..",
            b"0420......0120..",
            b"0320......0220..",
            b"02330....034330.",
            b".02120000246520.",
            b"..0001255363420.",
            b".....000031120..",
            b"..........02320.",
            b"..........01430.",
            b".000....00320...",
            b"0433100034310...",
            b"022234332100....",
            b".000000000......",
        ],
        &[
            0x33191d, 0x683317, 0x925127, 0xad6935, 0xdc924e, 0xf4bd74, 0xffe48a,
        ],
    );
}

pub(super) fn string(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".......43.....",
            b"......42.3....",
            b"......13......",
            b".......331....",
            b".4.......331..",
            b"32..34432..321",
            b"41.32.__.32.21",
            b"31.31.___13..2",
            b".3243321.12..3",
            b"..121..123..23",
            b"....11211..23.",
            b"......3..232..",
            b"......1331....",
        ],
        &[
            [57, 75, 81],
            [99, 124, 137],
            [149, 167, 174],
            [205, 215, 207],
            [253, 250, 242],
        ],
    );
}

pub(super) fn feather(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"..........2332",
            b"........233322",
            b".......3332122",
            b".....233331221",
            b"....233331221.",
            b".....33312....",
            b"...233312221..",
            b"..233312211...",
            b"..33312111....",
            b"..3312........",
            b".2312211......",
            b".21221........",
            b"12............",
            b"0.............",
        ],
        &[
            [101, 78, 66],
            [119, 143, 160],
            [190, 212, 216],
            [253, 248, 228],
        ],
    );
}

pub(super) fn pearl(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".....1111.....",
            b"...12344421...",
            b"..1455554221..",
            b".145665433321.",
            b".156653333321.",
            b"14554332222210",
            b"14543322222210",
            b"13433222211210",
            b"13322221113310",
            b".132221112441.",
            b".122211134310.",
            b"..1111243210..",
            b"...11111100...",
            b".....0000.....",
        ],
        &[
            [20, 38, 62],
            [24, 74, 90],
            [19, 113, 116],
            [29, 158, 147],
            [77, 202, 167],
            [159, 238, 202],
            [240, 255, 231],
        ],
    );
}

pub(super) fn eye(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".....1111.....",
            b"...12233221...",
            b"..1355555431..",
            b".135760055431.",
            b".137750055431.",
            b"12365500554321",
            b"13455000054421",
            b"13455000054421",
            b"12455000054321",
            b".124550044321.",
            b".123450054321.",
            b"..1233443321..",
            b"...11222211...",
            b".....0000.....",
        ],
        &[
            [12, 33, 44],
            [21, 74, 75],
            [31, 121, 98],
            [85, 151, 59],
            [146, 195, 60],
            [176, 221, 89],
            [230, 247, 140],
            [251, 255, 223],
        ],
    );
}

pub(super) fn bone_meal(c: &mut Sprite) {
    c.stamp(
        [1, 2],
        &[
            b".......11.....",
            b"....1.1441....",
            b"...1411331..1.",
            b"...13322431...",
            b".1.12341221...",
            b"..1433124431..",
            b"..13244132431.",
            b".143213343221.",
            b"13324423231221",
            b"12233321332211",
            b".11122221111..",
            b".....111...1..",
        ],
        &[
            [70, 60, 57],
            [95, 83, 74],
            [169, 155, 134],
            [226, 211, 183],
            [255, 250, 228],
        ],
    );
}

#[test]
fn fertilizer_and_white_dye_have_distinct_tiles_and_silhouettes() {
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    let dye = Stack::dye(15).unwrap();
    assert_ne!(origin(meal), origin(dye));
    let [x, y] = origin(meal);
    assert!((0..256).any(|i| sheet()[(x + i % 16, y + i / 16)].0 == [255, 250, 228, 255]));
    let mask = |s| {
        let [x, y] = origin(s);
        std::array::from_fn::<_, 256, _>(|i| {
            sheet()[(x + i as u32 % 16, y + i as u32 / 16)][3] != 0
        })
    };
    assert_ne!(mask(meal), mask(dye));
    assert!(mask(meal).iter().filter(|pixel| **pixel).count() > 60);
}

// A shallow wooden dish under loose pigment. Each column gives the first
// filled row, ordered by dye index from black through white.
pub(super) fn dye(c: &mut Sprite, meta: u64) {
    const PROFILES: [[usize; 12]; 16] = [
        [10, 9, 8, 7, 7, 6, 6, 5, 4, 3, 4, 8],
        [9, 7, 6, 6, 5, 3, 3, 4, 5, 4, 5, 8],
        [8, 5, 3, 3, 4, 5, 6, 6, 7, 8, 9, 10],
        [9, 8, 6, 5, 5, 5, 4, 3, 2, 4, 7, 9],
        [9, 8, 7, 5, 4, 4, 5, 7, 6, 6, 7, 9],
        [9, 7, 6, 6, 5, 4, 3, 3, 3, 5, 7, 9],
        [9, 7, 6, 5, 4, 3, 4, 6, 5, 4, 6, 8],
        [10, 7, 6, 4, 3, 3, 3, 4, 6, 6, 7, 9],
        [9, 6, 6, 7, 6, 5, 5, 3, 4, 6, 8, 9],
        [8, 6, 4, 5, 6, 6, 5, 4, 3, 4, 5, 7],
        [9, 8, 6, 5, 3, 2, 2, 3, 5, 6, 8, 9],
        [10, 9, 8, 7, 6, 5, 4, 3, 2, 2, 5, 8],
        [9, 7, 4, 3, 4, 5, 6, 4, 4, 5, 6, 8],
        [9, 7, 6, 5, 6, 5, 3, 2, 2, 3, 6, 9],
        [9, 8, 6, 4, 2, 3, 4, 5, 5, 5, 6, 9],
        [10, 8, 7, 5, 5, 4, 4, 3, 3, 2, 2, 5],
    ];
    c.stamp(
        [1, 10],
        &[
            b"32..........21",
            b"23321111112210",
            b".013432222110.",
            b"...01222210...",
            b".....0000.....",
        ],
        &[
            [65, 39, 32],
            [108, 61, 42],
            [160, 99, 61],
            [206, 152, 102],
            [244, 198, 143],
        ],
    );
    let index = meta as usize & 15;
    let color = DYES[15 - index];
    let profile = PROFILES[index];
    for (i, top) in profile.into_iter().enumerate() {
        let floor = match i {
            0 | 1 | 10 | 11 => 10,
            _ => 11,
        };
        // Facets break up the slope. Catch light on the left side of
        // each ridge, then darken the edge where powder meets the tray.
        let lit = i == 0 || top < profile[i - 1];
        for (depth, row) in c.pixels[top..=floor].iter_mut().enumerate() {
            let y = top + depth;
            let grain = (i + 2 * y + index) % 5;
            let tone = match (i, depth) {
                (_, _) if y == floor => shade(color, 148),
                (11, _) => shade(color, 158),
                (_, 0) if lit => light(color, 104),
                (_, 1) if lit => light(color, 67),
                (_, 0) => light(color, 38),
                (9.., _) if !lit => shade(color, 187),
                (_, _) if grain == 0 => shade(color, 212),
                (..=5, _) if grain <= 2 => light(color, 60),
                (_, _) if grain == 2 => light(color, 34),
                _ => color,
            };
            row[i + 2] = Some(tone);
        }
    }

    // Leave a smooth patch and a pattern of grains for similar shades.
    for row in &mut c.pixels[8..11] {
        row[5..9].fill(Some(color));
    }

    const MARKS: [[&[u8; 3]; 3]; 16] = [
        [b"000", b"0.0", b"000"],
        [b"0.0", b"000", b".0."],
        [b"..0", b".00", b"00."],
        [b"00.", b"0.0", b".00"],
        [b".0.", b"0.0", b".0."],
        [b"0.0", b"0.0", b"000"],
        [b".00", b"00.", b".00"],
        [b"000", b"...", b"000"],
        [b"0.0", b"...", b"0.0"],
        [b".0.", b"000", b".0."],
        [b"0..", b".0.", b"..0"],
        [b".0.", b"000", b"0.0"],
        [b"000", b".0.", b".0."],
        [b"0.0", b".0.", b"0.0"],
        [b".0.", b"0.0", b"000"],
        [b"...", b"000", b"..."],
    ];
    let [r, g, b] = color.map(u16::from);
    let ink = if 3 * r + 6 * g + b < 1280 {
        light(color, 60)
    } else {
        shade(color, 191)
    };
    c.stamp([6, 8], &MARKS[index], &[ink]);
}

#[test]
fn dyes_are_distinct_even_without_color() {
    let mut marks = std::collections::HashSet::new();
    for meta in 0..16 {
        let [x, y] = origin(Stack::dye(meta).unwrap());
        let mark = std::array::from_fn::<_, 9, _>(|i| {
            let u = x + 6 + i as u32 % 3;
            let v = y + 8 + i as u32 / 3;
            sheet()[(u, v)] != sheet()[(x + 5, y + 9)]
        });
        assert!(marks.insert(mark));
    }
}

pub(super) fn rod(c: &mut Sprite, id: u16) {
    match id {
        280 => {
            c.stamp(
                [2, 2],
                &[
                    b"..........43",
                    b".........421",
                    b"........3210",
                    b".......3210.",
                    b"......2210..",
                    b".....221....",
                    b"....4210....",
                    b"...3210.....",
                    b"..3210......",
                    b".3210.......",
                    b"321.........",
                    b"11..........",
                ],
                &[
                    [55, 42, 26],
                    [84, 59, 30],
                    [133, 93, 47],
                    [170, 126, 59],
                    [215, 175, 95],
                ],
            );
        }
        352 => {
            c.stamp(
                [1, 1],
                &[
                    b".........33...",
                    b"........3431..",
                    b"........342123",
                    b"........342332",
                    b".......3421121",
                    b"......3421..1.",
                    b".....3321.....",
                    b"....3421......",
                    b".343421.......",
                    b"343321........",
                    b"33121.........",
                    b".1321.........",
                    b"..32..........",
                    b"..21..........",
                ],
                &[
                    [113, 105, 88],
                    [163, 155, 128],
                    [202, 188, 152],
                    [233, 228, 200],
                    [255, 254, 234],
                ],
            );
        }
        _ => {
            c.stamp(
                [1, 1],
                &[
                    b"...........33.",
                    b"..........3441",
                    b".........01431",
                    b"........32011.",
                    b".......34310..",
                    b"......34411...",
                    b".....02431....",
                    b"....31010.....",
                    b"...34310......",
                    b"..34411.......",
                    b".02431........",
                    b"32010.........",
                    b"4310..........",
                    b"11............",
                ],
                &[
                    [147, 66, 14],
                    [218, 104, 11],
                    [253, 164, 15],
                    [255, 221, 65],
                    [255, 248, 152],
                ],
            );
        }
    }
}

pub(super) fn ball(c: &mut Sprite, id: u16) {
    let palette = match id {
        332 => [
            [94, 141, 177],
            [141, 188, 209],
            [186, 216, 232],
            [219, 239, 249],
            [254, 255, 249],
        ],

        _ => [
            [46, 85, 51],
            [82, 140, 75],
            [125, 192, 101],
            [165, 222, 138],
            [222, 253, 191],
        ],
    };

    if id == 341 {
        c.stamp(
            [2, 2],
            &[
                b"....3332....",
                b"..33433322..",
                b".3344433221.",
                b".3444332221.",
                b"334332222121",
                b"333322232211",
                b"232222222121",
                b"222222211221",
                b"121211112210",
                b".1222222110.",
                b".0112111100.",
                b"...000000...",
            ],
            &palette,
        );
    } else {
        c.stamp(
            [2, 2],
            &[
                b"....3333....",
                b"..34333332..",
                b".3443333322.",
                b".4433333222.",
                b"333333322221",
                b"333334222221",
                b"333322232211",
                b"332222222111",
                b".2221222110.",
                b".2222211110.",
                b"..11111000..",
                b"....0000....",
            ],
            &palette,
        );
    }
}

pub(super) fn egg(c: &mut Sprite, meta: u64) {
    c.stamp(
        [3, 1],
        &[
            b"....33....",
            b"...4333...",
            b"..443332..",
            b"..433322..",
            b".43332222.",
            b".33332222.",
            b"4433222221",
            b"4333222221",
            b"3322222311",
            b"3222222211",
            b".22222211.",
            b".22221110.",
            b"..111100..",
            b"....00....",
        ],
        match meta {
            1 => &[
                [45, 84, 116],
                [71, 133, 166],
                [127, 190, 204],
                [176, 223, 225],
                [222, 247, 241],
            ],
            2 => &[
                [96, 50, 36],
                [145, 76, 45],
                [181, 106, 64],
                [216, 143, 89],
                [249, 192, 131],
            ],
            _ => &[
                [138, 97, 69],
                [196, 154, 106],
                [231, 206, 162],
                [250, 229, 186],
                [255, 251, 224],
            ],
        },
    );
}

pub(super) fn tear(c: &mut Sprite) {
    c.stamp(
        [5, 3],
        &[
            b"...3...", b"...32..", b"..332..", b"..4321.", b".44331.", b".433322", b"4333321",
            b"3322321", b".22111.", b"..011..",
        ],
        &[
            [83, 106, 160],
            [126, 154, 194],
            [174, 203, 222],
            [224, 241, 240],
            [255, 255, 255],
        ],
    );
}

pub(super) fn magma(c: &mut Sprite) {
    c.stamp(
        [2, 2],
        &[
            b"....4444....",
            b"..45555432..",
            b".4546655331.",
            b".5566544321.",
            b"454655433021",
            b"555544330221",
            b"444443302331",
            b"343432023321",
            b".2321132210.",
            b".1212321100.",
            b"..01121000..",
            b"....0000....",
        ],
        &[
            [96, 25, 28],
            [147, 37, 20],
            [209, 62, 14],
            [244, 116, 24],
            [245, 200, 36],
            [248, 236, 93],
            [255, 255, 193],
        ],
    );
}

pub(super) fn fermented_eye(c: &mut Sprite) {
    c.stamp(
        [2, 2],
        &[
            b".....2221..",
            b"...2344332.",
            b"..234554321",
            b"..334443222",
            b".3233321110",
            b".2222212100",
            b".1112110001",
            b".121100..11",
            b"210.01..11.",
            b"10..01.110.",
            b"....10..0..",
        ],
        &[
            [50, 14, 39],
            [85, 24, 48],
            [124, 31, 57],
            [163, 40, 63],
            [211, 71, 88],
            [249, 160, 162],
        ],
    );
}

// Check the actual atlas after automatic outlining. At slot scale the
// empty center and the length of the loose end distinguish a lead from string.
#[test]
fn lead_keeps_a_clear_loop_above_one_long_free_end() {
    let [x, y] = origin(Stack::one(420));
    let painted = |u, v| sheet()[(x + u, y + v)][3] != 0;
    for v in 4..=5 {
        assert!((4..=8).all(|u| !painted(u, v)));
        assert!((0..4).any(|u| painted(u, v)) && (9..16).any(|u| painted(u, v)));
    }
    // The open side of the tail faces left. It curves back under the loop.
    assert!((0..7).all(|u| !painted(u, 10)));
    assert!((9..16).any(|u| painted(u, 10)));
    assert!((4..=9).all(|u| (12..16).any(|v| painted(u, v))));
}

#[test]
fn dye_heaps_have_distinct_profiles_on_a_shallow_tray() {
    let mut profiles = std::collections::HashSet::new();
    for meta in 0..16 {
        let [x, y] = origin(Stack::dye(meta).unwrap());
        let rim = |u| sheet()[(x + u, y + 12)].0;
        assert!(rim(2)[3] > 0 && rim(13)[3] > 0);
        let profile = std::array::from_fn::<_, 12, _>(|i| {
            (0..16).find(|v| sheet()[(x + 2 + i as u32, y + v)][3] != 0)
        });
        assert!(profiles.insert(profile), "dye {meta}");
    }
}

pub(super) fn wind_charge(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b".....45531....",
            b"...566666421..",
            b"..66322346631.",
            b".562....14662.",
            b".52..554..3530",
            b"46..6556422530",
            b"66.66.22544530",
            b"56263.0433320.",
            b"46344333110.1.",
            b".5621110...32.",
            b".4662.....551.",
            b"..3664455541..",
            b"...24444431...",
            b".....1220.....",
        ],
        &[
            [42, 62, 103],
            [66, 93, 151],
            [91, 127, 187],
            [129, 166, 220],
            [163, 204, 235],
            [204, 243, 255],
            [247, 255, 255],
        ],
    );
}

#[test]
fn wind_charge_has_its_own_sprite_across_all_menu_and_armor_variants() {
    check_unique_sprite(Stack::one(723), 275);
}

#[test]
fn end_crystal_has_its_own_sprite_across_all_menu_and_armor_variants() {
    check_unique_sprite(Stack::one(724), 527);
}

#[cfg(test)]
fn check_unique_sprite(stack: Stack, tile_index: u32) {
    use rustcraft_survival::{ITEMS, creative};

    let [x, y] = origin(stack);
    assert_eq!([x, y], [tile_index % 16 * 16, tile_index / 16 * 16]);
    for stack in ITEMS
        .iter()
        .filter(|it| sprite_item(it.id))
        .map(|it| Stack::one(it.id))
        .chain(creative::search("").map(|(_, s, _)| s))
        .filter(|s| sprite_item(s.id) && s.id != stack.id)
    {
        assert_ne!(origin(stack), [x, y], "{stack:?}");
    }
    for tile in ITEMS.iter().filter_map(|it| armor_tile(it.id)) {
        assert_ne!(tile, tile_index);
    }
    let atlas = sheet();
    let mut expected = image::RgbaImage::new(x + 16, y + 16);
    rasterize(&mut expected, stack);
    let mut filled = 0;
    for i in 0..256 {
        let p = (x + i % 16, y + i / 16);
        assert_eq!(expected[p], atlas[p]);
        filled += usize::from(atlas[p].0[3] > 0);
    }
    assert!(filled > 100);
}

pub(super) fn end_crystal(c: &mut Sprite) {
    c.stamp(
        [1, 1],
        &[
            b"....333322....",
            b".3332___11222.",
            b"32___2____1132",
            b"22_32_676__212",
            b"2_2_787655_1_1",
            b"2_1777866542_1",
            b"2_1766555442_2",
            b"1__255549421_2",
            b"12__245542__21",
            b".22__1191_211.",
            b"..1222_11221..",
            b"...00122110...",
            b".022111199110.",
            b".099990900000.",
        ],
        &[
            [47, 36, 68],
            [87, 116, 151],
            [149, 212, 228],
            [222, 255, 255],
            [123, 40, 150],
            [201, 39, 163],
            [250, 89, 195],
            [255, 158, 222],
            [255, 245, 249],
            [92, 59, 139],
        ],
    );
}

// Etched basalt with stepped surf, a teal inlay and a copper rim.
pub(super) fn tide(c: &mut Sprite) {
    c.stamp(
        [2, 1],
        &[
            b"..78888777..",
            b".8233333327.",
            b"823222221127",
            b"823111111217",
            b"822166611117",
            b"821651466117",
            b"816511115618",
            b"815414411518",
            b"821166561117",
            b"821541145117",
            b"821111111127",
            b".7212221127.",
            b".0711111170.",
            b"..00000000..",
        ],
        &[
            [27, 37, 49],
            [43, 58, 67],
            [62, 80, 89],
            [109, 134, 135],
            [14, 124, 140],
            [39, 199, 191],
            [156, 255, 226],
            [155, 82, 59],
            [247, 163, 99],
        ],
    );
}

#[test]
fn tide_template_has_its_own_tile() {
    check_unique_sprite(Stack::one(729), 689);
}

// Warm oak struts, brass pins and a beveled stone base.
pub(super) fn armor_stand(c: &mut Sprite) {
    c.portrait(
        &[
            b"......0000......",
            b"......0530......",
            b".0000042000000..",
            b"0434443343444320",
            b"0321111111212120",
            b"0320031..2100210",
            b"0210031..2100210",
            b".00.031..210.00.",
            b"....04322210....",
            b"....02111110....",
            b"....031..210....",
            b"....031..210....",
            b"..004310021000..",
            b".09943188217890.",
            b"0888887777777770",
            b"0666666666666660",
        ],
        &[
            0x26191c, 0x65331c, 0x985123, 0xc37e3b, 0xeeb25d, 0xfde587, 0x383741, 0x606372,
            0x91959e, 0xd3d4d1,
        ],
    );
}

#[test]
fn armor_stand_has_a_unique_and_complete_sprite() {
    check_unique_sprite(Stack::one(816), 1151);
}

#[test]
fn rough_lapis_is_a_distinct_mineral_from_blue_dye() {
    check_unique_sprite(Stack::one(775), 1069);
    assert_ne!(origin(Stack::one(775)), origin(Stack::dye(4).unwrap()));
}
