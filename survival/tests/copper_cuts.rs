//! Complete cut and chiseled copper state, recipe and station coverage.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative, item,
    life::{Aim, Command, Explorer, Life, Station},
    placement,
    stonecutting::{Cut, Target, choices},
};
use rustcraft_voxel::{Block, World, machines::Instrument};

fn stack(id: u16, meta: u64, count: u8) -> Stack {
    Stack { id, meta, count }
}

#[test]
fn each_cut_and_chiseled_variant_keeps_its_exact_age_across_saves() {
    assert!(item(220).is_some());
    let mut world = World::new(470);
    let mut cells = Vec::new();
    for m in 0..16 {
        let held = stack(220, m, 1);
        assert!(held.valid() && ItemSet::Current.allows(held));
        assert!(!ItemSet::GlowSquid.allows(held));
        assert_eq!(
            creative::PALETTE
                .iter()
                .filter(|&&(id, v)| (id, u64::from(v)) == (220, m))
                .count(),
            1
        );
        let json = serde_json::to_value(held).unwrap();
        assert_eq!(json["meta"]["material"], m);
        assert_eq!(serde_json::from_value::<Stack>(json).unwrap(), held);
        let block = placement::block(held).unwrap();
        assert_eq!(placement::pick(block), Some(held));
        assert_eq!(Block::from_state_id(block.state_id()), Some(block));
        assert_eq!((block.launch_id(), u64::from(block.variant())), (220, m));
        assert!(block.is_solid() && !block.can_waterlog());
        assert_eq!(block.emission(), 0);
        let storage = placement::block(stack(219, m % 8, 1)).unwrap();
        assert_eq!(block.copper(), storage.copper());
        assert_eq!(block.can_oxidize(), m % 8 < 3);
        assert_eq!(Instrument::above(block), Instrument::above(storage));
        for target in 0..8 {
            let finish = placement::block(stack(219, target, 1))
                .unwrap()
                .patina()
                .unwrap();
            let candidate = block.with_patina(finish).unwrap();
            assert_eq!(
                placement::pick(candidate),
                Some(stack(220, (m / 8) * 8 + target, 1))
            );
        }
        for x in [-17, -16, -1, 0, 15, 16] {
            let z = m as i32 - 8;
            world.set(x, 113, z, block);
            cells.push((x, z, block));
        }
    }
    for m in [16, 17, 255, u64::MAX] {
        let s = stack(220, m, 1);
        assert!(!s.valid() && placement::block(s).is_none() && choices(s).next().is_none());
    }
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    for (x, z, b) in cells {
        assert_eq!(loaded.get(x, 113, z), b);
    }
}

#[test]
fn cutter_yields_keep_the_finish_and_never_reverse_or_make_ingots() {
    for v in 0..8 {
        let solid = stack(219, v, 1);
        let cut = stack(220, v, 1);
        let chiseled = stack(220, v + 8, 1);
        let from_storage = choices(solid).collect::<Vec<_>>();
        assert_eq!(
            from_storage,
            [
                stack(220, v, 4),
                stack(220, v + 8, 4),
                stack(224, v, 8),
                stack(225, v, 4),
                stack(227, v, 4)
            ]
        );
        assert_eq!(
            choices(cut).collect::<Vec<_>>(),
            [chiseled, stack(224, v, 2), stack(225, v, 1)]
        );
        assert!(choices(chiseled).next().is_none());
        for bad in [0, 65] {
            assert!(choices(stack(219, v, bad)).next().is_none());
        }
        for shape in [cut, chiseled] {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(shape);
            assert_eq!(grid.result(true), None);
        }
    }
}

