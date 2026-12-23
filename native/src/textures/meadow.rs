//! Meadow cutouts. Draw tall plants as a single 16×32 silhouette so that
//! both halves share a root and a seam. Give them separate slot portraits.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 2121;
pub(crate) const TOP: u32 = 1824;
pub(crate) const HEIGHT: u32 = 64;
const CACTUS_FLOWER: u16 = 4187;
const SUNFLOWER: u16 = 4196;

type Rows<const N: usize> = [&'static [u8; 16]; N];

struct Plant {
    parent: u32,
    classic: [u32; 10],
    storybook: [u32; 10],
    icon: Rows<16>,
    growth: Growth,
}

// Slots 0–12 are portraits, 13–24 are pairs of lower and upper tiles,
// 25–26 complete the sunflower and 27–58 are rotated flower patches.
enum Growth {
    Single,
    Double(u32, &'static Rows<32>),
    Patch(u32, &'static Rows<16>),
}

fn plant(id: u16) -> Option<&'static Plant> {
    PLANTS.get(usize::from(id.checked_sub(CACTUS_FLOWER)?))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 59)
}

pub(crate) fn source(id: u16) -> u32 {
    plant(id).expect("meadow plant").parent * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    let [_, r, g, b] = plant(id).expect("meadow plant").classic[7].to_be_bytes();
    [r, g, b]
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    plant(id)?;
    Some(FIRST + u32::from(id - CACTUS_FLOWER))
}

// For patches, rotation counts clockwise quarter turns from north.
// The sunflower always looks east. Use 0 for the face and 2 for the back.
pub(crate) fn selector(id: u16, upper: bool, count: u8, rotation: u8) -> Option<u32> {
    let slot = match plant(id)?.growth {
        Growth::Single => return icon(id),
        Growth::Double(_, _) if id == SUNFLOWER && upper && rotation == 2 => 25,
        Growth::Double(start, _) => start + u32::from(upper),
        Growth::Patch(start, _) => {
            start + 4 * u32::from(count.clamp(1, 4) - 1) + u32::from(rotation % 4)
        }
    };
    Some(FIRST + slot)
}

pub(crate) fn sunflower_stem() -> u32 {
    FIRST + 26
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for (i, plant) in PLANTS.iter().enumerate() {
        let id = CACTUS_FLOWER + i as u16;
        let parent = source(id);
        let look = builtin(pack, parent / 3, 0);
        let colors = if look == Some(Look::Storybook) {
            plant.storybook
        } else {
            plant.classic
        };
        let mut paint = |tile: u32, rows: &[&[u8; 16]], count: u8, rotation: u8| {
            let slot = tile - FIRST;
            for (y, row) in rows.iter().enumerate() {
                for (x, &mark) in row.iter().enumerate() {
                    if mark == b'.' {
                        continue;
                    }
                    let (x, y) = (x as u32, y as u32);
                    if count < 4 {
                        let quadrant = match (x < 8, y < 8) {
                            (true, true) => 1,
                            (false, true) => 2,
                            (false, false) => 3,
                            (true, false) => 4,
                        };
                        if quadrant > count {
                            continue;
                        }
                    }
                    let [_, r, g, b] = colors[usize::from(mark - b'0')].to_be_bytes();
                    let mut pixel = [r, g, b, 255];
                    // Apply edits before turning the patch. Its flowers and
                    // their tint should move together even in a custom pack.
                    if look.is_none() {
                        let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(tint[c]) - i32::from(pixel[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(tint[3]) / (5 * 255))
                                as u8;
                        }
                    }
                    let (x, y) = match rotation {
                        1 => (15 - y, x),
                        2 => (15 - x, 15 - y),
                        3 => (y, 15 - x),
                        _ => (x, y),
                    };
                    art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
                }
            }
        };
        paint(icon(id).unwrap(), &plant.icon, 4, 0);
        let tile = |upper, count, rotation| selector(id, upper, count, rotation).unwrap();
        match plant.growth {
            Growth::Single => (),
            Growth::Double(_, rows) => {
                paint(tile(false, 1, 0), &rows[16..], 4, 0);
                if id == SUNFLOWER {
                    paint(sunflower_stem(), &rows[..16], 4, 0);
                    paint(tile(true, 1, 0), &SUN, 4, 0);
                    paint(tile(true, 1, 2), &CALYX, 4, 0);
                } else {
                    paint(tile(true, 1, 0), &rows[..16], 4, 0);
                }
            }
            Growth::Patch(_, rows) => {
                for count in 1..=4 {
                    for rotation in 0..4 {
                        paint(tile(false, count, rotation), rows, count, rotation);
                    }
                }
            }
        }
    }
    art
}

static PLANTS: [Plant; 13] = [
    // Cactus flower
    Plant {
        parent: 38,
        classic: [
            0x2c572d, 0x527e37, 0x88ab43, 0xb3ca58, 0x882c54, 0xb73f61, 0xde546e, 0xf47683,
            0xffa695, 0xffd7ae,
        ],
        storybook: [
            0x245244, 0x3c8050, 0x70ac61, 0xb4da74, 0x843663, 0xb84472, 0xde5c7e, 0xf7778c,
            0xffb4a6, 0xffe2c0,
        ],
        icon: [
            b"................",
            b"................",
            b"................",
            b"................",
            b"................",
            b"......88........",
            b"...8..987...8...",
            b"..897.877..97...",
            b"..8767766.876...",
            b"...765999766....",
            b".88765989556788.",
            b"..987676567678..",
            b"...7766565676...",
            b"....65545554....",
            b".....311112.....",
            b".......01.......",
        ],
        growth: Growth::Single,
    },
    // Firefly bush
    Plant {
        parent: 31,
        classic: [
            0x252f20, 0x384628, 0x525c2d, 0x686d35, 0x858341, 0xa6954e, 0xc7ad5c, 0x909046,
            0xfff787, 0xfffff0,
        ],
        storybook: [
            0x243438, 0x334b3e, 0x46684c, 0x588054, 0x7d965a, 0xa5ac62, 0xcec879, 0x8eac64,
            0xfff895, 0xfffff2,
        ],
        icon: [
            b"................",
            b"..........6.....",
            b"....56...65.....",
            b"....45...5...6..",
            b".6...4...4..65..",
            b".54..3..84..5...",
            b"..4..37.73.44.5.",
            b"..37.35.33.3.54.",
            b".5.3..4.29.374..",
            b".4834.3.22.23...",
            b"..322.3.2222.84.",
            b".7.22.212122.3..",
            b"..32311211223...",
            b"...212101121....",
            b"....10101101....",
            b".....001010.....",
        ],
        growth: Growth::Single,
    },
    // Large fern
    Plant {
        parent: 31,
        classic: [
            0x1d432f, 0x285938, 0x34713b, 0x44833c, 0x559446, 0x70aa4f, 0x95c660, 0x61a645,
            0x83b853, 0xaed875,
        ],
        storybook: [
            0x194144, 0x205c51, 0x2a7251, 0x348957, 0x49a260, 0x6ab869, 0x99d583, 0x65bb70,
            0x7fcb79, 0xbce699,
        ],
        icon: [
            b"................",
            b".......6........",
            b"......55.5......",
            b".....45245......",
            b"......424..55...",
            b"..55.442.543....",
            b"..343.42.42.55..",
            b"....332243433...",
            b"..44322223..44..",
            b".33..3221.342...",
            b"...43421222.33..",
            b".432.1111222332.",
            b"..332212141...2.",
            b".21.411121132...",
            b"...32.101..11...",
            b"......101.......",
        ],
        growth: Growth::Double(
            13,
            &[
                b"................",
                b".......6........",
                b".......55.......",
                b"....6..54.......",
                b"....55.44.65....",
                b".....454454.....",
                b"...65.4434......",
                b"...6554433.65...",
                b"...445443555....",
                b"....5453354.....",
                b"...454433..55...",
                b".....4433454....",
                b"..655..3344.....",
                b"..5555432..55...",
                b"...54533245455..",
                b".55..433234.45..",
                b"..55443323..44..",
                b"..4453322344345.",
                b".45553322243.34.",
                b".44.443222444...",
                b"..554432222434..",
                b"..4343221222.33.",
                b"..3.4321122334..",
                b".45332211232334.",
                b".34.33211233224.",
                b"..43221112233...",
                b".32..221112233..",
                b"....3210111..32.",
                b"..4222101112....",
                b".32.111011.221..",
                b"...21100101..1..",
                b"..11..10101.....",
            ],
        ),
    },
    // Lilac
    Plant {
        parent: 38,
        classic: [
            0x26482d, 0x407236, 0x6aa33e, 0x9bcb57, 0x733d74, 0x994f96, 0xb961b1, 0xdb83cf,
            0xf2a5e3, 0xffd6ee,
        ],
        storybook: [
            0x245052, 0x36855c, 0x65ac65, 0xa9dc7c, 0x633a80, 0x88549f, 0xac73c4, 0xd38ce4,
            0xf2b3f1, 0xffe0fa,
        ],
        icon: [
            b".......9........",
            b"......87.8......",
            b"......7797......",
            b"..8..87667..8...",
            b".97..7656..978..",
            b".878..65..877...",
            b"..676.12..765...",
            b"..565.22.656.3..",
            b".3.12.21.52.32..",
            b".322211122.22...",
            b"..1121111222.33.",
            b".32..12111.222..",
            b"..22111121121...",
            b"....110111......",
            b"......011.......",
            b".......01.......",
        ],
        growth: Growth::Double(
            15,
            &[
                b"................",
                b".......9........",
                b"......87........",
                b"......798.......",
                b".....8976.......",
                b"......7678......",
                b"...8.87667..9...",
                b"..97.76765.87...",
                b"..878.656..798..",
                b".8767.75..8767..",
                b"..766.12..667...",
                b".76765.2..575.8.",
                b"..565.12.12..97.",
                b"...12.12.1..876.",
                b".3.12.11.1.7677.",
                b".3221.1211.656..",
                b"..2212111.12....",
                b"....11211.12.33.",
                b".8.3.111112222..",
                b".78222111211....",
                b".677121111..33..",
                b"..56211111232...",
                b"..1111011222....",
                b".321111111..22..",
                b"..22101112221...",
                b"....1110121.....",
                b"...3211011..33..",
                b"....221011222...",
                b"......10111.....",
                b"......101.......",
                b"......101.......",
                b"......101.......",
            ],
        ),
    },
    // Peony
    Plant {
        parent: 38,
        classic: [
            0x1e3e30, 0x2c5b3b, 0x47804c, 0x7eac5e, 0xa74970, 0xd36b92, 0xea8fb0, 0xf6aec7,
            0xffd0dd, 0xfff3eb,
        ],
        storybook: [
            0x193b43, 0x245957, 0x39876a, 0x72b979, 0x964577, 0xc36e9e, 0xe088b9, 0xf5b3da,
            0xffdaeb, 0xfff7f1,
        ],
        icon: [
            b"................",
            b"....989.89......",
            b"...89788987.....",
            b"...87876777.....",
            b"....767565......",
            b".....6554...88..",
            b"..33..12..89798.",
            b"..222.11..77677.",
            b"...12111...655..",
            b".89..11..3211...",
            b".778.1122221.33.",
            b".665.121112222..",
            b"..1121111211....",
            b"....11011.......",
            b"......011.......",
            b"......011.......",
        ],
        growth: Growth::Double(
            17,
            &[
                b"................",
                b".....99.98......",
                b"....9878988.....",
                b"...898767987....",
                b"...879878677....",
                b"....7675657.....",
                b".....65554......",
                b"......12...89...",
                b"..33..12..89898.",
                b"..322211.987778.",
                b"...22211.876568.",
                b"....1112..6555..",
                b".898..12..111...",
                b"98788.11.121....",
                b"87767.1122...33.",
                b".656..121..3222.",
                b"..112211122221..",
                b".32111111211....",
                b"..2221101..888..",
                b"...112111.98897.",
                b"..33.1111.77676.",
                b"..22221111.665..",
                b"..89.12101111...",
                b".9878710112..33.",
                b".87657101122222.",
                b"..65511011111...",
                b"....111011......",
                b"......1011.332..",
                b"......1012221...",
                b"......10111.....",
                b"......101.......",
                b"......101.......",
            ],
        ),
    },
    // Pink petals
    Plant {
        parent: 38,
        classic: [
            0x3c6b31, 0x659536, 0x95bc43, 0xbad766, 0xb63870, 0xd35a82, 0xee87af, 0xf7a6c0,
            0xffcddd, 0xfff3f2,
        ],
        storybook: [
            0x31624d, 0x4b9453, 0x7ab754, 0xb1de83, 0xab376c, 0xd55b8f, 0xec80b0, 0xf7add0,
            0xffd0e3, 0xfff3f4,
        ],
        icon: [
            b"................",
            b"..........88....",
            b".........9788...",
            b".....89..8587...",
            b"....9988..77.3..",
            b"...897778.1.32..",
            b"...8755681211...",
            b"....776721...88.",
            b"..33.62111..9788",
            b"...22211.1228587",
            b".....11..21..77.",
            b"..88711.32......",
            b".975871.2.......",
            b".8776721........",
            b"..676.1.........",
            b"................",
        ],
        growth: Growth::Patch(
            27,
            &[
                b"..89............",
                b".9787.....88....",
                b".8587.3..9978...",
                b"..77122..87578..",
                b"..112.87..777.3.",
                b"..21.857..1122..",
                b".32...67.221....",
                b"................",
                b"..........98....",
                b".89......8877...",
                b"9788..3..7578.3.",
                b"8587.22...7722..",
                b".7711.87..11....",
                b"..122857.22.87..",
                b"...32.76.2.857..",
                b"............76..",
            ],
        ),
    },
    // Red shrub
    Plant {
        parent: 32,
        classic: [
            0x411f21, 0x692727, 0x892f27, 0xa83726, 0xcb482e, 0xde6436, 0xf08246, 0xc3442e,
            0xed7350, 0xff9954,
        ],
        storybook: [
            0x471e37, 0x6d2540, 0x982d3a, 0xb7423b, 0xd94c36, 0xec7548, 0xf99c59, 0xd74b3e,
            0xf28462, 0xffb770,
        ],
        icon: [
            b"................",
            b"................",
            b"......55..6.....",
            b"..65...54.54....",
            b"..544.443.45.66.",
            b"...443.3323445..",
            b".55.432.2344....",
            b"..543232324.55..",
            b".4.3323222344...",
            b".5443212123.455.",
            b"..432122112344..",
            b".3322211112332..",
            b"..4431101112.33.",
            b"..32221011223...",
            b"....11100111....",
            b"......1001......",
        ],
        growth: Growth::Single,
    },
    // Rose bush
    Plant {
        parent: 38,
        classic: [
            0x233f27, 0x376436, 0x58913b, 0x8fbc47, 0x75192d, 0xa41e30, 0xce2531, 0xe83c39,
            0xfc6052, 0xff9680,
        ],
        storybook: [
            0x1b423e, 0x286c4c, 0x4c9856, 0x8cc867, 0x78163d, 0xa82746, 0xd52840, 0xf4484a,
            0xff6e5c, 0xffa887,
        ],
        icon: [
            b"................",
            b".......87.......",
            b"..87..9768..8...",
            b".9687.7567.978..",
            b".7567..54..657..",
            b"..55.3.12..54.3.",
            b"...122.11.1222..",
            b".33.11211211.87.",
            b"..22211112..9687",
            b".878.121122.7567",
            b".75711211.1155..",
            b"..54.1011222....",
            b"..112101121..33.",
            b"....110111222...",
            b"......011.......",
            b"......011.......",
        ],
        growth: Growth::Double(
            19,
            &[
                b"................",
                b"......887.......",
                b".....97687......",
                b".....86657......",
                b"..88..654....3..",
                b".9767..12...32..",
                b".7567..12..2288.",
                b"..54..311..19767",
                b"...122211.327567",
                b"....11121222.54.",
                b"..33.1211112221.",
                b"...2221111211...",
                b".88..11121..33..",
                b"9767.12111.3222.",
                b"756712111.3221..",
                b".54111211221.88.",
                b"..11221111119767",
                b".3211101121.7567",
                b"..2211011112254.",
                b"....1112111111..",
                b"..87121111.33...",
                b".968711012222...",
                b".75672101111....",
                b"..54111011.87.3.",
                b"..1221101196872.",
                b"...111101175671.",
                b"..32.11011254...",
                b"...22110111133..",
                b"....111011222...",
                b"......10111.....",
                b"......101.......",
                b"......101.......",
            ],
        ),
    },
    // Short dry grass
    Plant {
        parent: 32,
        classic: [
            0x694124, 0x82572d, 0x9d713e, 0xb38246, 0xc09856, 0xd4aa63, 0xe3be7e, 0xcfa363,
            0xecd08c, 0xf9e4b3,
        ],
        storybook: [
            0x704338, 0x895637, 0xa66e43, 0xbc854d, 0xd29d5c, 0xdcb675, 0xe9ca8a, 0xd9ac6f,
            0xf7db9c, 0xfff2c2,
        ],
        icon: [
            b"................",
            b"................",
            b"................",
            b"................",
            b"................",
            b"................",
            b"................",
            b"......9.........",
            b"..88..8..89.....",
            b"...86.6..6..88..",
            b".8..655.66.68...",
            b"..65.5445.56.8..",
            b"...54344345.66..",
            b".54.323324354...",
            b"...322121232....",
            b"....2111122.....",
        ],
        growth: Growth::Single,
    },
    // Sunflower
    Plant {
        parent: 37,
        classic: [
            0x244a29, 0x40742d, 0x6b9c2c, 0xa9c841, 0x723925, 0x995020, 0xce771e, 0xf2a91a,
            0xffda3c, 0xfff38e,
        ],
        storybook: [
            0x1d5849, 0x378750, 0x64b757, 0xadd962, 0x742f39, 0xa54e30, 0xdb762c, 0xf9b82e,
            0xffe05a, 0xfff6b5,
        ],
        icon: [
            b"................",
            b"......98.89.....",
            b"....98888889....",
            b"....88766788....",
            b"...9875655789...",
            b"...8865454688...",
            b"....87545578....",
            b"...9876556789...",
            b"....88877888....",
            b"......98.89.....",
            b".......12...33..",
            b"...33..12.322...",
            b"....22112221....",
            b"......1121......",
            b".......11.......",
            b".......11.......",
        ],
        growth: Growth::Double(
            21,
            &[
                b"................",
                b"................",
                b"................",
                b"................",
                b"................",
                b".......12.......",
                b".......12.......",
                b".......12.......",
                b".......12.......",
                b".......12.......",
                b".......12.......",
                b".......12.......",
                b".......12..3332.",
                b".......12.3222..",
                b".......122221...",
                b".......1211.....",
                b"...33..12.......",
                b"..3222.12.......",
                b"...222112.......",
                b"....11112.......",
                b".......12..332..",
                b".......12.32222.",
                b".......1222211..",
                b".......111......",
                b"...332.12.......",
                b"..3222212.......",
                b"..2111112.......",
                b".......11...32..",
                b".......1122222..",
                b".......111111...",
                b".......01.......",
                b".......01.......",
            ],
        ),
    },
    // Tall dry grass
    Plant {
        parent: 32,
        classic: [
            0x694124, 0x82572d, 0x9d713e, 0xb38246, 0xc09856, 0xd4aa63, 0xe3be7e, 0xcfa363,
            0xecd08c, 0xf9e4b3,
        ],
        storybook: [
            0x704338, 0x895637, 0xa66e43, 0xbc854d, 0xd29d5c, 0xdcb675, 0xe9ca8a, 0xd9ac6f,
            0xf7db9c, 0xfff2c2,
        ],
        icon: [
            b"................",
            b"........9.......",
            b"....98..8...9...",
            b".9..86..6..88...",
            b".86..6.66..6..9.",
            b"..6..5.65.56.86.",
            b"..56.5.45.55.6..",
            b".8.5.5454.4.55..",
            b".665.4544.454.8.",
            b"..5454344344.86.",
            b".8.44334334466..",
            b"..64432332444...",
            b".54332323233445.",
            b"...32221322233..",
            b"..32212121222...",
            b"...2111101122...",
        ],
        growth: Growth::Single,
    },
    // Tall grass
    Plant {
        parent: 31,
        classic: [
            0x21442b, 0x325529, 0x436f32, 0x528939, 0x689f41, 0x7fb34a, 0xa0c954, 0x76ae44,
            0x9aca61, 0xb4da70,
        ],
        storybook: [
            0x1a473e, 0x285d42, 0x367a4b, 0x499855, 0x5eb65d, 0x7bc665, 0x9adb80, 0x71bb62,
            0x91d278, 0xb4e78a,
        ],
        icon: [
            b"................",
            b"......6.........",
            b"...6..5..6...6..",
            b"...5..4.55..55..",
            b".6.5..4.44..4...",
            b".55.4.4.34.54...",
            b"..4.4.3.34.4..6.",
            b"..3.343.33.4.54.",
            b".53.34323333.4..",
            b"..433332323334..",
            b".432323231232.4.",
            b"..3222312121223.",
            b"..211221211122..",
            b"..211121111112..",
            b"...1011010111...",
            b"...1010010101...",
        ],
        growth: Growth::Double(
            23,
            &[
                b"................",
                b"................",
                b".........6......",
                b"....6....5......",
                b"....55...5......",
                b".....5..54...6..",
                b".6...54.54..55..",
                b"..5..44.44..5...",
                b"..54.34.44.54...",
                b"...4.34.43.44...",
                b"...4.34.43.43..6",
                b"...4453.43.43.55",
                b".5.3453.43.43.4.",
                b".5.3443.4353.44.",
                b".453343.4343.43.",
                b"..43443.3343.43.",
                b"..4334353343433.",
                b"..3434343233432.",
                b".53433343223332.",
                b".44333343222323.",
                b"..3332323322322.",
                b"..3232323221322.",
                b".432223232212223",
                b".332212232211223",
                b".23221221221122.",
                b"..2221221211122.",
                b"..2121121211122.",
                b"..2111121211121.",
                b"..1111121110111.",
                b"..1110110110111.",
                b"..1010110100111.",
                b"..1010100100101.",
            ],
        ),
    },
    // Wildflowers
    Plant {
        parent: 37,
        classic: [
            0x36642a, 0x548e3a, 0x85b747, 0xb5d568, 0xd37319, 0xf9b727, 0xffdf53, 0xfff397,
            0xb8dcdb, 0xfffdf2,
        ],
        storybook: [
            0x275f4e, 0x409052, 0x76b958, 0xa6dc76, 0xdb6525, 0xffa82f, 0xffda57, 0xfff3a0,
            0xb3e3e3, 0xfffdf4,
        ],
        icon: [
            b"................",
            b"...........99...",
            b".....76...9599..",
            b"....7665..889...",
            b"....6455..11....",
            b"...3.55..21..76.",
            b"..322111.1..7665",
            b"...11..211226455",
            b".99..3.12.21.55.",
            b"995922211..23...",
            b".88..1121.99....",
            b"...321.1.9599...",
            b"...21.11..88....",
            b"....76.1.21.....",
            b"...645521.......",
            b"....55..........",
        ],
        growth: Growth::Patch(
            43,
            &[
                b"...........76...",
                b".76.......7665..",
                b"6455.99...6455..",
                b".5529599...55...",
                b"..12.88..322.99.",
                b".321.....21.9599",
                b"..21.........88.",
                b"................",
                b"............99..",
                b".99........9599.",
                b"9599.76...3.88..",
                b".88.6455..21....",
                b"..12.55..221.76.",
                b"..211...32..6455",
                b"..32.........55.",
                b"................",
            ],
        ),
    },
];

const SUN: Rows<16> = [
    b"......8998......",
    b"...99.9889.99...",
    b"...9887887889...",
    b"....87766778....",
    b"..998765655789..",
    b"..887665456788..",
    b"...7865454567...",
    b"..887655445678..",
    b"..988765556789..",
    b"....87766778....",
    b"...9887887889...",
    b"...88.9889.88...",
    b"......8998......",
    b"................",
    b"................",
    b"................",
];

const CALYX: Rows<16> = [
    b"......7887......",
    b"...88.8778.88...",
    b"...8772772778...",
    b"....72233227....",
    b"..887232232788..",
    b"..777122121777..",
    b"...6221221216...",
    b"..777221122777..",
    b"..877212112778..",
    b"....72211227....",
    b"...8772222778...",
    b"...77.8778.77...",
    b"......7887......",
    b"................",
    b"................",
    b"................",
];

#[cfg(test)]
mod tests {
    use super::*;
    use image::imageops::{crop_imm, rotate90};
    use std::collections::HashSet;

    fn crop(art: &RgbaImage, tile: u32) -> RgbaImage {
        let slot = index(tile).unwrap();
        crop_imm(art, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
    }

    fn mask(tile: &RgbaImage) -> Vec<u8> {
        tile.pixels().map(|p| p[3]).collect()
    }

    #[test]
    fn both_packs_fill_the_same_cutouts_and_keep_distinct_icons() {
        assert_eq!((FIRST, TOP, HEIGHT), (2121, 1824, 64));
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 59), None);
        for id in [31, 160, 4186, 4200] {
            assert_eq!(selector(id, false, 1, 0), None);
            assert_eq!(icon(id), None);
        }
        let [a, b] = Look::ALL.map(|look| sheet(&look.terrain()));
        assert_eq!(a.dimensions(), (256, 64));
        let mut shapes = HashSet::new();
        for id in 4187..=4199 {
            assert!(shapes.insert(mask(&crop(&a, icon(id).unwrap()))), "{id}");
        }
        for tile in FIRST..FIRST + 59 {
            let (a, b) = (crop(&a, tile), crop(&b, tile));
            assert_ne!(a, b, "slot {tile}");
            assert_eq!(mask(&a), mask(&b));
            assert!(a.pixels().any(|p| p[3] == 255));
            assert!(a.pixels().any(|p| p[3] == 0));
            assert!(a.pixels().all(|p| p[3] == 255 || p.0 == [0; 4]));
        }
    }

    #[test]
    fn tall_stems_span_the_seam_and_only_the_east_side_shows_seeds() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for id in [4189, 4190, 4191, 4194, 4196, 4198] {
                let lower = crop(&art, selector(id, false, 1, 0).unwrap());
                let upper = crop(
                    &art,
                    if id == 4196 {
                        sunflower_stem()
                    } else {
                        selector(id, true, 1, 0).unwrap()
                    },
                );
                assert_ne!(lower, upper);
                assert_ne!(lower, crop(&art, icon(id).unwrap()));
                assert!((0..16).any(|x| lower[(x, 15)][3] == 255), "{id}");
                assert!(
                    (0..16).any(|x| lower[(x, 0)][3] == 255 && upper[(x, 15)][3] == 255),
                    "{id}"
                );
            }
            let front = crop(&art, selector(4196, true, 1, 0).unwrap());
            let back = crop(&art, selector(4196, true, 1, 2).unwrap());
            assert_eq!(mask(&front), mask(&back));
            assert!(front[(7, 6)][0] > front[(7, 6)][1]);
            assert!(back[(7, 6)][0] < back[(7, 6)][1]);
            assert_eq!(crop(&art, sunflower_stem())[(7, 6)][3], 255);
        }
    }

    #[test]
    fn each_patch_gains_one_quadrant_and_turns_as_a_unit() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for id in [4192, 4199] {
                let mut poses = HashSet::new();
                let mut previous = RgbaImage::new(16, 16);
                for count in 1..=4 {
                    let patch =
                        |rotation| crop(&art, selector(id, false, count, rotation).unwrap());
                    let north = patch(0);
                    let mut added = 0;
                    for (x, y, p) in north.enumerate_pixels() {
                        let old = previous[(x, y)];
                        if *p != old {
                            assert_eq!(old[3], 0);
                            assert_eq!((x < 8, y < 8), (matches!(count, 1 | 4), count <= 2));
                            added += 1;
                        }
                    }
                    assert!(added >= 12);
                    let mut facing = north.clone();
                    for turn in 0..4 {
                        assert_eq!(facing, patch(turn));
                        assert!(poses.insert(mask(&facing)));
                        facing = rotate90(&facing);
                    }
                    previous = north;
                }
            }
        }
    }

    #[test]
    fn editing_the_rose_tints_only_its_descendants_without_filling_gaps() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let parent = 38 * 3;
        for y in 0..16 {
            for x in 0..16 {
                pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)] = Rgba([12, 50, 255, 255]);
            }
        }
        let after = sheet(&pack);
        assert_eq!(mask(&before), mask(&after));
        for id in 4187..=4199 {
            let changed = matches!(id, 4187 | 4190..=4192 | 4194);
            for tile in [
                icon(id),
                selector(id, false, 2, 1),
                selector(id, true, 4, 3),
            ] {
                let tile = tile.unwrap();
                assert_eq!(crop(&before, tile) != crop(&after, tile), changed, "{id}");
            }
        }
    }
}
