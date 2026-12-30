//! Inventory glass, arrow stains and live particles use the same pigments.
//! Small marks stay identifiable when the hue is hard to distinguish.
use super::*;
use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};

pub(super) fn tile(s: Stack) -> u32 {
    let Some((f, form)) = Formula::read(s) else {
        return 255;
    };
    let row = match form {
        Delivery::Drink => 320,
        Delivery::Splash => 369,
        Delivery::Lingering => 418,
        Delivery::Tipped => 467,
    };
    row + u32::from(f.index())
}

// The strengthened Turtle Master mix shifts three points toward
// green. The seal remains the larger, non-color cue for its grade.
pub(crate) fn solution(f: Formula) -> Rgb {
    if f.kind() == Kind::TurtleMaster && f.grade() == Grade::Strong {
        [141, 133, 230]
    } else {
        pigment(f.kind())
    }
}

pub(crate) fn pigment(k: Kind) -> Rgb {
    use Kind::*;
    match k {
        Water | Uncraftable => [50, 113, 211],
        Awkward => [74, 103, 186],
        Mundane => [62, 125, 196],
        Thick => [51, 95, 158],
        NightVision => [162, 207, 68],
        Invisibility => [180, 197, 210],
        Leaping => [205, 215, 104],
        FireResistance => [239, 147, 31],
        Swiftness => [26, 185, 206],
        Slowness => [104, 135, 181],
        WaterBreathing => [52, 188, 168],
        Healing => [216, 41, 54],
        Harming => [141, 61, 94],
        Poison => [106, 147, 61],
        Regeneration => [212, 82, 165],
        Strength => [221, 177, 22],
        Weakness => [82, 91, 99],
        Luck => [74, 157, 25],
        TurtleMaster => [141, 130, 230],
        SlowFalling => [199, 179, 163],
        Infestation => [124, 135, 129],
        Oozing => [103, 205, 122],
        Weaving => [100, 83, 71],
        WindCharging => [157, 167, 214],
        Freezing => [113, 206, 211],
    }
}

pub(super) fn badge(kind: Kind) -> [&'static [u8; 5]; 4] {
    use Kind::*;
    match kind {
        Water => [b".....", b".0...", b"...0.", b"....."],
        Awkward => [b"..0..", b".....", b".0.0.", b"....."],
        Thick => [b".....", b".000.", b".000.", b"....."],
        Mundane => [b"...0.", b"..0..", b".0...", b"....."],
        Uncraftable => [b".000.", b"...0.", b"..0..", b"....."],
        FireResistance => [b"..0..", b".00.0", b"00000", b".000."],
        Poison => [b".000.", b"0.0.0", b"00000", b".0.0."],
        Regeneration => [b".0.0.", b"00000", b".000.", b"..0.."],
        Swiftness => [b".0.0.", b"..0.0", b"..0.0", b".0.0."],
        Healing => [b"..0..", b".000.", b"..0..", b"..0.."],
        Harming => [b"0...0", b".0.0.", b"..0..", b".0.0."],
        Weakness => [b".....", b"00000", b".....", b".0.0."],
        Strength => [b"..0..", b".000.", b"0.0.0", b".000."],
        Slowness => [b"..0..", b"0.0.0", b".000.", b"..0.."],
        WaterBreathing => [b".0..0", b"..00.", b"0..0.", b".00.."],
        NightVision => [b".000.", b"0.0.0", b".000.", b"....."],
        Invisibility => [b".00..", b"0...0", b".....", b"..00."],
        Leaping => [b"..0..", b".0.0.", b"0.0.0", b"..0.."],
        Luck => [b".0.0.", b".000.", b".0.0.", b"..0.."],
        TurtleMaster => [b".000.", b"00000", b"0...0", b".000."],
        SlowFalling => [b"...00", b"..00.", b".00..", b"0...."],
        Infestation => [b".0.0.", b"00000", b"0.0.0", b"....."],
        Oozing => [b".....", b".000.", b"0.0.0", b"00000"],
        Weaving => [b"0...0", b".000.", b".000.", b"0...0"],
        WindCharging => [b".00..", b"...0.", b"00000", b"..0.."],
        Freezing => [b"..0..", b"0.0.0", b".000.", b"0.0.0"],
    }
}

