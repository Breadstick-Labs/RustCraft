use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, harvest, labels,
    life::{Aim, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, machines::Instrument};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

#[test]
fn portable_finishes_have_only_valid_color_metadata_and_matching_search_results() {
    for (id, name, count) in [
        (172, "Terracotta", 1),
        (159, "Terracotta", 16),
        (235, "Glazed Terracotta", 16),
        (253, "Stained Glass", 16),
        (160, "Stained Glass Pane", 16),
        (171, "Carpet", 16),
    ] {
        for meta in 0..count {
            let input = stack(id, meta);
            let block = placement::block(input).unwrap();
            assert_eq!(block.variant(), meta as u8);
            assert_eq!(placement::pick(block), Some(input));
            let label = if count == 1 {
                name.to_owned()
            } else {
                let wool = labels::name(Some(stack(35, meta)));
                format!("{} {name}", wool.strip_suffix(" Wool").unwrap())
            };
            assert_eq!(labels::name(Some(input)), label);
            let full = Stack { count: 64, ..input };
            assert!(creative::search(&label).any(|(_, s, _)| s == full));
        }
        for invalid in [count, 16, 255, u64::MAX] {
            assert_eq!(placement::block(stack(id, invalid)), None);
        }
    }
}

fn dye_ring(source: u16, output: u16) {
    for meta in 0..16 {
        let mut grid = CraftGrid {
            slots: [Some(Stack::one(source)); 9],
        };
        grid.slots[4] = Some(stack(351, 15 - meta));
        let mut pack = Inventory::default();
        assert_eq!(grid.collect(false, &mut pack), None);
        let eight = Some(Stack {
            count: 8,
            ..stack(output, meta)
        });
        assert_eq!(grid.collect(true, &mut pack), eight);
        assert_eq!(pack.belt[0], eight);
        assert_eq!(grid.slots, [None; 9]);

        for other in 0..16 {
            grid.slots.fill(Some(stack(output, other)));
            grid.slots[4] = Some(stack(351, 15 - meta));
            let before = grid.slots;
            assert_eq!(grid.collect(true, &mut pack), None);
            assert_eq!(grid.slots, before);
        }
        for corner in [0, 1, 2, 3, 5, 6, 7, 8] {
            grid.slots.fill(Some(Stack::one(source)));
            grid.slots[corner] = Some(stack(351, 15 - meta));
            assert_eq!(grid.result(true), None);
        }
    }
}

#[test]
fn only_uncolored_fired_clay_takes_a_dye_and_only_matching_glaze_fits_the_result_slot() {
    dye_ring(172, 159);
    assert_eq!(Furnace::result_for(Stack::one(82)), Some(Stack::one(172)));
    assert_eq!(Furnace::result_for(Stack::one(172)), None);
    assert_eq!(Furnace::result_for(stack(159, 16)), None);
    for meta in 0..16 {
        let clay = stack(159, meta);
        let glazed = stack(235, meta);
        assert_eq!(Furnace::result_for(clay), Some(glazed));
        assert_eq!(Furnace::result_for(glazed), None);
        for other in 0..16 {
            let mut f = Furnace {
                input: Some(clay),
                output: Some(stack(235, other)),
                fuel: Some(Stack::one(263)),
                ..Default::default()
            };
            for _ in 0..200 {
                f.tick();
            }
            if meta == other {
                assert_eq!(f.output, Some(Stack { count: 2, ..glazed }));
                assert!(f.input.is_none());
            } else {
                assert_eq!(f.output, Some(stack(235, other)));
                assert_eq!(f.input, Some(clay));
                assert_eq!(f.fuel, Some(Stack::one(263)));
                assert_eq!(f.burn_left, 0);
            }
        }
    }
}