#[test]
fn four_matching_blocks_make_four_cut_and_mixed_finishes_never_match() {
    for m in 0..8 {
        for corner in [0, 1, 3, 4] {
            let mut grid = CraftGrid::default();
            let positions = [corner, corner + 1, corner + 3, corner + 4];
            for p in positions {
                grid.slots[p] = Some(stack(219, m, 2));
            }
            let expected = stack(220, m, 4);
            assert_eq!(grid.result(true), Some(expected));
            assert_eq!(grid.result(false), (corner == 0).then_some(expected));
            for p in positions {
                for other in 0..8 {
                    if other != m {
                        grid.slots[p] = Some(stack(219, other, 1));
                        assert_eq!(grid.result(true), None);
                    }
                }
                grid.slots[p] = Some(stack(219, m, 2));
            }
            let mut inv = Inventory::default();
            let full = Some(stack(3, 0, 64));
            inv.belt.fill(full);
            inv.bag.fill(full);
            inv.belt[0] = Some(stack(220, m, 61));
            let before = grid.slots;
            assert_eq!(grid.collect(true, &mut inv), None);
            assert_eq!(grid.slots, before);
            inv.belt[0] = Some(stack(220, m, 60));
            assert_eq!(grid.collect(true, &mut inv), Some(expected));
            assert_eq!(inv.belt[0], Some(stack(220, m, 64)));
            for p in positions {
                assert_eq!(grid.slots[p], Some(stack(219, m, 1)));
            }
        }
    }
}

#[test]
fn both_shapes_take_one_comb_in_every_empty_pair_and_never_rewax() {
    for v in 0..16 {
        for a in 0..9 {
            for b in 0..9 {
                if a == b {
                    continue;
                }
                let mut g = CraftGrid::default();
                g.slots[a] = Some(Stack::one(603));
                g.slots[b] = Some(stack(220, v, 1));
                let expected = (v % 8 < 4).then(|| stack(220, v + 4, 1));
                assert_eq!(g.result(true), expected);
                assert_eq!(
                    g.result(false),
                    expected.filter(|_| [0, 1, 3, 4].contains(&a) && [0, 1, 3, 4].contains(&b))
                );
                let idle = g.slots;
                assert_eq!(g.collect(true, &mut Inventory::default()), expected);
                assert_eq!(g.slots, if expected.is_some() { [None; 9] } else { idle });
            }
        }
    }
}

const SITE: [i32; 3] = [-16, 116, -2];
const HIT: Aim = Aim {
    feet: [-15.5, 115., 0.5],
    direction: [0., 0., -1.],
    hit: Some((SITE, [-16, 116, -1])),
    slot: 0,
    can_place: false,
};

fn quick(v: u64, room: u32) {
    let mut w = World::new(35);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(SITE[0], SITE[1], SITE[2], Block::Stonecutter);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(a.station, Station::Stonecutter(SITE));
    let input = stack(219, v % 8, 64);
    let result = stack(220, v, 4);
    a.pack.grid.slots[0] = Some(input);
    let full = Some(stack(3, 0, 64));
    a.pack.items.belt.fill(full);
    a.pack.items.bag.fill(full);
    for j in 0..room / 64 {
        a.pack.items.bag[j as usize] = None;
    }
    let residual = (room % 64) as u8;
    if residual != 0 {
        a.pack.items.belt[0] = Some(stack(220, v, 64 - residual));
    }
    let run = |result| {
        Command::Cut(Cut {
            station: SITE,
            input,
            result,
            target: Target::Inventory,
        })
    };
    let before = a.pack.items.clone();
    for bad in [stack(220, v ^ 1, 4), stack(220, v, 3), stack(219, v % 8, 1)] {
        l.act(&mut w, &mut a, HIT, false, Some(run(bad)));
        assert_eq!(a.pack.grid.slots[0], Some(input));
        assert_eq!(a.pack.items, before);
        assert!(a.journal.made.is_empty());
    }
    l.act(&mut w, &mut a, HIT, false, Some(run(result)));
    let batches = (room / 4).min(64);
    let made = 4 * batches;
    let remaining = 64 - batches as u8;
    assert_eq!(
        a.pack.grid.slots[0],
        (remaining > 0).then_some(stack(219, v % 8, remaining))
    );
    let stored = a
        .pack
        .items
        .belt
        .iter()
        .chain(&a.pack.items.bag)
        .flatten()
        .filter(|s| s.id == 220 && s.meta == v)
        .map(|s| u32::from(s.count))
        .sum::<u32>();
    assert_eq!(
        stored,
        made + if residual > 0 {
            64 - u32::from(residual)
        } else {
            0
        }
    );
    assert_eq!(a.journal.made.get(&220).copied().unwrap_or(0), made);
    let after = a.pack.items.clone();
    l.act(&mut w, &mut a, HIT, false, Some(run(result)));
    assert_eq!(a.pack.items, after);
    assert_eq!(a.journal.made.get(&220).copied().unwrap_or(0), made);
}

