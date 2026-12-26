use super::*;
use crate::creative;

fn colored(id: u16, meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(id)
    }
}

#[test]
fn matching_wool_sets_each_harness_color_in_the_guide_and_on_the_table() {
    let palette = creative::search("harness").collect::<Vec<_>>();
    assert_eq!(palette.len(), 16);
    for meta in 0..16 {
        let harness = colored(708, meta);
        assert_eq!(palette[meta as usize].1, harness);
        assert!(harness.valid());
        let mut grid = CraftGrid::default();
        grid.slots[3..6].fill(Some(Stack::one(334)));
        grid.slots[6] = Some(Stack::one(20));
        grid.slots[7] = Some(colored(35, meta));
        assert_eq!(grid.result(true), None);
        grid.slots[8] = Some(Stack::one(20));
        assert_eq!(grid.result(false), None);
        assert_eq!(grid.collect(true, &mut Inventory::default()), Some(harness));
        assert_eq!(grid.slots, [None; 9]);
    }
}

#[test]
fn recoloring_needs_a_different_shade_and_spends_one_of_each() {
    for old in 0..16 {
        for new in 0..16 {
            let mut grid = CraftGrid::default();
            grid.slots[1] = Some(colored(351, 15 - new));
            grid.slots[3] = Some(colored(708, old));
            let expected = (old != new).then_some(colored(708, new));
            assert_eq!(grid.collect(false, &mut Inventory::default()), expected);
            assert_eq!(
                grid.slots.iter().flatten().count(),
                if old == new { 2 } else { 0 }
            );
        }
    }
}
