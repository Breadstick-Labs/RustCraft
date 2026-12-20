//! Measured registry, recipes and inventory flow. The checked-in verifier
//! independently enumerates the allowed shapes, keys and tick sequences.
use super::*;
use crate::{CraftGrid, Inventory, validation::record};
use serde_json::json;

#[test]
fn activator_shapes_and_pickaxes_preserve_one_rail_identity() {
    let mut poses = std::collections::BTreeSet::new();
    for wet in [false, true] {
        for active in [false, true] {
            for (axis, rise, name) in [
                (false, None, "ns"),
                (true, None, "ew"),
                (true, Some([1, 0]), "east"),
                (true, Some([-1, 0]), "west"),
                (false, Some([0, 1]), "south"),
                (false, Some([0, -1]), "north"),
            ] {
                let block = Block::activator(axis, rise, active, wet);
                assert!(poses.insert(block.state_id()));
                assert_eq!(Block::from_state_id(block.state_id()), Some(block));
                for tool in [0, 270, 274, 257, 278, 285] {
                    let harvest = crate::mining::harvest_state(block, tool, false, true).unwrap();
                    record(
                        "freight_state",
                        format!("{name}/{}/{}/{tool}", u8::from(active), u8::from(wet)),
                        json!({
                            "state":block.state_id(),"axis":block.activator_along_x(),"rise":block.activator_rise(),
                            "powered":block.activator_powered(),"wet":block.is_waterlogged(),"id":block.launch_id(),
                            "picked":crate::placement::pick(block),"ticks":harvest.ticks,"drop":harvest.drop
                        }),
                    );
                }
            }
        }
    }
    assert_eq!(poses.len(), 24);
}

#[test]
fn iron_ties_and_torch_need_a_table_and_a_cart_fits_the_pocket_grid() {
    let mut grid = CraftGrid::default();
    for (s, id) in grid
        .slots
        .iter_mut()
        .zip([265, 280, 265, 265, 76, 265, 265, 280, 265])
    {
        *s = stack(id, 1);
    }
    assert!(grid.result(false).is_none());
    let mut bag = Inventory::default();
    let output = grid.collect(true, &mut bag);
    assert_eq!(output, stack(211, 6));
    record(
        "freight_table",
        "rail",
        json!({"made":output,"belt":bag.belt[0],"left":grid.slots}),
    );
    for (key, a, b) in [("cart", 0, 4), ("reversed", 4, 0)] {
        let mut bag = Inventory::default();
        grid.slots[a] = stack(210, 1);
        grid.slots[b] = stack(328, 1);
        let output = grid.collect(false, &mut bag);
        assert_eq!(output, stack(408, 1));
        record(
            "freight_table",
            key,
            json!({"made":output,"belt":bag.belt[0],"left":grid.slots}),
        );
    }
}

#[test]
fn activation_edges_pause_a_checkpointed_cart_but_never_block_external_extraction() {
    let (mut l, mut w, id) = cart(Block::ActivatorRail);
    put(&mut l, &mut w, UP, Block::Chest);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 0).unwrap() = stack(265, 40);
    put(&mut l, &mut w, offset(EAST, [0, -1, 0]), Block::Stone);
    put(&mut l, &mut w, EAST, Block::Lever);
    for n in 1..=40 {
        if n == 11 || n == 21 {
            assert!(l.machines.interact(&mut w, EAST, l.time));
        }
        if n == 15 || n == 25 {
            reload(&mut l, &mut w);
            for q in [P, UP, EAST] {
                let _ = at(&mut w, q);
            }
        }
        advance(&mut l, &mut w);
        if n == 16 {
            assert_eq!(l.fleet.take_cargo_if(id, |_, _| true), Some((265, 0)));
        }
        let enabled = matches!(
            l.fleet.views().next().unwrap().kind,
            VehicleKind::HopperCart { enabled: true }
        );
        let cargo = l.cart_slots(id).unwrap()[0].unwrap().count;
        let chest = l.chest(UP).unwrap()[0].unwrap().count;
        assert_eq!(cargo + chest + u8::from(n >= 16), 40);
        record(
            "freight_flow",
            n,
            json!({"cell":P,"tick":l.time,"cargo":cargo,"chest":chest,
                "enabled":enabled,"powered":at(&mut w,P).activator_powered()
            }),
        );
    }
}
