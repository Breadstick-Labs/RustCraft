//! The symbols on the sides and lids are wayfinding cues in Millwater Reach.
//! The hall fixtures share the portable blocks' faces and supply their own light.
use super::{Tile, workshop};

pub(super) fn pixel(id: u32, face: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    let panel = match id {
        123 => &TIDEGLASS,
        124 => return SUNREED.sample(x, y),
        125 => &COUNTER,
        126 => &ARCH,
        127 => &SUN,
        _ => unreachable!(),
    };

    // Keep each rim around the base. The counter rests on boards, while
    // the glass housings have a recessed brass collar and a colored lens.
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if face != 2 || u.min(v) < 2 {
        return Some(panel.solid(x, y));
    }
    if id == 125 {
        return Some(workshop::plank(x, y - 2));
    }

    Some(match (u, v) {
        (2, _) | (_, 2) => [45, 42, 48],
        (3, 3) => [195, 132, 68],
        (6.., 6..) => match id {
            123 => [92, 155, 158],
            126 => [82, 227, 213],
            _ => [255, 199, 82],
        },
        (5.., 5..) => [192, 121, 57],
        (4.., 4..) if u + v >= 10 => [62, 48, 45],
        _ => [97, 77, 65],
    })
}

// The three seed heads are staggered to stay distinct on crossed planes.
const SUNREED: Tile = Tile {
    colors: &[
        0x2e5533, 0x467438, 0x709337, 0xa3b83f, 0xd7bf53, 0xad661f, 0xe29022, 0xf8b82e, 0xffda5d,
        0xfff2aa,
    ],
    rows: &[
        b".......8........",
        b"......986.......",
        b"......896...8...",
        b"..8...875..986..",
        b".986..76...897..",
        b".897...6...875..",
        b".875...4...76...",
        b"..76.3.4....4...",
        b"..4..3.4..3.4..3",
        b"3.4..324.32.4.32",
        b"324..224.2..432.",
        b".324..241..342..",
        b"..324.231.321..3",
        b"3..2132113201.32",
        b".32.12213201132.",
        b"...210112.1021..",
    ],
};

// Tideglass uses luminance for its power tint. Separate the three bright
// crests with deep troughs so they stay visible across all sixteen levels.
const TIDEGLASS: Tile = Tile {
    colors: &[
        0x11262d, 0x39505b, 0x936437, 0xe1ad65, 0x183d51, 0x22647a, 0x369694, 0x7cd9c9, 0xc1f4e8,
        0xeffffc,
    ],
    rows: &[
        b"0000000000000000",
        b"0233333333333320",
        b"0204444444444010",
        b"0145555555555410",
        b"0345789855577430",
        b"0147966898996410",
        b"0145655566755410",
        b"0345789855577430",
        b"0147966898996410",
        b"0145655566755410",
        b"0345789855577430",
        b"0147966898996410",
        b"0145655566755410",
        b"0204444444444010",
        b"0222222222222220",
        b"0000000000000000",
    ],
};

// The bound sheaf appears at the counter and again on the hall coffer.
const COUNTER: Tile = Tile {
    colors: &[
        0x4c2d24, 0x864523, 0xbd7d3d, 0xf4bc4d, 0x103642, 0x205963, 0x24706d, 0xffe77f, 0xc1422c,
        0xff7441,
    ],
    rows: &[
        b"0000000000000000",
        b"0322222222222230",
        b"0244444444444410",
        b"0245645734565410",
        b"0147353773537410",
        b"0267735335377620",
        b"0255337227335520",
        b"0245633333365410",
        b"0245653223665410",
        b"0245599999865410",
        b"0245889888865410",
        b"0245537233865410",
        b"0245632323665420",
        b"0144444444444410",
        b"0211111111111120",
        b"0000000000000000",
    ],
};

// A mint arch above a pool of light marks the way back to the wharf.
const ARCH: Tile = Tile {
    colors: &[
        0x282736, 0x755032, 0xd89749, 0xffd575, 0x123858, 0x18577a, 0x228e9e, 0x43decc, 0x87f7df,
        0xe0fff0,
    ],
    rows: &[
        b"0011000000001100",
        b"0322111111112230",
        b"1244556666554421",
        b"1245689999865421",
        b"0145899889985410",
        b"0146986446896410",
        b"0158964444698510",
        b"0158954444598510",
        b"0158954774598510",
        b"0158847887488510",
        b"0157846776487510",
        b"0157845665487510",
        b"1268876666788621",
        b"1245566666655421",
        b"0221111111111220",
        b"0011000000001100",
    ],
};

// The other seal has eight amber rays and a hot white center.
const SUN: Tile = Tile {
    colors: &[
        0x282736, 0x755032, 0xd89749, 0xffd575, 0x823824, 0xb94e21, 0xe97a1c, 0xffa82d, 0xffda5b,
        0xfff8b9,
    ],
    rows: &[
        b"0011000000001100",
        b"0322111111112230",
        b"1244554884554421",
        b"1248554774558421",
        b"0155755555575510",
        b"0155568888655510",
        b"0144589999854410",
        b"0187589999857810",
        b"0187589999857810",
        b"0144589999854410",
        b"0155568888655510",
        b"0155755555575510",
        b"1248554774558421",
        b"1244554884554421",
        b"0221111111111220",
        b"0011000000001100",
    ],
};

#[test]
fn only_sunreed_has_cutouts_and_it_reaches_the_ground() {
    for face in 0..3 {
        for id in 123..=127 {
            let painted = |i: u32| pixel(id, face, i % 16, i / 16).is_some();
            if id == 124 {
                assert!((240..256).any(painted));
                assert!((0..240).any(|i| !painted(i)));
            } else {
                assert!((0..256).all(painted), "hole in block {id} face {face}");
            }
        }
    }
}
