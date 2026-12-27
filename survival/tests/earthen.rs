use rustcraft_survival::{
    CraftGrid, Stack, creative,
    enchant::Enchantments,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, World};

const P: [i32; 3] = [15, 115, 0];

fn aim(turn: u8, slot: usize) -> Aim {
    let x = [0.125, 0.5, 0.875][slot % 3];
    let y = if slot < 3 { 114.13 } else { 113.63 };
    let (feet, direction, adjacent) = match turn {
        0 => ([16. - x, y, -2.], [0., 0., 1.], [15, 115, -1]),
        1 => ([18., y, 1. - x], [-1., 0., 0.], [16, 115, 0]),
        2 => ([15. + x, y, 3.], [0., 0., -1.], [15, 115, 1]),
        _ => ([13., y, x], [1., 0., 0.], [14, 115, 0]),
    };
    Aim {
        feet,
        direction,
        slot: 0,
        hit: Some((P, adjacent)),
        can_place: true,
    }
}

fn reload(life: &mut Life, w: &mut World) {
    let mut terrain = Vec::new();
    w.snapshot().write_to(&mut terrain).unwrap();
    *w = World::from_bytes(&terrain).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn drops(life: &Life, id: u16) -> u16 {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id => Some(u16::from(s.count)),
            _ => None,
        })
        .sum()
}

#[test]
fn earthen_recipes_pick_and_creative_are_canonical() {
    for (key, id, ingredients) in [
        (
            "chiseled_bookshelf",
            4327,
            [5, 5, 5, 138, 138, 138, 5, 5, 5],
        ),
        ("decorated_pot", 4328, [0, 336, 0, 336, 0, 336, 0, 336, 0]),
    ] {
        let item = Stack::one(id);
        let entries: Vec<_> = creative::search(key).collect();
        assert_eq!(entries.len(), 1);
        let (idx, s, _) = entries[0];
        assert_eq!(s, Stack { count: 64, ..item });
        assert_eq!(creative::stack(idx.into()), Some(s));
        assert_eq!(placement::block(item), Block::from_launch_id(id));
        assert!(!Stack { meta: 1, ..item }.valid());
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            assert_eq!(placement::pick(b), Some(item));
        }
        let mut grid = CraftGrid {
            slots: ingredients.map(|n| (n != 0).then_some(Stack::one(n))),
        };
        if id == 4327 {
            grid.slots[0].as_mut().unwrap().meta = 1;
            grid.slots[4].as_mut().unwrap().meta = 2;
            assert_eq!(item.fuel_ticks(), 300);
        }
        assert_eq!(grid.result(true), Some(item));
        grid.slots[4] = Some(Stack::one(4));
        assert_eq!(grid.result(true), None);
    }
}

#[test]
fn earthen_shelf_selects_each_book_only_on_its_front_and_remembers_removal() {
    // Six distinct, usable books. Ordinary books have no variant number.
    let books =
        [0, 1, 0x101, 0x102, 0x104, 0x140].map(|meta| Stack::checked(403, meta, 1).unwrap());
    for turn in 0..4 {
        let mut life = Life::default();
        let mut w = World::new(72);
        let mut a = Explorer::default();
        let b = Block::ChiseledBookshelf.facing(aim(turn, 0).direction);
        assert_eq!(b.storage_turn(), turn);
        assert!(life.change(&mut w, P, b));
        a.pack.items.belt[0] = Some(Stack::one(340));
        life.act(
            &mut w,
            &mut a,
            aim((turn + 2) % 4, 0),
            false,
            Some(Command::Use),
        );
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(340)));
        a.pack.items.belt[0] = Some(Stack {
            meta: 1,
            ..Stack::one(340)
        });
        let refused = life.act(&mut w, &mut a, aim(turn, 0), false, Some(Command::Use));
        assert_eq!(refused.changed, None);
        assert_eq!(w.get(15, 115, 0), b);
        for (i, book) in books.iter().enumerate() {
            a.pack.items.belt[0] = Some(*book);
            let out = life.act(&mut w, &mut a, aim(turn, i), false, Some(Command::Use));
            assert_eq!(out.changed, Some(P));
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(w.get(15, 115, 0).shelf_mask(), Some((2 << i) - 1));
            assert_eq!(life.earthen_signal(P), Some(i as u8 + 1));
        }
        reload(&mut life, &mut w);
        for (i, book) in books.iter().enumerate().rev() {
            life.act(&mut w, &mut a, aim(turn, i), false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0].take(), Some(*book));
            assert_eq!(life.earthen_signal(P), Some(i as u8 + 1));
        }
        reload(&mut life, &mut w);
        assert_eq!(w.get(15, 115, 0), b);
        assert_eq!(life.earthen_signal(P), Some(1));
    }
}

