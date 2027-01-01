//! Independent registration and recipe controls for pollinator homes.
use rustcraft_survival::{CraftGrid, Inventory, Stack, creative, eggs, item, placement};
use rustcraft_voxel::{Block, machines::Instrument};

fn stack(id: u16, meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(id)
    }
}

#[test]
fn apiary_materials_and_cage_have_unambiguous_saved_identities() {
    for (id, name) in [(236, "Bee Nest"), (237, "Beehive")] {
        let definition = item(id).unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(definition.limit, 64);
        assert_eq!(definition.fuel, 0);
        assert_eq!(
            creative::PALETTE.iter().filter(|s| **s == (id, 0)).count(),
            1
        );
        let states: Vec<_> = Block::ALL
            .iter()
            .copied()
            .filter(|b| b.launch_id() == id)
            .collect();
        assert_eq!(states.len(), 24);
        for b in states {
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
            assert!(b.is_solid() && !b.can_waterlog());
            assert_eq!(Instrument::above(b), Instrument::Bass);
            assert_eq!(placement::pick(b), Some(Stack::one(id)));
        }
        for meta in 0..=5 {
            let s = stack(id, meta);
            assert!(s.valid());
            assert!(placement::block(s).is_some());
            let encoded = serde_json::to_string(&s).unwrap();
            assert!(encoded.contains("\"material\""));
            assert_eq!(serde_json::from_str::<Stack>(&encoded).unwrap(), s);
        }
        for meta in [6, 7, 8, 31, u64::MAX] {
            assert!(!stack(id, meta).valid());
        }
    }
    let bee = eggs::from_meta(127).expect("missing bee egg");
    assert_eq!(bee.name, "Bee");
    assert!(bee.preset.is_none());
    assert_eq!(
        eggs::configured(rustcraft_voxel::Block::BeeSpawner)
            .unwrap()
            .meta,
        127
    );
    assert!(stack(383, 127).valid());
    assert!(creative::PALETTE.contains(&(383, 127)));
    assert!(!stack(383, 128).valid());
}

#[test]
fn apiary_mixed_plank_recipe_requires_the_full_comb_row() {
    for variant in 0..12 {
        let mut grid = CraftGrid::default();
        for (i, slot) in grid.slots.iter_mut().enumerate() {
            *slot = Some(if (3..6).contains(&i) {
                Stack::one(603)
            } else {
                stack(5, (variant + i as u64) % 12)
            });
        }
        assert_eq!(grid.result(false), None);
        assert_eq!(grid.result(true), Some(Stack::one(237)));
        for i in 0..9 {
            let tmp = grid.slots[i].take();
            assert!(grid.result(true).is_none());
            grid.slots[i] = tmp;
        }
        let mut inventory = Inventory::default();
        let _ = grid.collect(true, &mut inventory);
        assert!(grid.slots.iter().all(Option::is_none));
        assert_eq!(inventory.belt[0], Some(Stack::one(237)));
    }
}

#[test]
fn apiary_keep_existing_wax_supply_and_irreversible_2_by_2() {
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(Stack::one(603));
    }
    assert_eq!(grid.result(true), Some(Stack::one(222)));
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(Stack::one(222));
    assert_eq!(grid.result(true), None);
    grid.slots[0] = Some(Stack::one(603));
    grid.slots[1] = Some(Stack::one(219));
    assert_eq!(grid.result(true), Some(stack(219, 4)));
}

#[test]
fn honey_and_comb_blocks_keep_distinct_drops_across_a_world_reload() {
    let mut world = rustcraft_voxel::World::new(74);
    let blocks = [
        (15, 238, Block::HoneyBlock),
        (16, 222, Block::HoneycombBlock),
    ];
    for (x, id, block) in blocks {
        assert_eq!(placement::block(Stack::one(id)), Some(block));
        world.set(x, 115, 0, block);
    }
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = rustcraft_voxel::World::from_bytes(&bytes).unwrap();
    for (x, id, block) in blocks {
        let saved = restored.get(x, 115, 0);
        assert_eq!(saved, block);
        assert_eq!(placement::pick(saved), Some(Stack::one(id)));
        for tool in [0, 359, 278] {
            let result = rustcraft_survival::harvest(saved.launch_id(), tool, false, true).unwrap();
            assert_eq!(result.drop, Some(Stack::one(id)));
        }
    }
}
