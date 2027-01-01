use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, RECIPES, Stack, creative, item, labels,
    life::{Aim, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, World, wood};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

fn craft(ingredient: Stack, width: usize, out: Stack) {
    let recipes: Vec<_> = RECIPES.iter().filter(|r| r.output == out).collect();
    assert_eq!(recipes.len(), 1, "{out:?}");
    let recipe = recipes[0];
    assert_eq!(usize::from(recipe.width), width);
    assert_eq!(recipe.height, 1);
    for i in 0..width {
        assert_eq!(recipe.example(i).stack, ingredient);
    }
    for y in 0..3 {
        for x in 0..=3 - width {
            let mut grid = CraftGrid::default();
            let offset = 3 * y + x;
            grid.slots[offset..offset + width].fill(Some(ingredient));
            let mut full = Inventory {
                belt: [Some(Stack { count: 64, ..out }); 9],
                bag: [Some(Stack { count: 64, ..out }); 27],
            };
            let before = grid.slots;
            assert_eq!(grid.collect(true, &mut full), None);
            assert_eq!(grid.slots, before);
            assert_eq!(grid.result(false), (x + width <= 2 && y < 2).then_some(out));
            full.belt[1] = None;
            assert_eq!(grid.collect(true, &mut full), Some(out));
            assert_eq!(full.belt[1], Some(out));
            assert!(grid.slots.iter().all(Option::is_none));
        }
    }
}

#[test]
fn personal_and_table_crafting_preserve_the_wood_or_metal() {
    let mut materials = vec![Stack::one(265), Stack::one(266)];
    for wood in wood::ALL {
        let meta = u64::from(wood.meta);
        let board = stack(5, meta);
        materials.push(board);
        for (id, width, name) in [(206, 1, "Button"), (72, 2, "Pressure Plate")] {
            let out = stack(id, meta);
            let expected = format!("{} {name}", wood.name);
            assert_eq!(labels::name(Some(out)), expected);
            craft(board, width, out);
        }
    }
    for (id, metal, weight) in [(207, 266, "Light"), (208, 265, "Heavy")] {
        let out = Stack::one(id);
        assert_eq!(
            labels::name(Some(out)),
            format!("{weight} Weighted Pressure Plate")
        );
        craft(Stack::one(metal), 2, out);
    }
    for &a in &materials {
        for &b in &materials {
            if a != b {
                let mut grid = CraftGrid::default();
                grid.slots[0] = Some(a);
                grid.slots[1] = Some(b);
                assert_eq!(grid.result(false), None, "{a:?} {b:?}");
                assert_eq!(grid.result(true), None);
            }
        }
    }
}

#[test]
fn the_furnace_uses_definition_ticks_only_for_combustible_species() {
    for (id, n, ticks) in [(72, 13, 300), (206, 13, 100), (207, 1, 0), (208, 1, 0)] {
        assert_eq!(item(id).unwrap().fuel, ticks);
        for meta in 0..n {
            let s = stack(id, meta);
            let duration = if matches!(meta, 10 | 11) { 0 } else { ticks };
            assert_eq!(s.fuel_ticks(), duration);
            let mut furnace = Furnace {
                input: Some(Stack::one(4)),
                fuel: Some(s),
                ..Default::default()
            };
            furnace.tick();
            assert_eq!(furnace.burn_left, duration);
            assert_eq!(furnace.fuel, (duration == 0).then_some(s));
        }
        for meta in [n, 16, 1 << 32, u64::MAX] {
            let s = stack(id, meta);
            assert!(!s.valid(), "{s:?}");
            assert_eq!(s.fuel_ticks(), 0);
            assert!(placement::block(s).is_none());
            assert!(serde_json::from_str::<Stack>(&serde_json::to_string(&s).unwrap()).is_err());
        }
    }
}

