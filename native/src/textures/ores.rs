//! Broken minerals embedded in the same rock as their neighbors.
//! The two cuts through a deposit turn the crystals, never the host grain.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face, quarry};
use rustcraft_voxel::Block::Deepslate;

pub(crate) const FIRST: u32 = 1897;
pub(crate) const TOP: u32 = 1600;
pub(crate) const HEIGHT: u32 = 32;
const LIT: u32 = 24;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < LIT + 3)
}

pub(crate) fn selector(id: u16, lit: bool, face: u32) -> Option<u32> {
    let slot = match id {
        4109 if lit => LIT,
        4103..=4110 => 3 * u32::from(id - 4103),
        _ => return None,
    };
    Some(FIRST + slot + face.min(2))
}

// Editable launch tiles. Both states of redstone follow a single edit.
pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = [87, 16, 56, 14, 15, 21, 73, 87][usize::from(id - 4103)];
    parent * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4103 => [109, 74, 65],
        4104 => [50, 51, 59],
        4105 => [71, 140, 145],
        4106 => [157, 125, 67],
        4107 => [138, 107, 95],
        4108 => [63, 82, 135],
        4109 => [147, 61, 66],
        4110 => [167, 97, 50],
        _ => unreachable!(),
    }
}

type Rows = [&'static [u8; 16]; 16];

// Heat-folded plates. Flakes break off the lips of the three heavy
// layers and expose the same pale metal as the cut across the folds.
const LAYERS: Rows = [
    b"2243441122344322",
    b"2346553235445442",
    b"1545421155431233",
    b"1443220244111232",
    b"0221133243023511",
    b"2354546123325432",
    b"4553442245464423",
    b"3214231655531124",
    b"1123211554310021",
    b"2422011323133411",
    b"2323554332346532",
    b"3234466543355323",
    b"5423343123423412",
    b"2212132112201123",
    b"1123421133343231",
    b"1343223215454432",
];

const FOLDS: Rows = [
    b"2312122333121123",
    b"2554455554444532",
    b"2412123321213542",
    b"1314555544421331",
    b"1455212212552123",
    b"2352345554245311",
    b"2442354334134432",
    b"1552152215115342",
    b"2143142134522432",
    b"2354155435542421",
    b"3243231221023421",
    b"1355332343433533",
    b"2314545555433521",
    b"1322112213121123",
    b"1434544345555532",
    b"2134422122433311",
];

// Broad charcoal pockets. A sliver of reflected light over a black
// cleft keeps the coal readable against an already dark matrix.
const COAL: Rows = [
    b"................",
    b"..32.....44.....",
    b".3221....212....",
    b".121......10....",
    b"..0..3..........",
    b".....21......3..",
    b"...........4321.",
    b".23........211..",
    b".210...32...1...",
    b"......421.......",
    b".....3211...21..",
    b"....110.....1...",
    b".........3......",
    b"..33.....211....",
    b"..12.....10.....",
    b"................",
];

// Cleaved kites with a bright shoulder and a much darker right facet.
const DIAMOND: Rows = [
    b"................",
    b".....44.........",
    b".....21.....43..",
    b".....0.....331..",
    b".42......4.10...",
    b".31.....54......",
    b"..0....343......",
    b"......331...31..",
    b"......10.....0..",
    b"..34............",
    b".320......54.3..",
    b".1........3331..",
    b".......4..21....",
    b".....321...0....",
    b"......0.....32..",
    b"................",
];

// Rounded beads in close groups linked by thin amber bridges.
const GOLD: Rows = [
    b"................",
    b".........4......",
    b".43.....534.....",
    b".21....331......",
    b"........10......",
    b".....54.....4...",
    b".....21....443..",
    b"......0....210..",
    b"..3.............",
    b".21.....45......",
    b".0....4432......",
    b".....33321..32..",
    b".....1110...10..",
    b"..4.............",
    b"..21............",
    b"................",
];

// Thin ochre ledges that split along the bedding of the slate.
const IRON: Rows = [
    b"................",
    b"....3.......3...",
    b".3342....43.21..",
    b".211.32332......",
    b".1...1.120......",
    b"..........34....",
    b"...43....342....",
    b".3221...3423....",
    b".200....1112232.",
    b"...........1....",
    b"......31........",
    b"....3.234.......",
    b".332...22..3....",
    b".211...0.3322...",
    b"..0......211....",
    b"................",
];

// Long, uneven cobalt lenses with two flecks of pyrite.
const LAPIS: Rows = [
    b"................",
    b"........4.......",
    b"..43....321.....",
    b".325442..0..43..",
    b".210.1.....332..",
    b".....34....132..",
    b"....321.....1...",
    b"....10.....4....",
    b"...34.....432...",
    b"..434....231....",
    b".3321....32.....",
    b".121.....21.42..",
    b"..0....340..3...",
    b"......232331....",
    b"......11.....23.",
    b"................",
];

// Branching hairline cracks carry heat away from scarlet inclusions.
const REDSTONE: Rows = [
    b"................",
    b"..34............",
    b"..1234.....34...",
    b"...211....421...",
    b"....0..33..0....",
    b".......10.......",
    b"................",
    b"....4......34...",
    b"...42....233....",
    b"..220...2311....",
    b"..10....10......",
    b"................",
    b".....24.....23..",
    b"....21....2431..",
    b"...........1....",
    b"................",
];

// Sparse sprays of small native gold flakes in vesicular red rock.
const FLAKES: Rows = [
    b"................",
    b"..54.......43...",
    b"..32.......20...",
    b"...1............",
    b"........54......",
    b"......321...45..",
    b"...3..0.....31..",
    b"....1...45..0...",
    b"........3.......",
    b".45......1......",
    b".33..5....34....",
    b".1...31...31....",
    b"..........1.....",
    b"..53...43....41.",
    b"..21...210....1.",
    b"................",
];

// The changing redstone palette always follows the same set of cracks.
fn deposit(id: u16, lit: bool, face: u32) -> Tile {
    let (rows, classic): (&Rows, &[u32]) = match id {
        4103 => (
            if face == 0 { &LAYERS } else { &FOLDS },
            &[
                0x302023, 0x452e2c, 0x553a35, 0x6a4940, 0x845d54, 0xa17a6d, 0xb99787,
            ],
        ),
        4104 => (
            &COAL,
            &[0x26262e, 0x101013, 0x1a1a1e, 0x242327, 0x323237, 0x424147],
        ),
        4105 => (
            &DIAMOND,
            &[0x273942, 0x13565c, 0x217d87, 0x28b0b7, 0x58dbd4, 0xadeee5],
        ),
        4106 | 4110 => (
            if id == 4106 { &GOLD } else { &FLAKES },
            &[
                0x503b2b, 0x87501c, 0xb67514, 0xd89b14, 0xfcce31, 0xffef85, 0xfff4bc,
            ],
        ),
        4107 => (
            &IRON,
            &[0x463936, 0x805640, 0x9e7356, 0xba8d6f, 0xd6aa88, 0xe8bf9b],
        ),
        4108 => (
            &LAPIS,
            &[
                0x1e2640, 0x112250, 0x193575, 0x254aa4, 0x3466c8, 0x588ae2, 0xae8a52,
            ],
        ),
        4109 if lit => (
            &REDSTONE,
            &[
                0x88111b, 0xa21921, 0xd61e23, 0xed332b, 0xff4a2d, 0xff8552, 0xa71921,
            ],
        ),
        4109 => (
            &REDSTONE,
            &[
                0x610c13, 0x780d15, 0x9f0d16, 0xc41019, 0xe61b1d, 0xfc3a2d, 0x871018,
            ],
        ),
        _ => unreachable!(),
    };
    Tile {
        rows,
        colors: classic,
    }
}

fn at(image: &RgbaImage, slot: u32, x: u32, y: u32) -> Rgba<u8> {
    image[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
}

pub(crate) fn sheet(pack: &RgbaImage, rocks: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..LIT + 3 {
        let lit = slot >= LIT;
        let id = if lit { 4109 } else { 4103 + (slot / 3) as u16 };
        let face = slot % 3;
        let parent = source(id, face);
        let look = is_original_face(pack, parent / 3, face);
        let art = deposit(id, lit, face);
        // Both horizontal faces meet the end grain of upright deepslate.
        let slate = quarry::index(quarry::selector(Deepslate, face.min(1))).unwrap();
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = match (id, face) {
                    (4103, _) => (x, y),
                    (_, 1) => (y, x),
                    (_, 2) => (15 - x, y),
                    _ => (x, y),
                };
                let out = (slot % 16 * 16 + x, slot / 16 * 16 + y);
                let mineral = art.sample(u, v);
                if mineral.is_none() && id != 4110 {
                    sheet[out] = at(rocks, slate, x, y);
                    continue;
                }
                // Expose netherrack at full strength between the flakes.
                // On the minerals, apply only a quarter of a custom edit.
                let chip = at(pack, parent, x, y);
                let base = super::pixel(parent / 3, face, x, y);
                let [r, g, b] = std::array::from_fn(|c| {
                    let delta =
                        (i32::from(chip[c]) - i32::from(base[c])) * i32::from(chip[3]) / 255;
                    match mineral {
                        Some(rgb) if !look => (i32::from(rgb[c]) + delta / 4).clamp(0, 255) as u8,
                        Some(rgb) => rgb[c],
                        None => (i32::from(base[c]) + delta) as u8,
                    }
                });
                sheet[out] = Rgba([r, g, b, 255]);
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn deposits_keep_their_host_and_ignition_only_heats_the_cracks() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 27), None);
        assert_eq!(selector(4102, false, 0), None);
        assert_eq!(selector(4111, true, 0), None);
        let mut unique = HashSet::new();
        for look in Look::ALL {
            let pack = look.terrain();
            let rocks = quarry::sheet(&pack);
            let atlas = sheet(&pack, &rocks);
            assert_eq!(atlas.dimensions(), (256, 32));
            for (x, y, p) in atlas.enumerate_pixels() {
                assert_eq!(p[3], if y < 16 || x < 176 { 255 } else { 0 });
            }
            for id in 4103..=4110 {
                for face in 0..3 {
                    let slot = 3 * u32::from(id - 4103) + face;
                    assert_eq!(selector(id, false, face).and_then(index), Some(slot));
                    let hot = selector(id, true, face).and_then(index).unwrap();
                    assert_eq!(hot, if id == 4109 { 24 + face } else { slot });
                    let slate = quarry::index(quarry::selector(Deepslate, face.min(1))).unwrap();
                    let mut count = 0;
                    let mut pixels = Vec::new();
                    for i in 0..256 {
                        let (x, y) = (i % 16, i / 16);
                        let host = if id == 4110 {
                            at(&pack, 3 * 87 + face, x, y)
                        } else {
                            at(&rocks, slate, x, y)
                        };
                        let p = at(&atlas, slot, x, y);
                        pixels.push(p);
                        count += usize::from(p != host);
                        if id == 4109 {
                            let lit = at(&atlas, hot, x, y);
                            if p == host {
                                assert_eq!(lit, p);
                            } else {
                                assert!(lit[0] >= p[0] && lit[1] > p[1]);
                            }
                        }
                    }
                    if id == 4103 && face == 2 {
                        // Both exposed ends reveal the same folds.
                        for (i, &p) in pixels.iter().enumerate() {
                            assert_eq!(p, at(&atlas, 1, i as u32 % 16, i as u32 / 16));
                        }
                    } else {
                        assert!(unique.insert(pixels), "{look:?} {id} face {face}");
                    }
                    if id != 4103 {
                        assert!(
                            (48..=90).contains(&count),
                            "{id} has {count} mineral pixels"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn transparent_edits_disappear_and_a_redstone_edit_follows_both_states() {
        let mut pack = Look::Classic.terrain();
        let rocks = quarry::sheet(&pack);
        let original = sheet(&pack, &rocks);
        let blank = RgbaImage::from_pixel(256, 384, Rgba([255, 0, 255, 0]));
        assert_eq!(sheet(&blank, &quarry::sheet(&blank)), original);

        let tile = 73 * 3;
        pack[(tile % 16 * 16 + 2, tile / 16 * 16 + 1)] = Rgba([0, 255, 255, 255]);
        let edited = sheet(&pack, &rocks);
        for slot in 0..27 {
            for i in 0..256 {
                let sample = |atlas| at(atlas, slot, i % 16, i / 16);
                assert_eq!(
                    sample(&edited) != sample(&original),
                    matches!(slot, 18 | 24) && i == 18
                );
            }
        }
    }
}
