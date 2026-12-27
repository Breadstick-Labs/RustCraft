//! Overlapping neck guards on a high-collared blanket. Keep the trim and
//! cloth separate from the dyed plates, just like the worn model.
use super::*;
use rustcraft_survival::life::horses::Armor;

/// Folded cloth, a leather suspension loop and two brass-rimmed lenses.
pub(super) fn harness(c: &mut Sprite, color: usize) {
    let cloth = DYES[color];
    c.stamp(
        [1, 1],
        &[
            b"...32222223...",
            b"..31......13..",
            b".321______12..",
            b".21..3333..12.",
            b"..3330110333..",
            b".359430035943.",
            b"23594433259442",
            b"23144122114412",
            b"20111033011102",
            b".200222222002.",
            b".787777777786.",
            b".877766667776.",
            b".7766....6676.",
            b"..66......66..",
        ],
        &[
            [60, 34, 28],
            [105, 60, 33],
            [167, 103, 53],
            [247, 190, 89],
            [55, 111, 132],
            [216, 252, 244],
            shade(cloth, 151),
            cloth,
            light(cloth, 84),
            [121, 200, 213],
        ],
    );
}

#[test]
fn harness_sprites_keep_each_color_and_never_cover_another_item() {
    let mut tiles = std::collections::HashSet::new();
    for (meta, color) in DYES.into_iter().enumerate() {
        let stack = Stack {
            meta: meta as u64,
            ..Stack::one(708)
        };
        let [x, y] = origin(stack);
        assert!(tiles.insert([x, y]));
        assert_eq!(&sheet()[(x + 6, y + 11)].0[..3], &color);
    }
    for (_, stack, _) in rustcraft_survival::creative::search("") {
        if sprite_item(stack.id) && stack.id != 708 {
            assert!(!tiles.contains(&origin(stack)), "{stack:?}");
        }
    }
}

fn colors(material: Armor, stack: Stack) -> [Rgb; 8] {
    let (plate, cloth, trim) = match material {
        Armor::Leather => (
            Armor::tint(stack).unwrap_or([170, 90, 49]),
            [130, 46, 54],
            [229, 163, 96],
        ),
        Armor::Copper => ([207, 116, 83], [36, 121, 110], [242, 163, 118]),
        Armor::Iron => ([192, 198, 202], [49, 50, 64], [241, 245, 250]),
        Armor::Golden => ([255, 195, 51], [151, 46, 48], [255, 236, 133]),
        Armor::Diamond => ([62, 221, 216], [36, 110, 105], [255, 215, 95]),
        Armor::Netherite => ([74, 67, 77], [216, 121, 39], [154, 136, 145]),
    };
    [
        shade(plate, 59),
        shade(plate, 84),
        plate,
        light(plate, 76),
        cloth,
        trim,
        [36, 29, 39],
        shade(cloth, 72),
    ]
}

pub(super) fn draw(c: &mut Sprite, stack: Stack) {
    let Some(material) = Armor::from_item(stack.id) else {
        return;
    };
    let palette = colors(material, stack);
    c.stamp(
        [1, 1],
        &[
            b"...33.........",
            b"..3221........",
            b".353321.......",
            b".262221.......",
            b"32110321......",
            b"210.121033333.",
            b"10..2124222221",
            b"....1215211121",
            b"...32524222211",
            b"...22215111010",
            b"...21145474510",
            b"...110.7474.10",
            b"....5..444..5.",
            b".......55.....",
        ],
        &palette,
    );
    match material {
        Armor::Leather => c.stamp([8, 8], &[b"1515", b"5151"], &palette),
        Armor::Copper => c.stamp([9, 6], &[b"443", b"453", b"443"], &palette),
        Armor::Iron => c.stamp([11, 7], &[b"30", b"05"], &palette),
        Armor::Golden => c.stamp([8, 5], &[b"5.5.5", b"25552"], &palette),
        Armor::Diamond => c.stamp([9, 7], &[b".3.", b"353", b".0."], &palette),
        Armor::Netherite => c.stamp([8, 7], &[b"50005", b"15051", b".050."], &palette),
    }
}

#[test]
fn every_material_uses_its_own_free_tile_and_only_leather_changes_color() {
    let mut looks = std::collections::HashSet::new();
    for (kind, tile) in Armor::ALL.into_iter().zip([223, 225, 228, 237, 240, 244]) {
        let stack = Stack::one(kind as u16);
        let [x, y] = origin(stack);
        assert_eq!(y + x / 16, tile);
        assert!(dyed_tack(stack).is_none());
        assert!(
            looks.insert(
                (0..256)
                    .map(|i| sheet()[(x + i % 16, y + i / 16)].0)
                    .collect::<Vec<_>>()
            )
        );
        let painted = dyed_tack(Stack { meta: 1, ..stack });
        assert_eq!(painted.is_some(), kind == Armor::Leather);
    }
    let dye = |meta| {
        dyed_tack(Stack {
            meta,
            ..Stack::one(512)
        })
        .unwrap()
    };
    let dark = dye(1);
    let light = dye(0x1000000);
    assert_eq!(dark[(5, 10)][0], 0);
    assert_eq!(light[(5, 10)][0], 255);
    assert_eq!(dark[(7, 11)], light[(7, 11)]);
}

/// A ribbed shell plate with a curled inner ridge and a buckled chin strap.
pub(super) fn shell(c: &mut Sprite, stack: Stack) {
    let Some(material) = Armor::nautilus(stack.id) else {
        return;
    };
    let palette = colors(material, stack);
    c.stamp(
        [1, 1],
        &[
            b"....1335331...",
            b"..3322122221..",
            b".352211112251.",
            b".321035531121.",
            b"32205222251210",
            b"32152100121210",
            b"52152135051510",
            b"22152122021110",
            b"12105211101210",
            b".110022220151.",
            b"..2100000147..",
            b"...15474454...",
            b"....745547....",
            b".....7777.....",
        ],
        &palette,
    );
}

#[test]
fn nautilus_plates_have_dedicated_art_and_addresses() {
    let mut looks = std::collections::HashSet::new();
    for id in 526..=530 {
        let stack = Stack::one(id);
        let [x, y] = origin(stack);
        assert_eq!(y + x / 16, 276 + u32::from(id - 526));
        assert_eq!(
            rustcraft_survival::creative::search("")
                .filter(|(_, s, _)| sprite_item(s.id) && origin(*s) == [x, y])
                .map(|(_, s, _)| s)
                .collect::<Vec<_>>(),
            [stack]
        );
        let pixels = (0..256)
            .map(|i| sheet()[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(pixels.iter().filter(|p| p[3] > 0).count() > 100);
        assert!(looks.insert(pixels));
    }
}
