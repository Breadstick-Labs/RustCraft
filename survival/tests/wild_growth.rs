use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, enchant,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, World, shape};

const P: [i32; 3] = [15, 116, 0];

fn aim(hit: [i32; 3], adj: [i32; 3]) -> Aim {
    Aim {
        feet: [15.5, 116., -3.5],
        direction: [0., -0.3, 1.],
        slot: 3,
        hit: Some((hit, adj)),
        can_place: true,
    }
}

fn harvest(w: &mut World, block: Block, tool: Option<Stack>, t: u64) -> Vec<Stack> {
    w.set(15, 115, 0, EndStone);
    w.set(15, 116, 0, block);
    let mut l = Life::default();
    l.time = t;
    let mut a = Explorer::default();
    a.pack.items.belt[3] = tool;
    for _ in 0..80 {
        l.act(w, &mut a, aim(P, [15, 116, -1]), true, None);
        if w.get(15, 116, 0) == Air {
            break;
        }
    }
    assert_eq!(w.get(15, 116, 0), Air);
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn wild_growth_states_have_one_clean_portable_item_each() {
    for (key, b, count) in [
        ("brown_mushroom_block", BrownMushroomBlock, 64),
        ("red_mushroom_block", RedMushroomBlock, 64),
        ("chorus_flower", ChorusFlower, 6),
        ("chorus_plant", ChorusPlant, 1),
        ("mushroom_stem", MushroomStem, 64),
        ("shelf_mushroom", ShelfMushroom, 8),
    ] {
        let s = Stack::one(b.launch_id());
        assert!(
            creative::search(key)
                .any(|(i, item, _)| creative::key(i.into()) == Some(key) && item.id == s.id)
        );
        assert_eq!(placement::block(s), Some(b));
        assert!(!Stack { meta: 1, ..s }.valid());
        let poses = Block::ALL.iter().filter(|pose| pose.launch_id() == s.id);
        assert_eq!(poses.clone().count(), count);
        for &pose in poses {
            assert_eq!(placement::pick(pose), Some(s));
            assert_eq!(
                pose.ticks_randomly(),
                matches!(pose.chorus_age(), Some(0..=4))
            );
        }
    }
}

#[test]
fn wild_growth_placed_caps_join_across_chunk_edges_and_pick_clean_items() {
    for cap in [BrownMushroomBlock, RedMushroomBlock] {
        let mut w = World::new(43);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let s = Stack::one(cap.launch_id());
        a.pack.items.belt[3] = Some(Stack { count: 2, ..s });
        w.set(15, 115, 0, Stone);
        w.set(15, 116, 0, Air);
        w.set(16, 116, 0, Air);
        l.act(
            &mut w,
            &mut a,
            aim([15, 115, 0], P),
            false,
            Some(Command::Use),
        );
        assert_eq!(a.pack.items.belt[3], Some(s));
        assert_eq!(w.get(15, 116, 0).mushroom_pores(), Some(0));
        let q = [16, 116, 0];
        l.act(&mut w, &mut a, aim(P, q), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[3], None);
        assert_eq!(w.get(15, 116, 0).mushroom_pores(), Some(2));
        assert_eq!(w.get(16, 116, 0).mushroom_pores(), Some(1));
        assert!(l.change(&mut w, q, Air));
        let remaining = w.get(15, 116, 0);
        assert_eq!(remaining.mushroom_pores(), Some(2));
        assert_eq!(placement::pick(remaining), Some(s));
    }
}

#[test]
fn wild_growth_connections_use_all_six_neighbors_and_only_root_downward() {
    for mask in 0u8..64 {
        let shape = shape::resolve(ChorusPlant, [0; 3], true, |p| {
            let axis = p.iter().position(|&i| i != 0).unwrap();
            let face = 2 * axis + usize::from(p[axis] > 0);
            if mask & (1 << face) == 0 {
                Air
            } else if face == 2 {
                EndStone
            } else if face % 2 == 0 {
                ChorusPlant
            } else {
                DeadChorusFlower
            }
        });
        assert_eq!(shape.parts().len(), 1 + mask.count_ones() as usize);
        let bounds = shape.bounds().unwrap();
        for axis in 0..3 {
            assert_eq!(
                bounds.min[axis],
                if mask & (1 << (2 * axis)) == 0 { 3 } else { 0 }
            );
            assert_eq!(
                bounds.max[axis],
                if mask & (2 << (2 * axis)) == 0 {
                    13
                } else {
                    16
                }
            );
        }
    }
    assert_eq!(
        shape::resolve(ChorusPlant, [0; 3], false, |_| EndStone)
            .parts()
            .len(),
        2
    );
}

#[test]
fn wild_growth_mining_through_popped_fruit_and_silk_without_fortune() {
    let mut w = World::new(43);
    let tool = |effect, rank| {
        let mut tool = Stack::one(279);
        tool.enchant(
            (0..4096)
                .filter_map(|seed| enchant::roll(279, 40, seed))
                .find(|s| s.level(effect) == rank)
                .unwrap(),
        );
        Some(tool)
    };
    let (silk, fortune) = (tool(33, 1), tool(35, 3));
    assert_eq!(
        harvest(&mut w, DeadChorusFlower, None, 0),
        [Stack::one(4301)]
    );
    assert!(harvest(&mut w, Block::mushroom_stem(63), fortune, 0).is_empty());
    assert_eq!(
        harvest(&mut w, Block::mushroom_stem(63), silk, 0),
        [Stack::one(4303)]
    );
    for cap in [BrownMushroomBlock, RedMushroomBlock] {
        for mask in 0..64 {
            let b = cap.with_mushroom_pores(mask);
            assert!(shape::at(b, [Air; 4], true).full());
            assert_eq!(placement::pick(b), Some(Stack::one(cap.launch_id())));
        }
        let joined = cap.with_mushroom_pores(63);
        assert_eq!(
            harvest(&mut w, joined, silk, 0),
            [Stack::one(cap.launch_id())]
        );
        for tick in 0..9 {
            assert_eq!(
                harvest(&mut w, joined, None, tick),
                harvest(&mut w, cap, None, tick)
            );
        }
    }
    assert_eq!(harvest(&mut w, ShelfMushroom, None, 0), [Stack::one(4304)]);
    assert_eq!(
        harvest(&mut w, Block::shelf_mushroom(2, true), silk, 0),
        [Stack {
            count: 2,
            ..Stack::one(4304)
        }]
    );
    let mut input = None;
    let mut empty = false;
    for t in 0..24 {
        let plain = harvest(&mut w, ChorusPlant, None, t);
        assert_eq!(harvest(&mut w, ChorusPlant, silk, t), plain);
        assert_eq!(harvest(&mut w, ChorusPlant, fortune, t), plain);
        if plain.is_empty() {
            empty = true
        } else {
            assert_eq!(plain, [Stack::one(650)]);
            input = Some(plain[0]);
        }
    }
    assert!(empty && input.is_some());
    let mut furnace = Furnace {
        input,
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..200 {
        furnace.tick();
    }
    assert_eq!(furnace.output, Some(Stack::one(651)));
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = furnace.output;
    }
    assert_eq!(
        grid.result(false),
        Some(Stack {
            count: 4,
            ..Stack::one(4148)
        })
    );
}

#[test]
fn wild_growth_poplar_saplings_supply_shelves_without_overwriting_neighbors() {
    // The selected trees grow an east-facing shelf across a column seam.
    let site = [16, 117, 0];
    for (time, occupied, nearby, expected) in [
        (7, Air, false, Air),
        (18, Air, false, Block::shelf_mushroom(1, false)),
        (27, Air, false, Block::shelf_mushroom(1, true)),
        (27, Torch, false, Torch),
        (27, Air, true, Air),
    ] {
        let mut w = World::new(43);
        w.set(15, 115, 0, Dirt);
        let mut l = Life::default();
        l.time = time;
        let mut a = Explorer::default();
        a.pack.items.belt[3] = placement::pick(PoplarSapling);
        l.act(
            &mut w,
            &mut a,
            aim([15, 115, 0], P),
            false,
            Some(Command::Use),
        );
        assert_eq!(w.get(15, 116, 0), PoplarSapling);
        if occupied != Air {
            w.set(16, 116, 0, Stone);
            w.set(16, 117, 0, occupied);
        }
        a.pack.items.belt[3] = Some(Stack {
            meta: 15,
            ..Stack::one(351)
        });
        let mut use_meal = aim(P, [15, 117, 0]);
        if nearby {
            use_meal.feet = [16.5, 116., 0.5];
        }
        l.act(&mut w, &mut a, use_meal, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[3], None);
        assert_eq!(w.get(15, 117, 0), PoplarLog);
        assert_eq!(w.get(16, 117, 0), expected);
        if let Some((_, large)) = expected.shelf() {
            assert!(l.take_changes().contains(&site));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert_eq!(w.get(16, 117, 0), expected);
            l.act(&mut w, &mut a, aim(site, [16, 117, -1]), true, None);
            assert_eq!(w.get(16, 117, 0), Air);
            assert_eq!(w.get(15, 117, 0), PoplarLog);
            let drop = Stack {
                count: 1 + u8::from(large),
                ..Stack::one(4304)
            };
            assert!(
                l.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s == drop))
            );
        }
    }
}

