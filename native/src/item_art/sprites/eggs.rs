//! A different face on each shell, readable even without its base hue.
use super::*;
use rustcraft_survival::{eggs, life::Creature};

type Mark = [&'static [u8; 8]; 5];

// Use gaps between the launch items (351 and 373 route to their own
// banks), quilts, armor, lead and potion variants. Keep pack IDs stable.
#[rustfmt::skip]
fn style(kind:Creature) -> (u32,Rgb,Rgb,Mark) {
    use Creature::*;
    match kind {
        Pig => (95, [248,158,180], [192,71,103], [b".0....0.", b"..1111..", b".1101011", b"..1111..", b"........"]),
        Sheep => (117, [255,247,230], [197,140,120], [b"...22...", b".111111.", b".101101.", b"..1111..", b"...00..."]),
        Cow => (142, [121,76,59], [247,234,235], [b"111...11", b"10....01", b"1.1111.1", b"..1001..", b"1..11..1"]),
        Chicken => (143, [255,245,221], [244,165,27], [b".0....0.", b"..1111..", b"...11...", b"...33...", b"...3...."]),
        Mooshroom => (144, [222,71,70], [242,225,188], [b".11..11.", b"11111111", b"...00...", b".011110.", b"..1001.."]),
        Wolf => (145, [175,183,195], [248,246,240], [b"1......1", b".0....0.", b"..1111..", b".110011.", b"11.11.11"]),
        Squid => (146, [59,83,126], [143,212,205], [b"11....11", b"10....01", b".111111.", b"1.1..1.1", b"1.1..1.1"]),
        SnowGolem => (147, [240,251,255], [224,120,40], [b".00..00.", b"..11111.", b"...11...", b"0......0", b".00..00."]),
        Villager => (148, [185,130,97], [152,220,114], [b"00000000", b"11.00.11", b"...00...", b"...00...", b"..0000.."]),
        Zombie => (149, [129,179,107], [49,134,153], [b".00..00.", b"...00...", b"..0000..", b"1......1", b"111..111"]),
        Skeleton => (156, [232,226,207], [119,116,121], [b"00....00", b"00.11.00", b"..1001..", b".000000.", b".0.00.0."]),
        Creeper => (157, [123,197,73], [82,132,51], [b".00..00.", b".00..00.", b"...00...", b"..0000..", b"..0..0.."]),
        Spider => (158, [85,70,85], [238,78,82], [b"........", b"1..11..1", b".11..11.", b"..2002..", b"..2..2.."]),
        CaveSpider => (159, [39,98,113], [255,107,75], [b"..1..1..", b"1......1", b".11..11.", b"..2002..", b"..2..2.."]),
        Silverfish => (248, [158,173,186], [83,94,122], [b"11....11", b"..1111..", b".10..01.", b"..1111..", b"11....11"]),
        Slime => (249, [154,233,119], [63,132,71], [b"11..111.", b"11..111.", b"........", b"..11....", b"..11...."]),
        Enderman => (250, [57,52,74], [236,123,247], [b"........", b"111..111", b"121..121", b"........", b".......1"]),
        Blaze => (251, [250,180,57], [163,69,18], [b"1.1..1.1", b"00....00", b"...11...", b".1.11.1.", b".1....1."]),
        Ghast => (252, [227,226,226], [115,119,130], [b"00....00", b".1....1.", b".1.00.1.", b".100001.", b".1....1."]),
        Pigman => (253, [215,142,130], [138,175,83], [b"11....22", b"10....00", b".12222..", b"..2002..", b"11...1.."]),
        MagmaCube => (254, [89,45,67], [255,150,33], [b"1......1", b"111..111", b"133..331", b"........", b"..1111.."]),
    }
}

pub(super) fn tile(meta: u64) -> u32 {
    eggs::from_meta(meta).map_or(255, |egg| style(egg.kind).0)
}

pub(super) fn draw(c: &mut Sprite, meta: u64) {
    let Some(egg) = eggs::from_meta(meta) else {
        return;
    };
    let (_, shell, spot, face) = style(egg.kind);
    c.stamp(
        [2, 1],
        &[
            b".....11.....",
            b"....2110....",
            b"...241110...",
            b"..24111110..",
            b"..21111113..",
            b".2111111103.",
            b".2111111103.",
            b"211111111003",
            b"211111111003",
            b"011111110003",
            b".0111110003.",
            b".0011100033.",
            b"..00000033..",
            b"....3333....",
        ],
        &[
            shade(shell, 204),
            shell,
            light(shell, 79),
            shade(shell, 148),
            light(shell, 182),
        ],
    );
    c.stamp(
        [4, 6],
        &face,
        &[[35, 24, 41], spot, [252, 246, 229], [200, 55, 40]],
    );
}

#[test]
fn all_eggs_have_unique_art_and_do_not_overwrite_existing_pack_slots() {
    use std::collections::HashSet;
    let mut used: HashSet<_> = rustcraft_survival::ITEMS
        .iter()
        .filter(|it| it.id >= 256 && it.id != 383)
        .map(|it| origin(Stack::one(it.id)))
        .collect();
    for (id, meta) in (0..16)
        .flat_map(|m| [(351, m), (355, m)])
        .chain([(263, 1)])
        .chain(bottles::variants().map(|m| (373, m.into())))
    {
        used.insert(origin(Stack {
            meta,
            ..Stack::one(id)
        }));
    }
    for n in (298..=317).filter_map(armor_tile) {
        used.insert([n % 16 * 16, n / 16 * 16]);
    }
    let atlas = sheet();
    let mut art = HashSet::new();
    for egg in eggs::EGGS {
        let [x, y] = origin(Stack {
            meta: egg.meta.into(),
            ..Stack::one(383)
        });
        assert!(used.insert([x, y]), "{}", egg.name);
        let pixels = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(pixels.iter().filter(|p| p[3] > 0).count() > 70);
        assert!(art.insert(pixels), "{}", egg.name);
    }
}
