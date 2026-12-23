//! Broken minerals embedded in the same rock as their neighbors.
//! The two cuts through a deposit turn the crystals, never the host grain.
use super::{Look, Rgba, RgbaImage, Tile, builtin, quarry};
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
    b"2210122111001112",
    b"5442134454212345",
    b"3655432325655433",
    b"2234431123344322",
    b"1102312012223111",
    b"3420011100110023",
    b"5465312354321356",
    b"3245543246654433",
    b"2223432123443112",
    b"3112323012231123",
    b"1001112100100011",
    b"4354311145531244",
    b"3466554344565443",
    b"2224433212334322",
    b"1122332212223211",
    b"2121132112111122",
];

const FOLDS: Rows = [
    b"2211223333221122",
    b"2123556543443111",
    b"1234322211225432",
    b"2452145554312532",
    b"3431353222651342",
    b"3521420112343243",
    b"4421532542142243",
    b"3512431123132133",
    b"2311344332132132",
    b"1430112221232143",
    b"1343211123431243",
    b"2134434443212532",
    b"3211233321124321",
    b"2342111113443212",
    b"1223444443221122",
    b"2122223332111122",
];

// Broad charcoal pockets. A sliver of reflected light over a black
// cleft keeps the coal readable against an already dark matrix.
const COAL: Rows = [
    b"................",
    b"...........543..",
    b"..5442....43210.",
    b".43210....3210..",
    b".22100.....100..",
    b"..00............",
    b"......544...532.",
    b".....43210..10..",
    b".43..2100.......",
    b".210......5432..",
    b"..0......32110..",
    b"....543...100...",
    b"..543210...0....",
    b"..21100.....43..",
    b"...00.......10..",
    b"................",
];

// Cleaved kites with a bright shoulder and a much darker right facet.
const DIAMOND: Rows = [
    b"................",
    b"....5.......4...",
    b"...654.....531..",
    b"..55431.....1...",
    b"...4320.42......",
    b"....10..10..5...",
    b"...........643..",
    b".53.......55421.",
    b".31...4....320..",
    b".....531....0...",
    b"......0.........",
    b"...4.....5..53..",
    b"..543...654.20..",
    b"...20..54321....",
    b"........310.....",
    b".........0......",
];

// Rounded beads in close groups linked by thin amber bridges.
const GOLD: Rows = [
    b"................",
    b"..54.....43.....",
    b".6532....20.54..",
    b".431153....6532.",
    b"..10.20....3210.",
    b"............00..",
    b"....54..53......",
    b"..56532120...43.",
    b"..4310.......10.",
    b"...00.....54....",
    b".........6542...",
    b".53.....54312...",
    b".21..43.210.53..",
    b"....532.....21..",
    b"....20..........",
    b"................",
];

// Thin ochre ledges that split along the bedding of the slate.
const IRON: Rows = [
    b"................",
    b".......432......",
    b"....554210..43..",
    b"..543210....10..",
    b"..210...........",
    b".........54..43.",
    b".43.....432..10.",
    b".21..554320.....",
    b".....32104310...",
    b"...42......0....",
    b"..543......5543.",
    b".43210....43210.",
    b"..0..321..10....",
    b"......10...432..",
    b"..........3210..",
    b"................",
];

// Long, uneven cobalt lenses with two flecks of pyrite.
const LAPIS: Rows = [
    b"................",
    b"....543...42....",
    b"..554321..10....",
    b".4436320........",
    b".32110......54..",
    b".......54..5431.",
    b"......5431.4320.",
    b".43...4320.310..",
    b".10...321.......",
    b"..........5543..",
    b"...42....543321.",
    b"..531....436210.",
    b"..431.....310...",
    b"..320..43.......",
    b"..0....10.......",
    b"................",
];

// Branching hairline cracks carry heat away from scarlet inclusions.
const REDSTONE: Rows = [
    b"................",
    b"..54......54....",
    b"..421....5431...",
    b"...10..21320....",
    b"....1.0..0..54..",
    b".....54...1.31..",
    b"....5431...2....",
    b".53..32112..54..",
    b".21.1....1..431.",
    b"...0..54..21.0..",
    b"..54..321..1....",
    b".5431...1...54..",
    b"..31.....0.5431.",
    b".....54...2120..",
    b".....31.........",
    b"................",
];

