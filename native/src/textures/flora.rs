//! Full-height flower cutouts double as slot sprites. Draw their smaller
//! counterparts separately to preserve narrow stems and gaps between petals.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 1826;
pub(crate) const TOP: u32 = super::pots::TOP + super::pots::HEIGHT;
pub(crate) const HEIGHT: u32 = 32;
const COUNT: u32 = FLOWERS.len() as u32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 2 * COUNT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn selector(meta: u8, potted: bool) -> u32 {
    FIRST + u32::from(meta) + if potted { COUNT } else { 0 }
}

pub(crate) fn source(meta: u8) -> u32 {
    // Follow the existing rose for warm blooms and the wither rose,
    // and the yellow flower for the rest.
    match meta {
        6 | 8..=10 | 12 => 38 * 3,
        _ => 37 * 3,
    }
}

pub(crate) fn pigment(meta: u8) -> [u8; 3] {
    let [_, r, g, b] = FLOWERS[usize::from(meta)].classic[7].to_be_bytes();
    [r, g, b]
}

// 0–3 are leaves and stems, 4–9 are the bloom from shadow to highlight.
// The bluet and oxeye reserve the first warm tones for their centres.
struct Flower {
    classic: [u32; 10],
    storybook: [u32; 10],
    ground: [&'static [u8; 16]; 16],
    pot: [&'static [u8; 10]; 10],
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, plant) in FLOWERS.iter().enumerate() {
        let tile = source(i as u8);
        let look = builtin(pack, tile / 3, tile % 3);
        let palette = if look == Some(Look::Storybook) {
            plant.storybook
        } else {
            plant.classic
        };
        for potted in [false, true] {
            let slot = selector(i as u8, potted) - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let mark = if !potted {
                        plant.ground[y][x]
                    } else if (3..13).contains(&x) && (1..11).contains(&y) {
                        plant.pot[y - 1][x - 3]
                    } else {
                        continue;
                    };
                    if mark == b'.' {
                        continue;
                    }
                    let [_, r, g, b] = palette[usize::from(mark - b'0')].to_be_bytes();
                    let mut pixel = [r, g, b, 255];
                    let (x, y) = (x as u32, y as u32);
                    if look.is_none() {
                        let tint = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(tint[3]) / (5 * 255))
                                as u8;
                        }
                    }
                    sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
                }
            }
        }
    }
    sheet
}

