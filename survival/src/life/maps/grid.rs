use super::*;
use crate::{
    CraftGrid,
    life::{Aim, Command},
};
use rustcraft_voxel::{Block, Generator};

const TABLE: [i32; 3] = [5, 96, 4];
const AIM: Aim = Aim {
    feet: [5.5, 96., 6.5],
    direction: [0., -0.4, -0.9],
    slot: 0,
    hit: Some((TABLE, [5, 96, 5])),
    can_place: false,
};

#[test]
fn both_grids_clone_the_precise_chart_or_route_once_per_blank_slot() {
    let chart = Stack::chart(7, Dimension::Nether);
    let routes = (820..=835).map(|id| Stack::one(id).mark_map([-732, 31]).unwrap());
    for source in std::iter::once(chart).chain(routes) {
        for table in [false, true] {
            let mut grid = CraftGrid::default();
            let cells: &[usize] = if table {
                &[0, 1, 2, 3, 4, 5, 6, 7, 8]
            } else {
                &[0, 1, 3, 4]
            };
            for &middle in cells {
                grid.slots = [None; 9];
                grid.slots[middle] = Some(Stack { count: 3, ..source });
                assert!(grid.result(table).is_none());
                let mut total = 1;
                for &i in cells {
                    if middle == i {
                        continue;
                    }
                    grid.slots[i] = Some(Stack {
                        count: 10,
                        ..Stack::one(MAP)
                    });
                    total += 1;
                    assert_eq!(
                        grid.result(table),
                        Some(Stack {
                            count: total,
                            ..source
                        })
                    );
                }
                let mut inv = crate::Inventory::default();
                assert_eq!(
                    grid.collect(table, &mut inv),
                    Some(Stack {
                        count: total,
                        ..source
                    })
                );
                assert_eq!(
                    inv.belt[0],
                    Some(Stack {
                        count: total,
                        ..source
                    })
                );
                for &i in cells {
                    assert_eq!(
                        grid.slots[i].unwrap().count,
                        if i == middle { 2 } else { 9 }
                    );
                }
                let other = if middle == 0 { 1 } else { 0 };
                for extra in [chart, Stack::one(820), Stack::one(339)] {
                    grid.slots[other] = Some(extra);
                    assert!(grid.result(table).is_none());
                }
            }
        }
    }
}

fn grid(map: Stack) -> CraftGrid {
    let mut grid = CraftGrid {
        slots: [Some(Stack {
            count: 2,
            ..Stack::one(339)
        }); 9],
    };
    grid.slots[4] = Some(map);
    grid
}

#[test]
fn an_enlargement_claims_a_new_sheet_only_when_the_result_fits() {
    let mut world = World::with_generator(37, Generator::Void);
    world.set(TABLE[0], TABLE[1], TABLE[2], Block::CraftingTable);
    let mut l = Life::default();
    let mut a = Explorer {
        station: Station::Table(TABLE),
        ..Default::default()
    };
    let mut id = 0;
    l.atlas.survey(&world, &mut id, [5, 6]);
    let map = Stack::chart(id, Dimension::Overworld);
    let original = l.atlas.preview(id).unwrap();
    let locked = l.atlas.fork(id, true).unwrap();
    let next = l.atlas.next_sheet().unwrap();
    let take = Some(Command::TakeOutput(Slot::CraftResult));
    for invalid in [
        Stack::chart(id, Dimension::End),
        Stack::chart(locked, Dimension::Overworld),
        Stack::chart(next, Dimension::Overworld),
        Stack::one(820).mark_map([4, -5]).unwrap(),
        Stack::one(MAP),
    ] {
        a.pack.grid = grid(invalid);
        assert!(l.paper_result(&a).is_none());
        l.act(&mut world, &mut a, AIM, false, take);
        assert_eq!(a.pack.grid.slots, grid(invalid).slots);
        assert!(a.pack.cursor.is_none());
    }
    a.pack.grid = grid(Stack { count: 2, ..map });
    assert_eq!(l.paper_result(&a), Some(map));
    let before = a.pack.grid.slots;
    a.pack.cursor = Some(Stack::one(1));
    l.act(&mut world, &mut a, AIM, false, take);
    assert_eq!(l.atlas.next_sheet(), Some(next));
    assert_eq!(a.pack.grid.slots, before);
    a.pack.cursor = None;
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    l.act(
        &mut world,
        &mut a,
        AIM,
        false,
        Some(Command::QuickMove(Slot::CraftResult)),
    );
    assert_eq!(a.pack.grid.slots, before);
    assert_eq!(l.atlas.next_sheet(), Some(next));
    // The visible preview is advisory. Recheck a removed corner.
    let old = a.pack.grid.slots[0].take();
    assert!(l.paper_result(&a).is_none());
    l.act(&mut world, &mut a, AIM, false, take);
    assert!(a.pack.cursor.is_none());
    assert_eq!(l.atlas.next_sheet(), Some(next));
    a.pack.grid.slots[0] = old;
    l.act(&mut world, &mut a, AIM, false, take);
    let zoomed = Stack::chart(next, Dimension::Overworld);
    assert_eq!(a.pack.cursor.take(), Some(zoomed));
    assert!(a.pack.grid.slots.iter().all(|s| s.unwrap().count == 1));
    assert_eq!(a.pack.grid.slots[4], Some(map));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(l.atlas.preview(id).unwrap(), original);
    assert_eq!(l.atlas.preview(next).unwrap().0, original.0 + 1);
    a.pack.grid.slots[4] = Some(zoomed);
    assert!(l.paper_result(&a).is_none());
    l.act(&mut world, &mut a, AIM, false, take);
    assert!(a.pack.cursor.is_none());
    a.pack.items.belt[0] = None;
    a.pack.grid.slots[4] = Some(map);
    l.act(
        &mut world,
        &mut a,
        AIM,
        false,
        Some(Command::SwapBelt(Slot::CraftResult, 0)),
    );
    assert!(a.pack.grid.slots.iter().all(Option::is_none));
    assert_eq!(
        a.pack.items.belt[0],
        Some(Stack::chart(next + 1, Dimension::Overworld))
    );
}
