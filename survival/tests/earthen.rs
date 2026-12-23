use rustcraft_survival::{
    CraftGrid, ItemSet, Stack, creative,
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
        assert_eq!(ItemSet::Chest.palette(idx.into()), None);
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
        for i in 0..6 {
            a.pack.items.belt[0] = Some(Stack {
                meta: i as u64,
                ..Stack::one(340)
            });
            let out = life.act(&mut w, &mut a, aim(turn, i), false, Some(Command::Use));
            assert_eq!(out.changed, Some(P));
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(w.get(15, 115, 0).shelf_mask(), Some((2 << i) - 1));
            assert_eq!(life.earthen_signal(P), Some(i as u8 + 1));
        }
        reload(&mut life, &mut w);
        for i in (0..6).rev() {
            life.act(&mut w, &mut a, aim(turn, i), false, Some(Command::Use));
            assert_eq!(
                a.pack.items.belt[0].take(),
                Some(Stack {
                    meta: i as u64,
                    ..Stack::one(340)
                })
            );
            assert_eq!(life.earthen_signal(P), Some(i as u8 + 1));
        }
        reload(&mut life, &mut w);
        assert_eq!(w.get(15, 115, 0), b);
        assert_eq!(life.earthen_signal(P), Some(1));
    }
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
