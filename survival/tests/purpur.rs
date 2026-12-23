use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, ItemSet, RECIPES, SMELTING, Stack, creative, item,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    stonecutting::choices,
};
use rustcraft_voxel::{
    Block, World, lighting,
    machines::Instrument,
    maps::{Atlas, ink},
};

fn pile(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn pop_chorus_before_crafting_purpur_and_stack_slabs_vertically_for_a_pillar() {
    let mut kiln = Furnace {
        input: Some(Stack::one(650)),
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..199 {
        kiln.tick();
    }
    assert_eq!(kiln.output, None);
    kiln.tick();
    assert_eq!(kiln.output, Some(Stack::one(651)));
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = kiln.output;
    }
    grid.slots[0] = Some(Stack::one(650));
    assert_eq!(grid.result(false), None);
    grid.slots[0] = kiln.output;
    assert_eq!(
        grid.collect(false, &mut Inventory::default()),
        Some(pile(4148, 4))
    );
    assert_eq!(grid.slots, [None; 9]);
    grid.slots[..2].fill(Some(Stack::one(4150)));
    assert_eq!(grid.result(false), None);
    grid.slots[3] = grid.slots[1].take();
    assert_eq!(grid.result(false), Some(Stack::one(4149)));
}

#[test]
fn cut_only_blocks_but_craft_from_any_combination_of_blocks_and_pillars() {
    assert!(choices(Stack::one(4148)).eq([Stack::one(4149), pile(4150, 2), Stack::one(4151)]));
    for id in 4149..=4153 {
        assert_eq!(choices(Stack::one(id)).next(), None);
    }
    for (slots, expected) in [
        (&[0, 1, 2][..], pile(4150, 6)),
        (&[0, 3, 4, 6, 7, 8][..], pile(4151, 4)),
    ] {
        for mask in 0..(1 << slots.len()) {
            let mut grid = CraftGrid::default();
            for (i, &s) in slots.iter().enumerate() {
                grid.slots[s] = Some(Stack::one(4148 + ((mask >> i) & 1)));
            }
            assert_eq!(grid.result(false), None);
            assert_eq!(grid.result(true), Some(expected));
            for invalid in [
                Stack::one(4150),
                Stack::one(4152),
                Stack::one(4153),
                Stack {
                    meta: 1,
                    ..Stack::one(4149)
                },
            ] {
                grid.slots[0] = Some(invalid);
                assert_eq!(grid.result(true), None);
            }
        }
    }
}

#[test]
fn preview_and_petrified_stacks_have_keys_without_creative_slots() {
    for (id, key) in [
        (4148, "purpur_block"),
        (4149, "purpur_pillar"),
        (4150, "purpur_slab"),
        (4151, "purpur_stairs"),
        (4152, "chiseled_soulshale"),
        (4153, "petrified_oak_slab"),
        (650, "chorus_fruit"),
        (651, "popped_chorus_fruit"),
    ] {
        let def = item(id).unwrap();
        assert_eq!(def.item_key, Some(key));
        assert_eq!(def.block_key, (id >= 4148).then_some(key));
        let full = pile(id, 64);
        assert_eq!(
            placement::block(full).map(|b| b.launch_id()),
            (id >= 4148).then_some(id)
        );
        assert_eq!(creative::search(key).any(|(_, s, _)| s == full), id < 4152);
        assert_eq!(creative::PALETTE.contains(&(id, 0)), id < 4152);
        assert_eq!(full.fuel_ticks(), 0);
        assert!(full.valid());
        assert_eq!(
            serde_json::from_slice::<Stack>(&serde_json::to_vec(&full).unwrap()).unwrap(),
            full
        );
        for old in [ItemSet::Original, ItemSet::Copper, ItemSet::Chest] {
            assert!(!old.allows(full));
            assert_eq!(Inventory::default().insert_for(old, full), Some(full));
        }
        for invalid in [
            Stack { meta: 1, ..full },
            Stack {
                meta: u64::MAX,
                ..full
            },
            pile(id, 0),
            pile(id, 65),
        ] {
            assert!(!invalid.valid());
            assert_eq!(placement::block(invalid), None);
            assert!(
                serde_json::from_slice::<Stack>(&serde_json::to_vec(&invalid).unwrap()).is_err()
            );
        }
    }
}

const AIM: Aim = Aim {
    feet: [4.5, 114., 6.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some(([4, 114, 4], [4, 114, 5])),
    can_place: true,
};

#[test]
fn petrified_oak_does_not_replace_either_wooden_slab() {
    let mixed = Stack {
        meta: 2,
        ..Stack::one(44)
    };
    for (stack, block, state) in [
        (mixed, Block::WoodenSlab, 163),
        (Stack::one(138), Block::OakSlab, 653),
    ] {
        assert_eq!(placement::block(stack), Some(block));
        assert_eq!(Block::from_state_id(state), Some(block));
        assert_eq!(stack.fuel_ticks(), 150);
        assert_eq!(Instrument::above(block), Instrument::Bass);
        assert_eq!(placement::pick(block), Some(stack));
        let mut grid = CraftGrid::default();
        grid.slots[..3].fill(Some(Stack::one(5)));
        if stack == mixed {
            grid.slots[1].as_mut().unwrap().meta = 1;
        }
        assert_eq!(grid.result(true), Some(Stack { count: 6, ..stack }));
    }
    assert_eq!(
        placement::block(Stack::one(4153)),
        Some(Block::PetrifiedOakSlab)
    );
    assert!(RECIPES.iter().all(|r| !matches!(r.output.id, 4152 | 4153)));
    assert!(SMELTING.iter().all(|(_, s)| !matches!(s.id, 4152 | 4153)));
    assert!(creative::PALETTE.iter().all(|&(id, meta)| {
        choices(Stack {
            id,
            meta: meta.into(),
            count: 1,
        })
        .all(|s| !matches!(s.id, 4152 | 4153))
    }));
}

#[test]
fn mining_drops_light_map_and_note_match_every_pose() {
    let mut world = World::new(7);
    let mut counts = [0; 6];
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4148..=4153))
    {
        let id = b.launch_id();
        counts[usize::from(id - 4148)] += 1;
        let soul = id == 4152;
        let slab = b.slab().is_some();
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        let opacity = if b.is_waterlogged() {
            3
        } else if (slab && !b.is_double_slab()) || id == 4151 {
            0
        } else {
            15
        };
        assert_eq!((lighting::opacity(b), b.emission()), (opacity, 0), "{b:?}");
        assert_eq!(
            Instrument::above(b),
            if soul {
                Instrument::Harp
            } else {
                Instrument::Drum
            }
        );
        let color = match id {
            4152 => [58, 142, 140],
            4153 => [143, 119, 72],
            _ => [178, 76, 216],
        };
        world.set(4, 114, 4, b);
        let page = Atlas::default().survey(&world, &mut 0, [4, 4]);
        assert_eq!(ink(page[page.len() / 2]), Some(color), "{b:?}");
        for tool in [0, 271, 270] {
            let pick = tool == 270;
            let ticks = match (pick, slab, soul) {
                (true, false, false) => 23,
                (true, _, _) => 30,
                (false, _, true) => 60,
                (false, true, false) => 201,
                _ => 150,
            };
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
            let mut life = Life::default();
            world.set(4, 114, 4, b);
            for _ in 0..ticks {
                assert_eq!(world.get(4, 114, 4), b, "{b:?} {tool}");
                life.act(&mut world, &mut actor, AIM, true, None);
            }
            assert_eq!(
                world.get(4, 114, 4),
                if b.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Air
                },
                "{b:?} {tool}"
            );
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            });
            let expected =
                (soul || pick).then_some(pile(id, if b.is_double_slab() { 2 } else { 1 }));
            assert!(drops.eq(expected), "{b:?} {tool}");
        }
    }
    assert_eq!(counts, [1, 3, 5, 16, 1, 5]);
}

