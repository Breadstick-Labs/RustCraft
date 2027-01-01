//! Portable furniture and workshop fittings, derived from the obvious
//! features of their placed models.
use super::*;

// The first six drawings have the same steel shell and a different
// payload. The last six carry the lip or fittings of the placed block.
static FITTINGS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/fittings.png"), 4, 3);
pub(super) fn draw(c: &mut Sprite, id: u16) {
    let slot = match id {
        328 => 0,
        342 => 1,
        343 => 2,
        407 => 3,
        408 => 4,
        836 => 5,
        249 => 6,
        380 => 7,
        379 => 8,
        356 => 9,
        210 => 10,
        642 => 11,
        _ => unreachable!("workshop fitting"),
    };
    c.cutout(&FITTINGS, slot);
}

// Sample the rails explicitly. A uniform 16-to-7 resize loses the bindings
// at rows 4 and 11 and can turn a pierced panel into a solid one.
pub(super) fn door(c: &mut Sprite, species: u32) {
    if matches!(species, 0 | 13) {
        let colors = if species == 0 {
            [
                [66, 48, 31],
                [98, 74, 46],
                [132, 103, 61],
                [158, 131, 79],
                [181, 151, 96],
                [212, 178, 120],
                [240, 193, 72],
            ]
        } else {
            [
                [75, 72, 74],
                [113, 111, 111],
                [145, 143, 144],
                [177, 177, 175],
                [213, 213, 211],
                [245, 245, 239],
                [101, 104, 103],
            ]
        };
        // Leave four clear lights. Suggest all four lower fields with
        // paired shadow and highlight steps, even at hotbar resolution.
        c.stamp(
            [3, 1],
            &[
                b"5554455442",
                b"4211122112",
                b"32__41__32",
                b"01__31__42",
                b"42__31__32",
                b"4355444452",
                b"32__42__32",
                b"32__32__32",
                b"42__42__42",
                b"4322322162",
                b"3233123402",
                b"0144134412",
                b"3232123212",
                b"3443444342",
            ],
            &colors,
        );
        return;
    }

    let columns = [0, 2, 3, 5, 7, 10, 12, 13, 15];
    let rows = [0, 2, 4, 6, 8, 11, 13, 0, 2, 4, 7, 11, 13, 15];
    for (y, v) in rows.into_iter().enumerate() {
        for (x, u) in columns.into_iter().enumerate() {
            let [r, g, b, alpha] = crate::textures::joinery::panel(species, y < 7, false, u, v);
            let color = if alpha == 0 {
                // Fill between the smaller openings with the same jamb.
                let [r, g, b, _] = crate::textures::joinery::panel(species, y < 7, false, 2, v);
                [r, g, b]
            } else {
                [r, g, b]
            };
            c.pixels[y + 1][x + 3] = Some(color);
            if x == columns.len() - 1 {
                c.pixels[y + 1][12] = Some(shade(color, 176));
            }
        }
    }
    // Keep glazing and hardware legible at belt scale.
    if !matches!(species, 1 | 8) {
        c.stamp(
            [10, 8],
            &[b"01", b"22"],
            &[[234, 189, 91], [169, 114, 52], [66, 42, 29]],
        );
    }
    let metal = [[57, 50, 53], [129, 116, 105], [187, 169, 149]];
    match species {
        1 | 8 => {
            c.stamp([3, 3], &[b"010000010"], &metal);
            c.stamp([3, 12], &[b"010000010"], &metal);
            c.stamp([8, 8], &[b"010", b"101", b"020"], &metal);
        }
        3 => c.stamp(
            [4, 3],
            &[b".__.__.", b"___.___", b".__.__.", b".._._.."],
            &[],
        ),
        4 => {
            for y in [3, 9] {
                c.stamp([5, y], &[b"_._._"; 4], &[]);
            }
        }
        5 => {
            for y in [3, 10] {
                c.stamp(
                    [4, y],
                    &[b"000.000", b"0...0..", b"0...0..", b"111.111"],
                    &[[46, 26, 14], [116, 80, 44]],
                );
            }
        }
        7 => c.stamp(
            [5, 2],
            &[b"_._._", b".0.0.", b"_._._", b".0.0.", b"_._._"],
            &[[181, 128, 129]],
        ),
        9 => c.stamp(
            [5, 2],
            &[b".._..", b".___.", b"_____", b".___.", b".._.."],
            &[],
        ),
        10 => {
            for y in [4, 10] {
                c.stamp(
                    [3, y],
                    &[b"000000000", b"122212221"],
                    &[[59, 24, 45], [91, 34, 69], [148, 62, 96]],
                );
            }
        }
        11 => c.stamp(
            [5, 5],
            &[b".000.", b"01110", b"02320", b"02320", b"04440", b".000."],
            &[
                [13, 45, 54],
                [66, 181, 155],
                [25, 106, 106],
                [94, 222, 182],
                [22, 139, 139],
            ],
        ),
        12 => c.stamp(
            [4, 2],
            &[
                b".0_0_0.", b".11111.", b"_0___0_", b"_1___1_", b"_0___0_", b".11111.", b".0_0_0.",
            ],
            &[[126, 93, 36], [230, 197, 92]],
        ),
        _ => {}
    }
}