#[test]
fn glaze_faces_the_placer_across_all_four_compass_directions_and_reloads() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for color in 0..16 {
        let s = stack(235, color);
        let mut placed = Vec::new();
        for (turn, [dx, dz]) in [[0, -1], [1, 0], [0, 1], [-1, 0]].into_iter().enumerate() {
            let (x, z) = (color as i32, turn as i32);
            w.set(x, 114, z, Block::Stone);
            let aim = Aim {
                feet: [
                    x as f32 + 0.5 + 2. * dx as f32,
                    115.,
                    z as f32 + 0.5 + 2. * dz as f32,
                ],
                direction: [-0.8 * dx as f32, -0.6, -0.8 * dz as f32],
                slot: 0,
                hit: Some(([x, 114, z], [x, 115, z])),
                can_place: true,
            };
            actor.mode = Mode::Survival;
            actor.pack.items.belt[0] = Some(s);
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(actor.pack.items.belt[0], None);
            let block = w.get(x, 115, z);
            assert_eq!(block.glaze_turn(), Some(turn as u8));
            assert_eq!(placement::pick(block), Some(s));
            assert_eq!(Instrument::above(block), Instrument::Drum);
            assert!(!placed.contains(&block));
            placed.push(block);
        }
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for x in 0..16 {
        for z in 0..4 {
            let b = restored.get(x, 115, z);
            assert_eq!(b.glaze_turn(), Some(z as u8));
            assert_eq!(placement::pick(b), Some(stack(235, x as u64)));
        }
    }
    for (id, hand, wood, diamond) in [(159, 125, 19, 5), (172, 125, 19, 5), (235, 140, 21, 6)] {
        for (tool, ticks) in [(0, hand), (270, wood), (278, diamond)] {
            let result = harvest(id, tool, false, true).unwrap();
            assert_eq!(result.ticks, ticks);
            assert_eq!(result.drop.is_some(), tool != 0);
        }
    }
}

#[test]
fn color_glass_once_and_cut_only_matching_sheets_into_sixteen_panes() {
    dye_ring(20, 253);
    dye_ring(102, 160);
    for meta in 0..16 {
        let mut grid = CraftGrid::default();
        for start in [0, 3] {
            let sheet = Some(stack(253, meta));
            grid.slots.fill(None);
            grid.slots[start..start + 6].fill(sheet);
            let out = Some(Stack {
                count: 16,
                ..stack(160, meta)
            });
            assert_eq!(grid.result(true), out);
            assert_eq!(grid.result(false), None);
            for slot in start..start + 6 {
                for other in 0..16 {
                    grid.slots[slot] = Some(stack(253, other));
                    assert_eq!(grid.result(true), if other == meta { out } else { None });
                }
                grid.slots[slot] = Some(Stack::one(20));
                assert_eq!(grid.result(true), None);
                grid.slots[slot] = sheet;
            }
            let mut pack = Inventory::default();
            assert_eq!(grid.collect(true, &mut pack), out);
            assert_eq!(pack.belt[0], out);
            assert_eq!(grid.slots, [None; 9]);
        }
    }
}

#[test]
fn glass_and_panes_keep_their_light_and_color_across_placement_and_reload() {
    let mut world = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut expected = vec![];
    for (z, id) in [(0, 253), (1, 160)] {
        for tool in [0, 270, 278, 279, 284, 359] {
            let result = harvest(id, tool, false, true).unwrap();
            assert_eq!(result.ticks, 9);
            assert_eq!(result.drop, None);
        }
        for x in 0..16 {
            let s = stack(id, x as u64);
            actor.mode = Mode::Survival;
            actor.pack.items.belt[0] = Some(s);
            world.set(x, 114, z, Block::Stone);
            let aim = Aim {
                feet: [x as f32 + 0.5, 115., z as f32 + 2.5],
                direction: [0., -0.6, -0.8],
                slot: 0,
                hit: Some(([x, 114, z], [x, 115, z])),
                can_place: true,
            };
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            let b = world.get(x, 115, z);
            assert_eq!(placement::pick(b), Some(s));
            assert_eq!(actor.pack.items.belt[0], None);
            assert_eq!(Instrument::above(b), Instrument::Hat);
            assert_eq!(rustcraft_voxel::lighting::opacity(b), 0);
            expected.push(([x, 115, z], b));
        }
    }
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    for ([x, y, z], b) in expected {
        assert_eq!(loaded.get(x, y, z), b);
    }
}