// Launch 250 in variant order.
const FLOWERS: [Flower; 13] = [
    // Allium
    Flower {
        classic: [
            0x244e38, 0x3a773b, 0x689b40, 0x9ec556, 0x653879, 0x854497, 0xa752c0, 0xc274dc,
            0xe197f4, 0xf4cfff,
        ],
        storybook: [
            0x1c4850, 0x297b65, 0x53a56a, 0xa1d675, 0x572c72, 0x7c428f, 0xa956b6, 0xd477d3,
            0xee9de7, 0xffe4ed,
        ],
        ground: [
            b".......88.......",
            b".....987798.....",
            b"....78987876....",
            b"....88767867....",
            b"...7678987675...",
            b"....78676766....",
            b"....56767575....",
            b".....565455.....",
            b".......10.......",
            b".......21.......",
            b".......21.......",
            b".......21..3....",
            b"....3..21.32....",
            b"....32.21.21....",
            b".....212111.....",
            b"......1100......",
        ],
        pot: [
            b"....88....",
            b"...9876...",
            b"..787876..",
            b"..676765..",
            b"...5654...",
            b"....21....",
            b"....21....",
            b"....213...",
            b"..32111...",
            b"....10....",
        ],
    },
    // Azure Bluet
    Flower {
        classic: [
            0x2e562d, 0x527a36, 0x80a53f, 0xb6ca54, 0xd09024, 0xffe04b, 0x8dacc0, 0xb5cfdb,
            0xe2eff4, 0xfffff9,
        ],
        storybook: [
            0x19494b, 0x387f5a, 0x78af63, 0xcadc7b, 0xd77e39, 0xffd362, 0x929ec8, 0xc4c6e6,
            0xece8ff, 0xfffde7,
        ],
        ground: [
            b"................",
            b"................",
            b"................",
            b".......98.......",
            b"......9598......",
            b"......8476......",
            b"...9...81..98...",
            b"..958..21.9598..",
            b"..876..21.7476..",
            b"...22..21..71...",
            b"...121.21.12....",
            b"..32.222112.33..",
            b"..221.2111.321..",
            b"...1212101211...",
            b".....121210.....",
            b"......1100......",
        ],
        pot: [
            b"..........",
            b"..........",
            b"....9.....",
            b"...958....",
            b".9..71..9.",
            b"858.21.958",
            b".72121.71.",
            b"..112111..",
            b".3211122..",
            b"....10....",
        ],
    },
    // Blue Orchid
    Flower {
        classic: [
            0x1b5449, 0x277e51, 0x4da35e, 0x91cd69, 0x174e94, 0x2268b6, 0x178bc5, 0x1cb8e5,
            0x64deef, 0xffde74,
        ],
        storybook: [
            0x153d50, 0x1e7667, 0x42aa7a, 0xb7dc7c, 0x423785, 0x4050ae, 0x277ec5, 0x20bae7,
            0x86ede3, 0xffa54b,
        ],
        ground: [
            b"................",
            b".........87.....",
            b".......8786788..",
            b".......7797765..",
            b".....88.56755...",
            b"...878671655....",
            b"...7797621......",
            b"....665521.87...",
            b".....5512187677.",
            b".......21779765.",
            b"...33..21.5655..",
            b"...322.21..55...",
            b"...122221...33..",
            b"....1212133321..",
            b".....12122211...",
            b"......11110.....",
        ],
        pot: [
            b"....878...",
            b"...87976..",
            b".87.565...",
            b"879721....",
            b".66521877.",
            b"....21796.",
            b".33.21.55.",
            b".12221.33.",
            b"..121221..",
            b"....10....",
        ],
    },
    // Cornflower
    Flower {
        classic: [
            0x234b3d, 0x39704b, 0x619558, 0x9cbc61, 0x292963, 0x3847a3, 0x4262d0, 0x5686f2,
            0x85b6ff, 0xbbddff,
        ],
        storybook: [
            0x21394c, 0x2d685f, 0x59977a, 0x9cd47a, 0x38225f, 0x4b369d, 0x5253cb, 0x637eed,
            0x96b3ff, 0xcaeafa,
        ],
        ground: [
            b"................",
            b".......9..8.....",
            b"....98.78.78....",
            b"...7876767678...",
            b"....76544576....",
            b"....68544576....",
            b".....767765.....",
            b"......5115......",
            b".......21...3...",
            b"...3...21..32...",
            b"...32..21.21....",
            b"....2122111.....",
            b".....1121.......",
            b"...32..21.32....",
            b"....2112111.....",
            b"......110.......",
        ],
        pot: [
            b"..9.8.8...",
            b"..767678..",
            b"..65456...",
            b"...676....",
            b"....11....",
            b"....21.3..",
            b"..3.2121..",
            b"..21211...",
            b"....21....",
            b"....10....",
        ],
    },
    // Golden Dandelion
    Flower {
        classic: [
            0x64301f, 0x9c5018, 0xd37b14, 0xf5b628, 0xd88b16, 0xf5b822, 0xffd73d, 0xffec63,
            0xfff899, 0xffffe2,
        ],
        storybook: [
            0x5a2433, 0x9a4131, 0xd26d23, 0xffa320, 0xd37b20, 0xffae28, 0xffdb4d, 0xfff182,
            0xfff4ad, 0xfffff2,
        ],
        ground: [
            b"................",
            b"................",
            b"................",
            b"................",
            b".......99.......",
            b".....89997......",
            b"....98767689....",
            b"....86554577....",
            b".....667865.....",
            b"......5445......",
            b".......31.......",
            b"...32..31..33...",
            b"....32221332....",
            b"...332131132....",
            b".....222211.....",
            b"......1100......",
        ],
        pot: [
            b"..........",
            b"..........",
            b"..........",
            b"....99....",
            b"..987689..",
            b"...5765...",
            b"....31....",
            b"..323133..",
            b"...1211...",
            b"....10....",
        ],
    },
    // Lily of the Valley
    Flower {
        classic: [
            0x1f5135, 0x3b7a3b, 0x72ac42, 0xb1d95e, 0x708c99, 0x98b9c0, 0xbad8dd, 0xd9ebec,
            0xf4f6ee, 0xfffffc,
        ],
        storybook: [
            0x184451, 0x267c62, 0x55b567, 0xbbe672, 0x7983ae, 0x9ba8cb, 0xbfd0e9, 0xe0e6fc,
            0xfff6eb, 0xfffff7,
        ],
        ground: [
            b"................",
            b".....3322.......",
            b"....32..21......",
            b"...98...21......",
            b"..99873221......",
            b"..85759.21......",
            b".....99821...3..",
            b"...3285711..32..",
            b"...98..21..321..",
            b"..9987.21..321..",
            b"..8575.21.3321..",
            b".......21.321...",
            b"..3332.212321...",
            b"...322121221....",
            b"....1221121.....",
            b"......1100......",
        ],
        pot: [
            b"...332....",
            b"..98.21...",
            b".975.21...",
            b"...3221...",
            b"..98.21..3",
            b".975.21.32",
            b".....21321",
            b".332.2121.",
            b"..122121..",
            b"....10....",
        ],
    },
    // Orange Tulip
    Flower {
        classic: [
            0x255636, 0x41833f, 0x75ac49, 0xafcc57, 0x953624, 0xc35120, 0xe6701d, 0xff9328,
            0xffb43c, 0xffda69,
        ],
        storybook: [
            0x20455a, 0x2a8265, 0x63b570, 0xb1db78, 0xa22c3e, 0xcd452b, 0xf56924, 0xff902b,
            0xffbb51, 0xffe999,
        ],
        ground: [
            b"................",
            b"......8..7......",
            b".....987678.....",
            b".....886678.....",
            b".....785677.....",
            b".....677765.....",
            b"......5655......",
            b".......11.......",
            b".......21...3...",
            b"...3...21..32...",
            b"...32..21.321...",
            b"...321.21.221...",
            b"....22121221....",
            b".....211211.....",
            b"......1211......",
            b".......10.......",
        ],
        pot: [
            b"..........",
            b"...8..7...",
            b"...9768...",
            b"...7677...",
            b"....55....",
            b"....21..3.",
            b".3..21.32.",
            b".32.2121..",
            b"..21211...",
            b"....10....",
        ],
    },
    // Oxeye Daisy
    Flower {
        classic: [
            0x285536, 0x457739, 0x7ba241, 0xaac954, 0xc67719, 0xf0a626, 0xffd94a, 0xa2bcca,
            0xdce8ea, 0xfffff2,
        ],
        storybook: [
            0x284352, 0x358162, 0x6baa68, 0xb9d978, 0xbf5730, 0xf59f2b, 0xffe055, 0xaba5c9,
            0xe8e4f5, 0xfffff4,
        ],
        ground: [
            b"................",
            b".......99.......",
            b"....99.98.99....",
            b"....89888898....",
            b".....865568.....",
            b"...9986665899...",
            b"...8875545788...",
            b".....878878.....",
            b"....98788788....",
            b"....87.21.77....",
            b".......21.......",
            b"...33..21.......",
            b"...322.21..33...",
            b"....121213321...",
            b".....111221.....",
            b".......10.......",
        ],
        pot: [
            b"....99....",
            b"..989898..",
            b"...8658...",
            b".98765589.",
            b"...8778...",
            b"..87.177..",
            b"....21....",
            b"..3321.33.",
            b"...21221..",
            b"....10....",
        ],
    },
    // Pink Tulip
    Flower {
        classic: [
            0x27573e, 0x417e44, 0x72ac4a, 0xabc965, 0x953e68, 0xbe5683, 0xdc7499, 0xf094b8,
            0xffb9d5, 0xffe4ec,
        ],
        storybook: [
            0x1f4455, 0x277764, 0x53ad79, 0xb6df85, 0x893782, 0xbd508a, 0xe56ea0, 0xfa91c2,
            0xffc5d9, 0xffe9e1,
        ],
        ground: [
            b"................",
            b".......8........",
            b".....9.87.8.....",
            b".....887678.....",
            b".....786678.....",
            b".....677676.....",
            b"......5765......",
            b".......51.......",
            b"...3...21.......",
            b"...32..21...3...",
            b"...321.21..32...",
            b"...221.21.321...",
            b"....22121221....",
            b"....1211211.....",
            b".....11211......",
            b".......10.......",
        ],
        pot: [
            b"..........",
            b"....8.....",
            b"...9878...",
            b"...8767...",
            b"...5765...",
            b".3..21....",
            b".32.21..3.",
            b"..2121.32.",
            b"...21121..",
            b"....10....",
        ],
    },
    // Poppy
    Flower {
        classic: [
            0x254932, 0x40743d, 0x699846, 0x93b54a, 0x391d30, 0x8d2334, 0xbe2733, 0xe7392d,
            0xff5840, 0xff8a5c,
        ],
        storybook: [
            0x223b46, 0x277160, 0x5ba56b, 0xabce62, 0x2f1530, 0x881940, 0xc31e3e, 0xef363b,
            0xff6540, 0xffa06c,
        ],
        ground: [
            b"................",
            b"................",
            b"................",
            b"........888.....",
            b"....99878987....",
            b"...9887678877...",
            b"...8765446776...",
            b"...7766447765...",
            b"....67787765....",
            b".....566655.....",
            b".......10.......",
            b".....3.21..33...",
            b"...332121.321...",
            b"....221211212...",
            b"...11112111.....",
            b"......110.......",
        ],
        pot: [
            b"..........",
            b"..........",
            b"....887...",
            b"..987886..",
            b"..764477..",
            b"..67776...",
            b"....51....",
            b".32.21.33.",
            b"..212121..",
            b"....10....",
        ],
    },
    // Red Tulip
    Flower {
        classic: [
            0x245133, 0x467b38, 0x74a73d, 0xb3cf5b, 0x7b1832, 0xaa1d30, 0xd52230, 0xf43e35,
            0xff6a48, 0xff9f65,
        ],
        storybook: [
            0x194455, 0x247662, 0x5daf64, 0xb7db68, 0x721940, 0x9f193e, 0xcb1c40, 0xfa3142,
            0xff675c, 0xffad7f,
        ],
        ground: [
            b"................",
            b".....8....8.....",
            b".....98.778.....",
            b".....885677.....",
            b".....786676.....",
            b".....777665.....",
            b"......6655......",
            b".......11..3....",
            b".......21.32....",
            b".......21.32....",
            b"...33..21321....",
            b"...322.21221....",
            b"....2212111.....",
            b".....21211......",
            b"......121.......",
            b".......10.......",
        ],
        pot: [
            b"..........",
            b"...8..8...",
            b"...9767...",
            b"...8676...",
            b"....65....",
            b"....21.3..",
            b"....2132..",
            b".33.2121..",
            b"..21211...",
            b"....10....",
        ],
    },
    // White Tulip
    Flower {
        classic: [
            0x235639, 0x438146, 0x6ea647, 0xa7c864, 0x708893, 0x91aeb4, 0xb1cdd0, 0xd4e6e7,
            0xf2f5ed, 0xfffffd,
        ],
        storybook: [
            0x1c4955, 0x32856a, 0x5caf70, 0xb8de79, 0x726d99, 0x9894ba, 0xb8bddb, 0xe3e2fa,
            0xfff6eb, 0xfffff9,
        ],
        ground: [
            b"................",
            b"........9.......",
            b".....89.898.....",
            b".....988678.....",
            b".....987677.....",
            b".....786676.....",
            b"......6755......",
            b"....3..21.......",
            b"....32.21.......",
            b"....32.21.......",
            b"....32121..33...",
            b"....22121.321...",
            b".....21213221...",
            b".....1121211....",
            b"......1211......",
            b".......10.......",
        ],
        pot: [
            b"..........",
            b"...9.98...",
            b"...9898...",
            b"...8877...",
            b"....65....",
            b".3..21....",
            b".32.21.33.",
            b"..321221..",
            b"...1111...",
            b"....10....",
        ],
    },
    // Wither Rose
    Flower {
        classic: [
            0x252121, 0x42432b, 0x646432, 0x868142, 0x110f16, 0x231d26, 0x38303a, 0x4b4346,
            0x66565b, 0x87757a,
        ],
        storybook: [
            0x211d32, 0x3c3d43, 0x61604b, 0x928357, 0x0f0b1c, 0x211731, 0x382641, 0x54405d,
            0x70576d, 0x99737c,
        ],
        ground: [
            b"................",
            b"................",
            b"......8887......",
            b"....98755687....",
            b"....75998657....",
            b"...885655856....",
            b"...765574565....",
            b"....6556565.....",
            b".....55445......",
            b"......010..32...",
            b"...33..11.321...",
            b"....22111110....",
            b"..2321011.......",
            b"...111.11.33....",
            b".......11110....",
            b".......10.......",
        ],
        pot: [
            b"..........",
            b"...8877...",
            b"..975567..",
            b"..759846..",
            b"..65465...",
            b"...551....",
            b"....11.32.",
            b".3211110..",
            b"..1011....",
            b"....10....",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn crop(sheet: &RgbaImage, meta: u8, potted: bool) -> RgbaImage {
        let slot = index(selector(meta, potted)).unwrap();
        image::imageops::crop_imm(sheet, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
    }

    #[test]
    fn each_bloom_has_its_own_connected_silhouette_in_both_looks() {
        assert_eq!(TOP, 1504);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 26), None);
        let [classic, storybook] = Look::ALL.map(|look| sheet(&look.terrain()));
        assert_eq!(classic.dimensions(), (256, 32));
        for potted in [false, true] {
            let mut shapes = HashSet::new();
            for meta in 0..13 {
                let a = crop(&classic, meta, potted);
                let b = crop(&storybook, meta, potted);
                assert_ne!(a, b);
                assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
                let mask: Vec<_> = a.pixels().map(|p| p[3]).collect();
                assert!(shapes.insert(mask), "{meta} {potted}");
                let mut opaque = HashSet::new();
                let bottom = if potted { 10 } else { 15 };
                for (x, y, p) in a.enumerate_pixels() {
                    if p[3] == 0 {
                        continue;
                    }
                    assert_eq!(p[3], 255);
                    if potted {
                        assert!((3..13).contains(&x) && (1..11).contains(&y));
                        assert!(y < bottom || (6..10).contains(&x));
                    }
                    opaque.insert((x, y));
                }
                let mut pending = vec![(7, bottom)];
                assert!(opaque.contains(&pending[0]));
                while let Some((x, y)) = pending.pop() {
                    if opaque.remove(&(x, y)) {
                        pending.extend([
                            (x.saturating_sub(1), y),
                            (x + 1, y),
                            (x, y.saturating_sub(1)),
                            (x, y + 1),
                        ]);
                    }
                }
                assert!(opaque.is_empty(), "{meta} {potted} detached {opaque:?}");
            }
        }
    }

    #[test]
    fn custom_rose_tints_the_poppy_without_replacing_its_silhouette() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let tile = 38 * 3;
        for y in 0..16 {
            for x in 0..16 {
                pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([40, 150, 230, 255]);
            }
        }
        let after = sheet(&pack);
        for potted in [false, true] {
            let a = crop(&before, 9, potted);
            let b = crop(&after, 9, potted);
            assert_ne!(a, b);
            assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
            assert_eq!(crop(&before, 5, potted), crop(&after, 5, potted));
        }
    }
}