#[test]
fn projected_blocks_are_read_only_and_hidden_stacks_still_place_for_current_players() {
    let mut world = World::new(7);
    for id in 4148..=4153 {
        let stack = Stack::one(id);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        world.set(4, 114, 4, Block::Stone);
        world.set(4, 114, 5, Block::Air);
        actor.pack.items.belt[0] = Some(stack);
        actor.item_set = ItemSet::Chest;
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(world.get(4, 114, 5), Block::Air);
        assert_eq!(actor.pack.items.belt[0], Some(stack));
        actor.item_set = ItemSet::Current;
        for (target, can_place) in [(Block::Stone, true), (Block::Air, false)] {
            world.set(4, 114, 5, target);
            life.act(
                &mut world,
                &mut actor,
                Aim { can_place, ..AIM },
                false,
                Some(Command::Use),
            );
            assert_eq!(world.get(4, 114, 5), target);
            assert_eq!(actor.pack.items.belt[0], Some(stack));
        }
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        let placed = world.get(4, 114, 5);
        assert_eq!(placed.launch_id(), id);
        assert_eq!(actor.pack.items.belt[0], None);
        actor.item_set = ItemSet::Chest;
        actor.pack.items.belt[0] = Some(Stack::one(278));
        world.set(4, 114, 4, placed);
        for _ in 0..32 {
            life.act(&mut world, &mut actor, AIM, true, None);
        }
        assert_eq!(world.get(4, 114, 4), placed);
        assert!(life.entities.is_empty());
    }
}
