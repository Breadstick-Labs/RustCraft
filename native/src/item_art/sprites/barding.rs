//! Overlapping neck guards on a high-collared blanket. Keep the trim and
//! cloth separate from the dyed plates, just like the worn model.
use super::*;
use rustcraft_survival::life::horses::Armor;

pub(super) fn draw(c: &mut Sprite, stack: Stack) {
    let Some(material) = Armor::from_item(stack.id) else {
        return;
    };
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
    let palette = [
        shade(plate, 59),
        shade(plate, 84),
        plate,
        light(plate, 76),
        cloth,
        trim,
        [36, 29, 39],
        shade(cloth, 72),
    ];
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