#[test]
fn matching_wool_weaves_three_and_one_dye_only_recolors_a_different_carpet() {
    for color in 0..16 {
        let carpet = stack(171, color);
        assert_eq!(
            creative::stack(407 + color as usize),
            Some(Stack {
                count: 64,
                ..carpet
            })
        );
        let mut grid = CraftGrid::default();
        let mut pack = Inventory::default();
        for other in 0..16 {
            grid.slots[0] = Some(stack(35, color));
            grid.slots[1] = Some(stack(35, other));
            let expected = (other == color).then_some(Stack { count: 3, ..carpet });
            assert_eq!(grid.result(false), expected);
            assert_eq!(grid.collect(false, &mut pack), expected);
            grid.slots[0] = Some(stack(171, other));
            grid.slots[1] = Some(stack(351, 15 - color));
            let dyed = (color != other).then_some(carpet);
            assert_eq!(grid.result(false), dyed);
            grid.slots.swap(0, 1);
            assert_eq!(grid.collect(false, &mut pack), dyed);
        }
        assert_eq!(
            pack.belt[0],
            Some(Stack {
                count: 18,
                ..carpet
            })
        );
        grid.slots = [None; 9];
        grid.slots[0] = Some(stack(35, color));
        grid.slots[3] = grid.slots[0];
        assert_eq!(grid.result(true), None);
        grid.slots.fill(Some(carpet));
        grid.slots[4] = Some(stack(351, color));
        assert_eq!(grid.result(true), None);
        grid.slots = [None; 9];
        grid.slots[0] = Some(stack(171, 16));
        grid.slots[1] = Some(stack(351, color));
        assert_eq!(grid.result(true), None);
    }
}

#[test]
fn all_carpets_give_the_same_three_tick_harvest_and_fuel_per_layer() {
    for tool in [0, 278, 279, 359] {
        let h = harvest(171, tool, false, true).unwrap();
        assert_eq!(h.ticks, 3);
        assert_eq!(h.drop, Some(Stack::one(171)));
    }
    let mut world = World::new(64);
    let mut life = Life::default();
    let mut builder = Explorer::default();
    for x in 0..16 {
        let s = stack(171, x as u64);
        let mut furnace = Furnace {
            input: Some(Stack::one(12)),
            fuel: Some(Stack { count: 3, ..s }),
            ..Default::default()
        };
        furnace.tick();
        assert_eq!(furnace.burn_left, 67);
        for _ in 1..200 {
            furnace.tick();
        }
        assert_eq!(furnace.output, Some(Stack::one(20)));
        assert!(furnace.fuel.is_none());
        world.set(x, 114, 0, Block::Glowstone);
        builder.pack.items.belt[0] = Some(s);
        let aim = Aim {
            feet: [x as f32 + 0.5, 115., 2.5],
            direction: [0., -0.6, -0.8],
            slot: 0,
            hit: Some(([x, 114, 0], [x, 115, 0])),
            can_place: true,
        };
        life.act(&mut world, &mut builder, aim, false, Some(Command::Use));
        assert_eq!(builder.pack.items.belt[0], None);
        let b = world.get(x, 115, 0);
        assert_eq!(placement::pick(b), Some(s));
        assert_eq!(Instrument::above(b), Instrument::Harp);
        assert_eq!(rustcraft_voxel::lighting::opacity(b), 0);
        assert_eq!(rustcraft_voxel::shape::layer_height(b), Some(1));
        let mut walker = rustcraft_voxel::player::Player::in_world(&world);
        walker.relocate([x as f32 + 0.5, 115.5, 0.5]);
        for _ in 0..20 {
            walker.step(&mut world, Default::default(), false, 0.05);
        }
        assert_eq!(walker.feet[1], 115.0625);
        assert_eq!(
            rustcraft_voxel::player::support(&mut world, walker.feet),
            Some(b)
        );
    }
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for x in 0..16 {
        assert_eq!(
            placement::pick(restored.get(x, 115, 0)),
            Some(stack(171, x as u64))
        );
    }
}