#[test]
fn frost_walker_book_keeps_its_rank_across_shelf_reload() {
    let mut life = Life::default();
    let mut w = World::new(72);
    let mut a = Explorer::default();
    let hit = aim(1, 4);
    let b = Block::ChiseledBookshelf.facing(hit.direction);
    assert!(life.change(&mut w, P, b));
    let book = Stack {
        meta: 1,
        ..Stack::one(403)
    };
    a.pack.items.belt[0] = Some(book);
    life.act(&mut w, &mut a, hit, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    reload(&mut life, &mut w);
    life.act(&mut w, &mut a, hit, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(book));
    assert_eq!(w.get(15, 115, 0), b);
}

#[test]
fn earthen_pot_stores_one_stack_rejects_mixed_items_and_shatters_without_wear() {
    let mut life = Life::default();
    let mut w = World::new(77);
    let mut a = Explorer::default();
    let aim = aim(2, 1);
    assert!(life.change(&mut w, P, Block::DecoratedPot));
    a.pack.items.belt[0] = Some(Stack {
        count: 64,
        ..Stack::one(4)
    });
    for n in 1..=64 {
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(life.earthen_signal(P), Some(1 + ((14 * n) / 64) as u8));
        if n == 2 {
            let prior = a.pack.items.belt[0].replace(Stack::one(1));
            life.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(1)));
            a.pack.items.belt[0] = prior;
        }
    }
    assert_eq!(a.pack.items.belt[0], None);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert!(life.change(&mut w, P, Block::DecoratedPot.with_waterlogged(true)));
    reload(&mut life, &mut w);
    assert_eq!(life.earthen_signal(P), Some(15));
    a.pack.items.belt[0] = Some(Stack::one(278));
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    life.act(&mut w, &mut a, aim, true, None);
    assert_eq!(w.get(15, 115, 0), Block::Water);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(278)));
    assert_eq!(life.earthen_signal(P), None);
    assert_eq!(drops(&life, 4), 64);
    assert_eq!(drops(&life, 336), 4);
    assert_eq!(drops(&life, 4328), 0);
}

#[test]
fn earthen_break_drops_only_the_intended_container_and_all_contents() {
    let silk = (0..17)
        .map(|i| Enchantments(1 << (i * 3)))
        .find(|s| s.level(33) == 1)
        .unwrap();
    for (b, tool, silky, expected) in [
        (Block::ChiseledBookshelf, 279, false, 0),
        (Block::ChiseledBookshelf, 279, true, 4327),
        (Block::DecoratedPot, 0, false, 4328),
        (Block::DecoratedPot, 278, true, 4328),
        (Block::decorated_pot(0, false, true), 278, true, 336),
    ] {
        let mut life = Life::default();
        let mut w = World::new(77);
        let mut a = Explorer::default();
        let aim = aim(0, 1);
        assert!(life.change(&mut w, P, b));
        a.pack.items.belt[0] = Some(Stack::one(340));
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        if tool != 0 {
            let mut item = Stack::one(tool);
            if silky {
                item.enchant(silk);
            }
            a.pack.items.belt[0] = Some(item);
        }
        for _ in 0..50 {
            if life.act(&mut w, &mut a, aim, true, None).changed == Some(P) {
                break;
            }
        }
        assert_eq!(drops(&life, 340), 1);
        for id in [4327, 4328, 336] {
            assert_eq!(
                drops(&life, id),
                if id != expected {
                    0
                } else if id == 336 {
                    4
                } else {
                    1
                }
            );
        }
    }
}

