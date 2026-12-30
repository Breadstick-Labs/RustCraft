//! Individual deposits and processed materials, kept on the same pixel grid
//! as the other item icons. Light comes from the upper left.
use super::*;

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

const MEAL: [&[u8; 16]; 16] = [
    b"................",
    b"........00......",
    b".....00.0640....",
    b"..0.0640.0530...",
    b".060.03107630.0.",
    b".0.023057530.060",
    b"...0376423365300",
    b"..02465357755530",
    b"..03773467434530",
    b".024454434577420",
    b".046657763465320",
    b"035647644324210.",
    b"023442245543210.",
    b".0012223322100..",
    b"...000111100....",
    b"......0000......",
];

pub(super) fn bone_meal(c: &mut Sprite) {
    c.portrait(
        &MEAL,
        &[
            0x251e2a, 0x46373c, 0x6f6054, 0x998673, 0xb6ae9b, 0xdcd1b0, 0xf2e5c6, 0xfffae4,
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
    // A rolled lip with a bright reflection along its upper left edge.
    c.stamp(
        [1, 10],
        &[
            b"21..........10",
            b"05332111111230",
            b"03576433333210",
            b"..0134444210..",
            b"....011110....",
        ],
        &[
            [61, 34, 32],
            [100, 49, 31],
            [152, 74, 33],
            [190, 103, 46],
            [207, 139, 64],
            [228, 156, 71],
            [244, 184, 94],
            [255, 224, 150],
        ],
    );
    let index = meta as usize & 15;
    let color = DYES[15 - index];
    let profile = PROFILES[index];
    let [r, g, b] = color;
    // The powder is more saturated than the dyed cloth. Warm lit edges
    // and cool shadows keep black and white from becoming flat fills.
    let sun = [
        r.saturating_add(33),
        g.saturating_add(15),
        b.saturating_add(9),
    ];
    let bright = light(sun, 90);
    let low = shade([r, g, b.saturating_add(18)], 161);
    for (i, top) in profile.into_iter().enumerate() {
        let floor = if (2..10).contains(&i) { 11 } else { 10 };
        let uphill = i == 0 || profile[i - 1] > top;
        let ridge = i == 11 || profile[i + 1] > top;
        for (depth, row) in c.pixels[top..=floor].iter_mut().enumerate() {
            let y = top + depth;
            let pigment = match (depth, uphill, ridge) {
                _ if y == floor => low,
                (0, true, _) => bright,
                (0, false, false) => light(sun, 37),
                (1, true, _) => sun,
                (2, true, _) if i < 7 => light(sun, 33),
                (2, _, true) if i >= 7 => shade(color, 204),
                (_, _, true) if i >= 7 => low,
                (0, _, true) => sun,
                // Small flakes catch the light at breaks in each slope.
                _ if matches!((i, y), (3, 7) | (2, 9) | (6, 6) | (9, 9)) => light(sun, 19),
                _ if matches!((i, y), (4, 7) | (8, 7) | (9, 10)) => shade(color, 191),
                _ if i == 0 || i >= 10 => shade(color, 188),
                _ if i <= 4 && y <= 8 => sun,
                _ if i + 2 * y > 27 => shade(color, 211),
                _ => color,
            };
            row[i + 2] = Some(pigment);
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
        light(color, 88)
    } else {
        shade(color, 173)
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

// Check the finished atlas. At slot scale the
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
