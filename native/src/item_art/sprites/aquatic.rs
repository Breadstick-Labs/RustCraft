//! Buckets share a steel hull and waterline. Repaint just the animal
//! from the same markings the player sees after release.
use super::*;
use rustcraft_survival::fish::*;

static PAILS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/pails.png"), 3, 3);

pub(super) fn draw(c: &mut Sprite, id: u16) {
    match id {
        325..=327 => c.cutout(&PAILS, u32::from(id - 325)),
        335 => c.cutout(&PAILS, 3),
        652 => c.cutout(&PAILS, 4),
        523 => c.cutout(&PAILS, 5),
        525 => c.cutout(&PAILS, 6),
        COD_BUCKET => c.cutout(&PAILS, 7),
        PUFFER_BUCKET => c.cutout(&PAILS, 8),
        REEF_BUCKET => tropical(c, PRESETS[0].1),
        SALMON_BUCKET => salmon(c, Size::Medium),
        524 => axolotl(c, 0),
        _ => unreachable!(),
    }
}

pub(crate) fn painted_bucket(s: Stack) -> Option<image::RgbaImage> {
    let mut c = Sprite::default();
    match s.id {
        REEF_BUCKET | SALMON_BUCKET => match Fish::release(s, 0)?.0 {
            Fish::Tropical(t) => tropical(&mut c, t),
            Fish::Salmon(size) => salmon(&mut c, size),
            _ => return None,
        },
        524 => {
            let rustcraft_survival::Components::Pond { coat, .. } = s.components()? else {
                return None;
            };
            axolotl(&mut c, coat);
        }
        _ => return None,
    }
    let mut image = image::RgbaImage::new(16, 16);
    paint(&mut image, [0, 0], &c);
    Some(image)
}

fn rgb(c: u32) -> Rgb {
    let [_, r, g, b] = c.to_be_bytes();
    [r, g, b]
}

fn axolotl(c: &mut Sprite, coat: u8) {
    let (body, gill) = crate::avatars::AXOLOTLS[usize::from(coat)];
    let (body, gill) = (rgb(body), rgb(gill));
    c.cutout(&PAILS, 1);
    c.stamp(
        [1, 0],
        &[
            b".5..........5.",
            b".44..0000..44.",
            b"5.4033333204.5",
            b"54432222222445",
            b"..4202222024..",
            b"54422111122445",
            b"...12222221...",
        ],
        &[
            [40, 23, 36],
            shade(body, 171),
            body,
            light(body, 107),
            gill,
            light(gill, 91),
        ],
    );
}

fn salmon(c: &mut Sprite, size: Size) {
    const PALETTE: [Rgb; 7] = [
        [30, 23, 36],
        [22, 69, 65],
        [40, 123, 102],
        [76, 165, 142],
        [186, 49, 51],
        [235, 88, 61],
        [255, 206, 156],
    ];
    c.cutout(&PAILS, 1);
    match size {
        Size::Small => c.stamp(
            [4, 3],
            &[b"...222..", b".3544212", b"30565442", b".6654..1"],
            &PALETTE,
        ),
        Size::Medium => c.stamp(
            [3, 1],
            &[
                b"......12...",
                b"...233321.2",
                b"..354445212",
                b".5044554441",
                b"46666554..2",
                b".16..11....",
            ],
            &PALETTE,
        ),
        Size::Large => c.stamp(
            [1, 0],
            &[
                b"........12....",
                b".....233332..2",
                b"....3554452122",
                b"..355444555412",
                b".5054445554412",
                b"46655566642..2",
                b".16666..11...1",
            ],
            &PALETTE,
        ),
    }
}

fn tropical(c: &mut Sprite, t: Tropical) {
    use crate::avatars::REEF_INKS as INKS;
    use Pattern::*;
    let body = rgb(INKS[usize::from(t.base())]);
    let detail = rgb(INKS[usize::from(t.detail())]);
    let trim = if body == detail {
        shade(detail, 166)
    } else {
        detail
    };
    let inks = [
        [25, 20, 31],
        shade(body, 149),
        body,
        light(body, 61),
        trim,
        shade(trim, 177),
    ];
    c.cutout(&PAILS, 1);
    // Keep the eye and tail uncovered by the five-column flank panel.
    c.stamp(
        [2, 1],
        &[
            b"....0440....",
            b"..0333330..4",
            b".33222222044",
            b"302222222245",
            b"122222221045",
            b"..1115110..5",
        ],
        &inks,
    );
    if t.pattern.large() {
        c.stamp([4, 0], &[b"..44...", b".43334.", b"3333331"], &inks);
    }
    let marks = match t.pattern {
        Kob => [b"4..4.", b"4..4.", b"4..4."],
        Sunstreak => [b".....", b".....", b"44444"],
        Snooper => [b"..444", b"...44", b"....4"],
        Dasher => [b"4..4.", b"4..4.", b".4..4"],
        Brinely => [b"44444", b".4...", b"....."],
        Spotty => [b"....4", b".4...", b"...4."],
        Flopper => [b".....", b"...44", b"44444"],
        Stripey => [b"4.4.4", b"4.4.4", b"4.4.4"],
        Glitter => [b"...44", b"44444", b".4..."],
        Blockfish => [b"....4", b"..444", b"44444"],
        Betty => [b"...4.", b"44444", b".4..."],
        Clayfish => [b"4...4", b"44444", b"4...4"],
    };
    c.stamp([5, 3], &marks, &inks);
}

#[test]
fn captured_markings_reach_the_bucket_without_changing_its_hull() {
    use std::collections::HashSet;
    let mut badges = HashSet::new();
    let [x, y] = origin(Stack::one(326));
    let mut check = |s: Stack| {
        let art = crate::item_art::painted_item(s).unwrap();
        for v in 7..16 {
            for u in 0..16 {
                assert_eq!(sheet()[(x + u, y + v)], art[(u, v)]);
            }
        }
        assert!(badges.insert(art.into_raw()), "{s:?}");
    };
    for (_, t) in PRESETS {
        let f = Fish::Tropical(t);
        let bucket = |hp| f.bucket(hp).unwrap();
        check(bucket(1));
        assert_eq!(painted_bucket(bucket(1)), painted_bucket(bucket(3)));
    }
    for size in Size::ALL {
        check(Fish::Salmon(size).bucket(2).unwrap())
    }
    for coat in 0..5 {
        check(Stack {
            meta: coat | 1 << 3,
            ..Stack::one(524)
        })
    }
}

#[test]
fn a_two_color_reef_fish_keeps_both_pigments_and_its_pattern() {
    let mut shapes = std::collections::HashSet::new();
    for pattern in Pattern::ALL {
        let t = Tropical::new(pattern, 1, 9).unwrap();
        let icon = painted_bucket(Fish::Tropical(t).bucket(3).unwrap()).unwrap();
        for i in [t.base(), t.detail()] {
            let ink = rgb(crate::avatars::REEF_INKS[usize::from(i)]);
            assert!(icon.pixels().any(|p| p.0[..3] == ink));
        }
        assert!(shapes.insert(icon.into_raw()));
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
