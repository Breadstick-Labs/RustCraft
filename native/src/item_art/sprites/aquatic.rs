//! Share the steel rim and waterline with a full bucket. The small fish
//! badges tell the species apart even on the nine-slot belt. A bucket's
//! preserved size or markings are also shown in its label.
use super::*;
use rustcraft_survival::fish::*;

const COPPER: [Rgb; 7] = [
    INK,
    [122, 44, 31],
    [203, 69, 28],
    [245, 121, 34],
    [255, 174, 60],
    [249, 249, 230],
    [165, 202, 210],
];
const SUN: [Rgb; 7] = [
    INK,
    [106, 73, 38],
    [186, 111, 39],
    [239, 164, 41],
    [254, 216, 77],
    [255, 244, 190],
    [86, 150, 155],
];
const RUN: [Rgb; 7] = [
    INK,
    [45, 87, 81],
    [72, 132, 112],
    [159, 53, 49],
    [216, 78, 64],
    [250, 159, 124],
    [245, 220, 182],
];

// The dark back curls under the tied neck. Cool glassy highlights pick
// out the widest side of the ink bulb at belt size.
pub(super) fn glow_ink(c: &mut Sprite) {
    c.stamp(
        [1, 2],
        &[
            b"..........889.",
            b".........9a981",
            b"..........901.",
            b".........4311.",
            b"........75321.",
            b"......4675321.",
            b"....34556531..",
            b"..2565445421..",
            b".4677443431...",
            b"2556542321....",
            b".23345621.....",
            b"...1221.......",
        ],
        &[
            [23, 45, 57],
            [12, 67, 71],
            [19, 99, 101],
            [23, 137, 134],
            [32, 174, 165],
            [59, 211, 182],
            [115, 239, 197],
            [195, 255, 229],
            [124, 77, 75],
            [192, 128, 101],
            [250, 203, 164],
        ],
    );
}

pub(super) fn draw(c: &mut Sprite, id: u16) {
    match id {
        REEF => c.stamp(
            [1, 2],
            &[
                b".....110......",
                b"....34331.....",
                b"..43300030....",
                b".4440560440.33",
                b"45040550340343",
                b"3444055044303.",
                b"2333055033302.",
                b".2343050220221",
                b"..22300031..11",
                b"....14111.....",
                b".....11.......",
            ],
            &COPPER,
        ),
        RAW_SALMON | COOKED_SALMON => {
            let palette = if id == COOKED_SALMON {
                [
                    INK,
                    [89, 47, 32],
                    [157, 78, 51],
                    [173, 76, 40],
                    [222, 126, 70],
                    [252, 171, 97],
                    [255, 220, 158],
                ]
            } else {
                RUN
            };
            c.stamp(
                [1, 1],
                &[
                    b".........2221.",
                    b".......2212111",
                    b".....122150221",
                    b"....1125444216",
                    b"....225445566.",
                    b"...124455644..",
                    b"...144456.33..",
                    b"..134454......",
                    b"1123346.......",
                    b".11236........",
                    b"...116........",
                    b"...121........",
                    b"..12221.......",
                    b".112.11.......",
                ],
                &palette,
            );
            if id == COOKED_SALMON {
                c.stamp(
                    [5, 4],
                    &[b"..0..1", b"...0..", b".1..0.", b"..1..."],
                    &[palette[3], palette[6]],
                );
            }
        }
        PUFFER => c.stamp(
            [1, 1],
            &[
                b".......2......",
                b"...1..24..2...",
                b"...12234332...",
                b".1224434442.1.",
                b"..43444334421.",
                b".450544450541.",
                b".4555444555422",
                b"66443313344466",
                b"16444151144461",
                b"..2451115442..",
                b".125555555521.",
                b"..155555552...",
                b"..2.115511.1..",
                b"......1.......",
            ],
            &SUN,
        ),
        524 | 525 => {
            fittings::bucket(c, 326);
            if id == 524 {
                // External gills sit above the waterline. Leave both
                // corners of the rim exposed on the belt.
                c.stamp(
                    [2, 0],
                    &[
                        b".2........2.",
                        b"3.25444452.3",
                        b".2355555532.",
                        b"214044440412",
                        b".3304324033.",
                        b"2.23333332.2",
                        b"....1111....",
                    ],
                    &[
                        INK,
                        [108, 39, 66],
                        [194, 55, 96],
                        [244, 118, 145],
                        [254, 172, 191],
                        [255, 224, 207],
                    ],
                );
            } else {
                // A single translucent fin curls up the far side.
                c.stamp(
                    [3, 0],
                    &[
                        b"........22",
                        b"..2332.343",
                        b".255443.32",
                        b"260433322.",
                        b"100322111.",
                        b".2111.....",
                        b"...22.....",
                    ],
                    &[
                        INK,
                        [55, 36, 31],
                        [93, 58, 39],
                        [138, 91, 50],
                        [177, 124, 67],
                        [210, 169, 100],
                        WHITE,
                    ],
                );
            }
        }
        _ => {
            fittings::bucket(c, 326);
            let badge = match id {
                REEF_BUCKET => [
                    b"..43..3..",
                    b".440504.3",
                    b"404050403",
                    b".430503.2",
                    b"..32..2..",
                ],
                COD_BUCKET => [
                    b"....2....",
                    b".433332.3",
                    b"404343332",
                    b".455542.2",
                    b"...2.....",
                ],
                SALMON_BUCKET => [
                    b".....1221",
                    b"...125021",
                    b".2244456.",
                    b"124456...",
                    b"..121....",
                ],
                PUFFER_BUCKET => [
                    b"..23432..",
                    b".4504504.",
                    b"644434446",
                    b"..45554..",
                    b"..2.1.2..",
                ],
                _ => return,
            };
            let palette = match id {
                REEF_BUCKET => COPPER,
                COD_BUCKET => [
                    INK,
                    [84, 60, 42],
                    [135, 97, 65],
                    [182, 140, 94],
                    [223, 184, 125],
                    [255, 235, 187],
                    WHITE,
                ],
                SALMON_BUCKET => RUN,
                _ => SUN,
            };
            c.stamp([4, 1], &badge, &palette);
        }
    }
}

