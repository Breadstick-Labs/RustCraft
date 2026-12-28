//! Exercise portable family identity independently of the physical states.
use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, labels,
    life::{Aim, Body, Command, Creature, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, lighting, player::Player, shape};

const PLACE: [i32; 3] = [16, 116, 0];
const WALL: [i32; 3] = [16, 116, -1];

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

fn slabs() -> impl Iterator<Item = Stack> {
    [
        (44, 6),
        (137, 8),
        (138, 14),
        (145, 16),
        (147, 16),
        (164, 11),
        (169, 10),
        (175, 3),
        (224, 8),
        (244, 1),
        (4115, 1),
        (4116, 1),
        (4117, 1),
        (4126, 1),
        (4127, 1),
        (4128, 1),
        (4139, 1),
        (4140, 1),
        (4141, 1),
        (4150, 1),
        (4153, 1),
        (4156, 1),
        (4160, 1),
        (4219, 1),
    ]
    .into_iter()
    .flat_map(|(id, n)| (0..n).map(move |meta| stack(id, meta)))
}

fn point(player: &mut Player, at: [f32; 3]) {
    let eye = player.eye().to_array();
    let [dx, dy, dz] = std::array::from_fn(|i| at[i] - eye[i]);
    player.yaw = dx.atan2(-dz);
    player.pitch = dy.atan2(dx.hypot(dz));
}

fn aim(p: &Player, target: placement::Target) -> Aim {
    Aim {
        feet: p.feet,
        direction: p.forward().into(),
        hit: Some(target.hit),
        can_place: target.clear_of(p),
        slot: 0,
    }
}