#[test]
fn wild_growth_shelves_attach_grow_reload_drop_and_craft() {
    for (turn, [x, y, z]) in [[15, 116, 1], [14, 116, 0], [15, 116, -1], [16, 116, 0]]
        .into_iter()
        .enumerate()
    {
        let mut w = World::new(43);
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[3] = Some(Stack::one(4304));
        for ([i, j, k], base) in [([15, 115, 0], Stone), ([x, y, z], Fence)] {
            w.set(i, j, k, base);
            assert_eq!(
                l.act(&mut w, &mut a, aim([i, j, k], P), false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(a.pack.items.belt[3], Some(Stack::one(4304)));
        }
        w.set(x, y, z, Stone);
        assert_eq!(
            l.act(&mut w, &mut a, aim([x, y, z], P), false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(w.get(15, 116, 0).shelf(), Some((turn as u8, false)));
        assert_eq!(a.pack.items.belt[3], None);
        a.pack.items.belt[3] = Some(Stack {
            meta: 15,
            ..Stack::one(351)
        });
        l.act(
            &mut w,
            &mut a,
            aim(P, [15, 117, 0]),
            false,
            Some(Command::Use),
        );
        assert_eq!(a.pack.items.belt[3], None);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(w.get(15, 116, 0).shelf(), Some((turn as u8, true)));
        l.environment.set(&mut w, 0, [x, y, z], Air);
        l.tick(&mut w, &[[15.5, 116., -3.5]]);
        assert_eq!(w.get(15, 116, 0), Air);
        let drops: Vec<_> = l
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(
            drops,
            [Stack {
                count: 2,
                ..Stack::one(4304)
            }]
        );
    }
    for id in [39, 40, 4304] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(4304));
        grid.slots[1] = Some(Stack::one(id));
        assert_eq!(grid.result(false), None);
        grid.slots[3] = Some(Stack::one(281));
        assert_eq!(
            grid.collect(false, &mut Inventory::default()),
            Some(Stack::one(282))
        );
    }
}