#[test]
fn earthen_two_arrows_shatter_a_pot_only_once() {
    let mut w = World::new(77);
    let mut life = Life::default();
    assert!(life.change(&mut w, P, Block::DecoratedPot));
    w.set(15, 115, 1, Block::Air);
    for _ in 0..2 {
        life.throw_item([15.5, 115.5, 1.25], [0., 0., -1.], 262, None);
    }
    life.tick(&mut w, &[[15.5, 115., 3.]]);
    assert_eq!(w.get(15, 115, 0), Block::Air, "{:?}", life.entities);
    assert_eq!(drops(&life, 336), 4);
}

#[test]
fn wood_shelf_catalog_recipe_and_all_saved_poses() {
    use rustcraft_voxel::{shape, wood};
    for kind in wood::ALL {
        let id = 4354 + u16::from(kind.meta);
        let item = Stack::one(id);
        let key = format!("{}_shelf", kind.name.replace(' ', "_").to_lowercase());
        let found: Vec<_> = creative::search(&key).collect();
        assert_eq!(found.len(), 1, "{key}");
        let (index, stack, _) = found[0];
        assert_eq!(creative::key(index.into()), Some(key.as_str()));
        assert_eq!(stack, Stack { count: 64, ..item });
        assert_eq!(creative::stack(index.into()), Some(stack));
        assert_eq!(item.fuel_ticks(), if kind.burns() { 300 } else { 0 });
        let input = if kind.meta == 12 {
            Stack {
                meta: 1,
                ..Stack::one(204)
            }
        } else {
            Stack {
                meta: kind.meta.into(),
                ..Stack::one(151)
            }
        };
        let mut grid = CraftGrid {
            slots: [Some(input); 9],
        };
        grid.slots[3..6].fill(None);
        assert_eq!(grid.result(true), Some(Stack { count: 6, ..item }), "{key}");
        grid.slots[2].as_mut().unwrap().meta ^= 1;
        assert_eq!(grid.result(true), None);
        let canonical = placement::block(item).unwrap();
        for turn in 0..4 {
            let base = canonical.facing(aim(turn, 0).direction);
            assert_eq!(base, Block::wood_shelf(kind.meta, turn, 0, false));
            for power in 0..5 {
                for wet in [false, true] {
                    let b = Block::wood_shelf(kind.meta, turn, power, wet);
                    assert_eq!(Block::from_state_id(b.state_id()), Some(b));
                    assert_eq!(b.wood_kind(), Some(kind));
                    assert_eq!(b.storage_turn(), turn);
                    assert_eq!(b.shelf_power(), power);
                    assert_eq!(b.is_waterlogged(), wet);
                    assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
                    assert_eq!(placement::pick(b), Some(item));
                    for collision in [false, true] {
                        let part = shape::at(b, [Block::Air; 4], collision).bounds().unwrap();
                        let axis = if turn % 2 == 0 { 2 } else { 0 };
                        let start = if matches!(turn, 0 | 3) { 11 } else { 0 };
                        assert_eq!((part.min[axis], part.max[axis]), (start, start + 5));
                    }
                }
            }
        }
    }
}