#[test]
fn active_poses_share_one_portable_form_and_guard_new_stack_data() {
    let mut picks = std::collections::BTreeSet::new();
    for &b in Block::ALL {
        if !matches!(b.launch_id(), 72 | 206..=208) {
            continue;
        }
        let s = placement::pick(b).unwrap();
        assert_eq!(s, stack(b.launch_id(), b.variant().into()));
        assert!(s.valid());
        assert_eq!(s.is_switch_addition(), b.is_switch_addition());
        let data = serde_json::to_string(&s).unwrap();
        assert_eq!(data.contains("material"), s.is_switch_addition());
        assert_eq!(serde_json::from_str::<Stack>(&data).unwrap(), s);
        if picks.insert((s.id, s.meta)) {
            let results: Vec<_> = creative::search(&labels::name(Some(s)))
                .filter(|(_, choice, _)| choice.id == s.id && choice.meta == s.meta)
                .collect();
            assert_eq!(results.len(), 1, "{s:?}");
            let (index, creative_stack, _) = results[0];
            assert_eq!(creative_stack.count, 64);
            assert_eq!(creative::stack(index.into()), Some(creative_stack));
        }
    }
    assert_eq!(picks.len(), 28);
}

#[test]
fn unsupported_mounts_keep_the_hand_full_and_supported_switches_activate() {
    let p = [1, 115, 1];
    let mut w = World::new(300);
    for id in [69, 72, 77, 206, 207, 208] {
        let n = if id == 72 || id == 206 { 13 } else { 1 };
        for meta in 0..n {
            let s = stack(id, meta);
            let b = placement::block(s).unwrap();
            for face in [
                [0, -1, 0],
                [0, 1, 0],
                [1, 0, 0],
                [-1, 0, 0],
                [0, 0, 1],
                [0, 0, -1],
            ] {
                if !matches!(id, 69 | 77 | 206) && face != [0, -1, 0] {
                    continue;
                }
                let support = std::array::from_fn(|i| p[i] + face[i]);
                let mut life = Life::default();
                let mut actor = Explorer::default();
                actor.pack.items.belt[0] = Some(s);
                let aim = Aim {
                    feet: [1.5, 115., -1.5],
                    direction: [0., 0., 1.],
                    slot: 0,
                    hit: Some((support, p)),
                    can_place: true,
                };
                w.set(p[0], p[1], p[2], Block::Air);
                w.set(support[0], support[1], support[2], Block::Air);
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert_eq!(w.get(p[0], p[1], p[2]), Block::Air);
                assert_eq!(actor.pack.items.belt[0], Some(s));
                w.set(support[0], support[1], support[2], Block::Stone);
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                let placed = w.get(p[0], p[1], p[2]);
                assert_eq!(
                    placed,
                    b.facing(aim.direction).attached(face).unwrap(),
                    "{s:?} {face:?}"
                );
                assert_eq!(actor.pack.items.belt[0], None);
                if matches!(id, 69 | 77 | 206) {
                    life.act(
                        &mut w,
                        &mut actor,
                        Aim {
                            hit: Some((p, support)),
                            ..aim
                        },
                        false,
                        Some(Command::Use),
                    );
                    life.tick(&mut w, &[aim.feet]);
                } else {
                    life.tick(&mut w, &[[1.5, 115., 1.5]]);
                }
                assert_eq!(life.machines.signal(p), if id >= 207 { 1 } else { 15 });
                assert_eq!(placement::pick(w.get(p[0], p[1], p[2])), Some(s));
                if matches!(id, 69 | 77) {
                    assert!(life.change(&mut w, support, Block::Air));
                    for _ in 0..4 {
                        life.tick(&mut w, &[aim.feet]);
                    }
                    assert_eq!(w.get(p[0], p[1], p[2]), Block::Air);
                    assert_eq!(life.machines.signal(p), 0);
                } else {
                    w.set(support[0], support[1], support[2], Block::Air);
                }
            }
        }
    }
}

