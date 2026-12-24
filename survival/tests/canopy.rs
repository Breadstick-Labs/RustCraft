use rustcraft_survival::{Stack, creative, labels, placement};
use rustcraft_voxel::Block;

#[test]
fn seeds_and_leaf_colors_survive_creative_placement_pick_and_storage() {
    let saplings = [
        "Oak Sapling",
        "Spruce Sapling",
        "Birch Sapling",
        "Jungle Sapling",
        "Acacia Sapling",
        "Dark Oak Sapling",
        "Mangrove Propagule",
        "Cherry Sapling",
        "Pale Oak Sapling",
        "Poplar Sapling",
    ];
    let leaves = [
        "Oak Leaves",
        "Spruce Leaves",
        "Birch Leaves",
        "Jungle Leaves",
        "Acacia Leaves",
        "Dark Oak Leaves",
        "Mangrove Leaves",
        "Cherry Leaves",
        "Pale Oak Leaves",
        "Yellow Poplar Leaves",
        "Orange Poplar Leaves",
        "Red Poplar Leaves",
    ];
    for (id, names) in [(6, &saplings[..]), (18, &leaves[..])] {
        for (index, name) in names.iter().enumerate() {
            let held = Stack {
                id,
                meta: index as u64,
                count: 1,
            };
            assert!(held.valid(), "{name}");
            assert_eq!(labels::name(Some(held)), *name);
            assert_eq!(
                creative::search(name)
                    .filter(|(_, stack, _)| (stack.id, stack.meta) == (id, held.meta))
                    .count(),
                1,
                "{name}"
            );
            let b = Block::from_item(id, held.meta).unwrap();
            assert_eq!(b.variant(), index as u8);
            assert_eq!(b.is_solid(), id == 18);
            assert_eq!(b.natural_leaves(), id == 18);
            let placed = b.placed();
            assert_eq!(Block::from_state_id(placed.state_id()), Some(placed));
            assert_eq!(placement::pick(placed), Some(held), "{name}");
            assert!(!placed.natural_leaves());
            assert_eq!(placed.ticks_as_plant(), id == 6);
            assert_eq!(placed.placed(), placed);
        }
        for meta in [names.len() as u64, 16, u64::MAX] {
            assert!(Block::from_item(id, meta).is_none());
            assert!(!Stack { id, meta, count: 1 }.valid());
        }
    }
}