pub(super) fn boat(c: &mut Sprite, id: u16) {
    let wood = crate::item_art::chest_wood(match id {
        333 => 621,
        632.. => id - 10,
        _ => id,
    });
    // Use the hull pigment from the full-size craft all the way to
    // the end of the oar. Dark cord binds each side of the raft.
    let ink = [
        [33, 22, 29],
        shade(wood, 95),
        shade(wood, 151),
        shade(wood, 207),
        wood,
        light(wood, 44),
        light(wood, 93),
        light(wood, 149),
        [63, 46, 24],
        [119, 94, 40],
    ];
    c.open.fill(u16::MAX);
    c.stamp(
        [0, 0],
        if matches!(id, 631 | 641) {
            &RAFT
        } else {
            &HULL
        },
        &ink,
    );
    if matches!(id, 621..=631) {
        c.stamp(
            [5, 1],
            &[
                b".0000000.",
                b"076655430",
                b"055544320",
                b"034444320",
                b"002980110",
                b"055872320",
                b"043832210",
                b"000002210",
            ],
            &[
                [40, 21, 34],
                [83, 35, 23],
                [110, 56, 22],
                [153, 85, 28],
                [200, 121, 38],
                [237, 149, 55],
                [255, 183, 75],
                [255, 219, 131],
                [138, 160, 162],
                [252, 253, 234],
            ],
        );
    }
    c.stamp(
        [8, 7],
        &[
            b"000.....",
            b"0650....",
            b".0340...",
            b"..0340..",
            b"...0340.",
            b"...05630",
            b"....0650",
            b"....0520",
            b".....00.",
        ],
        &ink,
    );
}
const HULL: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b"..........0000..",
    b"...00...0066640.",
    b"..0650056531350.",
    b"...0235621122320",
    b"...0751213335640",
    b".006423446654320",
    b"0753123575433210",
    b"065546664332210.",
    b".065753343210...",
    b"..044332210.....",
    b"...022110.......",
    b"....0000........",
    b"................",
];
const RAFT: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b"..........000...",
    b"...00..005650...",
    b"..054006986360..",
    b"...021532983350.",
    b"...0653263986450",
    b".00698253269820.",
    b"054239836434210.",
    b"0435619836530...",
    b".02156198350....",
    b"..02135530......",
    b"...021210.......",
    b"....000.........",
    b"................",
];

pub(super) fn saddle(c: &mut Sprite) {
    c.portrait(
        &[
            b"................",
            b"..000......00...",
            b".04320....0530..",
            b".05210000044320.",
            b"0432433433322210",
            b"0433322222111110",
            b"0322111112221120",
            b"013255543210020.",
            b".0233994310..00.",
            b"..012221210.....",
            b"...0112100......",
            b"....0210........",
            b"...088780.......",
            b"...07..70.......",
            b"...077670.......",
            b"....0000........",
        ],
        &[
            0x321822, 0x6c2e1a, 0x9e441c, 0xc8682a, 0xe39141, 0xf2ba62, 0x454144, 0x81858f,
            0xd9eddd, 0xffd76c,
        ],
    );
}