#[test]
fn profiles_do_not_expose_technical_forms_as_inventory_metadata() {
    // Pin the last state in this registry expansion. Later families append
    // states without shifting existing world and network IDs.
    assert_eq!(Block::DownPolishedBlackstonePressurePlate.state_id(), 2680);
    assert_eq!(
        Block::ALL.iter().filter(|b| b.slab().is_some()).count(),
        535
    );
    for (id, count) in [
        (43, 6),
        (44, 6),
        (136, 1),
        (137, 8),
        (138, 14),
        (145, 16),
        (147, 16),
        (164, 11),
        (169, 10),
        (175, 3),
        (224, 8),
        (244, 1),
        (4115, 1),
        (4116, 1),
        (4117, 1),
        (4126, 1),
        (4127, 1),
        (4128, 1),
        (4139, 1),
        (4140, 1),
        (4141, 1),
        (4150, 1),
        (4153, 1),
        (4156, 1),
        (4160, 1),
        (4219, 1),
    ] {
        for invalid in [count, 15, 16, 255, u64::MAX]
            .into_iter()
            .filter(|&m| m >= count)
        {
            assert_eq!(placement::block(stack(id, invalid)), None);
            assert!(!stack(id, invalid).valid());
        }
    }
    let mut states = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    let mut w = World::new(71);
    for s in slabs() {
        let name = labels::name(Some(s));
        assert!(names.insert(name.clone()), "{name}");
        assert_eq!(
            creative::search(&name).any(|(_, full, _)| full == Stack { count: 64, ..s }),
            s.id != 4153
        );
        let lower = placement::block(s).unwrap();
        let slab = lower.slab().unwrap();
        for b in [
            slab.lower,
            slab.upper,
            slab.double,
            slab.lower.with_waterlogged(true),
            slab.upper.with_waterlogged(true),
        ] {
            assert!(states.insert(b), "{b:?}");
            assert_eq!(placement::pick(b), Some(s));
            assert_eq!(
                b.with_waterlogged(false)
                    .with_waterlogged(b.is_waterlogged()),
                b
            );
            assert_eq!(b.with_waterlogged(true).is_waterlogged(), b != slab.double);
            assert_eq!(
                lighting::opacity(b),
                if b.is_double_slab() {
                    15
                } else if b.is_waterlogged() {
                    lighting::opacity(Block::Water)
                } else {
                    0
                }
            );
            assert_eq!(shape::full_face(b, [0, -1, 0]), !b.is_lower_slab());
            assert_eq!(shape::full_face(b, [0, 1, 0]), !b.is_upper_slab());
            for dx in [-1, 1] {
                assert_eq!(shape::full_face(b, [dx, 0, 0]), b == slab.double);
            }
            for part in [
                Block::Rail,
                Block::PoweredRail,
                Block::DetectorRail,
                Block::RedstoneWire,
            ] {
                assert_eq!(shape::supports_trail(b, part), !b.is_lower_slab());
            }
            w.set(i32::from(b.state_id()) - 360, 116, -16, b);
        }
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    assert_eq!(states.len(), 535);
    for b in states {
        assert_eq!(restored.get(i32::from(b.state_id()) - 360, 116, -16), b);
    }
}

#[test]
fn legacy_double_stacks_reload_and_place_without_becoming_portable_variants() {
    let mut w = World::new(65);
    let mut p = Player::in_world(&w);
    p.relocate([16.5, 115., 2.5]);
    point(&mut p, [16.5, 116.5, 0.]);
    w.set(16, 116, -1, Block::Stone);
    let mut life = Life::default();
    assert!(creative::PALETTE.iter().all(|(id, _)| *id != 43));
    for meta in 0..6 {
        let mut actor = Explorer::default();
        let old = stack(43, meta);
        assert!(old.valid());
        assert!(labels::name(Some(old)).to_lowercase().contains("double"));
        actor.pack.items.belt[0] = Some(old);
        let saved = serde_json::to_vec(&actor.pack.items).unwrap();
        actor.pack.items = serde_json::from_slice(&saved).unwrap();
        assert_eq!(actor.pack.items.belt[0], Some(old));
        w.set(16, 116, 0, Block::Air);
        let target = placement::target(&mut w, &p, Some(old)).unwrap();
        assert!(target.slab_preview(&p).is_none());
        let result = life.act_from(
            &mut w,
            &mut actor,
            aim(&p, target),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert_eq!(result.changed, Some(PLACE));
        assert_eq!(actor.pack.items.belt[0], None);
        let b = w.get(16, 116, 0);
        assert!(b.is_double_slab());
        assert_eq!(b, placement::block(old).unwrap());
        assert_eq!(placement::pick(b), Some(stack(44, meta)));
    }
}

#[test]
fn wire_climbs_a_top_slab_and_only_descends_a_double() {
    use Block::*;
    use rustcraft_voxel::machines::Machines;
    let low = [15, 116, 0];
    let high = [16, 117, 0];
    for s in slabs() {
        let material = placement::block(s).unwrap().slab().unwrap();
        for riser in [
            material.upper,
            material.upper.with_waterlogged(true),
            material.double,
        ] {
            for up in [false, true] {
                let mut w = World::new(65);
                let mut m = Machines::default();
                let switch = if up { [14, 116, 0] } else { [17, 117, 0] };
                for (p, b) in [
                    ([14, 115, 0], Stone),
                    ([15, 115, 0], Stone),
                    ([17, 116, 0], Stone),
                    (PLACE, riser),
                    (low, RedstoneWire),
                    (high, RedstoneWire),
                    (switch, Lever),
                ] {
                    w.set(p[0], p[1], p[2], b);
                    m.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
                }
                m.tick(&mut w, 0);
                assert!(m.interact(&mut w, switch, 1));
                m.tick(&mut w, 1);
                let (source, other) = if up { (low, high) } else { (high, low) };
                assert_eq!(m.signal(source), 15);
                assert_eq!(
                    m.signal(other),
                    if up || riser.is_double_slab() { 14 } else { 0 },
                    "{riser:?} up={up}"
                );
            }
        }
    }
}

#[test]
fn each_source_cuts_six_only_at_the_table_and_two_nether_slabs_carve_one_block() {
    let mut pack = Inventory::default();
    for s in slabs().filter(|s| *s != stack(44, 2) && s.id != 4153) {
        let full = placement::block(s).unwrap().slab().unwrap().source;
        let ingredient = stack(full.launch_id(), u64::from(full.variant()));
        for row in [0, 3, 6] {
            let mut pack = Inventory::default();
            let mut grid = CraftGrid::default();
            grid.slots[row..row + 3].fill(Some(ingredient));
            assert_eq!(grid.collect(false, &mut pack), None);
            assert_eq!(
                grid.collect(true, &mut pack),
                Some(Stack { count: 6, ..s }),
                "{s:?}"
            );
            assert_eq!(grid.slots, [None; 9]);
            grid.slots[row..row + 3].fill(Some(ingredient));
            grid.slots[row + 1] = Some(Stack::one(if ingredient.id == 133 { 1 } else { 133 }));
            let before = grid.slots;
            assert_eq!(grid.result(true), None);
            assert_eq!(grid.slots, before);
        }
    }
    for mask in 0..8 {
        let mut grid = CraftGrid::default();
        for (i, slot) in grid.slots[..3].iter_mut().enumerate() {
            *slot = Some(Stack::one(if mask & (1 << i) == 0 { 24 } else { 132 }));
        }
        assert_eq!(
            grid.result(true),
            Some(Stack {
                count: 6,
                ..stack(44, 1)
            })
        );
        for wrong in [130, 131] {
            grid.slots[1] = Some(Stack::one(wrong));
            assert_eq!(grid.result(true), None);
        }
    }
    let mut grid = CraftGrid::default();
    grid.slots[1] = Some(stack(137, 4));
    for bad in [stack(137, 5), stack(44, 4), stack(138, 0), stack(137, 8)] {
        grid.slots[4] = Some(bad);
        assert_eq!(grid.result(false), None);
    }
    grid.slots[4] = grid.slots[1];
    assert_eq!(grid.collect(false, &mut pack), Some(Stack::one(136)));
    assert_eq!(grid.slots, [None; 9]);
}

#[test]
fn slab_fuel_counts_survive_reloading_a_working_furnace() {
    for s in slabs() {
        let wooden = s.id == 138 && !matches!(s.meta, 10 | 11) || s == stack(44, 2);
        let wool = s.id == 147;
        let count = if wool { 4 } else { 2 };
        assert_eq!(
            s.fuel_ticks(),
            if wool {
                50
            } else if wooden {
                150
            } else {
                0
            }
        );
        let mut f = Furnace {
            input: Some(Stack::one(4)),
            fuel: Some(Stack { count, ..s }),
            ..Default::default()
        };
        for _ in 0..150 {
            f.tick();
        }
        assert_eq!(f.output, None);
        assert_eq!(f.fuel.unwrap().count, if wooden || wool { 1 } else { 2 });
        let mut f: Furnace = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        for _ in 0..50 {
            f.tick();
        }
        assert_eq!(f.output, (wooden || wool).then_some(Stack::one(1)));
    }
    for meta in [12, 13] {
        assert_eq!(stack(138, meta).fuel_ticks(), 150);
    }
    assert_eq!(stack(138, 14).fuel_ticks(), 0);
}

#[test]
fn side_height_selects_the_same_preview_and_edit_for_all_families_and_modes() {
    let mut w = World::new(65);
    let mut p = Player::in_world(&w);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    w.set(16, 116, -1, Block::Stone);
    for s in slabs() {
        let slab = placement::block(s).unwrap().slab().unwrap();
        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
            actor.mode = mode;
            for (height, top) in [(0.25, false), (0.5, false), (0.75, true)] {
                p.relocate([16.5, 115., 2.5]);
                p.sneaking = height != 0.25;
                point(&mut p, [16.5, 116. + height, 0.]);
                for old in [Block::Air, Block::Water, Block::FlowingWater] {
                    w.set(16, 116, 0, old);
                    actor.pack.items.belt[0] = Some(s);
                    let target = placement::target(&mut w, &p, Some(s)).unwrap();
                    assert_eq!(target.hit, (WALL, PLACE));
                    let (preview, bounds) = target.slab_preview(&p).unwrap();
                    assert_eq!(preview, PLACE);
                    assert_eq!(bounds.min[1], if top { 8 } else { 0 });
                    let result = life.act_from(
                        &mut w,
                        &mut actor,
                        aim(&p, target),
                        false,
                        Some(Command::Use),
                        Some(&p),
                    );
                    assert_eq!(result.changed, Some(PLACE), "{s:?} {mode:?} {old:?}");
                    let expected = if top { slab.upper } else { slab.lower }
                        .with_waterlogged(old == Block::Water);
                    assert_eq!(w.get(16, 116, 0), expected);
                    assert_eq!(
                        actor.pack.items.belt[0],
                        (mode == Mode::Creative).then_some(s)
                    );
                    actor.pack.items.belt[0] = Some(s);
                    p.relocate([16.5, if top { 114. } else { 116. }, 2.5]);
                    point(&mut p, [16.5, 116.5, 0.5]);
                    let target = placement::target(&mut w, &p, Some(s)).unwrap();
                    let (dest, additional) = target.slab_preview(&p).unwrap();
                    assert_eq!(dest, PLACE);
                    assert_eq!(additional.min[1], if top { 0 } else { 8 });
                    let result = life.act_from(
                        &mut w,
                        &mut actor,
                        aim(&p, target),
                        false,
                        Some(Command::Use),
                        Some(&p),
                    );
                    assert_eq!(result.changed, Some(PLACE));
                    assert_eq!(w.get(16, 116, 0), slab.double);
                    p.relocate([16.5, 115., 2.5]);
                    p.sneaking = height != 0.25;
                    point(&mut p, [16.5, 116. + height, 0.]);
                }
            }
        }
    }
}

#[test]
fn placing_between_water_sources_fills_only_the_missing_half() {
    use Block::{
        Air, FallingWater, FlowingWater, Water, WetMangroveRoots, WetOakStairsEast,
        WetOakStairsWest, WetOpenBambooTrapdoorEast, WetUpperOpenCherryTrapdoorWest,
        WhiteStainedGlassPaneWaterlogged as Pane,
    };
    let mut w = World::new(65);
    let mut player = Player::in_world(&w);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    w.set(16, 116, -1, Block::Stone);
    for s in slabs() {
        let slab = placement::block(s).unwrap().slab().unwrap();
        for (height, half) in [(0.25, slab.lower), (0.75, slab.upper)] {
            let wet = half.with_waterlogged(true);
            player.relocate([16.5, 115., 2.5]);
            point(&mut player, [16.5, 116. + height, 0.]);
            for (old, west, east, south, expected) in [
                (Air, Water, Water, Air, wet),
                (Air, Pane, wet, Air, wet),
                (FlowingWater, Pane, Air, Water, wet),
                (Air, Water, FlowingWater, FallingWater, half),
                (FallingWater, Pane, Air, Air, half),
                (Air, half, Water, Air, half),
                (Air, WetOakStairsEast, Water, Air, half),
                (Air, Water, WetOakStairsWest, Air, half),
                (Air, WetOakStairsWest, WetOakStairsEast, Air, wet),
                (Air, WetMangroveRoots, WetMangroveRoots, Air, half),
                (FlowingWater, WetMangroveRoots, Water, Air, half),
                (Water, WetMangroveRoots, WetMangroveRoots, Air, wet),
                (
                    Air,
                    WetOpenBambooTrapdoorEast,
                    WetUpperOpenCherryTrapdoorWest,
                    Air,
                    half,
                ),
                (
                    Air,
                    WetUpperOpenCherryTrapdoorWest,
                    WetOpenBambooTrapdoorEast,
                    Air,
                    wet,
                ),
            ] {
                w.set(16, 116, 0, old);
                w.set(15, 116, 0, west);
                w.set(17, 116, 0, east);
                w.set(16, 116, 1, south);
                actor.pack.items.belt[0] = Some(s);
                let target = placement::target(&mut w, &player, Some(s)).unwrap();
                assert_eq!(target.hit, (WALL, PLACE));
                let result = life.act_from(
                    &mut w,
                    &mut actor,
                    aim(&player, target),
                    false,
                    Some(Command::Use),
                    Some(&player),
                );
                assert_eq!(result.changed, Some(PLACE));
                assert_eq!(
                    w.get(16, 116, 0),
                    expected,
                    "{s:?} {west:?} {east:?} {south:?}"
                );
                assert_eq!(w.get(15, 116, 0), west);
                assert_eq!(w.get(17, 116, 0), east);
                assert_eq!(w.get(16, 116, 1), south);
                assert!(actor.pack.items.belt[0].is_none());
            }
        }
    }
}

#[test]
fn adjacent_target_merge_checks_material_and_rejects_body_overlap() {
    let mut w = World::new(53);
    let mut p = Player::in_world(&w);
    p.relocate([16.5, 115., 2.5]);
    point(&mut p, [16.5, 116.75, 0.]);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    w.set(16, 116, -1, Block::Stone);
    w.set(16, 116, 0, Block::OakSlab);
    for s in [
        stack(138, 1),
        stack(44, 2),
        stack(137, 1),
        stack(4153, 0),
        stack(138, 0),
    ] {
        actor.pack.items.belt[0] = Some(s);
        let target = placement::target(&mut w, &p, Some(s)).unwrap();
        assert_eq!(target.hit, (WALL, PLACE));
        assert_eq!(target.slab_preview(&p).is_some(), s == stack(138, 0));
        if s == stack(138, 0) {
            let mut other = p;
            other.relocate([16.5, 116.5, 0.5]);
            assert!(!target.clear_of(&other));
            life.entity([16.5, 116.5, 0.5], Body::Creature(Creature::Sheep), 8);
        }
        let result = life.act_from(
            &mut w,
            &mut actor,
            aim(&p, target),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert_eq!(result.changed, None);
        assert_eq!(w.get(16, 116, 0), Block::OakSlab);
        assert_eq!(actor.pack.items.belt[0], Some(s));
    }
    life.entities.clear();
    let target = placement::target(&mut w, &p, actor.pack.items.belt[0]).unwrap();
    let result = life.act_from(
        &mut w,
        &mut actor,
        aim(&p, target),
        false,
        Some(Command::Use),
        Some(&p),
    );
    assert_eq!(result.changed, Some(PLACE));
    assert_eq!(w.get(16, 116, 0), Block::DoubleOakSlab);
}

#[test]
fn filling_the_other_half_neither_pops_a_mount_nor_leaves_it_after_removal() {
    for (base, dy, id, half) in [
        (Block::UpperBirchSlab, 1, 69, stack(138, 2)),
        (Block::UpperSmoothStoneSlab, 1, 66, stack(137, 6)),
        (Block::UpperSlab, 1, 331, stack(44, 0)),
        (Block::SandstoneSlab, -1, 77, stack(44, 1)),
    ] {
        let mut w = World::new(104);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mount = [16, 116 + dy, 0];
        let aim = Aim {
            feet: [16.5, 116., 2.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((PLACE, mount)),
            can_place: true,
        };
        w.set(16, 116, 0, base);
        a.pack.items.belt[0] = Some(Stack::one(id));
        assert_eq!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            Some(mount)
        );
        let attached = w.get(16, mount[1], 0);
        assert_ne!(attached, Block::Air);
        let merge = Aim {
            hit: Some((PLACE, [16, 116 - dy, 0])),
            ..aim
        };
        a.pack.items.belt[0] = Some(half);
        assert_eq!(
            l.act(&mut w, &mut a, merge, false, Some(Command::Use))
                .changed,
            Some(PLACE)
        );
        let step = |w: &mut World, l: &mut Life| {
            for _ in 0..3 {
                l.tick(w, &[aim.feet]);
            }
        };
        step(&mut w, &mut l);
        assert_eq!(w.get(16, 116, 0), base.slab().unwrap().double);
        assert_eq!(w.get(16, mount[1], 0), attached);
        assert!(l.change(&mut w, PLACE, Block::Air));
        step(&mut w, &mut l);
        assert_eq!(w.get(16, mount[1], 0), Block::Air);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(id)))
                .count(),
            1
        );
    }
}