#[test]
fn wood_shelf_clicks_swap_whole_stacks_and_spill_once_per_species() {
    for wood in 0..13 {
        let turn = wood % 4;
        let mut w = World::new(72);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let b = Block::wood_shelf(wood, turn, 0, false);
        assert!(life.change(&mut w, P, b));
        a.pack.items.belt[0] = Some(Stack::one(278));
        life.act(
            &mut w,
            &mut a,
            aim((turn + 2) % 4, 0),
            false,
            Some(Command::Use),
        );
        assert!(life.furnishings.shelves.is_empty());
        for i in 0..3 {
            a.pack.items.belt[0] = Some(Stack {
                count: (i + 1) as u8,
                ..Stack::one(4)
            });
            let out = life.act(&mut w, &mut a, aim(turn, i), false, Some(Command::Use));
            assert_eq!(out.changed, Some(P));
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(life.earthen_signal(P), Some((2 << i) - 1));
        }
        reload(&mut life, &mut w);
        a.pack.items.belt[0] = Some(Stack::one(278));
        life.act(&mut w, &mut a, aim(turn, 1), false, Some(Command::Use));
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack {
                count: 2,
                ..Stack::one(4)
            })
        );
        assert!(life.change(&mut w, P, b.with_waterlogged(true)));
        reload(&mut life, &mut w);
        assert!(life.change(&mut w, P, Block::Air));
        life.reconcile_cell(&mut w, P);
        assert_eq!(drops(&life, 4), 4);
        assert_eq!(drops(&life, 278), 1);
        assert!(life.furnishings.shelves.is_empty());
    }
}

#[test]
fn wood_shelf_rows_prioritize_left_and_swap_from_any_member() {
    for turn in 0..4 {
        let mut w = World::new(72);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let right = Block::wood_shelf(0, turn, 0, false).shelf_right();
        let pos = |i: i32, dy: i32| [P[0] + i * right[0], P[1] + dy, P[2] + i * right[2]];
        let edit = |life: &mut Life, w: &mut World, p, b| {
            assert!(life.change(w, p, b));
            life.machines.edit(w, p, [0.; 3], [0, -1, 0]);
        };
        let powers = |w: &World| {
            (0..5)
                .map(|i| w.edited_block(pos(i, 0)).unwrap().shelf_power())
                .collect::<Vec<_>>()
        };
        for i in (0..5).rev() {
            edit(
                &mut life,
                &mut w,
                pos(i, 0),
                Block::wood_shelf(i as u8, turn, 0, i == 2),
            );
            edit(&mut life, &mut w, pos(i, -1), Block::RedstoneBlock);
        }
        life.machines.tick(&mut w, 1);
        assert_eq!(powers(&w), [2, 3, 4, 2, 4]);
        assert!(w.edited_block(pos(2, 0)).unwrap().is_waterlogged());
        for (index, start, len) in [
            (0, 0, 3),
            (1, 0, 3),
            (2, 0, 3),
            (3, 3, 2),
            (4, 3, 2),
            (0, 0, 1),
        ] {
            if len == 1 {
                edit(&mut life, &mut w, pos(1, -1), Block::Air);
                life.machines.tick(&mut w, 2);
                assert_eq!(powers(&w), [1, 0, 2, 3, 4]);
            }
            let mut click = aim(turn, 0);
            click.feet[0] += (index * right[0]) as f32;
            click.feet[2] += (index * right[2]) as f32;
            let q = pos(index, 0);
            click.hit = Some((
                q,
                std::array::from_fn(|i| click.hit.unwrap().1[i] - P[i] + q[i]),
            ));
            let original = std::array::from_fn(|i| {
                Some(Stack {
                    count: (i + 1) as u8,
                    ..Stack::one(4)
                })
            });
            a.pack.items.belt = original;
            life.act(&mut w, &mut a, click, false, Some(Command::Use));
            let first = 9 - 3 * len;
            assert_eq!(a.pack.items.belt[..first], original[..first]);
            assert!(a.pack.items.belt[first..].iter().all(Option::is_none));
            for j in 0..len {
                let begin = first + 3 * j;
                assert_eq!(
                    life.furnishings.shelves[&pos(start + j as i32, 0)].slots,
                    original[begin..begin + 3]
                );
            }
            reload(&mut life, &mut w);
            life.act(&mut w, &mut a, click, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt, original);
            assert!(life.furnishings.shelves.is_empty());
        }
        edit(
            &mut life,
            &mut w,
            pos(1, 0),
            Block::wood_shelf(6, (turn + 1) % 4, 0, false),
        );
        edit(&mut life, &mut w, pos(1, -1), Block::RedstoneBlock);
        life.machines.tick(&mut w, 3);
        assert_eq!(powers(&w), [1, 1, 2, 3, 4]);
    }
}