pub(super) fn arrow(c: &mut Sprite, stack: Stack) {
    let formula = Formula::read(stack).map(|(f, _)| f);
    let gold = stack.id == rustcraft_survival::alchemy::SPECTRAL;
    let dye = if gold {
        [249, 177, 38]
    } else {
        formula.map_or(STEEL, solution)
    };
    let feathers = if gold {
        [250, 181, 49]
    } else {
        [193, 207, 202]
    };
    let shaft = if gold { [220, 123, 24] } else { [151, 92, 51] };
    let palette = [
        shade(shaft, 126),
        shaft,
        light(shaft, 135),
        shade(feathers, 134),
        feathers,
        light(feathers, 185),
        shade(dye, 75),
        shade(dye, 163),
        dye,
        light(dye, 88),
        light(dye, 193),
        WHITE,
        [49, 34, 37],
        light(feathers, 83),
        shade(feathers, 179),
    ];
    c.open.fill(u16::MAX);
    c.stamp(
        [0, 0],
        &[
            b"............6666",
            b"..........66aa96",
            b"..........6a9986",
            b".........6698766",
            b".........2196.6.",
            b"........c210.6..",
            b".......c210.....",
            b"......c210......",
            b"...cdc210.......",
            b"..c5e210........",
            b".c542104c.......",
            b".c4210453c......",
            b"c210453c........",
            b"210c53c.........",
            b"10.ccc..........",
            b"0...............",
        ],
        &palette,
    );
    if stack.id == 262 {
        return;
    }

    if gold {
        c.stamp([4, 2], &[b".9.", b"AB9", b".9."], &palette);
        c.stamp([10, 9], &[b".9.", b"AB9", b".9."], &palette);
        return;
    }
    let f = formula.unwrap();
    // Recognizable clusters of motes around the shaft. Keep the open
    // intervals clear of the one-pixel outline.
    c.stamp([2, 2], &[b".A_..9", b"___.87", b"...__."], &palette);
    c.stamp([10, 9], &[b"._8", b"._A", b".._", b"8.."], &palette);
    match f.grade() {
        Grade::Long => c.stamp([5, 5], &[b"9._", b".9.", b"_.9"], &palette),
        Grade::Strong => c.stamp([5, 5], &[b".A9.", b"A87.", b"97A.", b"..9."], &palette),
        Grade::Base if f.kind() == Kind::Uncraftable => {
            // The brew has water's tint. Use a hollow bead at the midpoint
            // to distinguish its arrow from a water-coated shaft.
            c.stamp([5, 5], &[b".A.", b"A.A", b".A."], &palette);
        }
        Grade::Base => {}
    }
}