#[test]
fn fish_tiles_stay_distinct_in_all_four_bucket_families() {
    let mut used = std::collections::BTreeSet::new();
    let mut images = std::collections::BTreeSet::new();
    for id in REEF..=PUFFER_BUCKET {
        let [x, y] = origin(Stack::one(id));
        assert!(used.insert([x, y]) && y >= 256 && y + 16 <= SPRITE_SIZE[1]);
        let data = image::imageops::crop_imm(sheet(), x, y, 16, 16).to_image();
        assert!(data.pixels().filter(|p| p[3] > 0).count() >= 70);
        assert!(images.insert(data.into_raw()));
    }
    for (name, kind) in PRESETS {
        let stack = Fish::Tropical(kind).bucket(1).unwrap();
        assert_eq!(origin(stack), origin(Stack::one(REEF_BUCKET)), "{name}");
    }
}

#[test]
fn amphibian_buckets_keep_their_badges_across_age_and_cooldowns() {
    let mut images = std::collections::BTreeSet::new();
    for id in [326, 519, 520, 521, 522, 523, 524, 525] {
        let [x, y] = origin(Stack::one(id));
        let image = image::imageops::crop_imm(sheet(), x, y, 16, 16).to_image();
        assert!(image.pixels().filter(|p| p[3] > 0).count() >= 70);
        assert!(images.insert(image.into_raw()));
    }
    for (id, meta) in [
        (524, 4 | 13 << 3 | 6000 << 23 | 2400 << 36),
        (525, 3 << 3 | 1700 << 7),
    ] {
        let stack = Stack {
            meta,
            ..Stack::one(id)
        };
        assert!(stack.valid());
        assert_eq!(origin(stack), origin(Stack::one(id)));
    }
}

#[test]
fn luminous_ink_has_a_dedicated_tile_and_mint_highlights() {
    let p = origin(Stack::one(602));
    assert_eq!(p, [0, 736]);
    let [x, y] = p;
    let sheet = sheet();
    let pixels = |[x, y]: [u32; 2]| (0..256).map(move |i| sheet[(x + i % 16, y + i / 16)].0);
    assert!(pixels([x, y]).filter(|v| v[3] > 0).count() > 70);
    assert!(pixels([x, y]).any(|[r, g, b, a]| r > 150 && g > 230 && b > 200 && a == 255));
    for raw in [351, 515, 517, 518, 601] {
        let other = origin(Stack::one(raw));
        assert_ne!(p, other);
        assert!(!pixels(p).eq(pixels(other)));
    }
}
