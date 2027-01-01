//! The operator wand and clock controller keep separate silhouettes in the belt.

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