pub(super) fn ingredient(c: &mut Sprite, id: u16) {
    match id {
        583 => c.stamp(
            [2, 1],
            &[
                b"....3322....",
                b"....2110....",
                b"...A99876...",
                b"....9.76....",
                b"....94A6....",
                b"...A85476...",
                b"..A9854486..",
                b".A9BA54C986.",
                b"A9A965BC9986",
                b"99BAABCDC876",
                b"89AAA9CC8876",
                b".89AB998877.",
                b"..89A99876..",
                b"...877776...",
            ],
            &[
                [69, 35, 44],
                [111, 61, 55],
                [165, 103, 65],
                [221, 160, 110],
                [126, 47, 132],
                [216, 92, 201],
                [79, 85, 136],
                [113, 145, 187],
                [161, 192, 223],
                [206, 227, 242],
                [250, 246, 252],
                [244, 181, 227],
                [223, 157, 222],
                [168, 96, 186],
            ],
        ),
        584 | 585 => {
            let palette = if id == 584 {
                [
                    [123, 59, 21],
                    [194, 106, 18],
                    [239, 160, 24],
                    [255, 208, 60],
                    [255, 244, 125],
                    [255, 255, 214],
                    [89, 53, 13],
                    [142, 89, 21],
                    [191, 143, 24],
                    [247, 205, 62],
                ]
            } else {
                [
                    [136, 48, 22],
                    [181, 61, 15],
                    [229, 91, 20],
                    [252, 132, 27],
                    [255, 174, 64],
                    [255, 212, 103],
                    [35, 78, 28],
                    [55, 124, 33],
                    [111, 175, 43],
                    [175, 222, 76],
                ]
            };
            c.stamp(
                [1, 1],
                &[
                    b"........89....",
                    b"........787.98",
                    b".....98.677887",
                    b"......8776776.",
                    b".......8766788",
                    b".....452276..7",
                    b"....45433216..",
                    b"....33343210..",
                    b"...44331110...",
                    b"..34323210....",
                    b"..232221......",
                    b".32110........",
                    b".110..........",
                    b"10............",
                ],
                &palette,
            );
            if id == 584 {
                c.stamp([1, 3], &[b".4.", b"454", b".4."], &palette);
                c.stamp([11, 11], &[b".4.", b"454", b".4."], &palette);
            }
        }
        586 => c.stamp(
            [1, 2],
            &[
                b".........443..",
                b"........45233.",
                b"........352221",
                b"........143211",
                b".......343321.",
                b"......4522210.",
                b"....444333210.",
                b"..4353232100..",
                b".3532232210...",
                b"4523221110....",
                b"31521100......",
                b".11100........",
            ],
            &[
                [82, 48, 36],
                [130, 78, 42],
                [166, 109, 63],
                [202, 154, 96],
                [231, 192, 137],
                [255, 232, 179],
            ],
        ),
        587 => c.stamp(
            [1, 2],
            &[
                b".......543.43.",
                b".....456445543",
                b"...45544335542",
                b"..454323545432",
                b".454235654432.",
                b".432454432342.",
                b"4324543234431.",
                b"535432344321..",
                b"33423545421...",
                b".234554321....",
                b"..2221100.....",
                b"....00........",
            ],
            &[
                [79, 62, 86],
                [120, 96, 120],
                [159, 137, 149],
                [186, 171, 172],
                [219, 207, 200],
                [245, 234, 215],
                [255, 252, 239],
            ],
        ),
        588 => {
            c.open.fill(u16::MAX);
            c.stamp([0, 0], &TURTLE, &SHELL);
        }

        589 => c.stamp(
            [2, 3],
            &[
                b".....54.....",
                b"...554443...",
                b"..54433333..",
                b".4433443322.",
                b"554333333343",
                b"432223333221",
                b".3322222211.",
                b"..21211111..",
                b"....0110....",
            ],
            &SHELL,
        ),
        590 => c.stamp(
            [1, 1],
            &[
                b"......4443....",
                b"....45555333..",
                b"...4653432442.",
                b"..46543424432.",
                b".3644343553221",
                b".4433354533211",
                b"35344665433321",
                b"34435554332111",
                b"33344333322110",
                b"32222233112210",
                b".211122212221.",
                b".12233211110..",
                b"...11222100...",
                b".....000......",
            ],
            &[
                [38, 59, 121],
                [58, 87, 157],
                [85, 117, 207],
                [123, 161, 240],
                [159, 205, 251],
                [200, 233, 255],
                [244, 254, 255],
            ],
        ),
        591 => c.stamp(
            [1, 1],
            &[
                b"...........43.",
                b"..........4520",
                b".........4521.",
                b"........3421..",
                b".......3420...",
                b"......3420....",
                b".....6660.....",
                b"....5730......",
                b"...3460.......",
                b"..3421........",
                b".4521.........",
                b"4521..........",
                b"321...........",
                b".0............",
            ],
            &[
                [44, 54, 100],
                [64, 76, 134],
                [98, 111, 172],
                [132, 145, 213],
                [178, 188, 244],
                [216, 223, 253],
                [139, 207, 223],
                [209, 245, 242],
            ],
        ),
        _ => unreachable!("ingredient art for {id}"),
    }
}