#[test]
fn every_fully_consumed_storage_stack_records_all_256_outputs() {
    for v in 0..16 {
        quick(v, 256);
    }
}

#[test]
fn quick_cut_stops_before_a_partial_yield_and_rejects_stale_requests() {
    for v in 0..16 {
        for room in [0, 1, 3, 4, 7, 64, 67, 251, 252, 255] {
            quick(v, room);
        }
    }
}

#[test]
fn stale_visitors_may_not_cut_the_new_material_in_a_previously_opened_window() {
    let mut w = World::new(93);
    let mut life = Life::default();
    let mut owner = Explorer::default();
    w.set(SITE[0], SITE[1], SITE[2], Block::Stonecutter);
    life.act(&mut w, &mut owner, HIT, false, Some(Command::Use));
    assert_eq!(owner.station, Station::Stonecutter(SITE));
    owner.item_set = ItemSet::GlowSquid;
    for v in 0..8 {
        let input = stack(219, v, 1);
        owner.pack.grid.slots[0] = Some(input);
        for result in [stack(220, v, 4), stack(220, v + 8, 4)] {
            let edit = Command::Cut(Cut {
                station: SITE,
                input,
                result,
                target: Target::Cursor,
            });
            life.act(&mut w, &mut owner, HIT, false, Some(edit));
            assert_eq!(owner.pack.grid.slots[0], Some(input));
            assert!(owner.pack.cursor.is_none());
            assert!(owner.journal.made.is_empty());
        }
    }
    let input = Stack::one(1);
    owner.pack.grid.slots[0] = Some(input);
    let result = stack(44, 0, 2);
    let edit = Command::Cut(Cut {
        station: SITE,
        input,
        result,
        target: Target::Cursor,
    });
    life.act(&mut w, &mut owner, HIT, false, Some(edit));
    assert_eq!(owner.pack.cursor, Some(result));
    assert!(owner.pack.grid.slots[0].is_none());
}

#[test]
fn sealing_each_carved_face_keeps_the_block_and_never_uses_a_second_comb() {
    use rustcraft_survival::{life::FieldAction, progress::Mode};
    let mut w = World::new(915);
    let mut life = Life::default();
    for v in 0..16 {
        let b = placement::block(stack(220, v, 1)).unwrap();
        for mode in [Mode::Survival, Mode::Creative] {
            w.set(SITE[0], SITE[1], SITE[2], b);
            let mut user = Explorer::default();
            user.mode = mode;
            user.pack.items.belt[0] = Some(stack(603, 0, 2));
            let first = life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
            let changed = v % 8 < 4;
            assert_eq!(first.changed, changed.then_some(SITE));
            assert_eq!(first.field_action, changed.then_some(FieldAction::Wax));
            let expected = stack(603, 0, 2 - u8::from(changed && mode == Mode::Survival));
            assert_eq!(user.pack.items.belt[0], Some(expected));
            let again = life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
            assert!(again.changed.is_none() && again.field_action.is_none());
            assert_eq!(user.pack.items.belt[0], Some(expected));
            assert_eq!(
                placement::pick(w.get(SITE[0], SITE[1], SITE[2])),
                Some(stack(220, v | 4, 1))
            );
        }
    }
}