// Sparse sprays of small native gold flakes in vesicular red rock.
const FLAKES: Rows = [
    b"................",
    b"......53........",
    b"...42.31...64...",
    b"...10.....542...",
    b"...........10...",
    b".54....42....53.",
    b".321..531....20.",
    b".......0........",
    b"....53....64....",
    b"....21....321...",
    b"..64....42...42.",
    b"..432...10...10.",
    b"...0............",
    b".....53....54...",
    b".....20...431...",
    b"................",
];

// The cooler shadows of Storybook collect into broader planes.
// The changing redstone palette always follows the same set of cracks.
fn deposit(id: u16, lit: bool, face: u32, story: bool) -> Tile {
    let (rows, classic, painted): (&Rows, &[u32], &[u32]) = match id {
        4103 => (
            if face == 0 { &LAYERS } else { &FOLDS },
            &[
                0x2f2023, 0x422b2b, 0x573a34, 0x724c40, 0x936556, 0xb18a73, 0xd4b099,
            ],
            &[
                0x26172c, 0x43273a, 0x603744, 0x83474a, 0xa76455, 0xd39169, 0xffcf98,
            ],
        ),
        4104 => (
            &COAL,
            &[0x07080d, 0x0c0e15, 0x191b22, 0x262935, 0x484f5c, 0x879099],
            &[0x0c0812, 0x120d1d, 0x1d1328, 0x2f2042, 0x524361, 0x9788b4],
        ),
        4105 => (
            &DIAMOND,
            &[
                0x113443, 0x105167, 0x137e96, 0x1ab0bc, 0x3fd6d1, 0x89f3e7, 0xebfff7,
            ],
            &[
                0x26234b, 0x214271, 0x0f829d, 0x10babb, 0x40ebcb, 0xacfcd7, 0xffffef,
            ],
        ),
        4106 | 4110 => (
            if id == 4106 { &GOLD } else { &FLAKES },
            &[
                0x593524, 0x95501a, 0xcc771b, 0xefa726, 0xffcd43, 0xffe773, 0xfff8ca,
            ],
            &[
                0x50223b, 0x9b392b, 0xd56225, 0xff9823, 0xffc435, 0xffee77, 0xffffd9,
            ],
        ),
        4107 => (
            &IRON,
            &[0x422e2b, 0x794632, 0xaa6849, 0xc89168, 0xdfaf89, 0xf2ccab],
            &[0x432336, 0x803e42, 0xb06654, 0xd88e6c, 0xf2b57d, 0xffdbad],
        ),
        4108 => (
            &LAPIS,
            &[
                0x101c38, 0x102c62, 0x144593, 0x1d5abd, 0x337bd6, 0x729fe9, 0xe2b86c,
            ],
            &[
                0x1d133c, 0x2d2368, 0x313ba6, 0x324fd0, 0x457df2, 0x87bcff, 0xffda6b,
            ],
        ),
        4109 if lit => (
            &REDSTONE,
            &[0x681d25, 0xb02529, 0xf63c22, 0xff6a2a, 0xffab49, 0xffeca1],
            &[0x741e36, 0xc02348, 0xff3843, 0xff7752, 0xffb65d, 0xffefac],
        ),
        4109 => (
            &REDSTONE,
            &[0x2d101c, 0x4d0e18, 0x8e0d1b, 0xc51723, 0xf43d34, 0xff8465],
            &[0x2a0c27, 0x550c2e, 0xa40b34, 0xdb1733, 0xff3345, 0xff886d],
        ),
        _ => unreachable!(),
    };
    Tile {
        rows,
        colors: if story { painted } else { classic },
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
        let look = builtin(pack, parent / 3, face);
        let art = deposit(id, lit, face, look == Some(Look::Storybook));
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
                        Some(rgb) if look.is_none() => {
                            (i32::from(rgb[c]) + delta / 4).clamp(0, 255) as u8
                        }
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