#[test]
fn wood_shelf_rejects_duplicate_ownership_invalid_slots_and_torn_groups() {
    use rustcraft_survival::furnishings::{Furnishings, Shelf};
    let mut w = World::new(72);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let shelf = Shelf {
        id: 4354,
        slots: [Some(Stack::one(4)), None, None],
    };
    let mut decor = Furnishings::default();
    assert!(decor.receive_shelves(vec![(P, shelf); 2]).is_none());
    let invalid = Shelf {
        slots: [
            Some(Stack {
                count: 2,
                ..Stack::one(278)
            }),
            None,
            None,
        ],
        ..shelf
    };
    assert!(decor.receive_shelves(vec![(P, invalid)]).is_none());
    assert!(decor.receive_shelves(vec![(P, shelf); 257]).is_none());
    life.furnishings.shelves.insert(P, shelf);
    let mut json = serde_json::to_value(&life).unwrap();
    let rows = json["furnishings"]["shelves"].as_array_mut().unwrap();
    rows.push(rows[0].clone());
    assert!(serde_json::from_value::<Life>(json).is_err());
    w.set(15, 115, 0, Block::wood_shelf(0, 2, 2, false));
    let held = Some(Stack::one(278));
    a.pack.items.belt[0] = held;
    life.act(&mut w, &mut a, aim(2, 0), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], held);
    assert_eq!(life.furnishings.shelves[&P], shelf);
}

#[test]
fn wood_shelf_placement_oblique_click_and_harvest() {
    for wood in 0..13 {
        let mut w = World::new(72);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let b = Block::wood_shelf(wood, 0, 0, false);
        let material = Some(Stack::one(b.launch_id()));
        a.pack.items.belt[0] = material;
        let mut click = aim(0, 1);
        click.hit = Some(([15, 115, 1], P));
        w.set(15, 115, 1, Block::Stone);
        click.can_place = false;
        life.act(&mut w, &mut a, click, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], material);
        click.can_place = true;
        life.act(&mut w, &mut a, click, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(w.get(15, 115, 0), b);
        // The cube boundary would select the right slot at x=15.15.
        // The actual front is z=11/16, so x=15.425 selects the middle.
        let mut ray = aim(0, 1);
        ray.feet[0] = 14.35;
        ray.direction = [0.4, 0., 1.];
        a.pack.items.belt[0] = Some(Stack::one(264));
        life.act(&mut w, &mut a, ray, false, Some(Command::Use));
        assert_eq!(life.earthen_signal(P), Some(2));
        reload(&mut life, &mut w);
        if wood != 0 {
            a.pack.items.belt[0] = Some(Stack::one(279));
        }
        for _ in 0..90 {
            if life.act(&mut w, &mut a, aim(0, 1), true, None).changed == Some(P) {
                break;
            }
        }
        assert_eq!(w.get(15, 115, 0), Block::Air);
        assert_eq!(drops(&life, 264), 1);
        assert_eq!(drops(&life, b.launch_id()), 1);
    }
}

#[test]
fn wood_shelf_creative_and_unbacked_books_never_copy_or_partially_swap() {
    let mut w = World::new(72);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.mode = rustcraft_survival::progress::Mode::Creative;
    let b = Block::wood_shelf(2, 0, 1, false);
    assert!(life.change(&mut w, P, b));
    let belt = &mut a.pack.items.belt;
    belt[6] = Some(Stack::one(264));
    belt[8] = Some(Stack {
        meta: 4,
        ..Stack::one(386)
    });
    let before = *belt;
    life.act(&mut w, &mut a, aim(0, 0), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt, before);
    assert!(life.furnishings.shelves.is_empty());
    a.pack.items.belt[8] = None;
    life.act(&mut w, &mut a, aim(0, 0), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt, [None; 9]);
    assert_eq!(life.furnishings.shelves[&P].slots, [before[6], None, None]);
    life.act(&mut w, &mut a, aim(0, 1), false, Some(Command::Use));
    assert!(life.furnishings.shelves.is_empty());
    assert_eq!(a.pack.items.belt[6], before[6]);
}
