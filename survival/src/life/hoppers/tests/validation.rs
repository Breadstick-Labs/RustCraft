//! The report exercises real transfers on loaded cells and independent station inventories.
use super::*;
use crate::{CraftGrid, Inventory, validation::record};
use serde_json::json;

const FACES: [([i32; 3], &str); 5] = [
    ([0, -1, 0], "down"),
    ([0, 0, -1], "north"),
    ([0, 0, 1], "south"),
    ([-1, 0, 0], "west"),
    ([1, 0, 0], "east"),
];

#[test]
fn shape_power_pick_and_hand_harvest_cover_all_ten_states() {
    let mut seen = std::collections::BTreeSet::new();
    for (d, name) in FACES {
        for enabled in [true, false] {
            let block = Block::hopper(d, enabled);
            assert!(seen.insert(block.state_id()));
            assert_eq!(Block::from_state_id(block.state_id()), Some(block));
            for tool in [0, 270, 274, 257, 278, 285] {
                let harvest = crate::mining::harvest_state(block, tool, false, true).unwrap();
                record(
                    "hopper_state",
                    format!("{name}/{}/{tool}", u8::from(enabled)),
                    json!({
                        "face":block.outlet(),"enabled":block.hopper_enabled(),
                        "id":block.launch_id(),"state":block.state_id(),
                        "picked":crate::placement::pick(block),
                        "ticks":harvest.ticks,"drop":harvest.drop
                    }),
                );
            }
        }
    }
    assert_eq!(seen.len(), 10);
}

#[test]
fn a_minute_of_real_inventory_flow_preserves_each_gap_through_a_save() {
    for (face, name) in FACES {
        let (mut life, mut world) = (Life::default(), World::new(79));
        put(&mut life, &mut world, P, Block::hopper(face, true));
        let dest = offset(P, face);
        for pos in [UP, dest] {
            put(&mut life, &mut world, pos, Block::Chest);
            life.prepare_storage(&mut world, pos);
        }
        for (slot, count) in [(0, 64), (1, 64), (2, 22)] {
            *life.storage_slot(UP, slot).unwrap() = stack(265, count);
        }
        slots(&mut life, P)[0] = stack(265, 1);
        let count = |life: &Life, pos| {
            life.chest(pos)
                .unwrap()
                .iter()
                .flatten()
                .map(|s| usize::from(s.count))
                .sum::<usize>()
        };
        let mut changes = vec![];
        for n in 1..=1200usize {
            step(&mut life, &mut world, 1);
            let delivered = count(&life, dest);
            assert_eq!(delivered, n.div_ceil(8));
            assert_eq!(count(&life, UP) + delivered, 150);
            assert_eq!(
                life.hopper(P).unwrap(),
                &[stack(265, 1), None, None, None, None]
            );
            if delivered > changes.len() {
                changes.push(n);
            }
            if n == 597 {
                reload(&mut life, &mut world);
                for pos in [UP, P, dest] {
                    let _ = at(&mut world, pos);
                }
            }
        }
        assert_eq!(changes.len(), 150);
        record(
            "hopper_route",
            name,
            json!({
                "source":UP,"hopper":P,"target":dest,"ticks":changes,
                "stored":count(&life,dest),"remaining":count(&life,UP),
                "slots":life.hopper(P),"cooldown":delay(&life,P)
            }),
        );
    }
}

#[test]
fn crafting_consumes_the_center_chest_and_all_five_ingots() {
    let mut grid = CraftGrid::default();
    for i in [0, 2, 3, 5, 7] {
        grid.slots[i] = stack(265, 1);
    }
    assert!(grid.result(true).is_none());
    grid.slots[4] = stack(54, 1);
    assert!(grid.result(false).is_none());
    let mut bag = Inventory::default();
    let output = grid.collect(true, &mut bag);
    assert_eq!(output, stack(210, 1));
    assert_eq!(bag.belt[0], output);
    assert!(grid.slots.iter().all(Option::is_none));
    record(
        "hopper_table",
        "workbench",
        json!({"product":output,"left":grid.slots,"belt":bag.belt[0]}),
    );
}

#[test]
fn every_fill_total_uses_the_real_slot_limits() {
    let (mut life, _) = scene();
    for n in 0..=320usize {
        for (i, slot) in slots(&mut life, P).iter_mut().enumerate() {
            let count = n.saturating_sub(i * 64).min(64) as u8;
            *slot = (count > 0).then(|| Stack {
                count,
                ..Stack::one(265)
            });
        }
        record("hopper_signal", n, json!({"level":life.hopper_signal(P)}));
    }
}
