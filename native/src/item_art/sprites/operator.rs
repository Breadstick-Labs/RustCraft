//! The operator wand and clock controller keep separate silhouettes in the belt.
use super::Sprite;

pub(super) fn command_cart(c: &mut Sprite) {
    // Copper console over a silver chassis, with three instrument lights.
    c.stamp(
        [1, 1],
        &[
            b"....666666....",
            b"...65555554...",
            b"..6554444454..",
            b"..4500000044..",
            b"..4517281344..",
            b"..4523231144..",
            b"..4500000044..",
            b"33555554444333",
            b"23333333333321",
            b"12321222212321",
            b".122222222221.",
            b"..1001111001..",
            b"..0230..0230..",
            b"...01....01...",
        ],
        &[
            [30, 32, 56],
            [60, 75, 98],
            [126, 152, 165],
            [219, 232, 232],
            [134, 51, 43],
            [220, 92, 49],
            [255, 191, 116],
            [127, 251, 215],
            [252, 222, 117],
        ],
    );
}

pub(super) fn debug_stick(c: &mut Sprite) {
    // A violet prism above an inlaid handle, with two detached sparks.
    c.stamp(
        [1, 1],
        &[
            b".........776..",
            b".....7..76466.",
            b"....767.754056",
            b".....7..646056",
            b".......326555.",
            b"......236124..",
            b"......3610....",
            b".....4510..7..",
            b"....4510..767.",
            b"...2350....7..",
            b"..2310........",
            b".4510.........",
            b"4510..........",
            b"510...........",
        ],
        &[
            [45, 26, 57],
            [111, 60, 69],
            [234, 143, 71],
            [255, 219, 140],
            [108, 52, 195],
            [166, 105, 248],
            [231, 174, 255],
            [254, 248, 232],
        ],
    );
}

#[test]
fn operator_tools_have_distinct_visible_icons_beyond_the_old_sheet() {
    use super::{origin, sheet};
    use rustcraft_survival::{ITEMS, Stack};
    for (id, tile) in [(836, 1132), (837, 1133)] {
        let stack = Stack::one(id);
        let [x, y] = origin(stack);
        assert_eq!([x, y], [tile % 16 * 16, tile / 16 * 16]);
        for item in ITEMS
            .iter()
            .filter(|i| i.id != id && crate::item_art::sprite_item(i.id))
        {
            assert_ne!(origin(Stack::one(item.id)), [x, y]);
        }
        let sheet = sheet();
        let pixels = (0..256).map(|i| sheet[(x + i % 16, y + i / 16)].0);
        let visible = pixels.clone().filter(|rgba| rgba[3] > 0).count();
        assert!((64..230).contains(&visible));
        assert!(pixels.collect::<std::collections::HashSet<_>>().len() >= 8);
    }
}