#[test]
fn mounted_controls_keep_pose_and_signal_through_reload() {
    use rustcraft_voxel::{machines::Machines, shape};
    let p = [1, 115, 1];
    let mut seen = std::collections::BTreeSet::new();
    for base in [Block::Lever, Block::StoneButton] {
        assert_eq!(base.control_turn(), None);
        assert_eq!(base.support(), None);
        for (turn, side) in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]]
            .into_iter()
            .enumerate()
        {
            for anchor in [[0, -1, 0], [0, 1, 0], side.map(|x| -x)] {
                let mut w = World::new(73);
                let mut m = Machines::default();
                let q: [i32; 3] = std::array::from_fn(|i| p[i] + anchor[i]);
                let low = base
                    .facing(side.map(|x| x as f32))
                    .attached(anchor)
                    .unwrap();
                assert_eq!(low.support(), Some(anchor));
                assert_eq!(low.control_turn(), Some(turn));
                assert!(!low.control_powered());
                assert!(seen.insert(low.state_id()));
                w.set(q[0], q[1], q[2], Block::Stone);
                w.set(p[0], p[1], p[2], low);
                // A mounted block identifies its anchor even if a caller supplied a default.
                m.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
                assert!(m.interact(&mut w, p, 0));
                m.tick(&mut w, 0);
                let high = w.get(p[0], p[1], p[2]);
                assert_eq!(high.mining_state(), low);
                assert_eq!(high.support(), Some(anchor));
                assert_eq!(high.control_turn(), Some(turn));
                assert!(high.control_powered());
                assert!(seen.insert(high.state_id()));
                for b in [low, high] {
                    assert_eq!(placement::pick(b), placement::pick(base));
                    assert!(shape::at(b, [Block::Air; 4], true).parts().is_empty());
                    assert_eq!(shape::at(b, [Block::Air; 4], false).parts().len(), 1);
                }
                let mut data = Vec::new();
                w.snapshot().write_to(&mut data).unwrap();
                w = World::from_bytes(&data).unwrap();
                m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
                assert_eq!(w.get(p[0], p[1], p[2]), high);
                assert_eq!(m.signal(p), 15);
                assert_eq!(m.mounted_controls(&mut w, q), [p]);
                if base == Block::Lever {
                    assert!(m.interact(&mut w, p, 20));
                }
                m.tick(&mut w, 20);
                assert_eq!(w.get(p[0], p[1], p[2]), low);
                assert_eq!(m.signal(p), 0);
            }
        }
    }
    assert_eq!(seen.len(), 48);
}

#[test]
fn a_survey_sees_through_buttons_and_preserves_plate_materials_under_load() {
    use rustcraft_voxel::maps::{Atlas, ink};
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut map = 0;
    let mut trials = 0;
    for ground in [Block::Stone, Block::Bricks] {
        w.set(4, 116, 4, ground);
        for &b in Block::ALL {
            let expected = match b.launch_id() {
                77 | 178 | 206 => ink(ground.launch_id() as u8),
                72 => ink(wood::get(b.variant().into()).unwrap().ink),
                207 => Some([250, 238, 77]),
                208 => Some([167, 167, 167]),
                _ => continue,
            };
            w.set(4, 117, 4, b);
            let view = atlas.survey(&w, &mut map, [4, 4]);
            assert_eq!(
                ink(view[view.len() / 2]),
                expected,
                "{b:?} above {ground:?}"
            );
            trials += 1;
        }
    }
    assert_eq!(trials, 2 * (370 + 24 + 2 + 24));
}

#[test]
fn saved_button_pixels_change_only_after_their_column_is_surveyed_again() {
    use rustcraft_voxel::maps::{Atlas, SIZE};
    let mut old = Atlas::default();
    let mut map = 0;
    let mut w = World::new(64);
    old.survey(&w, &mut map, [4, 4]);
    let mut data = serde_json::to_value(old).unwrap();
    // The former stone and polished blackstone values in two adjacent pixels.
    let center = (SIZE / 2 * (SIZE + 1)) as usize;
    data["sheets"][0]["pixels"][center] = 77.into();
    data["sheets"][0]["pixels"][center + 1] = 0.into();
    let mut atlas: Atlas = serde_json::from_value(data.clone()).unwrap();
    let prior = atlas.survey(&w, &mut map, [4, 4]);
    let i = prior.len() / 2;
    assert_eq!(&prior[i..=i + 1], [77, 0]);
    assert_eq!(serde_json::to_value(&atlas).unwrap(), data);
    for (x, b) in [
        (4, Block::StoneButton),
        (12, Block::PolishedBlackstoneButton),
    ] {
        w.set(x, 116, 4, Block::Stone);
        w.set(x, 117, 4, b);
    }
    let surveyed = atlas.survey(&w, &mut map, [4, 4]);
    assert_eq!(&surveyed[i..=i + 1], [1, 1]);
}