const TURTLE: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b".....000000.....",
    b"...0044545300...",
    b"..043233135420..",
    b".04254314313420.",
    b".05234334234320.",
    b"0433322221223220",
    b"0321322222213120",
    b"0322111111112120",
    b"0211000000001210",
    b"0310........0210",
    b".010........010.",
    b"..0..........0..",
    b"................",
    b"................",
];
pub(super) const SHELL: [Rgb; 6] = [
    [15, 54, 41],
    [28, 92, 54],
    [43, 126, 62],
    [69, 159, 74],
    [99, 185, 93],
    [146, 209, 122],
];

#[test]
fn the_enhanced_shell_mix_preserves_its_own_hue() {
    for (grade, green) in [(Grade::Base, 130), (Grade::Long, 130), (Grade::Strong, 133)] {
        let f = Formula::find(Kind::TurtleMaster, grade).unwrap();
        assert_eq!(solution(f), [141, green, 230]);
    }
}

#[test]
fn empty_formulas_share_the_water_tint_but_have_a_separate_mark() {
    assert_eq!(pigment(Kind::Uncraftable), pigment(Kind::Water));
    assert_ne!(badge(Kind::Uncraftable), badge(Kind::Water));
}

#[test]
fn each_elixir_has_its_own_art_and_a_stable_slot() {
    use std::collections::HashSet;
    let atlas = sheet();
    let mut slots = HashSet::from([255, 526]);
    let mut appearances = HashSet::new();
    let mut check = |s: Stack| {
        let [x, y] = origin(s);
        let tile = y + x / 16;
        assert!(slots.insert(tile), "{s:?} shares tile {tile}");
        let image: Vec<_> = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect();
        let coverage = image.iter().filter(|px| px[3] > 0).count();
        assert!((45..235).contains(&coverage), "{s:?} {coverage}");
        assert!(appearances.insert(image), "{s:?} repeated appearance");
        tile
    };
    for f in Formula::all() {
        for (form, start) in [
            (Delivery::Drink, 320),
            (Delivery::Splash, 369),
            (Delivery::Lingering, 418),
            (Delivery::Tipped, 467),
        ] {
            let s = f.stack(form);
            let tile = check(s);
            if s.elixir_item() {
                assert_eq!(tile, start + u32::from(f.index()));
            } else {
                assert!(tile <= 271);
            }
        }
    }
    for id in 582..=591 {
        assert_eq!(check(Stack::one(id)), 516 + u32::from(id - 582));
    }
    assert_eq!(appearances.len(), 206);
    for id in [373, 580, 581] {
        assert_eq!(
            origin(Stack {
                meta: 65536,
                ..Stack::one(id)
            }),
            [240, 240]
        );
    }
}

#[test]
fn glass_labels_remain_legible_without_hue() {
    let mut labels = std::collections::HashMap::new();
    for f in Formula::all() {
        for form in [Delivery::Drink, Delivery::Splash, Delivery::Lingering] {
            let [x, y] = origin(f.stack(form));
            let col = x + if form == Delivery::Splash { 5 } else { 6 };
            let mask = std::array::from_fn::<_, 20, _>(|i| {
                let [r, g, b, _] = sheet()[(col + i as u32 % 5, y + 9 + i as u32 / 5)].0;
                3 * u16::from(r) + 6 * u16::from(g) + u16::from(b) >= 1920
            });
            assert!(mask.iter().any(|&v| v));
            if let Some(k) = labels.insert(mask, f.kind()) {
                assert_eq!(k, f.kind());
            }
        }
    }
    assert_eq!(labels.len(), 26);
}
